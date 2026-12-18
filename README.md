# Agora

Software manager for the Meridian desktop. Browse, install, update, and remove applications and system packages from Flatpak remotes and native distribution repositories through PackageKit and AppStream.

## Features

- AppStream catalog browsing across Explore, Categories, Search, Installed, and Updates
- Unified app details merging Flatpak and native sources with a per-app source switcher
- Sandboxed screenshot and icon loading through `meridian-picture-loader`
- Flatpak sandbox permission summaries and verified publisher badges
- Live Flatpak updates and PackageKit offline system updates with restart confirmation
- Secondary System Packages search for non-AppStream command-line packages
- Local `.flatpakref`, `.flatpakrepo`, `.flatpak`, `.rpm`, and `.deb` file handling plus `appstream://` URI support
- Oneshot background update checks (`agora --check-updates`) driven by a systemd user timer

## Building

Requires Rust 1.92 or newer, `just`, `pkg-config`, `appstream-devel`, and `glib2-devel` (plus `desktop-file-utils` and `appstream` CLI for `just check`). PackageKit and `libflatpak.so.0` are both optional at runtime: Agora runs with both backends, native packages only, or Flatpak only.

```sh
just build
sudo just install
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
