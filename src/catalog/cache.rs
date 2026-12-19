use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

use crate::model::{
    AppEntry, AppId, AppLinks, Category, FlatpakScope, IconSource, OriginInfo, OriginKey,
    PermissionItem, PermissionLevel, ReleaseNote, RepoKind, RepoSource, RuntimeEntry, Screenshot,
};

const CACHE_MAGIC: &[u8; 8] = b"AGORACAT";
const CACHE_SCHEMA_VERSION: u32 = 3;
const MAX_CACHE_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_VEC_ITEMS: usize = 50_000;
const MAX_STRING_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskCatalogCache {
    pub locale: String,
    pub appstream_fingerprint: u64,
    pub native_available: bool,
    pub flatpak_available: bool,
    pub apps: Vec<Arc<AppEntry>>,
    pub runtimes: Vec<RuntimeEntry>,
    pub repos: Vec<RepoSource>,
    pub last_checked_epoch: Option<i64>,
}

pub fn default_cache_path() -> PathBuf {
    meridian_dirs::cache_home()
        .join("agora")
        .join("catalog-v1.bin")
}

pub fn compute_appstream_fingerprint() -> u64 {
    let mut dirs = vec![
        PathBuf::from("/usr/share/swcatalog/xml"),
        PathBuf::from("/var/cache/swcatalog/cache"),
        PathBuf::from("/usr/share/app-info/xmls"),
        PathBuf::from("/usr/share/metainfo"),
        PathBuf::from("/usr/share/appdata"),
        PathBuf::from("/var/lib/flatpak/appstream"),
        meridian_dirs::data_home().join("flatpak").join("appstream"),
    ];
    dirs.sort();
    fingerprint_paths(&dirs)
}

pub fn fingerprint_paths(paths: &[PathBuf]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for root in paths {
        // Descend 4 levels to cover flatpak/appstream/<remote>/<arch>/active/appstream.xml.gz.
        hash_path_metadata(root, 4, &mut hasher);
    }
    hasher.finish()
}

fn hash_path_metadata(path: &Path, depth: u8, hasher: &mut DefaultHasher) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    path.hash(hasher);
    meta.len().hash(hasher);
    if let Ok(modified) = meta.modified()
        && let Ok(dur) = modified.duration_since(UNIX_EPOCH)
    {
        dur.as_secs().hash(hasher);
        dur.subsec_nanos().hash(hasher);
    }
    if depth == 0 || !meta.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    children.sort();
    for child in children {
        hash_path_metadata(&child, depth - 1, hasher);
    }
}

pub fn load_disk_cache(path: &Path) -> Option<DiskCatalogCache> {
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_CACHE_FILE_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_CACHE_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_CACHE_FILE_BYTES {
        return None;
    }
    decode_cache(&bytes)
}

pub fn save_disk_cache(path: &Path, cache: &DiskCatalogCache) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut buf = Vec::with_capacity(64 * 1024);
    encode_cache(&mut buf, cache);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(&buf)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|err| err.error)?;
    Ok(())
}

fn encode_cache(out: &mut Vec<u8>, cache: &DiskCatalogCache) {
    out.extend_from_slice(CACHE_MAGIC);
    write_u32(out, CACHE_SCHEMA_VERSION);
    write_str(out, &cache.locale);
    write_u64(out, cache.appstream_fingerprint);
    write_bool(out, cache.native_available);
    write_bool(out, cache.flatpak_available);
    write_opt_i64(out, cache.last_checked_epoch);
    write_vec(out, &cache.apps, |buf, app| encode_app(buf, app));
    write_vec(out, &cache.runtimes, encode_runtime);
    write_vec(out, &cache.repos, encode_repo);
}

fn decode_cache(bytes: &[u8]) -> Option<DiskCatalogCache> {
    decode_cache_inner(bytes).ok()
}

type DecodeResult<T> = Result<T, ()>;

fn decode_cache_inner(bytes: &[u8]) -> DecodeResult<DiskCatalogCache> {
    let mut reader = Reader::new(bytes);
    if reader.read_exact(8)? != CACHE_MAGIC {
        return Err(());
    }
    if reader.read_u32()? != CACHE_SCHEMA_VERSION {
        return Err(());
    }
    let locale = reader.read_string()?;
    let appstream_fingerprint = reader.read_u64()?;
    let native_available = reader.read_bool()?;
    let flatpak_available = reader.read_bool()?;
    let last_checked_epoch = reader.read_opt_i64()?;
    let apps = reader.read_vec(|r| decode_app(r).map(Arc::new))?;
    let runtimes = reader.read_vec(decode_runtime)?;
    let repos = reader.read_vec(decode_repo)?;
    if !reader.is_eof() {
        return Err(());
    }
    Ok(DiskCatalogCache {
        locale,
        appstream_fingerprint,
        native_available,
        flatpak_available,
        apps,
        runtimes,
        repos,
        last_checked_epoch,
    })
}

