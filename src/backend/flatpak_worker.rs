use std::{
    fs::{self, File, Permissions},
    io::{self, BufReader, BufWriter, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::Path,
    process::{Child, ChildStdout, Command, ExitCode, Stdio},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use libappstream::gio::{self, prelude::CancellableExt};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    backend::flatpak::{self, TransactionSpec},
    model::{ActiveJob, BackendError, JobKind, JobPhase},
};

const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;
const GRACEFUL_CANCEL_TIMEOUT: Duration = Duration::from_millis(350);
const WORKER_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_READ_TIMEOUT: Duration = Duration::from_millis(100);
const HANDSHAKE_TOKEN_LEN: usize = 32;

#[derive(Debug, Serialize, Deserialize)]
struct WorkerFrame {
    event: WorkerEvent,
}

#[derive(Debug, Serialize, Deserialize)]
enum WorkerEvent {
    Progress(ActiveJob),
    DoneOk { message: String },
    DoneErr { error: BackendError },
}

pub struct FlatpakWorkerHandle {
    cancel_stream: Mutex<Option<UnixStream>>,
    child: Arc<Mutex<Option<Child>>>,
    cancellable: Mutex<Option<gio::Cancellable>>,
    applying: Arc<AtomicBool>,
    canceled: Arc<AtomicBool>,
    done: Arc<(Mutex<bool>, Condvar)>,
    exited: Arc<(Mutex<bool>, Condvar)>,
    kill_scheduled: AtomicBool,
    cancel_deadline: Mutex<Option<Instant>>,
}

impl FlatpakWorkerHandle {
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::SeqCst);
        if let Ok(guard) = self.cancellable.lock()
            && let Some(cancellable) = guard.as_ref()
        {
            cancellable.cancel();
        }
        if let Ok(mut guard) = self.cancel_stream.lock()
            && let Some(stream) = guard.take()
        {
            let _ = stream.shutdown(Shutdown::Write);
        }
        if self.applying.load(Ordering::Acquire) {
            return;
        }
        let deadline = self.record_cancel_deadline();
        if self.kill_scheduled.swap(true, Ordering::AcqRel) {
            return;
        }
        let child = Arc::clone(&self.child);
        let applying = Arc::clone(&self.applying);
        let done = Arc::clone(&self.done);
        // libostree does not abort an in-flight static-delta HTTP transfer on GCancellable,
        // so terminate the worker if it stays stuck downloading past the graceful window.
        let _ = thread::Builder::new()
            .name("flatpak-cancel".to_owned())
            .spawn(move || wait_and_kill_child(&done, &child, &applying, deadline));
    }

    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    fn record_cancel_deadline(&self) -> Instant {
        let fallback = Instant::now() + GRACEFUL_CANCEL_TIMEOUT;
        self.cancel_deadline
            .lock()
            .map_or(fallback, |mut guard| *guard.get_or_insert(fallback))
    }

    fn mark_done(&self) {
        let (lock, cv) = &*self.done;
        if let Ok(mut finished) = lock.lock() {
            *finished = true;
        }
        cv.notify_all();
    }

    fn attach_child(&self, mut child: Child, cancel_stream: UnixStream) -> bool {
        if let Some(stdout) = child.stdout.take() {
            let _ = spawn_exit_watcher(stdout, None, None, Some(Arc::clone(&self.exited)));
        }
        if let Ok(mut guard) = self.child.lock() {
            *guard = Some(child);
        }
        if let Ok(mut guard) = self.cancel_stream.lock() {
            *guard = Some(cancel_stream);
        }
        if self.is_canceled() {
            self.cancel();
            return false;
        }
        true
    }

    fn attach_cancellable(&self, cancellable: &gio::Cancellable) {
        if let Ok(mut guard) = self.cancellable.lock() {
            *guard = Some(cancellable.clone());
        }
        if self.is_canceled() {
            cancellable.cancel();
        }
    }
}

