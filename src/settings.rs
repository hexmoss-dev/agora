use meridian_toolkit::settings::{Choices, Group, Keys};
use serde::{Deserialize, Serialize};

use crate::model::{FlatpakScope, SourceKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Choices)]
#[serde(rename_all = "kebab-case")]
pub enum PreferredSourceSetting {
    #[default]
    Flatpak,
    Native,
}

impl From<PreferredSourceSetting> for SourceKind {
    fn from(value: PreferredSourceSetting) -> Self {
        match value {
            PreferredSourceSetting::Flatpak => Self::Flatpak,
            PreferredSourceSetting::Native => Self::Native,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Choices)]
#[serde(rename_all = "kebab-case")]
pub enum FlatpakScopeSetting {
    #[default]
    User,
    System,
}

impl From<FlatpakScopeSetting> for FlatpakScope {
    fn from(value: FlatpakScopeSetting) -> Self {
        match value {
            FlatpakScopeSetting::User => Self::User,
            FlatpakScopeSetting::System => Self::System,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Choices)]
#[serde(rename_all = "kebab-case")]
pub enum CheckInterval {
    SixHours,
    #[default]
    Daily,
    Weekly,
}

impl CheckInterval {
    pub const ALL: [Self; 3] = [Self::SixHours, Self::Daily, Self::Weekly];

    pub const fn systemd_duration(self) -> &'static str {
        match self {
            Self::SixHours => "6h",
            Self::Daily => "1d",
            Self::Weekly => "7d",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::SixHours => 0,
            Self::Daily => 1,
            Self::Weekly => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::SixHours,
            2 => Self::Weekly,
            _ => Self::Daily,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Keys)]
#[serde(default, rename_all = "kebab-case")]
pub struct AgoraPreferences {
    /// Preferred origin when an app is offered by both Flatpak and native repos.
    pub preferred_source: PreferredSourceSetting,
    /// Default installation scope for newly installed Flatpak apps.
    pub flatpak_scope: FlatpakScopeSetting,
    /// Include non-AppStream native packages in a secondary search section.
    pub show_system_packages: bool,
    /// Enable background update checks via the systemd user timer.
    pub auto_check_updates: bool,
    /// Interval between background update checks.
    pub check_interval: CheckInterval,
    /// Skip background update checks when `NetworkManager` reports a metered link.
    pub skip_metered_connections: bool,
    /// Download native system updates and apply them offline on restart.
    pub native_offline_updates: bool,
    /// One-time notice shown when `PackageKit` is absent on this system.
    pub seen_native_unavailable: bool,
    /// One-time notice shown when Flatpak is absent on this system.
    pub seen_flatpak_unavailable: bool,
}

impl Default for AgoraPreferences {
    fn default() -> Self {
        Self {
            preferred_source: PreferredSourceSetting::Flatpak,
            flatpak_scope: FlatpakScopeSetting::User,
            show_system_packages: true,
            auto_check_updates: true,
            check_interval: CheckInterval::Daily,
            skip_metered_connections: true,
            native_offline_updates: true,
            seen_native_unavailable: false,
            seen_flatpak_unavailable: false,
        }
    }
}

impl Group for AgoraPreferences {
    const NAME: &'static str = "preferences";
}
