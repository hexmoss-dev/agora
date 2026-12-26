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

#[test]
fn accept_with_timeout_returns_broken_pipe_when_child_exits_early() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sock_path = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&sock_path).expect("bind");
    let mut child = Command::new("sh")
        .args(["-c", "exit 1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn child");

    let token = [0x5a_u8; HANDSHAKE_TOKEN_LEN];
    let err = accept_with_timeout(&listener, &mut child, Duration::from_secs(2), &token)
        .expect_err("exited child must fail handshake");
    let _ = child.wait();
    assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
}

#[test]
fn accept_with_timeout_returns_timed_out_when_child_stays_silent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sock_path = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&sock_path).expect("bind");
    let mut child = Command::new("sleep")
        .arg("60")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn child");

    let token = [0x5a_u8; HANDSHAKE_TOKEN_LEN];
    let err = accept_with_timeout(&listener, &mut child, Duration::from_millis(60), &token)
        .expect_err("silent child must time out");
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn accept_with_timeout_accepts_peer_connection() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sock_path = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&sock_path).expect("bind");
    let mut child = Command::new("sleep")
        .arg("60")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn child");

    let token = [0x5a_u8; HANDSHAKE_TOKEN_LEN];
    let peer_path = sock_path.clone();
    let client = thread::spawn(move || {
        let mut conn = UnixStream::connect(&peer_path).expect("connect");
        conn.write_all(&token).expect("write token");
        conn.write_all(b"hi").expect("write");
    });

    let mut stream =
        accept_with_timeout(&listener, &mut child, Duration::from_secs(2), &token).expect("accept");
    let mut buf = [0_u8; 2];
    stream.read_exact(&mut buf).expect("read");
    assert_eq!(&buf, b"hi");

    client.join().expect("client thread");
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn bind_worker_socket_restricts_directory_and_socket_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().expect("tempdir");
    let (sock_dir, sock_path, _listener) = bind_worker_socket(root.path()).expect("bind socket");

    let dir_mode = std::fs::metadata(sock_dir.path())
        .expect("stat sock dir")
        .permissions()
        .mode()
        & 0o777;
    let sock_mode = std::fs::metadata(&sock_path)
        .expect("stat sock file")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(dir_mode, 0o700);
    assert_eq!(sock_mode, 0o600);
}

#[test]
fn accept_with_timeout_rejects_impostor_and_accepts_authenticated_peer() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sock_path = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&sock_path).expect("bind");
    let mut child = Command::new("sleep")
        .arg("60")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn child");

    let token = [0x42_u8; HANDSHAKE_TOKEN_LEN];
    let peer_path = sock_path.clone();
    let client = thread::spawn(move || {
        let mut impostor = UnixStream::connect(&peer_path).expect("impostor connect");
        let _ = impostor.write_all(&[0xaa_u8; HANDSHAKE_TOKEN_LEN]);
        let _ = impostor.write_all(b"no");
        drop(impostor);

        let mut genuine = UnixStream::connect(&peer_path).expect("genuine connect");
        genuine.write_all(&token).expect("write token");
        genuine.write_all(b"ok").expect("write payload");
    });

    let mut stream =
        accept_with_timeout(&listener, &mut child, Duration::from_secs(2), &token).expect("accept");
    let mut buf = [0_u8; 2];
    stream.read_exact(&mut buf).expect("read");
    assert_eq!(&buf, b"ok");

    client.join().expect("client thread");
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn accept_with_timeout_times_out_when_only_impostor_connects() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sock_path = dir.path().join("worker.sock");
    let listener = UnixListener::bind(&sock_path).expect("bind");
    let mut child = Command::new("sleep")
        .arg("60")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn child");

    let token = [0x42_u8; HANDSHAKE_TOKEN_LEN];
    let peer_path = sock_path.clone();
    let impostor = thread::spawn(move || {
        let mut conn = UnixStream::connect(&peer_path).expect("impostor connect");
        let _ = conn.write_all(&[0x00_u8; HANDSHAKE_TOKEN_LEN]);
    });

    let err = accept_with_timeout(&listener, &mut child, Duration::from_millis(120), &token)
        .expect_err("impostor must not satisfy handshake");
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);

    impostor.join().expect("impostor thread");
    let _ = child.kill();
    let _ = child.wait();
}

