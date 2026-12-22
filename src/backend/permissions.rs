use std::collections::BTreeSet;

use meridian_desktop::KeyFile;

use crate::{
    model::{PermissionItem, PermissionLevel},
    tr,
};

const SENSITIVE_FS_PREFIXES: &[&str] = &[
    "xdg-config/autostart",
    "~/.config/autostart",
    "~/.ssh",
    "~/.gnupg",
    "xdg-run/gvfs",
    "xdg-run/keyring",
    "xdg-run/docker",
    "xdg-run/podman",
    "/etc",
    "/var",
    "/run/docker",
    "/run/podman",
];

pub fn parse_flatpak_permissions(metadata_ini: &str) -> Vec<PermissionItem> {
    let keyfile = KeyFile::parse(metadata_ini);
    let mut items = Vec::new();

    parse_filesystems(&keyfile, &mut items);
    parse_shared(&keyfile, &mut items);
    parse_sockets(&keyfile, &mut items);
    parse_devices(&keyfile, &mut items);
    parse_allow(&keyfile, &mut items);
    parse_bus_policies(&keyfile, &mut items);

    items
}

fn active_tokens(keyfile: &KeyFile, group: &str, key: &str) -> Vec<String> {
    let mut active = Vec::new();
    for raw in keyfile
        .raw(group, key, None)
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        if let Some(negated) = raw.strip_prefix('!') {
            let negated_base = strip_fs_mode(negated);
            active.retain(|item: &String| strip_fs_mode(item) != negated_base);
        } else {
            active.push(raw.to_owned());
        }
    }
    active
}

fn strip_fs_mode(entry: &str) -> &str {
    entry
        .strip_suffix(":ro")
        .or_else(|| entry.strip_suffix(":rw"))
        .or_else(|| entry.strip_suffix(":create"))
        .unwrap_or(entry)
}

fn is_sensitive_path(base: &str) -> bool {
    let lower = base.to_ascii_lowercase();
    SENSITIVE_FS_PREFIXES
        .iter()
        .any(|prefix| lower == *prefix || lower.starts_with(&format!("{prefix}/")))
}

fn parse_filesystems(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let entries = active_tokens(keyfile, "Context", "filesystems");
    let mut host_write = false;
    let mut host_read_only = false;
    let mut home_write = false;
    let mut home_read_only = false;
    let mut sensitive_paths = Vec::new();
    let mut custom_paths = Vec::new();

    for entry in entries {
        let read_only = entry.ends_with(":ro");
        let base = strip_fs_mode(&entry);
        match base {
            "host" | "host-os" | "host-etc" if read_only => host_read_only = true,
            "host" | "host-os" | "host-etc" => host_write = true,
            "home" if read_only => home_read_only = true,
            "home" => home_write = true,
            path if !path.is_empty() && is_sensitive_path(path) => sensitive_paths.push(entry),
            path if !path.is_empty() => custom_paths.push(entry),
            _ => {}
        }
    }

    if host_write {
        out.push(perm(
            "drive-harddisk-symbolic",
            tr!("perm-host-fs-title"),
            tr!("perm-host-fs-body"),
            PermissionLevel::Warning,
        ));
    } else if host_read_only {
        out.push(perm(
            "drive-harddisk-symbolic",
            tr!("perm-host-fs-ro-title"),
            tr!("perm-host-fs-ro-body"),
            PermissionLevel::Moderate,
        ));
    } else if home_write {
        out.push(perm(
            "user-home-symbolic",
            tr!("perm-home-fs-title"),
            tr!("perm-home-fs-body"),
            PermissionLevel::Moderate,
        ));
    } else if home_read_only {
        out.push(perm(
            "user-home-symbolic",
            tr!("perm-home-fs-ro-title"),
            tr!("perm-home-fs-ro-body"),
            PermissionLevel::Moderate,
        ));
    } else if !custom_paths.is_empty() {
        let read_only = custom_paths.iter().all(|path| path.ends_with(":ro"));
        let summary = custom_paths
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let (title, level) = if read_only {
            (tr!("perm-custom-fs-ro-title"), PermissionLevel::Safe)
        } else {
            (tr!("perm-custom-fs-title"), PermissionLevel::Moderate)
        };
        out.push(perm("folder-symbolic", title, summary, level));
    }

    if !host_write && !sensitive_paths.is_empty() {
        let summary = sensitive_paths
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-sensitive-fs-title"),
            summary,
            PermissionLevel::Warning,
        ));
    }
}