fn encode_app(out: &mut Vec<u8>, app: &AppEntry) {
    write_str(out, app.id.as_str());
    write_str(out, &app.name);
    write_str(out, &app.summary);
    write_str(out, &app.description_markup);
    write_opt_str(out, app.developer.as_deref());
    write_opt_str(out, app.license.as_deref());
    write_opt_str(out, app.age_rating.as_deref());
    write_vec(out, &app.categories, |buf, &cat| {
        buf.push(category_to_u8(cat));
    });
    encode_icon(out, &app.icon);
    write_vec(out, &app.screenshots, encode_screenshot);
    write_vec(out, &app.releases, encode_release);
    write_opt_str(out, app.links.homepage.as_deref());
    write_opt_str(out, app.links.bugtracker.as_deref());
    write_opt_str(out, app.links.donation.as_deref());
    write_opt_str(out, app.links.vcs_browser.as_deref());
    write_opt_str(out, app.launchable_desktop_id.as_deref());
    write_vec(out, &app.origins, encode_origin);
    write_bool(out, app.featured);
}

fn decode_app(r: &mut Reader<'_>) -> DecodeResult<AppEntry> {
    Ok(AppEntry {
        id: AppId(r.read_string()?),
        name: r.read_string()?,
        summary: r.read_string()?,
        description_markup: r.read_string()?,
        developer: r.read_opt_string()?,
        license: r.read_opt_string()?,
        age_rating: r.read_opt_string()?,
        categories: r.read_vec(|r| category_from_u8(r.read_u8()?).ok_or(()))?,
        icon: decode_icon(r)?,
        screenshots: r.read_vec(decode_screenshot)?,
        releases: r.read_vec(decode_release)?,
        links: AppLinks {
            homepage: r.read_opt_string()?,
            bugtracker: r.read_opt_string()?,
            donation: r.read_opt_string()?,
            vcs_browser: r.read_opt_string()?,
        },
        launchable_desktop_id: r.read_opt_string()?,
        origins: r.read_vec(decode_origin)?,
        featured: r.read_bool()?,
    })
}

fn encode_icon(out: &mut Vec<u8>, icon: &IconSource) {
    match icon {
        IconSource::LocalFile(path) => {
            out.push(0);
            write_str(out, &path.to_string_lossy());
        }
        IconSource::Themed(name) => {
            out.push(1);
            write_str(out, name);
        }
        IconSource::RemoteUrl(url) => {
            out.push(2);
            write_str(out, url);
        }
        IconSource::Fallback => out.push(3),
    }
}

fn decode_icon(r: &mut Reader<'_>) -> DecodeResult<IconSource> {
    match r.read_u8()? {
        0 => Ok(IconSource::LocalFile(PathBuf::from(r.read_string()?))),
        1 => Ok(IconSource::Themed(r.read_string()?)),
        2 => Ok(IconSource::RemoteUrl(r.read_string()?)),
        3 => Ok(IconSource::Fallback),
        _ => Err(()),
    }
}

fn encode_screenshot(out: &mut Vec<u8>, shot: &Screenshot) {
    write_opt_str(out, shot.caption.as_deref());
    write_opt_str(out, shot.thumbnail_url.as_deref());
    write_str(out, &shot.full_url);
    write_bool(out, shot.is_default);
}

fn decode_screenshot(r: &mut Reader<'_>) -> DecodeResult<Screenshot> {
    Ok(Screenshot {
        caption: r.read_opt_string()?,
        thumbnail_url: r.read_opt_string()?,
        full_url: r.read_string()?,
        cached_thumbnail: None,
        cached_full: None,
        is_default: r.read_bool()?,
        load_failed: false,
    })
}

fn encode_release(out: &mut Vec<u8>, release: &ReleaseNote) {
    write_str(out, &release.version);
    write_opt_str(out, release.date.as_deref());
    write_opt_str(out, release.description_markup.as_deref());
}

fn decode_release(r: &mut Reader<'_>) -> DecodeResult<ReleaseNote> {
    Ok(ReleaseNote {
        version: r.read_string()?,
        date: r.read_opt_string()?,
        description_markup: r.read_opt_string()?,
    })
}

