%global app_id org.hexmoss.Agora

Name:           agora
# OBS reads Version directly from this spec on main and numbers Release automatically.
Version:        0.3.2
Release:        0
Summary:        Browse, install, and update software

# Own crate: GPL-3.0-or-later, with statically linked vendored crates.
License:        (0BSD OR Apache-2.0 OR MIT) AND Apache-2.0 AND (Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT) AND (Apache-2.0 OR GPL-2.0-only) AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR MIT) AND (Apache-2.0 OR MIT OR Zlib) AND Apache-2.0 WITH LLVM-exception AND BSD-2-Clause AND BSD-3-Clause AND GPL-3.0-or-later AND ISC AND MIT AND (MIT OR Unlicense) AND Unicode-3.0 AND Zlib
URL:            https://github.com/hexmoss-dev/agora
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz#/%{name}-%{version}.tar.gz
# Offline vendored crate sources produced for each tagged release.
Source1:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendor.tar.xz

# Matches the architectures supported by the meridian runtime packages.
ExclusiveArch:  x86_64 aarch64 riscv64

BuildRequires:  AppStream
BuildRequires:  cargo
BuildRequires:  dbus-1-common
BuildRequires:  desktop-file-utils
BuildRequires:  gcc
BuildRequires:  hicolor-icon-theme
BuildRequires:  memory-constraints
BuildRequires:  pkgconfig
BuildRequires:  rust >= 1.92
BuildRequires:  systemd-rpm-macros
BuildRequires:  pkgconfig(appstream)
BuildRequires:  pkgconfig(fontconfig)
BuildRequires:  pkgconfig(gio-2.0)
BuildRequires:  pkgconfig(glib-2.0)
BuildRequires:  pkgconfig(wayland-client)
BuildRequires:  pkgconfig(xkbcommon)

%{?systemd_ordering}

# Agora runs in a meridian session and spawns meridian-picture-loader for
# sandboxed image decoding; ash loads libvulkan.so.1 dynamically at run time.
Requires:       meridian
Requires:       meridian-picture-loader
Requires:       libvulkan.so.1()(64bit)
Requires:       dbus-1-common
Requires:       hicolor-icon-theme >= 0.17

# Both software backends are optional at runtime: Agora runs with both,
# native packages only, or Flatpak only.
Recommends:     PackageKit
Recommends:     libflatpak0

%description
Agora is a software manager written in Rust. It unifies Flatpak applications
and native distribution packages in a single catalog powered by AppStream,
PackageKit, and dynamically loaded libflatpak.

Browse featured software, categories, installed apps, runtimes, and pending
updates; switch sources per application; inspect sandbox permissions,
screenshots, and release notes; apply Flatpak updates live and native system
updates offline on restart; open local package descriptors and bundles; and
check for updates in the background via a systemd user timer.

%prep
%autosetup -n %{name}-%{version} -b 1
find vendor -type f \( -name '*.rs' -o -name '*.c' -o -name '*.h' \) -perm /111 -exec chmod -x {} +

%build
# Limit concurrent thin-LTO debuginfo=1 rustc links by available worker memory.
%limit_build -m 6144
export CARGO_BUILD_JOBS="%{_smp_build_ncpus}"
export CARGO_HOME="$PWD/.cargo-home"
export LIBEXECDIR="%{_libexecdir}"
# Undo -flto=auto from optflags so C archives built by cc-rs link cleanly with rustc.
export CFLAGS="%{optflags} -fno-lto"
export CXXFLAGS="%{optflags} -fno-lto"
# Line-table debuginfo preserves -debuginfo/-debugsource packages with half the link memory.
export RUSTFLAGS="-C debuginfo=1 -C strip=none -C link-arg=-Wl,-z,relro,-z,now"
%if 0%{?_cargo_target_dir:1}
export CARGO_TARGET_DIR="%{_cargo_target_dir}"
%endif
cargo build --release --offline --locked

%install
render_template() {
  sed -e 's|@bindir@|%{_bindir}|g' "$1" | install -Dpm 0644 /dev/stdin "$2"
}

%if 0%{?_cargo_target_dir:1}
target="%{_cargo_target_dir}/release"
%else
target="target/release"
%endif
install -Dpm 0755 "$target/agora" %{buildroot}%{_bindir}/agora

install -Dpm 0644 data/%{app_id}.desktop \
  %{buildroot}%{_datadir}/applications/%{app_id}.desktop
install -Dpm 0644 data/%{app_id}.metainfo.xml \
  %{buildroot}%{_datadir}/metainfo/%{app_id}.metainfo.xml
install -Dpm 0644 data/icons/hicolor/scalable/apps/%{app_id}.svg \
  %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
install -Dpm 0644 data/icons/hicolor/symbolic/apps/%{app_id}-symbolic.svg \
  %{buildroot}%{_datadir}/icons/hicolor/symbolic/apps/%{app_id}-symbolic.svg

render_template data/%{app_id}.service \
  %{buildroot}%{_datadir}/dbus-1/services/%{app_id}.service
render_template data/systemd/agora-updates.service \
  %{buildroot}%{_userunitdir}/agora-updates.service
install -Dpm 0644 data/systemd/agora-updates.timer \
  %{buildroot}%{_userunitdir}/agora-updates.timer
install -Dpm 0644 packaging/fedora/90-agora.preset \
  %{buildroot}%{_userpresetdir}/90-agora.preset

# English strings are compiled in; tag runtime Fluent catalogs with %%lang.
: > %{name}.lang
for catalog in locale/*/agora.ftl; do
  lang=$(basename "$(dirname "$catalog")")
  [ "$lang" = "en-US" ] && continue
  rpm_lang="${lang//-/_}"
  install -Dpm 0644 "$catalog" "%{buildroot}%{_datadir}/locale/${lang}/agora.ftl"
  echo "%%lang(${rpm_lang}) %{_datadir}/locale/${lang}/agora.ftl" >> %{name}.lang
done
sort -u -o %{name}.lang %{name}.lang

%pre
%systemd_user_pre agora-updates.timer

%post
%systemd_user_post agora-updates.timer

%preun
%systemd_user_preun agora-updates.timer

%postun
%systemd_user_postun agora-updates.timer

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstreamcli validate --no-net --pedantic %{buildroot}%{_datadir}/metainfo/%{app_id}.metainfo.xml
grep -qx 'Exec=%{_bindir}/agora' \
  %{buildroot}%{_datadir}/dbus-1/services/%{app_id}.service
grep -qx 'ExecStart=%{_bindir}/agora --check-updates' \
  %{buildroot}%{_userunitdir}/agora-updates.service
test -x %{buildroot}%{_bindir}/agora

%files -f %{name}.lang
%license LICENSE
%doc README.md docs
%{_bindir}/agora
%{_datadir}/applications/%{app_id}.desktop
%{_datadir}/metainfo/%{app_id}.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
%{_datadir}/icons/hicolor/symbolic/apps/%{app_id}-symbolic.svg
%{_datadir}/dbus-1/services/%{app_id}.service
%{_userunitdir}/agora-updates.service
%{_userunitdir}/agora-updates.timer
%{_userpresetdir}/90-agora.preset

%changelog
* Fri Jan 01 2027 sachesi <xsachesi@pm.me> - 0.3.2-0
- Build against meridian-toolkit and meridian crates 0.12.1 with zbus 6.12
- Add openSUSE OBS and Arch AUR packaging

* Thu Dec 31 2026 sachesi <xsachesi@pm.me> - 0.3.1-0
- Package agora 0.3.1 for openSUSE OBS
