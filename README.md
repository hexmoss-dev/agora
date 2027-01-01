# Agora

The software manager of the Meridian desktop, written in Rust on `meridian-toolkit`.

![Agora browsing featured applications and categories in its catalog](data/screenshots/explore.png)

## What it does

- Unifies Flatpak applications and native distribution packages in one catalog powered by AppStream, PackageKit, and dynamically loaded `libflatpak.so.0`.
- Browses featured picks, categories, installed apps, Flatpak runtimes, and pending updates, with instant catalog search and optional secondary search for command-line system packages.
- Merges multiple sources for the same application under one details page with a per-app source switcher, sandboxed screenshots and icons via `meridian-picture-loader`, human-readable Flatpak permission summaries, verified publisher badges, and release notes.
- Installs and removes apps with responsive cancellation, reverse-dependency simulation for native removals, and optional user data deletion for Flatpak removals.
- Applies Flatpak updates live and stages native distribution updates offline for installation on restart (or live if preferred), alongside a systemd user timer (`agora --check-updates`) for background update notifications.
- Opens `appstream://` URIs and local `.flatpakref`, `.flatpakrepo`, `.flatpak`, `.rpm`, and `.deb` files.

> [!NOTE]
> Agora runs natively on Wayland and requires a Vulkan loader and `meridian-picture-loader`. PackageKit and `libflatpak.so.0` are both optional at runtime: Agora runs with both backends, native packages only, or Flatpak only.

## Packages

Fedora 44, 45, and Rawhide, from [Copr](https://copr.fedorainfracloud.org/coprs/sachesi/meridian/):

    sudo dnf copr enable sachesi/meridian
    sudo dnf install agora

openSUSE Tumbleweed and Slowroll, from [OBS](https://build.opensuse.org/project/show/home:sachesi:meridian) (replace `openSUSE_Tumbleweed` with `openSUSE_Slowroll` for Slowroll, or `openSUSE_Factory_ARM` on aarch64):

    sudo zypper addrepo https://download.opensuse.org/repositories/home:/sachesi:/meridian/openSUSE_Tumbleweed/home:sachesi:meridian.repo
    sudo zypper refresh
    sudo zypper install agora

Arch Linux, from the AUR package [meridian-agora](https://aur.archlinux.org/packages/meridian-agora):

    git clone https://aur.archlinux.org/meridian-agora.git
    cd meridian-agora
    makepkg -si

Vendored source archives and checksums are attached to each [release](https://github.com/hexmoss-dev/agora/releases).

## Building

    just build
    sudo just install                   # prefix /usr/local
    just prefix=$HOME/.local build install

Building requires Rust 1.92 or newer, `just`, `gcc`, `pkg-config`, and development packages for AppStream, GLib/GIO, fontconfig, wayland-client, and xkbcommon. [docs/installing.md](docs/installing.md) covers dependencies, staging with `DESTDIR`, and removal.

## Documentation

- [Installing](docs/installing.md)
- [Using Agora](docs/usage.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)

The interface is available in English, Ukrainian, and Russian.

Agora is free software under the GNU General Public License, version 3 or later; see [LICENSE](LICENSE).
