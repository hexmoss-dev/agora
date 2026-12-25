use super::*;

#[test]
fn extracts_flatpak_remote_name_from_appstream_icon_path() {
    let sys = PathBuf::from(
        "/var/lib/flatpak/appstream/flathub/aarch64/active/icons/flatpak/64x64/org.example.App.png",
    );
    assert_eq!(remote_name_from_icon_path(&sys).as_deref(), Some("flathub"));

    let user = PathBuf::from(
        "/home/user/.local/share/flatpak/appstream/flathub-beta/x86_64/active/icons/64x64/app.png",
    );
    assert_eq!(
        remote_name_from_icon_path(&user).as_deref(),
        Some("flathub-beta")
    );

    let os = PathBuf::from("/usr/share/app-info/icons/fedora/64x64/firefox.png");
    assert_eq!(remote_name_from_icon_path(&os), None);
}