fn encode_origin(out: &mut Vec<u8>, origin: &OriginInfo) {
    match &origin.key {
        OriginKey::Flatpak {
            scope,
            remote,
            ref_name,
        } => {
            out.push(0);
            out.push(scope_to_u8(*scope));
            write_str(out, remote);
            write_str(out, ref_name);
        }
        OriginKey::Native { package_name, repo } => {
            out.push(1);
            write_str(out, package_name);
            write_str(out, repo);
        }
    }
    write_str(out, &origin.display_label);
    write_bool(out, origin.installed);
    write_opt_str(out, origin.installed_version.as_deref());
    write_opt_str(out, origin.available_version.as_deref());
    write_opt_u64(out, origin.download_size);
    write_opt_u64(out, origin.installed_size);
    write_opt_str(out, origin.branch.as_deref());
    write_opt_str(out, origin.eol_message.as_deref());
    write_bool(out, origin.verified);
    write_opt_str(out, origin.verified_website.as_deref());
    match &origin.permissions {
        None => out.push(0),
        Some(items) => {
            out.push(1);
            write_vec(out, items, encode_permission);
        }
    }
}

fn decode_origin(r: &mut Reader<'_>) -> DecodeResult<OriginInfo> {
    let key = match r.read_u8()? {
        0 => OriginKey::Flatpak {
            scope: scope_from_u8(r.read_u8()?).ok_or(())?,
            remote: r.read_string()?,
            ref_name: r.read_string()?,
        },
        1 => OriginKey::Native {
            package_name: r.read_string()?,
            repo: r.read_string()?,
        },
        _ => return Err(()),
    };
    let display_label = r.read_string()?;
    let installed = r.read_bool()?;
    let installed_version = r.read_opt_string()?;
    let available_version = r.read_opt_string()?;
    let download_size = r.read_opt_u64()?;
    let installed_size = r.read_opt_u64()?;
    let branch = r.read_opt_string()?;
    let eol_message = r.read_opt_string()?;
    let verified = r.read_bool()?;
    let verified_website = r.read_opt_string()?;
    let permissions = match r.read_u8()? {
        0 => None,
        1 => Some(r.read_vec(decode_permission)?),
        _ => return Err(()),
    };
    Ok(OriginInfo {
        key,
        display_label,
        installed,
        installed_version,
        available_version,
        download_size,
        installed_size,
        branch,
        eol_message,
        verified,
        verified_website,
        permissions,
    })
}

fn encode_permission(out: &mut Vec<u8>, item: &PermissionItem) {
    write_str(out, &item.icon);
    write_str(out, &item.title);
    write_str(out, &item.subtitle);
    out.push(match item.level {
        PermissionLevel::Safe => 0,
        PermissionLevel::Moderate => 1,
        PermissionLevel::Warning => 2,
    });
}

fn decode_permission(r: &mut Reader<'_>) -> DecodeResult<PermissionItem> {
    Ok(PermissionItem {
        icon: r.read_string()?,
        title: r.read_string()?,
        subtitle: r.read_string()?,
        level: match r.read_u8()? {
            0 => PermissionLevel::Safe,
            1 => PermissionLevel::Moderate,
            2 => PermissionLevel::Warning,
            _ => return Err(()),
        },
    })
}

fn encode_runtime(out: &mut Vec<u8>, rt: &RuntimeEntry) {
    write_str(out, &rt.id);
    write_str(out, &rt.name);
    write_str(out, &rt.version);
    write_str(out, &rt.branch);
    write_str(out, &rt.remote);
    out.push(scope_to_u8(rt.scope));
    write_u64(out, rt.installed_size);
    write_bool(out, rt.is_addon);
    write_bool(out, rt.unused);
}

fn decode_runtime(r: &mut Reader<'_>) -> DecodeResult<RuntimeEntry> {
    Ok(RuntimeEntry {
        id: r.read_string()?,
        name: r.read_string()?,
        version: r.read_string()?,
        branch: r.read_string()?,
        remote: r.read_string()?,
        scope: scope_from_u8(r.read_u8()?).ok_or(())?,
        installed_size: r.read_u64()?,
        is_addon: r.read_bool()?,
        unused: r.read_bool()?,
    })
}

fn encode_repo(out: &mut Vec<u8>, repo: &RepoSource) {
    write_str(out, &repo.id);
    write_str(out, &repo.title);
    write_opt_str(out, repo.url.as_deref());
    write_opt_str(out, repo.description.as_deref());
    write_bool(out, repo.enabled);
    match repo.kind {
        RepoKind::Flatpak(scope) => {
            out.push(0);
            out.push(scope_to_u8(scope));
        }
        RepoKind::Native => out.push(1),
    }
}