fn wait_and_kill_child(
    done: &(Mutex<bool>, Condvar),
    child: &Mutex<Option<Child>>,
    applying: &AtomicBool,
    deadline: Instant,
) {
    let (lock, cv) = done;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if !remaining.is_zero()
        && let Ok(guard) = lock.lock()
    {
        let _ = cv.wait_timeout_while(guard, remaining, |finished| !*finished);
    }
    if lock.lock().is_ok_and(|finished| *finished) || applying.load(Ordering::Acquire) {
        return;
    }
    if let Ok(mut guard) = child.lock()
        && let Some(proc) = guard.as_mut()
    {
        let _ = proc.kill();
    }
}

pub type WorkerRunner =
    Box<dyn FnOnce(Box<dyn Fn(ActiveJob) + Send + Sync>) -> Result<String, BackendError> + Send>;

pub fn spawn_transaction_worker(
    spec: &TransactionSpec,
) -> (Arc<FlatpakWorkerHandle>, WorkerRunner) {
    let initially_applying = matches!(spec.kind, JobKind::Remove | JobKind::RemoveUnused);
    let handle = Arc::new(FlatpakWorkerHandle {
        cancel_stream: Mutex::new(None),
        child: Arc::new(Mutex::new(None)),
        cancellable: Mutex::new(None),
        applying: Arc::new(AtomicBool::new(initially_applying)),
        canceled: Arc::new(AtomicBool::new(false)),
        done: Arc::new((Mutex::new(false), Condvar::new())),
        exited: Arc::new((Mutex::new(false), Condvar::new())),
        kill_scheduled: AtomicBool::new(false),
        cancel_deadline: Mutex::new(None),
    });
    let spec_owned = spec.clone();
    let runner_handle = Arc::clone(&handle);
    let runner: WorkerRunner =
        Box::new(move |on_progress: Box<dyn Fn(ActiveJob) + Send + Sync>| {
            let outcome = if runner_handle.is_canceled() {
                Err(BackendError::Canceled)
            } else if let Ok((child, stream)) =
                spawn_child_worker(&spec_owned, &runner_handle.exited)
                && let Ok(cancel_stream) = stream.try_clone()
            {
                run_child_worker(
                    &runner_handle,
                    child,
                    stream,
                    cancel_stream,
                    initially_applying,
                    &*on_progress,
                )
            } else {
                run_in_process_worker(&runner_handle, &spec_owned, on_progress)
            };
            runner_handle.mark_done();
            outcome
        });
    (handle, runner)
}

fn run_child_worker(
    handle: &FlatpakWorkerHandle,
    child: Child,
    stream: UnixStream,
    cancel_stream: UnixStream,
    initially_applying: bool,
    on_progress: &(dyn Fn(ActiveJob) + Send + Sync),
) -> Result<String, BackendError> {
    let outcome = if handle.attach_child(child, cancel_stream) {
        read_worker_stream(
            stream,
            &handle.applying,
            &handle.canceled,
            initially_applying,
            on_progress,
        )
    } else {
        drop(stream);
        Err(BackendError::Canceled)
    };
    reap_child(handle);
    if handle.is_canceled() {
        Err(BackendError::Canceled)
    } else {
        outcome
    }
}

fn reap_child(handle: &FlatpakWorkerHandle) {
    if !handle.is_canceled() || handle.applying.load(Ordering::Acquire) {
        if let Ok(mut guard) = handle.child.lock()
            && let Some(mut proc) = guard.take()
        {
            drop(guard);
            let _ = proc.wait();
        }
        handle.mark_done();
        return;
    }

    let deadline = handle.record_cancel_deadline();
    loop {
        let proc_to_wait = {
            let Ok(mut guard) = handle.child.lock() else {
                break;
            };
            let Some(proc) = guard.as_mut() else {
                break;
            };
            match proc.try_wait() {
                Ok(Some(_)) => {
                    guard.take();
                    break;
                }
                Ok(None) | Err(_) => {
                    if Instant::now() >= deadline {
                        let _ = proc.kill();
                        guard.take()
                    } else {
                        None
                    }
                }
            }
        };
        if let Some(mut proc) = proc_to_wait {
            let _ = proc.wait();
            break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            continue;
        }
        let (lock, cv) = &*handle.exited;
        if let Ok(guard) = lock.lock() {
            if *guard {
                let _ = cv.wait_timeout(guard, remaining.min(Duration::from_millis(5)));
            } else {
                let _ = cv.wait_timeout_while(guard, remaining, |exited| !*exited);
            }
        }
    }
    handle.mark_done();
}

