use super::*;

#[test]
fn rejects_non_https_and_private_urls() {
    assert!(validate_media_url("http://dl.flathub.org/a.png").is_err());
    assert!(validate_media_url("file:///etc/passwd").is_err());
    assert!(validate_media_url("https://localhost/a.png").is_err());
    assert!(validate_media_url("https://127.0.0.1/a.png").is_err());
    assert!(validate_media_url("https://100.64.0.1/a.png").is_err());
    assert!(validate_media_url("https://169.254.169.254/latest").is_err());
    assert!(validate_media_url("https://192.168.1.5/a.png").is_err());
    assert!(validate_media_url("https://[::1]/a.png").is_err());
    assert!(validate_media_url("https://[::ffff:127.0.0.1]/a.png").is_err());
    assert!(validate_media_url("https://[::127.0.0.1]/a.png").is_err());
    assert!(validate_media_url("https://dl.flathub.org/media/app.png").is_ok());
}

#[test]
fn validates_redirect_hops_external_links_and_image_sniffing() {
    let base = Url::parse("https://dl.flathub.org/repo/app.png").expect("valid base url");
    assert!(resolve_redirect_url(&base, "https://127.0.0.1/secret").is_err());
    assert!(resolve_redirect_url(&base, "http://dl.flathub.org/app.png").is_err());
    assert!(resolve_redirect_url(&base, "/cdn/app.png").is_ok());

    assert!(validate_external_link("https://www.blender.org").is_some());
    assert!(validate_external_link("http://example.org").is_some());
    assert!(validate_external_link("file:///etc/passwd").is_none());
    assert!(validate_external_link("javascript:alert(1)").is_none());

    assert_eq!(sniff_image_extension(b"\x89PNG\r\n\x1a\n..."), Some("png"));
    assert_eq!(
        sniff_image_extension(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
        Some("svg")
    );
    assert_eq!(sniff_image_extension(b"not an image payload"), None);
}

#[test]
fn evicts_oldest_files_and_indexes_cached_digests() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = MediaCache::in_dir(dir.path().to_path_buf());
    let url = "https://dl.flathub.org/media/demo.png";
    let parsed = validate_media_url(url).expect("valid url");
    let cached = dir.path().join(format!("{}.png", url_digest(&parsed)));
    fs::write(&cached, vec![1_u8; 600]).expect("write cached");

    let index = cache.index_cached_files();
    assert_eq!(
        MediaCache::lookup_indexed(&index, url),
        Some(cached.clone())
    );

    let past = SystemTime::now() - Duration::from_secs(60);
    fs::OpenOptions::new()
        .write(true)
        .open(&cached)
        .expect("open older")
        .set_modified(past)
        .expect("set mtime");
    let newer = dir.path().join("newer.png");
    fs::write(&newer, vec![2_u8; 600]).expect("write newer");

    let evicted = evict_lru_to_cap(dir.path(), 700).expect("evict cache");
    assert_eq!(evicted, 1);
    assert!(!cached.exists());
    assert!(newer.exists());
}

#[test]
fn validate_media_url_blocks_trailing_dot_local_hosts_and_special_ips() {
    for blocked in [
        "https://localhost./a.png",
        "https://sub.localhost./a.png",
        "https://printer.local./a.png",
        "https://0.1.2.3/a.png",
        "https://[64:ff9b::127.0.0.1]/a.png",
        "https://[64:ff9b:1::1]/a.png",
        "https://[2002:7f00:1::1]/a.png",
        "https://[2001::1]/a.png",
        "https://[100::1]/a.png",
        "https://[2001:db8::1]/a.png",
    ] {
        assert!(
            validate_media_url(blocked).is_err(),
            "expected {blocked} to be blocked"
        );
    }
}

#[test]
fn touch_mtime_ignores_fifo_without_blocking() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fifo = dir.path().join("media.fifo");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("run mkfifo");
    assert!(status.success());

    let (tx, rx) = std::sync::mpsc::channel();
    let fifo_clone = fifo.clone();
    std::thread::spawn(move || {
        touch_mtime(&fifo_clone);
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(1))
        .expect("touch_mtime must not block on FIFO");
}