fn decode_repo(r: &mut Reader<'_>) -> DecodeResult<RepoSource> {
    let id = r.read_string()?;
    let title = r.read_string()?;
    let url = r.read_opt_string()?;
    let description = r.read_opt_string()?;
    let enabled = r.read_bool()?;
    let kind = match r.read_u8()? {
        0 => RepoKind::Flatpak(scope_from_u8(r.read_u8()?).ok_or(())?),
        1 => RepoKind::Native,
        _ => return Err(()),
    };
    Ok(RepoSource {
        id,
        title,
        url,
        description,
        enabled,
        kind,
    })
}

const fn scope_to_u8(scope: FlatpakScope) -> u8 {
    match scope {
        FlatpakScope::User => 0,
        FlatpakScope::System => 1,
    }
}

const fn scope_from_u8(tag: u8) -> Option<FlatpakScope> {
    match tag {
        0 => Some(FlatpakScope::User),
        1 => Some(FlatpakScope::System),
        _ => None,
    }
}

const fn category_to_u8(cat: Category) -> u8 {
    match cat {
        Category::AudioVideo => 0,
        Category::Create => 1,
        Category::Develop => 2,
        Category::Games => 3,
        Category::Graphics => 4,
        Category::Network => 5,
        Category::Office => 6,
        Category::Science => 7,
        Category::System => 8,
        Category::Utilities => 9,
    }
}

const fn category_from_u8(tag: u8) -> Option<Category> {
    match tag {
        0 => Some(Category::AudioVideo),
        1 => Some(Category::Create),
        2 => Some(Category::Develop),
        3 => Some(Category::Games),
        4 => Some(Category::Graphics),
        5 => Some(Category::Network),
        6 => Some(Category::Office),
        7 => Some(Category::Science),
        8 => Some(Category::System),
        9 => Some(Category::Utilities),
        _ => None,
    }
}

fn write_bool(out: &mut Vec<u8>, value: bool) {
    out.push(u8::from(value));
}

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_opt_u64(out: &mut Vec<u8>, value: Option<u64>) {
    match value {
        Some(v) => {
            out.push(1);
            write_u64(out, v);
        }
        None => out.push(0),
    }
}

fn write_opt_i64(out: &mut Vec<u8>, value: Option<i64>) {
    match value {
        Some(v) => {
            out.push(1);
            out.extend_from_slice(&v.to_le_bytes());
        }
        None => out.push(0),
    }
}

fn write_str(out: &mut Vec<u8>, text: &str) {
    write_u32(out, text.len() as u32);
    out.extend_from_slice(text.as_bytes());
}

fn write_opt_str(out: &mut Vec<u8>, text: Option<&str>) {
    match text {
        Some(s) => {
            out.push(1);
            write_str(out, s);
        }
        None => out.push(0),
    }
}