fn run_in_process_worker(
    handle: &FlatpakWorkerHandle,
    spec: &TransactionSpec,
    on_progress: Box<dyn Fn(ActiveJob) + Send + Sync>,
) -> Result<String, BackendError> {
    let cancellable = gio::Cancellable::new();
    handle.attach_cancellable(&cancellable);
    if handle.is_canceled() {
        return Err(BackendError::Canceled);
    }
    let cancel_flag = Arc::clone(&handle.canceled);
    flatpak::run_transaction(spec, &cancellable, move |job| {
        if !cancel_flag.load(Ordering::Acquire) {
            on_progress(job);
        }
    })
}

fn generate_handshake_token() -> io::Result<[u8; HANDSHAKE_TOKEN_LEN]> {
    let mut token = [0_u8; HANDSHAKE_TOKEN_LEN];
    File::open("/dev/urandom")?.read_exact(&mut token)?;
    Ok(token)
}

fn constant_time_eq(left: &[u8; HANDSHAKE_TOKEN_LEN], right: &[u8; HANDSHAKE_TOKEN_LEN]) -> bool {
    let mut diff = 0_u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn bind_worker_socket(
    runtime_root: &Path,
) -> io::Result<(tempfile::TempDir, std::path::PathBuf, UnixListener)> {
    let sock_dir = tempfile::Builder::new()
        .prefix("agora-fp-")
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in(runtime_root)?;
    fs::set_permissions(sock_dir.path(), Permissions::from_mode(0o700))?;
    let sock_path = sock_dir.path().join("worker.sock");
    let listener = UnixListener::bind(&sock_path)?;
    fs::set_permissions(&sock_path, Permissions::from_mode(0o600))?;
    Ok((sock_dir, sock_path, listener))
}

fn spawn_child_worker(
    spec: &TransactionSpec,
    exited: &Arc<(Mutex<bool>, Condvar)>,
) -> io::Result<(Child, UnixStream)> {
    let exe = std::env::current_exe()?;
    let runtime_root = meridian_dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
    let (sock_dir, sock_path, listener) = bind_worker_socket(&runtime_root)?;
    let token = generate_handshake_token()?;

    let mut child = Command::new(exe)
        .arg("--flatpak-worker")
        .arg(&sock_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take()
        && let Err(error) = stdin.write_all(&token)
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }

    let mut stream = match accept_with_timeout_notifying(
        &listener,
        &mut child,
        WORKER_CONNECT_TIMEOUT,
        &token,
        Some(Arc::clone(exited)),
    ) {
        Ok(stream) => stream,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };
    drop(listener);
    drop(sock_dir);

    if let Err(error) = write_frame(&mut stream, spec).and_then(|()| stream.flush()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok((child, stream))
}

enum AcceptEvent {
    Connected(io::Result<UnixStream>),
    ChildExited,
}

fn verify_peer_token(
    stream: &mut UnixStream,
    expected_token: &[u8; HANDSHAKE_TOKEN_LEN],
    remaining: Duration,
) -> bool {
    let _ = stream.set_read_timeout(Some(remaining.min(HANDSHAKE_READ_TIMEOUT)));
    let mut received = [0_u8; HANDSHAKE_TOKEN_LEN];
    if stream.read_exact(&mut received).is_err() || !constant_time_eq(&received, expected_token) {
        return false;
    }
    let _ = stream.set_read_timeout(None);
    true
}

fn spawn_accept_thread(
    listener: UnixListener,
    expected_token: [u8; HANDSHAKE_TOKEN_LEN],
    deadline: Instant,
    tx: mpsc::Sender<AcceptEvent>,
    done: Arc<AtomicBool>,
) -> io::Result<thread::JoinHandle<()>> {
    thread::Builder::new()
        .name("flatpak-accept".to_owned())
        .spawn(move || {
            let result = loop {
                if done.load(Ordering::Acquire) {
                    return;
                }
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        if done.load(Ordering::Acquire) {
                            return;
                        }
                        let remaining = deadline.saturating_duration_since(Instant::now());
                        if remaining.is_zero() {
                            return;
                        }
                        if verify_peer_token(&mut stream, &expected_token, remaining) {
                            break Ok(stream);
                        }
                    }
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                    Err(err) => break Err(err),
                }
            };
            if !done.load(Ordering::Acquire) {
                let _ = tx.send(AcceptEvent::Connected(result));
            }
        })
}

