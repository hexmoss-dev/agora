use meridian_desktop::KeyFile;

use crate::model::{PermissionItem, PermissionLevel};

pub fn parse_flatpak_permissions(metadata_ini: &str) -> Vec<PermissionItem> {
    let keyfile = KeyFile::parse(metadata_ini);
    let mut items = Vec::new();

    parse_filesystems(&keyfile, &mut items);
    parse_shared(&keyfile, &mut items);
    parse_sockets(&keyfile, &mut items);
    parse_devices(&keyfile, &mut items);
    parse_bus_policies(&keyfile, &mut items);

    items
}

fn semicolon_list(keyfile: &KeyFile, group: &str, key: &str) -> Vec<String> {
    keyfile
        .raw(group, key, None)
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn parse_filesystems(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let entries = semicolon_list(keyfile, "Context", "filesystems");
    let mut has_host = false;
    let mut has_home = false;
    let mut custom_paths = Vec::new();

    for entry in entries {
        if entry.starts_with('!') {
            continue;
        }
        let base = entry.split(':').next().unwrap_or(entry.as_str());
        match base {
            "host" | "host-os" | "host-etc" => has_host = true,
            "home" => has_home = true,
            path if !path.is_empty() => custom_paths.push(entry),
            _ => {}
        }
    }

    if has_host {
        out.push(PermissionItem {
            icon: "drive-harddisk-symbolic".to_owned(),
            title: "Full File System Access".to_owned(),
            subtitle: "Can read and modify files anywhere on the system".to_owned(),
            level: PermissionLevel::Warning,
        });
    } else if has_home {
        out.push(PermissionItem {
            icon: "user-home-symbolic".to_owned(),
            title: "Home Folder Access".to_owned(),
            subtitle: "Can read and write files inside your home folder".to_owned(),
            level: PermissionLevel::Moderate,
        });
    } else if !custom_paths.is_empty() {
        let read_only = custom_paths.iter().all(|path| path.ends_with(":ro"));
        let summary = custom_paths
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        out.push(PermissionItem {
            icon: "folder-symbolic".to_owned(),
            title: if read_only {
                "Read-Only Folder Access".to_owned()
            } else {
                "Specific Folder Access".to_owned()
            },
            subtitle: summary,
            level: if read_only {
                PermissionLevel::Safe
            } else {
                PermissionLevel::Moderate
            },
        });
    }
}

fn parse_shared(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let shared = semicolon_list(keyfile, "Context", "shared");
    if shared.iter().any(|item| item == "network") {
        out.push(PermissionItem {
            icon: "network-wired-symbolic".to_owned(),
            title: "Network Access".to_owned(),
            subtitle: "Can connect to the internet and local network".to_owned(),
            level: PermissionLevel::Moderate,
        });
    }
}

fn parse_sockets(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let sockets = semicolon_list(keyfile, "Context", "sockets");
    let has = |name: &str| sockets.iter().any(|socket| socket == name);

    if has("x11") && !has("fallback-x11") {
        out.push(PermissionItem {
            icon: "dialog-warning-symbolic".to_owned(),
            title: "Legacy X11 Windowing".to_owned(),
            subtitle: "Uses X11 directly without Wayland display isolation".to_owned(),
            level: PermissionLevel::Warning,
        });
    }
    if has("session-bus") || has("system-bus") {
        out.push(PermissionItem {
            icon: "dialog-warning-symbolic".to_owned(),
            title: "Unrestricted D-Bus Access".to_owned(),
            subtitle: "Can talk to arbitrary system or session services".to_owned(),
            level: PermissionLevel::Warning,
        });
    }
    if has("pulseaudio") || has("pipewire") {
        out.push(PermissionItem {
            icon: "audio-volume-high-symbolic".to_owned(),
            title: "Audio Access".to_owned(),
            subtitle: "Can play or record sound".to_owned(),
            level: PermissionLevel::Safe,
        });
    }
}

fn parse_devices(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let devices = semicolon_list(keyfile, "Context", "devices");
    let has = |name: &str| devices.iter().any(|device| device == name);

    if has("all") {
        out.push(PermissionItem {
            icon: "computer-symbolic".to_owned(),
            title: "Full Device Access".to_owned(),
            subtitle: "Can access cameras, input controllers, and USB devices".to_owned(),
            level: PermissionLevel::Warning,
        });
    } else if has("dri") {
        out.push(PermissionItem {
            icon: "computer-symbolic".to_owned(),
            title: "GPU Acceleration".to_owned(),
            subtitle: "Uses hardware graphics rendering".to_owned(),
            level: PermissionLevel::Safe,
        });
    }
}

fn parse_bus_policies(keyfile: &KeyFile, out: &mut Vec<PermissionItem>) {
    let escapes = keyfile
        .raw("Session Bus Policy", "org.freedesktop.Flatpak", None)
        .is_some_and(|mode| mode != "none");
    if escapes {
        out.push(PermissionItem {
            icon: "dialog-warning-symbolic".to_owned(),
            title: "Host Command Execution".to_owned(),
            subtitle: "Can run commands outside the sandbox via Flatpak session helper".to_owned(),
            level: PermissionLevel::Warning,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_host_fs_x11_and_sandbox_escape_as_warnings() {
        let ini = "[Context]\n\
                   shared=network;ipc;\n\
                   sockets=x11;pulseaudio;\n\
                   devices=all;\n\
                   filesystems=host;\n\
                   [Session Bus Policy]\n\
                   org.freedesktop.Flatpak=talk\n";
        let perms = parse_flatpak_permissions(ini);
        assert!(
            perms.iter().any(
                |p| p.title == "Full File System Access" && p.level == PermissionLevel::Warning
            )
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == "Legacy X11 Windowing" && p.level == PermissionLevel::Warning)
        );
        assert!(
            perms
                .iter()
                .any(|p| p.title == "Full Device Access" && p.level == PermissionLevel::Warning)
        );
        assert!(perms.iter().any(|p| p.title == "Host Command Execution" && p.level == PermissionLevel::Warning));
        assert!(
            perms
                .iter()
                .any(|p| p.title == "Network Access" && p.level == PermissionLevel::Moderate)
        );
    }

    #[test]
    fn classifies_read_only_folder_and_wayland_dri_as_safe() {
        let ini = "[Context]\n\
                   sockets=wayland;fallback-x11;pulseaudio;\n\
                   devices=dri;\n\
                   filesystems=xdg-pictures:ro;\n";
        let perms = parse_flatpak_permissions(ini);
        assert!(perms.iter().all(|p| p.level == PermissionLevel::Safe));
        assert!(perms.iter().any(|p| p.title == "Read-Only Folder Access"));
        assert!(perms.iter().any(|p| p.title == "GPU Acceleration"));
    }
}
