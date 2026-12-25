use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

use super::{MAX_SYS_READ_BYTES, read_text, read_text_bounded};

pub(crate) fn run_on_fifo<T: Send + 'static>(
    name: &str,
    read: impl FnOnce(PathBuf) -> T + Send + 'static,
) -> T {
    let dir = tempfile::tempdir().expect("tempdir");
    let fifo_path = dir.path().join(name);
    let status = Command::new("mkfifo")
        .arg(&fifo_path)
        .status()
        .expect("spawn mkfifo");
    assert!(
        status.success(),
        "mkfifo failed for {}",
        fifo_path.display()
    );

    let (tx, rx) = mpsc::channel();
    let fifo_for_thread = fifo_path.clone();
    let handle = thread::spawn(move || {
        let _ = tx.send(read(fifo_for_thread));
    });

    if let Ok(outcome) = rx.recv_timeout(Duration::from_millis(500)) {
        handle.join().expect("reader thread");
        outcome
    } else {
        drop(OpenOptions::new().write(true).open(&fifo_path));
        let _ = handle.join();
        panic!(
            "reading FIFO {} blocked instead of failing fast",
            fifo_path.display()
        );
    }
}

#[test]
fn reads_regular_files_up_to_limit_and_rejects_oversized() {
    let dir = tempfile::tempdir().expect("tempdir");
    let exact = dir.path().join("exact.txt");
    let limit = usize::try_from(MAX_SYS_READ_BYTES).expect("64 KiB fits in usize");
    fs::write(&exact, "a".repeat(limit)).expect("write exact");
    assert_eq!(read_text(&exact).expect("read exact").len(), limit);

    let oversized = dir.path().join("oversized.txt");
    fs::write(&oversized, "a".repeat(limit + 1)).expect("write oversized");
    let err = read_text(&oversized).expect_err("oversized must fail");
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);

    let custom = dir.path().join("custom.txt");
    fs::write(&custom, "12345").expect("write custom");
    assert_eq!(read_text_bounded(&custom, 5).expect("exact 5"), "12345");
    let err = read_text_bounded(&custom, 4).expect_err("over 4 must fail");
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}

#[test]
fn rejects_fifo_directory_device_invalid_utf8_and_missing_paths() {
    let dir = tempfile::tempdir().expect("tempdir");
    let dir_err = read_text(dir.path()).expect_err("directory must fail");
    assert_eq!(dir_err.kind(), io::ErrorKind::InvalidInput);

    let dev_err = read_text(Path::new("/dev/null")).expect_err("device must fail");
    assert_eq!(dev_err.kind(), io::ErrorKind::InvalidInput);

    let fifo_err = run_on_fifo("state.fifo", |path| read_text(&path))
        .expect_err("FIFO must fail without blocking");
    assert_eq!(fifo_err.kind(), io::ErrorKind::InvalidInput);

    let bad_utf8 = dir.path().join("bad.bin");
    fs::write(&bad_utf8, [0xff, 0xfe]).expect("write invalid utf8");
    let utf8_err = read_text(&bad_utf8).expect_err("invalid utf8 must fail");
    assert_eq!(utf8_err.kind(), io::ErrorKind::InvalidData);

    let missing_err = read_text(&dir.path().join("missing.toml")).expect_err("missing must fail");
    assert_eq!(missing_err.kind(), io::ErrorKind::NotFound);
}