fn spawn_exit_watcher(
    mut stdout: ChildStdout,
    tx: Option<mpsc::Sender<AcceptEvent>>,
    done: Option<Arc<AtomicBool>>,
    exited: Option<Arc<(Mutex<bool>, Condvar)>>,
) -> io::Result<()> {
    thread::Builder::new()
        .name("flatpak-exit".to_owned())
        .spawn(move || {
            let mut buf = [0_u8; 64];
            loop {
                match stdout.read(&mut buf) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            if let Some(exited) = exited {
                let (lock, cv) = &*exited;
                if let Ok(mut flag) = lock.lock() {
                    *flag = true;
                }
                cv.notify_all();
            }
            if let (Some(tx), Some(done)) = (tx, done)
                && !done.load(Ordering::Acquire)
            {
                let _ = tx.send(AcceptEvent::ChildExited);
            }
        })?;
    Ok(())
}

#[cfg(test)]
fn accept_with_timeout(
    listener: &UnixListener,
    child: &mut Child,
    timeout: Duration,
    expected_token: &[u8; HANDSHAKE_TOKEN_LEN],
) -> io::Result<UnixStream> {
    accept_with_timeout_notifying(listener, child, timeout, expected_token, None)
}

fn accept_with_timeout_notifying(
    listener: &UnixListener,
    child: &mut Child,
    timeout: Duration,
    expected_token: &[u8; HANDSHAKE_TOKEN_LEN],
    exited: Option<Arc<(Mutex<bool>, Condvar)>>,
) -> io::Result<UnixStream> {
    if child.try_wait()?.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "flatpak worker exited before connecting",
        ));
    }

    let deadline = Instant::now() + timeout;
    let sock_path = listener
        .local_addr()
        .ok()
        .and_then(|addr| addr.as_pathname().map(Path::to_path_buf));
    let accept_listener = listener.try_clone()?;
    let (tx, rx) = mpsc::channel();
    let done = Arc::new(AtomicBool::new(false));
    if let Some(stdout) = child.stdout.take() {
        spawn_exit_watcher(stdout, Some(tx.clone()), Some(Arc::clone(&done)), exited)?;
    }
    let accept_thread = spawn_accept_thread(
        accept_listener,
        *expected_token,
        deadline,
        tx,
        Arc::clone(&done),
    )?;

    let (outcome, needs_wake) = match rx.recv_timeout(timeout) {
        Ok(AcceptEvent::Connected(result)) => (result, false),
        Ok(AcceptEvent::ChildExited) | Err(mpsc::RecvTimeoutError::Disconnected) => (
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "flatpak worker exited before connecting",
            )),
            true,
        ),
        Err(mpsc::RecvTimeoutError::Timeout) => (
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "timed out waiting for flatpak worker connection",
            )),
            true,
        ),
    };

    done.store(true, Ordering::Release);
    if needs_wake && let Some(path) = sock_path {
        let _ = UnixStream::connect(path);
    }
    let _ = accept_thread.join();
    outcome
}