fn write_vec<T>(out: &mut Vec<u8>, items: &[T], mut write_item: impl FnMut(&mut Vec<u8>, &T)) {
    write_u32(out, items.len() as u32);
    for item in items {
        write_item(out, item);
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    const fn is_eof(&self) -> bool {
        self.pos == self.bytes.len()
    }

    fn read_exact(&mut self, len: usize) -> DecodeResult<&'a [u8]> {
        let end = self.pos.checked_add(len).ok_or(())?;
        let slice = self.bytes.get(self.pos..end).ok_or(())?;
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> DecodeResult<u8> {
        Ok(self.read_exact(1)?[0])
    }

    fn read_bool(&mut self) -> DecodeResult<bool> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(()),
        }
    }

    fn read_u32(&mut self) -> DecodeResult<u32> {
        let raw: [u8; 4] = self.read_exact(4)?.try_into().map_err(|_| ())?;
        Ok(u32::from_le_bytes(raw))
    }

    fn read_u64(&mut self) -> DecodeResult<u64> {
        let raw: [u8; 8] = self.read_exact(8)?.try_into().map_err(|_| ())?;
        Ok(u64::from_le_bytes(raw))
    }

    fn read_opt_u64(&mut self) -> DecodeResult<Option<u64>> {
        match self.read_u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.read_u64()?)),
            _ => Err(()),
        }
    }

    fn read_opt_i64(&mut self) -> DecodeResult<Option<i64>> {
        match self.read_u8()? {
            0 => Ok(None),
            1 => {
                let raw: [u8; 8] = self.read_exact(8)?.try_into().map_err(|_| ())?;
                Ok(Some(i64::from_le_bytes(raw)))
            }
            _ => Err(()),
        }
    }

    fn read_string(&mut self) -> DecodeResult<String> {
        let len = self.read_u32()? as usize;
        if len > MAX_STRING_BYTES {
            return Err(());
        }
        let raw = self.read_exact(len)?;
        std::str::from_utf8(raw).map(str::to_owned).map_err(|_| ())
    }

    fn read_opt_string(&mut self) -> DecodeResult<Option<String>> {
        match self.read_u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.read_string()?)),
            _ => Err(()),
        }
    }

    fn read_vec<T>(
        &mut self,
        mut read_item: impl FnMut(&mut Self) -> DecodeResult<T>,
    ) -> DecodeResult<Vec<T>> {
        let count = self.read_u32()? as usize;
        if count > MAX_VEC_ITEMS {
            return Err(());
        }
        let mut items = Vec::with_capacity(count.min(256));
        for _ in 0..count {
            items.push(read_item(self)?);
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_catalog_cache_and_rejects_corrupt_bytes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("catalog-v1.bin");
        let app = Arc::new(AppEntry {
            id: AppId("org.example.Fast".to_owned()),
            name: "Fast App".to_owned(),
            summary: "Loads immediately".to_owned(),
            description_markup: "<p>Cached</p>".to_owned(),
            developer: Some("Example".to_owned()),
            license: Some("MIT".to_owned()),
            age_rating: Some("All Ages".to_owned()),
            categories: vec![Category::Utilities, Category::Develop],
            icon: IconSource::Themed("fast".to_owned()),
            screenshots: vec![Screenshot {
                caption: Some("Main".to_owned()),
                thumbnail_url: Some("https://example.org/thumb.png".to_owned()),
                full_url: "https://example.org/full.png".to_owned(),
                cached_thumbnail: None,
                cached_full: None,
                is_default: true,
                load_failed: false,
            }],
            releases: vec![ReleaseNote {
                version: "1.2.3".to_owned(),
                date: Some("2026-12-01".to_owned()),
                description_markup: Some("<p>Faster</p>".to_owned()),
            }],
            links: AppLinks {
                homepage: Some("https://example.org".to_owned()),
                bugtracker: None,
                donation: None,
                vcs_browser: None,
            },
            launchable_desktop_id: Some("org.example.Fast.desktop".to_owned()),
            origins: vec![OriginInfo {
                key: OriginKey::Flatpak {
                    scope: FlatpakScope::User,
                    remote: "flathub".to_owned(),
                    ref_name: "app/org.example.Fast/x86_64/stable".to_owned(),
                },
                display_label: "Flatpak (Flathub · User)".to_owned(),
                installed: true,
                installed_version: Some("1.2.3".to_owned()),
                available_version: Some("1.2.3".to_owned()),
                download_size: None,
                installed_size: Some(42_000),
                branch: Some("stable".to_owned()),
                eol_message: None,
                verified: true,
                verified_website: Some("example.org".to_owned()),
                permissions: None,
            }],
            featured: true,
        });
        let cache = DiskCatalogCache {
            locale: "en_US".to_owned(),
            appstream_fingerprint: 12345,
            native_available: true,
            flatpak_available: true,
            apps: vec![app],
            runtimes: vec![RuntimeEntry {
                id: "org.freedesktop.Platform".to_owned(),
                name: "Platform".to_owned(),
                version: "25.08".to_owned(),
                branch: "25.08".to_owned(),
                remote: "flathub".to_owned(),
                scope: FlatpakScope::User,
                installed_size: 1000,
                is_addon: false,
                unused: true,
            }],
            repos: vec![RepoSource {
                id: "flathub".to_owned(),
                title: "Flathub".to_owned(),
                url: Some("https://dl.flathub.org/repo/".to_owned()),
                description: None,
                enabled: true,
                kind: RepoKind::Flatpak(FlatpakScope::User),
            }],
            last_checked_epoch: Some(1_765_900_000),
        };

        save_disk_cache(&path, &cache).expect("save cache");
        let loaded = load_disk_cache(&path).expect("load cache");
        assert_eq!(loaded, cache);

        assert!(decode_cache(b"BADMAGIC").is_none());
        let mut truncated = fs::read(&path).expect("read cache");
        truncated.truncate(20);
        assert!(decode_cache(&truncated).is_none());
    }

    #[test]
    fn fingerprint_changes_when_directory_contents_change() {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths = vec![dir.path().to_path_buf()];
        let before = fingerprint_paths(&paths);
        fs::write(dir.path().join("catalog.xml"), "<components/>").expect("write file");
        let after = fingerprint_paths(&paths);
        assert_ne!(before, after);
    }
}