fn parse_shared(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let shared = active_tokens(keyfile, "Context", "shared");
    if shared.iter().any(|item| item == "network") {
        out.push(perm(
            "network-wired-symbolic",
            tr!("perm-network-title"),
            tr!("perm-network-body"),
            PermissionLevel::Moderate,
        ));
    }
}

fn parse_sockets(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let sockets = active_tokens(keyfile, "Context", "sockets");
    let has = |name: &str| sockets.iter().any(|socket| socket == name);

    if has("x11") || (has("fallback-x11") && !has("wayland")) {
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-x11-title"),
            tr!("perm-x11-body"),
            PermissionLevel::Warning,
        ));
    }
    if has("session-bus") || has("system-bus") {
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-dbus-all-title"),
            tr!("perm-dbus-all-body"),
            PermissionLevel::Warning,
        ));
    }
    if has("ssh-auth") {
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-ssh-auth-title"),
            tr!("perm-ssh-auth-body"),
            PermissionLevel::Warning,
        ));
    }
    if has("gpg-agent") {
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-gpg-agent-title"),
            tr!("perm-gpg-agent-body"),
            PermissionLevel::Warning,
        ));
    }
    if has("pcsc") {
        out.push(perm(
            "security-high-symbolic",
            tr!("perm-pcsc-title"),
            tr!("perm-pcsc-body"),
            PermissionLevel::Moderate,
        ));
    }
    if has("cups") {
        out.push(perm(
            "printer-symbolic",
            tr!("perm-cups-title"),
            tr!("perm-cups-body"),
            PermissionLevel::Safe,
        ));
    }
    if has("pulseaudio") || has("pipewire") {
        out.push(perm(
            "audio-volume-high-symbolic",
            tr!("perm-audio-title"),
            tr!("perm-audio-body"),
            PermissionLevel::Safe,
        ));
    }
}

fn parse_devices(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let devices = active_tokens(keyfile, "Context", "devices");
    let has = |name: &str| devices.iter().any(|device| device == name);

    if has("all") {
        out.push(perm(
            "computer-symbolic",
            tr!("perm-devices-all-title"),
            tr!("perm-devices-all-body"),
            PermissionLevel::Warning,
        ));
    } else {
        if has("dri") {
            out.push(perm(
                "computer-symbolic",
                tr!("perm-gpu-title"),
                tr!("perm-gpu-body"),
                PermissionLevel::Safe,
            ));
        }
        if has("kvm") {
            out.push(perm(
                "computer-symbolic",
                tr!("perm-kvm-title"),
                tr!("perm-kvm-body"),
                PermissionLevel::Moderate,
            ));
        }
    }
}

fn parse_allow(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let allowed = active_tokens(keyfile, "Context", "allow");
    if allowed.iter().any(|item| item == "devel") {
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-devel-title"),
            tr!("perm-devel-body"),
            PermissionLevel::Warning,
        ));
    }
}

fn parse_bus_policies(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let mut host_escape = false;
    let mut sensitive_session = BTreeSet::new();
    for bus_name in keyfile.keys("Session Bus Policy") {
        let mode = keyfile
            .raw("Session Bus Policy", bus_name, None)
            .unwrap_or_default()
            .trim();
        if mode.is_empty() || mode == "none" {
            continue;
        }
        if bus_name == "org.freedesktop.Flatpak" || bus_name.starts_with("org.freedesktop.Flatpak.")
        {
            host_escape = true;
        } else if is_sensitive_session_bus(bus_name) {
            sensitive_session.insert(bus_name.to_owned());
        }
    }

    if host_escape {
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-host-exec-title"),
            tr!("perm-host-exec-body"),
            PermissionLevel::Warning,
        ));
    }

    if !sensitive_session.is_empty() {
        let summary = sensitive_session
            .into_iter()
            .take(3)
            .collect::<Vec<_>>()
            .join(", ");
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-session-bus-title"),
            summary,
            PermissionLevel::Warning,
        ));
    }

    let system_buses: Vec<String> = keyfile
        .keys("System Bus Policy")
        .into_iter()
        .filter(|bus_name| {
            keyfile
                .raw("System Bus Policy", bus_name, None)
                .is_some_and(|mode| !mode.trim().is_empty() && mode.trim() != "none")
        })
        .map(str::to_owned)
        .collect();
    if !system_buses.is_empty() {
        let summary = system_buses
            .into_iter()
            .take(3)
            .collect::<Vec<_>>()
            .join(", ");
        out.push(perm(
            "dialog-warning-symbolic",
            tr!("perm-system-bus-title"),
            summary,
            PermissionLevel::Warning,
        ));
    }
}