fn read_worker_stream(
    stream: UnixStream,
    applying: &AtomicBool,
    canceled: &AtomicBool,
    lock_applying: bool,
    on_progress: &(dyn Fn(ActiveJob) + Send + Sync),
) -> Result<String, BackendError> {
    let mut reader = BufReader::new(stream);
    loop {
        let frame: WorkerFrame = match read_frame(&mut reader) {
            Ok(Some(frame)) => frame,
            Ok(None) => {
                return if canceled.load(Ordering::Acquire) {
                    Err(BackendError::Canceled)
                } else {
                    Err(BackendError::Failed(
                        "Flatpak worker ended unexpectedly".to_owned(),
                    ))
                };
            }
            Err(error) => {
                return if canceled.load(Ordering::Acquire) {
                    Err(BackendError::Canceled)
                } else {
                    Err(BackendError::Failed(format!(
                        "Flatpak worker protocol error: {error}"
                    )))
                };
            }
        };
        match frame.event {
            WorkerEvent::Progress(job) => {
                if !lock_applying {
                    applying.store(job.phase == JobPhase::Applying, Ordering::Release);
                }
                if !canceled.load(Ordering::Acquire) {
                    on_progress(job);
                }
            }
            WorkerEvent::DoneOk { message } => return Ok(message),
            WorkerEvent::DoneErr { error } => return Err(error),
        }
    }
}

pub fn run_worker_on_socket(socket_path: &Path) -> ExitCode {
    let mut token = [0_u8; HANDSHAKE_TOKEN_LEN];
    if let Err(error) = io::stdin().read_exact(&mut token) {
        tracing::error!("flatpak worker failed to read handshake token: {error}");
        return ExitCode::FAILURE;
    }
    let mut stream = match UnixStream::connect(socket_path) {
        Ok(stream) => stream,
        Err(error) => {
            tracing::error!("flatpak worker failed to connect to socket: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = stream.write_all(&token).and_then(|()| stream.flush()) {
        tracing::error!("flatpak worker failed to send handshake token: {error}");
        return ExitCode::FAILURE;
    }
    let spec: TransactionSpec = match read_frame(&mut stream) {
        Ok(Some(spec)) => spec,
        Ok(None) => return ExitCode::FAILURE,
        Err(error) => {
            tracing::error!("flatpak worker failed to read request: {error}");
            return ExitCode::FAILURE;
        }
    };

    let cancellable = gio::Cancellable::new();
    if let Ok(mut cancel_reader) = stream.try_clone() {
        let cancel_on_eof = cancellable.clone();
        thread::spawn(move || {
            let mut buf = [0_u8; 16];
            while let Ok(read) = cancel_reader.read(&mut buf) {
                if read == 0 {
                    break;
                }
            }
            cancel_on_eof.cancel();
        });
    }

    let writer = Arc::new(Mutex::new(BufWriter::new(stream)));
    let writer_for_progress = Arc::clone(&writer);
    let outcome = flatpak::run_transaction(&spec, &cancellable, move |job| {
        if let Ok(mut out) = writer_for_progress.lock() {
            let _ = write_frame(
                &mut *out,
                &WorkerFrame {
                    event: WorkerEvent::Progress(job),
                },
            );
            let _ = out.flush();
        }
    });

    let final_event = match outcome {
        Ok(message) => WorkerEvent::DoneOk { message },
        Err(error) => WorkerEvent::DoneErr { error },
    };
    if let Ok(mut out) = writer.lock() {
        let _ = write_frame(&mut *out, &WorkerFrame { event: final_event });
        let _ = out.flush();
    }
    ExitCode::SUCCESS
}

fn write_frame<T: Serialize>(writer: &mut impl Write, value: &T) -> io::Result<()> {
    let payload = toml::to_string(value)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
    let bytes = payload.as_bytes();
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "worker frame exceeds maximum size",
        ));
    }
    let len = u32::try_from(bytes.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "frame length overflow"))?;
    writer.write_all(&len.to_be_bytes())?;
    writer.write_all(bytes)
}

fn read_frame<T: DeserializeOwned>(reader: &mut impl Read) -> io::Result<Option<T>> {
    let mut header = [0_u8; 4];
    match reader.read_exact(&mut header) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(err),
    }
    let len = u32::from_be_bytes(header) as usize;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid worker frame size {len}"),
        ));
    }
    let mut buf = vec![0_u8; len];
    reader.read_exact(&mut buf)?;
    let text = String::from_utf8(buf)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
    let decoded = toml::from_str(&text)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
    Ok(Some(decoded))
}

#[cfg(test)]
mod tests;