fn dummy_install_spec() -> TransactionSpec {
    TransactionSpec {
        job_id: 99,
        target_key: "flatpak:user:flathub:app/org.demo.Stall/x86_64/stable".to_owned(),
        title: "Stall".to_owned(),
        kind: JobKind::Install,
        scope: FlatpakScope::User,
        action: FlatpakAction::Install {
            remote: "flathub".to_owned(),
            ref_name: "app/org.demo.Stall/x86_64/stable".to_owned(),
        },
    }
}

fn kill_pid_cleanup(pid: u32) {
    let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
}

#[test]
fn run_child_worker_kills_and_reaps_stalled_child_when_pre_canceled() {
    let (handle, _runner) = spawn_transaction_worker(&dummy_install_spec());
    handle.cancel();
    handle.cancel();

    let child = Command::new("sleep")
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn stalled child");
    let child_pid = child.id();
    let (parent_stream, _peer_stream) = UnixStream::pair().expect("socket pair");
    let cancel_stream = parent_stream.try_clone().expect("clone cancel stream");

    let (tx, rx) = mpsc::channel();
    let worker_handle = Arc::clone(&handle);
    let thread = thread::spawn(move || {
        let outcome = run_child_worker(
            &worker_handle,
            child,
            parent_stream,
            cancel_stream,
            false,
            &|_| {},
        );
        let _ = tx.send(outcome);
    });

    if let Ok(outcome) = rx.recv_timeout(Duration::from_secs(2)) {
        thread.join().expect("worker thread");
        assert!(
            matches!(outcome, Err(BackendError::Canceled)),
            "expected Canceled, got {outcome:?}"
        );
    } else {
        kill_pid_cleanup(child_pid);
        let _ = thread.join();
        panic!("run_child_worker hung on pre-canceled stalled child");
    }
}

#[test]
fn run_child_worker_kills_and_reaps_stalled_child_on_early_stream_eof_while_canceled() {
    let (handle, _runner) = spawn_transaction_worker(&dummy_install_spec());

    let child = Command::new("sleep")
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn stalled child");
    let child_pid = child.id();
    let (parent_stream, mut peer_stream) = UnixStream::pair().expect("socket pair");
    let cancel_stream = parent_stream.try_clone().expect("clone cancel stream");

    let (started_tx, started_rx) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    let worker_handle = Arc::clone(&handle);
    let thread = thread::spawn(move || {
        let outcome = run_child_worker(
            &worker_handle,
            child,
            parent_stream,
            cancel_stream,
            false,
            &move |_| {
                let _ = started_tx.send(());
            },
        );
        let _ = tx.send(outcome);
    });

    write_frame(
        &mut peer_stream,
        &WorkerFrame {
            event: WorkerEvent::Progress(ActiveJob {
                id: 99,
                target_key: "k".to_owned(),
                title: "Stall".to_owned(),
                kind: JobKind::Install,
                phase: JobPhase::Downloading,
                progress: Some(0.1),
                status_text: "Downloading".to_owned(),
                allow_cancel: true,
            }),
        },
    )
    .expect("send progress frame");
    peer_stream.flush().expect("flush progress frame");
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("worker stream must deliver initial progress");

    handle.cancel();
    drop(peer_stream);

    if let Ok(outcome) = rx.recv_timeout(Duration::from_secs(2)) {
        thread.join().expect("worker thread");
        assert!(
            matches!(outcome, Err(BackendError::Canceled)),
            "expected Canceled, got {outcome:?}"
        );
    } else {
        kill_pid_cleanup(child_pid);
        let _ = thread.join();
        panic!("run_child_worker hung after early stream EOF while canceled");
    }
}

#[test]
fn repeated_cancel_is_idempotent_and_wakes_immediately_on_fast_exit() {
    let (handle, _runner) = spawn_transaction_worker(&dummy_install_spec());
    for _ in 0..5 {
        handle.cancel();
    }
    assert!(handle.kill_scheduled.load(Ordering::Acquire));

    let child = Command::new("sh")
        .args(["-c", "exit 0"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn fast child");
    let (parent_stream, _peer_stream) = UnixStream::pair().expect("socket pair");
    let cancel_stream = parent_stream.try_clone().expect("clone cancel stream");

    let start = Instant::now();
    let outcome = run_child_worker(&handle, child, parent_stream, cancel_stream, false, &|_| {});
    assert!(matches!(outcome, Err(BackendError::Canceled)));
    assert!(
        start.elapsed() < GRACEFUL_CANCEL_TIMEOUT,
        "fast-exiting canceled child must not block for full grace timeout"
    );
    assert!(handle.done.0.lock().is_ok_and(|finished| *finished));
}