fn is_sensitive_session_bus(name: &str) -> bool {
    name == "*"
        || name == "org.freedesktop.secrets"
        || name.starts_with("org.freedesktop.secrets.")
        || name == "ca.desrt.dconf"
        || name.starts_with("org.freedesktop.systemd1")
        || name.starts_with("org.gnome.Shell")
        || name.starts_with("org.kde.KWin")
        || name.starts_with("org.freedesktop.impl.portal")
}

fn perm(icon: &str, title: String, subtitle: String, level: PermissionLevel) -> PermissionItem {
    PermissionItem {
        icon: icon.to_owned(),
        title,
        subtitle,
        level,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_host_fs_x11_and_sandbox_escape_as_warnings() {
        let ini = "[Context]\n\
                   shared=network;ipc;\n\
                   sockets=x11;fallback-x11;pulseaudio;\n\
                   devices=all;\n\
                   allow=devel;\n\
                   filesystems=host;xdg-config/autostart;\n\
                   [Session Bus Policy]\n\
                   org.freedesktop.Flatpak.*=talk\n\
                   org.freedesktop.secrets=talk\n\
                   [System Bus Policy]\n\
                   org.freedesktop.UDisks2=talk\n";
        let perms = parse_flatpak_permissions(ini);
        assert!(
            perms.iter().any(
                |p| p.title == tr!("perm-host-fs-title") && p.level == PermissionLevel::Warning
            )
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-x11-title") && p.level == PermissionLevel::Warning)
        );
        assert!(perms.iter().any(
            |p| p.title == tr!("perm-devices-all-title") && p.level == PermissionLevel::Warning
        ));
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-devel-title") && p.level == PermissionLevel::Warning)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-host-exec-title")
                    && p.level == PermissionLevel::Warning)
        );
        assert!(perms.iter().any(
            |p| p.title == tr!("perm-session-bus-title") && p.level == PermissionLevel::Warning
        ));
        assert!(perms.iter().any(
            |p| p.title == tr!("perm-system-bus-title") && p.level == PermissionLevel::Warning
        ));
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-network-title")
                    && p.level == PermissionLevel::Moderate)
        );
    }

    #[test]
    fn handles_negations_read_only_host_and_sensitive_paths() {
        let negated = "[Context]\nfilesystems=host;!host;xdg-pictures:ro;\nsockets=wayland;fallback-x11;\ndevices=dri;\n";
        let perms = parse_flatpak_permissions(negated);
        assert!(perms.iter().all(|p| p.level == PermissionLevel::Safe));
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-custom-fs-ro-title"))
        );
        assert!(perms.iter().any(|p| p.title == tr!("perm-gpu-title")));

        let host_ro = "[Context]\nfilesystems=host:ro;~/.ssh:ro;\n";
        let ro_perms = parse_flatpak_permissions(host_ro);
        assert!(ro_perms.iter().any(
            |p| p.title == tr!("perm-host-fs-ro-title") && p.level == PermissionLevel::Moderate
        ));
        assert!(
            ro_perms
                .iter()
                .any(|p| p.title == tr!("perm-sensitive-fs-title")
                    && p.level == PermissionLevel::Warning)
        );
    }

    #[test]
    fn parses_agent_sockets_fallback_x11_kvm_and_keyring_fs() {
        let ini = "[Context]\n\
                   sockets=fallback-x11;ssh-auth;gpg-agent;pcsc;cups;\n\
                   devices=kvm;\n\
                   filesystems=xdg-run/keyring;\n";
        let perms = parse_flatpak_permissions(ini);
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-x11-title") && p.level == PermissionLevel::Warning)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-ssh-auth-title")
                    && p.level == PermissionLevel::Warning)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-gpg-agent-title")
                    && p.level == PermissionLevel::Warning)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-pcsc-title") && p.level == PermissionLevel::Moderate)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-cups-title") && p.level == PermissionLevel::Safe)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-kvm-title") && p.level == PermissionLevel::Moderate)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == tr!("perm-sensitive-fs-title")
                    && p.level == PermissionLevel::Warning)
        );
    }
}
