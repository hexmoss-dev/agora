use std::{fmt, path::PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const APP_ID: &str = "org.hexmoss.Agora";
pub const MAX_SEARCH_APPS: usize = 200;
pub const MAX_SEARCH_SYSTEM_PACKAGES: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppId(pub String);

impl AppId {
    pub fn normalized(raw: &str) -> Self {
        let trimmed = raw.trim();
        let without_desktop = trimmed.strip_suffix(".desktop").unwrap_or(trimmed);
        Self(without_desktop.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    AudioVideo,
    Create,
    Develop,
    Games,
    Graphics,
    Network,
    Office,
    Science,
    System,
    Utilities,
}

impl Category {
    pub const ALL: [Self; 10] = [
        Self::AudioVideo,
        Self::Create,
        Self::Develop,
        Self::Games,
        Self::Graphics,
        Self::Network,
        Self::Office,
        Self::Science,
        Self::System,
        Self::Utilities,
    ];

    pub const fn appstream_names(self) -> &'static [&'static str] {
        match self {
            Self::AudioVideo => &["AudioVideo", "Audio", "Video", "Music", "Player"],
            Self::Create => &[
                "Photography",
                "2DGraphics",
                "3DGraphics",
                "AudioVideoEditing",
            ],
            Self::Develop => &["Development", "IDE", "RevisionControl", "WebDevelopment"],
            Self::Games => &["Game"],
            Self::Graphics => &["Graphics", "Viewer", "VectorGraphics", "RasterGraphics"],
            Self::Network => &["Network", "WebBrowser", "Email", "InstantMessaging", "Chat"],
            Self::Office => &["Office", "WordProcessor", "Spreadsheet", "Calendar"],
            Self::Science => &["Science", "Education", "Math", "Engineering"],
            Self::System => &["System", "Settings", "Monitor", "PackageManager"],
            Self::Utilities => &["Utility", "Accessibility", "Archiving", "TerminalEmulator"],
        }
    }

    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::AudioVideo => "audio-x-generic-symbolic",
            Self::Create => "camera-photo-symbolic",
            Self::Develop => "folder-code-symbolic",
            Self::Games => "input-gaming-symbolic",
            Self::Graphics => "applications-graphics-symbolic",
            Self::Network => "network-workgroup-symbolic",
            Self::Office => "x-office-document-symbolic",
            Self::Science => "applications-engineering-symbolic",
            Self::System => "preferences-system-symbolic",
            Self::Utilities => "utilities-terminal-symbolic",
        }
    }

    pub fn from_appstream_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.appstream_names().contains(&name))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    #[default]
    Flatpak,
    Native,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FlatpakScope {
    #[default]
    User,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SourceFilter {
    #[default]
    All,
    Flatpak,
    Native,
    Installed,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OriginKey {
    Flatpak {
        scope: FlatpakScope,
        remote: String,
        ref_name: String,
    },
    Native {
        package_name: String,
        repo: String,
    },
}

impl OriginKey {
    pub const fn source_kind(&self) -> SourceKind {
        match self {
            Self::Flatpak { .. } => SourceKind::Flatpak,
            Self::Native { .. } => SourceKind::Native,
        }
    }

    pub fn stable_id(&self) -> String {
        match self {
            Self::Flatpak {
                scope,
                remote,
                ref_name,
            } => {
                let scope_tag = match scope {
                    FlatpakScope::User => "user",
                    FlatpakScope::System => "system",
                };
                format!("flatpak:{scope_tag}:{remote}:{ref_name}")
            }
            Self::Native { package_name, repo } => format!("native:{repo}:{package_name}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionLevel {
    Safe,
    Moderate,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionItem {
    pub icon: String,
    pub title: String,
    pub subtitle: String,
    pub level: PermissionLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginInfo {
    pub key: OriginKey,
    pub display_label: String,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub available_version: Option<String>,
    pub download_size: Option<u64>,
    pub installed_size: Option<u64>,
    pub branch: Option<String>,
    pub eol_message: Option<String>,
    pub verified: bool,
    pub verified_website: Option<String>,
    pub permissions: Option<Vec<PermissionItem>>,
}

impl OriginInfo {
    pub fn display_version(&self) -> Option<&str> {
        self.available_version
            .as_deref()
            .or(self.installed_version.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum IconSource {
    LocalFile(PathBuf),
    Themed(String),
    RemoteUrl(String),
    #[default]
    Fallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screenshot {
    pub caption: Option<String>,
    pub thumbnail_url: Option<String>,
    pub full_url: String,
    pub cached_thumbnail: Option<PathBuf>,
    pub cached_full: Option<PathBuf>,
    pub is_default: bool,
    pub load_failed: bool,
}

impl Screenshot {
    pub fn display_path(&self) -> Option<&PathBuf> {
        self.cached_thumbnail.as_ref().or(self.cached_full.as_ref())
    }

    pub fn full_path(&self) -> Option<&PathBuf> {
        self.cached_full.as_ref().or(self.cached_thumbnail.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseNote {
    pub version: String,
    pub date: Option<String>,
    pub description_markup: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppLinks {
    pub homepage: Option<String>,
    pub bugtracker: Option<String>,
    pub donation: Option<String>,
    pub vcs_browser: Option<String>,
}

impl AppLinks {
    pub fn is_empty(&self) -> bool {
        self.homepage.is_none()
            && self.bugtracker.is_none()
            && self.donation.is_none()
            && self.vcs_browser.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub id: AppId,
    pub name: String,
    pub summary: String,
    pub description_markup: String,
    pub developer: Option<String>,
    pub license: Option<String>,
    pub age_rating: Option<String>,
    pub categories: Vec<Category>,
    pub icon: IconSource,
    pub screenshots: Vec<Screenshot>,
    pub releases: Vec<ReleaseNote>,
    pub links: AppLinks,
    pub launchable_desktop_id: Option<String>,
    pub origins: Vec<OriginInfo>,
    pub featured: bool,
}

impl AppEntry {
    pub fn is_installed(&self) -> bool {
        self.origins.iter().any(|origin| origin.installed)
    }

    pub fn has_source(&self, kind: SourceKind) -> bool {
        self.origins
            .iter()
            .any(|origin| origin.key.source_kind() == kind)
    }

    pub fn matches_filter(&self, filter: SourceFilter) -> bool {
        match filter {
            SourceFilter::All => true,
            SourceFilter::Flatpak => self.has_source(SourceKind::Flatpak),
            SourceFilter::Native => self.has_source(SourceKind::Native),
            SourceFilter::Installed => self.is_installed(),
        }
    }

    pub fn origin(&self, key: &OriginKey) -> Option<&OriginInfo> {
        self.origins.iter().find(|origin| origin.key == *key)
    }

    pub fn default_origin(
        &self,
        preferred: SourceKind,
        preferred_scope: FlatpakScope,
    ) -> Option<&OriginInfo> {
        let matches_scope = |origin: &OriginInfo| match origin.key {
            OriginKey::Flatpak { scope, .. } => scope == preferred_scope,
            OriginKey::Native { .. } => true,
        };
        self.origins
            .iter()
            .find(|origin| {
                origin.installed && origin.key.source_kind() == preferred && matches_scope(origin)
            })
            .or_else(|| {
                self.origins
                    .iter()
                    .find(|origin| origin.installed && origin.key.source_kind() == preferred)
            })
            .or_else(|| self.origins.iter().find(|origin| origin.installed))
            .or_else(|| {
                self.origins
                    .iter()
                    .find(|origin| origin.key.source_kind() == preferred && matches_scope(origin))
            })
            .or_else(|| {
                self.origins
                    .iter()
                    .find(|origin| origin.key.source_kind() == preferred)
            })
            .or_else(|| self.origins.first())
    }

    pub fn merge_origin(&mut self, incoming: OriginInfo) {
        let same = |existing: &OriginInfo| match (&existing.key, &incoming.key) {
            (
                OriginKey::Native {
                    package_name: a, ..
                },
                OriginKey::Native {
                    package_name: b, ..
                },
            ) => a == b,
            _ => existing.key == incoming.key,
        };
        if let Some(existing) = self.origins.iter_mut().find(|origin| same(origin)) {
            if incoming.installed && !existing.installed {
                existing.installed = true;
                existing.key = incoming.key;
                existing.display_label = incoming.display_label;
            }
            if existing.installed_version.is_none() {
                existing.installed_version = incoming.installed_version;
            }
            if existing.available_version.is_none() {
                existing.available_version = incoming.available_version;
            }
            if existing.download_size.is_none() {
                existing.download_size = incoming.download_size;
            }
            if existing.installed_size.is_none() {
                existing.installed_size = incoming.installed_size;
            }
            if existing.branch.is_none() {
                existing.branch = incoming.branch;
            }
            if existing.eol_message.is_none() {
                existing.eol_message = incoming.eol_message;
            }
            if !existing.verified && incoming.verified {
                existing.verified = true;
                existing.verified_website = incoming.verified_website;
            }
            if existing.permissions.is_none() && incoming.permissions.is_some() {
                existing.permissions = incoming.permissions;
            }
        } else {
            self.origins.push(incoming);
        }
    }

    pub fn desktop_launch_id(&self) -> &str {
        self.launchable_desktop_id
            .as_deref()
            .unwrap_or_else(|| self.id.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemPackage {
    pub package_id: String,
    pub name: String,
    pub version: String,
    pub arch: String,
    pub repo: String,
    pub summary: String,
    pub installed: bool,
    pub download_size: Option<u64>,
}

impl SystemPackage {
    pub fn origin_key(&self) -> OriginKey {
        OriginKey::Native {
            package_name: self.name.clone(),
            repo: self.repo.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub branch: String,
    pub remote: String,
    pub scope: FlatpakScope,
    pub installed_size: u64,
    pub is_addon: bool,
    pub unused: bool,
}

impl RuntimeEntry {
    pub fn unused_summary(runtimes: &[Self]) -> (usize, u64) {
        runtimes
            .iter()
            .filter(|rt| rt.unused)
            .fold((0, 0), |(count, bytes), rt| {
                (count + 1, bytes.saturating_add(rt.installed_size))
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum UpdateSeverity {
    #[default]
    Normal,
    Enhancement,
    Bugfix,
    Security,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingUpdate {
    pub id: String,
    pub app_id: Option<AppId>,
    pub origin: OriginKey,
    pub name: String,
    pub summary: String,
    pub icon: IconSource,
    pub old_version: Option<String>,
    pub new_version: String,
    pub latest_commit: Option<String>,
    pub download_size: Option<u64>,
    pub severity: UpdateSeverity,
    pub changelog: Option<String>,
    pub requires_restart: bool,
    pub is_runtime: bool,
}

impl PendingUpdate {
    pub fn is_app_update(&self) -> bool {
        self.app_id.is_some() && !self.is_runtime
    }

    pub fn is_security(&self) -> bool {
        matches!(
            self.severity,
            UpdateSeverity::Security | UpdateSeverity::Critical
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepoKind {
    Flatpak(FlatpakScope),
    Native,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSource {
    pub id: String,
    pub title: String,
    pub url: Option<String>,
    pub description: Option<String>,
    pub enabled: bool,
    pub kind: RepoKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalFileKind {
    FlatpakRef,
    FlatpakRepo,
    FlatpakBundle,
    Rpm,
    Deb,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalPackageInfo {
    pub path: PathBuf,
    pub kind: LocalFileKind,
    pub name: String,
    pub id: Option<String>,
    pub version: Option<String>,
    pub summary: Option<String>,
    pub remote_url: Option<String>,
    pub signed: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobKind {
    Install,
    Remove,
    Update,
    UpdateAll,
    PrepareOffline,
    InstallLocal,
    RemoveUnused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobPhase {
    Queued,
    Authorizing,
    Downloading,
    Applying,
    Canceling,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveJob {
    pub id: u64,
    pub target_key: String,
    pub title: String,
    pub kind: JobKind,
    pub phase: JobPhase,
    pub progress: Option<f32>,
    pub status_text: String,
    pub allow_cancel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendAvailability {
    Available,
    Unavailable(String),
}

impl BackendAvailability {
    pub const fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OfflineUpdateState {
    #[default]
    None,
    Prepared {
        count: usize,
    },
    CompletedSuccess,
    CompletedError(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalImpact {
    pub origin: OriginKey,
    pub app_id: Option<AppId>,
    pub app_name: String,
    pub dependent_packages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum BackendError {
    #[error("service unavailable: {0}")]
    Unavailable(String),
    #[error("authorization canceled")]
    AuthorizationDenied,
    #[error("operation canceled")]
    Canceled,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("{0}")]
    Failed(String),
}
