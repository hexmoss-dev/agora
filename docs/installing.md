# Installing

## Packages

Fedora 44, 45, and Rawhide, from the Copr project [sachesi/meridian](https://copr.fedorainfracloud.org/coprs/sachesi/meridian/):

    sudo dnf copr enable sachesi/meridian
    sudo dnf install agora

openSUSE Tumbleweed and Slowroll, from the OBS project [home:sachesi:meridian](https://build.opensuse.org/project/show/home:sachesi:meridian) (replace `openSUSE_Tumbleweed` with `openSUSE_Slowroll` for Slowroll, or `openSUSE_Factory_ARM` on aarch64):

    sudo zypper addrepo https://download.opensuse.org/repositories/home:/sachesi:/meridian/openSUSE_Tumbleweed/home:sachesi:meridian.repo
    sudo zypper refresh
    sudo zypper install agora

Arch Linux, from the AUR package [meridian-agora](https://aur.archlinux.org/packages/meridian-agora):

    git clone https://aur.archlinux.org/meridian-agora.git
    cd meridian-agora
    makepkg -si

Vendored source archives and checksums are attached to each [release](https://github.com/hexmoss-dev/agora/releases).

## What you need

To build: Rust 1.92 or newer, `just`, `gcc`, `pkg-config`, and development packages for AppStream, GLib/GIO, fontconfig, wayland-client, and xkbcommon. On Fedora that is `gcc appstream-devel glib2-devel fontconfig-devel wayland-devel libxkbcommon-devel just`. `just check` also needs `desktop-file-utils` (`desktop-file-validate`) and `appstream` (`appstreamcli`).

To run: a Wayland compositor, `meridian-picture-loader` (provided by `sachesi/meridian`, `home:sachesi:meridian`, and `meridian-desktop` on the AUR), and the Vulkan loader (`libvulkan.so.1`). PackageKit and `flatpak-libs` (`libflatpak.so.0`) are both optional at runtime: Agora runs with both backends, native packages only, or Flatpak only.

## Build

    just build          # release
    just build-debug
    just check          # rustfmt, clippy, desktop and metainfo validation
    just test           # unit, UI, and catalog parity tests
    just deny           # advisories, licenses, and sources of dependencies
    just run [ARGS]     # debug build, uninstalled, with tree icons and translations

English strings are compiled into the binary; other languages are loaded at runtime from `locale/<lang>/agora.ftl` under `XDG_DATA_HOME` and `XDG_DATA_DIRS`.

## Install

    sudo just install
    just prefix=$HOME/.local build install
    DESTDIR=/tmp/stage just install

`install` copies what `just build` produced; it never builds. The default prefix is `/usr/local` (overridable via `PREFIX` or `prefix=`). It puts `agora` in `bin`, and the desktop entry, AppStream metainfo, icons, D-Bus service file, background update check units (`share/systemd/user`), and translations under `share`, then refreshes the desktop and icon caches and enables the user update timer on non-root installs. With `DESTDIR` set, cache refreshes and timer activation are skipped for the package manager.

## Remove

    sudo just uninstall
    just prefix=$HOME/.local uninstall

User preferences are stored under `$XDG_CONFIG_HOME/org.hexmoss.Agora/`. Cached catalog snapshots, downloaded media, and update check state live under `$XDG_CACHE_HOME/agora/` and `$XDG_STATE_HOME/agora/` and can be removed safely.
