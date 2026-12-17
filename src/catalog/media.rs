use std::{
    fs,
    io::{self, Read, Write},
    net::{Ipv4Addr, Ipv6Addr},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime},
};

use sha2::{Digest, Sha256};
use thiserror::Error;
use url::{Host, Url};

pub const MAX_ICON_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_SCREENSHOT_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: u32 = 5;

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("invalid media URL: {0}")]
    InvalidUrl(String),
    #[error("download failed: {0}")]
    Http(String),
    #[error("media file exceeds size limit ({0} bytes)")]
    TooLarge(u64),
    #[error("cache I/O error: {0}")]
    Io(#[from] io::Error),
}

#[derive(Clone)]
pub struct MediaCache {
    root: PathBuf,
}

impl MediaCache {
    pub fn default_location() -> Self {
        let root = meridian_dirs::cache_home().join("agora").join("media");
        Self { root }
    }

    pub fn in_dir(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn cached_path(&self, raw_url: &str) -> Option<PathBuf> {
        let url = validate_media_url(raw_url).ok()?;
        let path = self.target_path(&url);
        path.is_file().then_some(path)
    }

    pub fn fetch(&self, raw_url: &str, max_bytes: u64) -> Result<PathBuf, MediaError> {
        let url = validate_media_url(raw_url)?;
        let target = self.target_path(&url);
        if target.is_file() {
            touch_mtime(&target);
            return Ok(target);
        }

        fs::create_dir_all(&self.root)?;
        let bytes = download_bounded(url.as_str(), max_bytes)?;

        let mut tmp = tempfile::NamedTempFile::new_in(&self.root)?;
        tmp.write_all(&bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&target)
            .map_err(|err| MediaError::Io(err.error))?;

        if let Err(error) = evict_lru_to_cap(&self.root, MAX_CACHE_BYTES) {
            tracing::debug!("media cache eviction failed: {error}");
        }
        Ok(target)
    }

    fn target_path(&self, url: &Url) -> PathBuf {
        let mut hasher = Sha256::new();
        hasher.update(url.as_str().as_bytes());
        let digest = hex::encode(hasher.finalize());
        let ext = safe_extension(url.path());
        self.root.join(format!("{digest}.{ext}"))
    }
}

pub fn validate_media_url(raw_url: &str) -> Result<Url, MediaError> {
    let url = Url::parse(raw_url.trim()).map_err(|err| MediaError::InvalidUrl(err.to_string()))?;
    if url.scheme() != "https" {
        return Err(MediaError::InvalidUrl(format!(
            "unsupported scheme {}",
            url.scheme()
        )));
    }
    let Some(host) = url.host() else {
        return Err(MediaError::InvalidUrl("missing host".to_owned()));
    };
    if is_blocked_host(&host) {
        return Err(MediaError::InvalidUrl(format!(
            "blocked local or private host {host}"
        )));
    }
    Ok(url)
}

fn is_blocked_host(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(domain) => {
            domain.eq_ignore_ascii_case("localhost")
                || domain.rsplit_once('.').is_some_and(|(_, tld)| {
                    tld.eq_ignore_ascii_case("localhost") || tld.eq_ignore_ascii_case("local")
                })
        }
        Host::Ipv4(ip) => is_private_v4(*ip),
        Host::Ipv6(ip) => is_private_v6(*ip),
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_private_v4(mapped);
    }
    let segments = ip.segments();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || (segments[0] & 0xffc0) == 0xfe80
}

fn safe_extension(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("png") => "png",
        Some("jpg" | "jpeg") => "jpg",
        Some("webp") => "webp",
        Some("svg") => "svg",
        Some("gif") => "gif",
        Some("avif") => "avif",
        _ => "img",
    }
}

fn http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        #[expect(
            deprecated,
            reason = "ring avoids pulling aws-lc-rs C/cmake build dependencies"
        )]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(provider)
            .build();
        ureq::Agent::config_builder()
            .https_only(true)
            .timeout_resolve(Some(CONNECT_TIMEOUT))
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(READ_TIMEOUT))
            .max_redirects(MAX_REDIRECTS)
            .tls_config(tls)
            .build()
            .into()
    })
}

fn download_bounded(url: &str, max_bytes: u64) -> Result<Vec<u8>, MediaError> {
    let response = http_agent()
        .get(url)
        .call()
        .map_err(|err| MediaError::Http(err.to_string()))?;

    let mut body = response.into_body();
    let mut reader = body.as_reader().take(max_bytes + 1);
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(MediaError::TooLarge(max_bytes));
    }
    Ok(bytes)
}

fn touch_mtime(path: &Path) {
    if let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

pub fn evict_lru_to_cap(dir: &Path, cap_bytes: u64) -> io::Result<usize> {
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total: u64 = 0;

    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let size = meta.len();
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        total = total.saturating_add(size);
        files.push((path, size, modified));
    }

    if total <= cap_bytes {
        return Ok(0);
    }

    files.sort_by_key(|(_, _, modified)| *modified);
    let mut evicted = 0;
    for (path, size, _) in files {
        if total <= cap_bytes {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
            evicted += 1;
        }
    }
    Ok(evicted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_https_and_private_urls() {
        assert!(validate_media_url("http://dl.flathub.org/a.png").is_err());
        assert!(validate_media_url("file:///etc/passwd").is_err());
        assert!(validate_media_url("https://localhost/a.png").is_err());
        assert!(validate_media_url("https://127.0.0.1/a.png").is_err());
        assert!(validate_media_url("https://192.168.1.5/a.png").is_err());
        assert!(validate_media_url("https://[::1]/a.png").is_err());
        assert!(validate_media_url("https://dl.flathub.org/media/app.png").is_ok());
    }

    #[test]
    fn evicts_oldest_files_until_under_cap() {
        let dir = tempfile::tempdir().unwrap();
        let older = dir.path().join("old.png");
        let newer = dir.path().join("new.png");
        fs::write(&older, vec![1_u8; 600]).unwrap();
        let past = SystemTime::now() - Duration::from_secs(60);
        fs::OpenOptions::new()
            .write(true)
            .open(&older)
            .unwrap()
            .set_modified(past)
            .unwrap();
        fs::write(&newer, vec![2_u8; 600]).unwrap();

        let evicted = evict_lru_to_cap(dir.path(), 700).unwrap();
        assert_eq!(evicted, 1);
        assert!(!older.exists());
        assert!(newer.exists());
    }
}
