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
pub const MAX_DESCRIPTOR_BYTES: u64 = 1024 * 1024;
pub const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: usize = 5;

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("invalid media URL: {0}")]
    InvalidUrl(String),
    #[error("download failed: {0}")]
    Http(String),
    #[error("media file exceeds size limit ({0} bytes)")]
    TooLarge(u64),
    #[error("too many redirects")]
    TooManyRedirects,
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

    pub fn fetch(&self, raw_url: &str, max_bytes: u64) -> Result<PathBuf, MediaError> {
        let url = validate_media_url(raw_url)?;
        if let Some(existing) = self.cached_path(url.as_str()) {
            touch_mtime(&existing);
            return Ok(existing);
        }

        fs::create_dir_all(&self.root)?;
        let bytes = download_https_bounded(url.as_str(), max_bytes)?;
        if bytes.is_empty() {
            return Err(MediaError::Http("empty response body".to_owned()));
        }
        let target = self.target_path_with_bytes(&url, &bytes);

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

    pub fn cached_path(&self, raw_url: &str) -> Option<PathBuf> {
        let url = validate_media_url(raw_url).ok()?;
        let direct = self.target_path(&url, safe_extension(url.path()));
        if direct.is_file() {
            return Some(direct);
        }
        let digest = url_digest(&url);
        for ext in ["png", "jpg", "webp", "gif", "avif", "svg"] {
            let candidate = self.root.join(format!("{digest}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    fn target_path_with_bytes(&self, url: &Url, bytes: &[u8]) -> PathBuf {
        let ext = sniff_image_extension(bytes).unwrap_or_else(|| safe_extension(url.path()));
        self.target_path(url, ext)
    }

    fn target_path(&self, url: &Url, ext: &str) -> PathBuf {
        let digest = url_digest(url);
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

pub fn validate_external_link(raw_url: &str) -> Option<String> {
    let url = Url::parse(raw_url.trim()).ok()?;
    matches!(url.scheme(), "https" | "http").then(|| url.to_string())
}

pub fn resolve_redirect_url(current: &Url, location: &str) -> Result<Url, MediaError> {
    let joined = current
        .join(location.trim())
        .map_err(|err| MediaError::InvalidUrl(err.to_string()))?;
    validate_media_url(joined.as_str())
}

pub fn download_https_bounded(raw_url: &str, max_bytes: u64) -> Result<Vec<u8>, MediaError> {
    let mut current = validate_media_url(raw_url)?;
    let agent = http_agent();

    for _ in 0..=MAX_REDIRECTS {
        let response = agent
            .get(current.as_str())
            .header("User-Agent", concat!("Agora/", env!("CARGO_PKG_VERSION")))
            .call()
            .map_err(|err| MediaError::Http(err.to_string()))?;
        let status = response.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let location = response
                .headers()
                .get("location")
                .and_then(|val| val.to_str().ok())
                .ok_or_else(|| MediaError::Http("redirect missing Location header".to_owned()))?;
            current = resolve_redirect_url(&current, location)?;
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(MediaError::Http(format!("HTTP {status}")));
        }
        if let Some(content_type) = response
            .headers()
            .get("content-type")
            .and_then(|val| val.to_str().ok())
            && content_type
                .trim()
                .to_ascii_lowercase()
                .starts_with("text/html")
        {
            return Err(MediaError::Http(format!(
                "unexpected content-type {content_type}"
            )));
        }

        let mut body = response.into_body();
        let mut reader = body.as_reader().take(max_bytes + 1);
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        if bytes.len() as u64 > max_bytes {
            return Err(MediaError::TooLarge(max_bytes));
        }
        return Ok(bytes);
    }

    Err(MediaError::TooManyRedirects)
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

fn url_digest(url: &Url) -> String {
    let mut hasher = Sha256::new();
    hasher.update(url.as_str().as_bytes());
    hex::encode(hasher.finalize())
}

fn sniff_image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && &bytes[8..12] == b"avif" {
        Some("avif")
    } else {
        None
    }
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
        // Redirects are followed manually so every hop passes host and scheme checks.
        ureq::Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_resolve(Some(CONNECT_TIMEOUT))
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(READ_TIMEOUT))
            .tls_config(tls)
            .build()
            .into()
    })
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
        assert!(validate_media_url("https://169.254.169.254/latest").is_err());
        assert!(validate_media_url("https://192.168.1.5/a.png").is_err());
        assert!(validate_media_url("https://[::1]/a.png").is_err());
        assert!(validate_media_url("https://[::ffff:127.0.0.1]/a.png").is_err());
        assert!(validate_media_url("https://dl.flathub.org/media/app.png").is_ok());
    }

    #[test]
    fn validates_redirect_hops_and_external_links() {
        let base = Url::parse("https://dl.flathub.org/repo/app.png").unwrap();
        assert!(resolve_redirect_url(&base, "https://127.0.0.1/secret").is_err());
        assert!(resolve_redirect_url(&base, "http://dl.flathub.org/app.png").is_err());
        assert!(resolve_redirect_url(&base, "/cdn/app.png").is_ok());

        assert!(validate_external_link("https://www.blender.org").is_some());
        assert!(validate_external_link("http://example.org").is_some());
        assert!(validate_external_link("file:///etc/passwd").is_none());
        assert!(validate_external_link("javascript:alert(1)").is_none());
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
