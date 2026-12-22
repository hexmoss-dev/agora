use std::{
    io::{self, BufReader, BufWriter, Read, Write},
    net::Shutdown,
    os::unix::net::{UnixListener, UnixStream},
    path::Path,
    process::{Child, Command, ExitCode, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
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
    finished: Arc<AtomicBool>,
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
        let child = Arc::clone(&self.child);
        let applying = Arc::clone(&self.applying);
        let finished = Arc::clone(&self.finished);
        // libostree does not abort an in-flight static-delta HTTP transfer on GCancellable,
        // so terminate the worker if it stays stuck downloading past the graceful window.
        thread::spawn(move || {
            thread::sleep(GRACEFUL_CANCEL_TIMEOUT);
            if finished.load(Ordering::Acquire) || applying.load(Ordering::Acquire) {
                return;
            }
            if let Ok(mut guard) = child.lock()
                && let Some(proc) = guard.as_mut()
            {
                let _ = proc.kill();
            }
        });
    }

    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    fn attach_child(&self, child: Child, cancel_stream: UnixStream) -> bool {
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
        finished: Arc::new(AtomicBool::new(false)),
    });
    let spec_owned = spec.clone();
    let runner_handle = Arc::clone(&handle);
    let runner: WorkerRunner =
        Box::new(move |on_progress: Box<dyn Fn(ActiveJob) + Send + Sync>| {
            let outcome = if runner_handle.is_canceled() {
                Err(BackendError::Canceled)
            } else if let Ok((child, stream)) = spawn_child_worker(&spec_owned)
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
            runner_handle.finished.store(true, Ordering::Release);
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
    if let Ok(mut guard) = handle.child.lock()
        && let Some(mut proc) = guard.take()
    {
        let _ = proc.wait();
    }
    if handle.is_canceled() {
        Err(BackendError::Canceled)
    } else {
        outcome
    }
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

fn spawn_child_worker(spec: &TransactionSpec) -> io::Result<(Child, UnixStream)> {
    let exe = std::env::current_exe()?;
    let runtime_root = meridian_dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
    let sock_dir = tempfile::Builder::new()
        .prefix("agora-fp-")
        .tempdir_in(runtime_root)?;
    let sock_path = sock_dir.path().join("worker.sock");
    let listener = UnixListener::bind(&sock_path)?;

    let mut child = Command::new(exe)
        .arg("--flatpak-worker")
        .arg(&sock_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()?;

    let mut stream = match accept_with_timeout(&listener, &mut child, WORKER_CONNECT_TIMEOUT) {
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

fn accept_with_timeout(
    listener: &UnixListener,
    child: &mut Child,
    timeout: Duration,
) -> io::Result<UnixStream> {
    listener.set_nonblocking(true)?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false)?;
                return Ok(stream);
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                if child.try_wait()?.is_some() {
                    return Err(io::Error::new(
                        io::ErrorKind::BrokenPipe,
                        "flatpak worker exited before connecting",
                    ));
                }
                if std::time::Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "timed out waiting for flatpak worker connection",
                    ));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(err) => return Err(err),
        }
    }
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
    let mut stream = match UnixStream::connect(socket_path) {
        Ok(stream) => stream,
        Err(error) => {
            tracing::error!("flatpak worker failed to connect to socket: {error}");
            return ExitCode::FAILURE;
        }
    };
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
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::{
        backend::flatpak::FlatpakAction,
        model::{FlatpakScope, LocalFileKind, LocalPackageInfo},
    };

    #[test]
    fn roundtrips_transaction_specs_and_worker_events() {
        let specs = [
            TransactionSpec {
                job_id: 1,
                target_key: "flatpak:user:flathub:app/org.demo.App/x86_64/stable".to_owned(),
                title: "Demo".to_owned(),
                kind: JobKind::Install,
                scope: FlatpakScope::User,
                action: FlatpakAction::Install {
                    remote: "flathub".to_owned(),
                    ref_name: "app/org.demo.App/x86_64/stable".to_owned(),
                },
            },
            TransactionSpec {
                job_id: 2,
                target_key: "unused-user".to_owned(),
                title: "Unused".to_owned(),
                kind: JobKind::RemoveUnused,
                scope: FlatpakScope::User,
                action: FlatpakAction::RemoveUnused,
            },
            TransactionSpec {
                job_id: 3,
                target_key: "local:/tmp/demo.flatpakref".to_owned(),
                title: "Demo".to_owned(),
                kind: JobKind::InstallLocal,
                scope: FlatpakScope::System,
                action: FlatpakAction::InstallLocal(LocalPackageInfo {
                    path: PathBuf::from("/tmp/demo.flatpakref"),
                    kind: LocalFileKind::FlatpakRef,
                    name: "Demo".to_owned(),
                    id: Some("org.demo.App".to_owned()),
                    version: None,
                    summary: None,
                    remote_url: Some("https://dl.flathub.org/repo/".to_owned()),
                    signed: true,
                    size_bytes: 512,
                }),
            },
        ];

        for spec in specs {
            let mut buf = Vec::new();
            write_frame(&mut buf, &spec).expect("encode spec");
            let mut cursor = buf.as_slice();
            let decoded: TransactionSpec = read_frame(&mut cursor)
                .expect("decode spec")
                .expect("present");
            assert_eq!(decoded.job_id, spec.job_id);
            assert_eq!(decoded.title, spec.title);
        }

        let events = [
            WorkerEvent::Progress(ActiveJob {
                id: 1,
                target_key: "k".to_owned(),
                title: "Demo".to_owned(),
                kind: JobKind::Install,
                phase: JobPhase::Downloading,
                progress: Some(0.5),
                status_text: "Downloading".to_owned(),
                allow_cancel: true,
            }),
            WorkerEvent::DoneOk {
                message: "Installed".to_owned(),
            },
            WorkerEvent::DoneErr {
                error: BackendError::Canceled,
            },
            WorkerEvent::DoneErr {
                error: BackendError::Failed("boom".to_owned()),
            },
        ];
        for event in events {
            let mut buf = Vec::new();
            write_frame(&mut buf, &WorkerFrame { event }).expect("encode event");
            let mut cursor = buf.as_slice();
            let decoded: WorkerFrame = read_frame(&mut cursor)
                .expect("decode event")
                .expect("present");
            assert!(matches!(
                decoded.event,
                WorkerEvent::Progress(_) | WorkerEvent::DoneOk { .. } | WorkerEvent::DoneErr { .. }
            ));
        }
    }

    #[test]
    fn rejects_oversized_or_zero_length_frames() {
        let zero = 0_u32.to_be_bytes();
        let mut cursor = zero.as_slice();
        assert!(read_frame::<WorkerFrame>(&mut cursor).is_err());

        let huge = ((MAX_FRAME_BYTES as u32) + 1).to_be_bytes();
        let mut cursor = huge.as_slice();
        assert!(read_frame::<WorkerFrame>(&mut cursor).is_err());
    }
}
