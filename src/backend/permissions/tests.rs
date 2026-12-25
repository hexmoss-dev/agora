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
        perms
            .iter()
            .any(|p| p.title == tr!("perm-host-fs-title") && p.level == PermissionLevel::Warning)
    );
    assert!(
        perms
            .iter()
            .any(|p| p.title == tr!("perm-x11-title") && p.level == PermissionLevel::Warning)
    );
    assert!(
        perms.iter().any(
            |p| p.title == tr!("perm-devices-all-title") && p.level == PermissionLevel::Warning
        )
    );
    assert!(
        perms
            .iter()
            .any(|p| p.title == tr!("perm-devel-title") && p.level == PermissionLevel::Warning)
    );
    assert!(
        perms
            .iter()
            .any(|p| p.title == tr!("perm-host-exec-title") && p.level == PermissionLevel::Warning)
    );
    assert!(
        perms.iter().any(
            |p| p.title == tr!("perm-session-bus-title") && p.level == PermissionLevel::Warning
        )
    );
    assert!(
        perms
            .iter()
            .any(|p| p.title == tr!("perm-system-bus-title") && p.level == PermissionLevel::Warning)
    );
    assert!(
        perms
            .iter()
            .any(|p| p.title == tr!("perm-network-title") && p.level == PermissionLevel::Moderate)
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
    assert!(
        ro_perms.iter().any(
            |p| p.title == tr!("perm-host-fs-ro-title") && p.level == PermissionLevel::Moderate
        )
    );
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
            .any(|p| p.title == tr!("perm-ssh-auth-title") && p.level == PermissionLevel::Warning)
    );
    assert!(
        perms
            .iter()
            .any(|p| p.title == tr!("perm-gpg-agent-title") && p.level == PermissionLevel::Warning)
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
