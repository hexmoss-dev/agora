use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

use sha2::{Digest, Sha256};
use thiserror::Error;
use ureq::unversioned::{
    resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
    transport::{DefaultConnector, NextTimeout},
};
use url::{Host, Url};

pub const MAX_ICON_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_SCREENSHOT_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_DESCRIPTOR_BYTES: u64 = 1024 * 1024;
pub const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(20);
const GLOBAL_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
const EVICT_EVERY_N_WRITES: usize = 16;

static CACHE_WRITES: AtomicUsize = AtomicUsize::new(0);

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
    #[error("unsupported image format")]
    UnsupportedFormat,
    #[error("cache I/O error: {0}")]
    Io(#[from] io::Error),
}

#[derive(Clone)]
pub struct MediaCache {
    root: PathBuf,
    index: Arc<RwLock<Option<HashMap<String, PathBuf>>>>,
}

impl MediaCache {
    pub fn default_location() -> Self {
        let root = meridian_dirs::cache_home().join("agora").join("media");
        Self::in_dir(root)
    }

    pub fn in_dir(root: PathBuf) -> Self {
        Self {
            root,
            index: Arc::new(RwLock::new(None)),
        }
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
        let ext = sniff_image_extension(&bytes).ok_or(MediaError::UnsupportedFormat)?;
        let digest = url_digest(&url);
        let target = self.root.join(format!("{digest}.{ext}"));

        let mut tmp = tempfile::NamedTempFile::new_in(&self.root)?;
        tmp.write_all(&bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&target)
            .map_err(|err| MediaError::Io(err.error))?;

        if let Ok(mut guard) = self.index.write()
            && let Some(map) = guard.as_mut()
        {
            map.insert(digest, target.clone());
        }

        let writes = CACHE_WRITES.fetch_add(1, Ordering::Relaxed) + 1;
        if writes.is_multiple_of(EVICT_EVERY_N_WRITES) {
            match evict_lru_to_cap(&self.root, MAX_CACHE_BYTES) {
                Ok(evicted) if evicted > 0 => {
                    if let Ok(mut guard) = self.index.write() {
                        *guard = None;
                    }
                }
                Ok(_) => {}
                Err(error) => tracing::debug!("media cache eviction failed: {error}"),
            }
        }
        Ok(target)
    }

    pub fn cached_path(&self, raw_url: &str) -> Option<PathBuf> {
        let url = validate_media_url(raw_url).ok()?;
        let digest = url_digest(&url);
        if let Ok(guard) = self.index.read()
            && let Some(map) = guard.as_ref()
            && let Some(path) = map.get(&digest)
            && path.is_file()
        {
            return Some(path.clone());
        }
        let direct = self.target_path(&url, safe_extension(url.path()));
        if direct.is_file() {
            return Some(direct);
        }
        for ext in ["png", "jpg", "webp", "gif", "avif", "svg"] {
            let candidate = self.root.join(format!("{digest}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    pub fn index_cached_files(&self) -> HashMap<String, PathBuf> {
        if let Ok(guard) = self.index.read()
            && let Some(map) = guard.as_ref()
        {
            return map.clone();
        }
        let fresh = scan_cache_dir(&self.root);
        if let Ok(mut guard) = self.index.write() {
            *guard = Some(fresh.clone());
        }
        fresh
    }

    pub fn lookup_indexed(index: &HashMap<String, PathBuf>, raw_url: &str) -> Option<PathBuf> {
        if index.is_empty() {
            return None;
        }
        let url = validate_media_url(raw_url).ok()?;
        index.get(&url_digest(&url)).cloned()
    }

    fn target_path(&self, url: &Url, ext: &str) -> PathBuf {
        let digest = url_digest(url);
        self.root.join(format!("{digest}.{ext}"))
    }
}

fn scan_cache_dir(root: &Path) -> HashMap<String, PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return HashMap::new();
    };
    let mut index = HashMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            && stem.len() == 64
            && stem.bytes().all(|b| b.is_ascii_hexdigit())
        {
            index.insert(stem.to_owned(), path);
        }
    }
    index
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

#[derive(Debug, Default)]
struct SafeResolver {
    inner: DefaultResolver,
}

impl Resolver for SafeResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let resolved = self.inner.resolve(uri, config, timeout)?;
        if resolved.is_empty() || resolved.iter().any(|addr| is_private_ip(addr.ip())) {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(resolved)
    }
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

fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_v4(v4),
        IpAddr::V6(v6) => is_private_v6(v6),
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    let is_cgnat = a == 100 && (64..=127).contains(&b);
    let is_benchmark = a == 198 && matches!(b, 18 | 19);
    let is_reserved = a >= 240;
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || is_cgnat
        || is_benchmark
        || is_reserved
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_private_v4(mapped);
    }
    let segments = ip.segments();
    if segments[..6] == [0, 0, 0, 0, 0, 0] && (segments[6] != 0 || segments[7] > 1) {
        let compat = Ipv4Addr::new(
            (segments[6] >> 8) as u8,
            segments[6] as u8,
            (segments[7] >> 8) as u8,
            segments[7] as u8,
        );
        return is_private_v4(compat);
    }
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
    } else if looks_like_svg(bytes) {
        Some("svg")
    } else {
        None
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let prefix = std::str::from_utf8(&bytes[..bytes.len().min(512)])
        .unwrap_or_default()
        .trim_start_matches('\u{feff}')
        .trim_start();
    prefix.starts_with("<svg") || (prefix.starts_with("<?xml") && prefix.contains("<svg"))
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
        // Redirects are followed manually so every hop passes host and scheme checks,
        // and SafeResolver blocks DNS responses pointing at private or loopback IPs.
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(GLOBAL_TIMEOUT))
            .timeout_resolve(Some(CONNECT_TIMEOUT))
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(READ_TIMEOUT))
            .tls_config(tls)
            .build();
        ureq::Agent::with_parts(config, DefaultConnector::default(), SafeResolver::default())
    })
}

fn touch_mtime(path: &Path) {
    if let Ok(file) = fs::OpenOptions::new().write(true).open(path)
        && let Err(error) = file.set_modified(SystemTime::now())
    {
        tracing::debug!("could not update mtime for {}: {error}", path.display());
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
}
