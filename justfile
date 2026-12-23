# Agora build and install tasks.
#
# `build` needs cargo; `install` only copies what is already in target/release,
# so the two can run as different users sharing this directory.
#
#   just build
#   sudo just install              (prefix /usr/local)
#   just prefix=$HOME/.local build install

set shell := ["bash", "-euo", "pipefail", "-c"]

app_id := "org.hexmoss.Agora"
crate := "agora"
prefix := env("PREFIX", "/usr/local")
destdir := env("DESTDIR", "")
bindir := destdir + prefix + "/bin"
datadir := destdir + prefix + "/share"
userunitdir := datadir + "/systemd/user"
release := "target/release"
translations := `(ls locale/*/agora.ftl | grep -v /en-US/ || true) | paste -sd' ' -`

default:
    @just --list

# Release build.
build:
    cargo build --release --locked

# Debug build.
build-debug:
    cargo build --locked

# Run the debug build uninstalled with translations and icons from this tree.
run *args: build-debug
    XDG_DATA_DIRS="$PWD:$PWD/data:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}" target/debug/{{crate}} {{args}}

# Formatting, clippy, desktop entry, and metainfo validation.
check:
    cargo fmt --check
    cargo clippy --all-targets --locked -- -D warnings
    desktop-file-validate data/{{app_id}}.desktop
    appstreamcli validate --no-net --pedantic data/{{app_id}}.metainfo.xml

# Unit and integration tests.
test:
    LC_ALL=C.UTF-8 cargo test --locked

# Advisories, licenses, and sources of dependencies.
deny:
    cargo deny check

# Install the release build. Does not build: run `just build` first.
install:
    @test -x {{release}}/{{crate}} || { echo "error: {{release}}/{{crate}} missing; run 'just build' first" >&2; exit 1; }
    install -Dm755 {{release}}/{{crate}} "{{bindir}}/{{crate}}"
    install -Dm644 data/{{app_id}}.desktop "{{datadir}}/applications/{{app_id}}.desktop"
    install -Dm644 data/{{app_id}}.metainfo.xml "{{datadir}}/metainfo/{{app_id}}.metainfo.xml"
    install -Dm644 data/icons/hicolor/scalable/apps/{{app_id}}.svg "{{datadir}}/icons/hicolor/scalable/apps/{{app_id}}.svg"
    install -Dm644 data/icons/hicolor/symbolic/apps/{{app_id}}-symbolic.svg "{{datadir}}/icons/hicolor/symbolic/apps/{{app_id}}-symbolic.svg"
    sed "s|@bindir@|{{prefix}}/bin|g" data/{{app_id}}.service | install -Dm644 /dev/stdin "{{datadir}}/dbus-1/services/{{app_id}}.service"
    sed "s|@bindir@|{{prefix}}/bin|g" data/systemd/agora-updates.service | install -Dm644 /dev/stdin "{{userunitdir}}/agora-updates.service"
    install -Dm644 data/systemd/agora-updates.timer "{{userunitdir}}/agora-updates.timer"
    for file in {{translations}}; do install -Dm644 "$file" "{{datadir}}/$file"; done
    [ -n "{{destdir}}" ] || update-desktop-database -q "{{datadir}}/applications" || true
    [ -n "{{destdir}}" ] || gtk4-update-icon-cache -qtf "{{datadir}}/icons/hicolor" || gtk-update-icon-cache -qtf "{{datadir}}/icons/hicolor" || true
    [ -n "{{destdir}}" ] || [ "$(id -u)" -eq 0 ] || { systemctl --user daemon-reload && systemctl --user enable --now agora-updates.timer; } || true
    @echo "installed to {{prefix}}"

# Remove what install put in place, with the same prefix.
uninstall:
    [ -n "{{destdir}}" ] || [ "$(id -u)" -eq 0 ] || systemctl --user disable --now agora-updates.timer || true
    rm -f "{{bindir}}/{{crate}}"
    rm -f "{{datadir}}/applications/{{app_id}}.desktop" "{{datadir}}/metainfo/{{app_id}}.metainfo.xml"
    rm -f "{{datadir}}/icons/hicolor/scalable/apps/{{app_id}}.svg" "{{datadir}}/icons/hicolor/symbolic/apps/{{app_id}}-symbolic.svg"
    rm -f "{{datadir}}/dbus-1/services/{{app_id}}.service"
    rm -f "{{userunitdir}}/agora-updates.service" "{{userunitdir}}/agora-updates.timer"
    for file in {{translations}}; do rm -f "{{datadir}}/$file"; done
    [ -n "{{destdir}}" ] || [ "$(id -u)" -eq 0 ] || systemctl --user daemon-reload || true
    [ -n "{{destdir}}" ] || update-desktop-database -q "{{datadir}}/applications" || true
    [ -n "{{destdir}}" ] || gtk4-update-icon-cache -qtf "{{datadir}}/icons/hicolor" || gtk-update-icon-cache -qtf "{{datadir}}/icons/hicolor" || true

# Remove build artifacts.
clean:
    cargo clean
