%global app_id org.hexmoss.Agora
# Line-table debuginfo preserves -debuginfo/-debugsource packages with half the link memory.
%global rustflags_debuginfo 1

Name:           agora
# The release workflow and Copr set Version to the tag they build.
Version:        0.3.2
Release:        1%{?dist}
Summary:        Browse, install, and update software

# Own crate: GPL-3.0-or-later.
# Statically linked dependency breakdown is installed in LICENSE.dependencies.
License:        (0BSD OR Apache-2.0 OR MIT) AND Apache-2.0 AND (Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT) AND (Apache-2.0 OR GPL-2.0-only) AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR MIT) AND (Apache-2.0 OR MIT OR Zlib) AND Apache-2.0 WITH LLVM-exception AND BSD-2-Clause AND BSD-3-Clause AND GPL-3.0-or-later AND ISC AND MIT AND (MIT OR Unlicense) AND Unicode-3.0 AND Zlib
URL:            https://github.com/hexmoss-dev/agora
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz#/%{name}-%{version}.tar.gz
# Offline vendored crate sources produced for each tagged release.
Source1:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendor.tar.xz

# Matches the architectures supported by the meridian runtime packages.
ExclusiveArch:  x86_64 aarch64 riscv64

BuildRequires:  appstream
BuildRequires:  cargo-rpm-macros >= 24
BuildRequires:  desktop-file-utils
BuildRequires:  gcc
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
Requires:       meridian-picture-loader%{?_isa}
Requires:       vulkan-loader%{?_isa}
Requires:       dbus-common
Requires:       hicolor-icon-theme

# Both software backends are optional at runtime: Agora runs with both,
# native packages only, or Flatpak only.
Recommends:     PackageKit
Recommends:     flatpak-libs%{?_isa}

%description
Agora is the software manager for the Meridian desktop, written in Rust. It
unifies Flatpak applications and native distribution packages in a single
catalog powered by AppStream, PackageKit, and dynamically loaded libflatpak.

Browse featured software, categories, installed apps, runtimes, and pending
updates; switch sources per application; inspect sandbox permissions,
screenshots, and release notes; apply Flatpak updates live and native system
updates offline on restart; open local package descriptors and bundles; and
check for updates in the background via a systemd user timer.

%prep
%autosetup -n %{name}-%{version} -b 1
%cargo_prep -v vendor
# Upstream crates occasionally ship executable source files whose #![...]
# attributes trip brp-mangle-shebangs when copied into debugsource.
find vendor -type f \( -name '*.rs' -o -name '*.c' -o -name '*.h' \) -perm /111 -exec chmod -x {} +

%build
# Limit concurrent thin-LTO debuginfo=1 rustc links on 8 GiB Copr builders.
%constrain_build -m 2400
export RPM_BUILD_NCPUS="%{_smp_build_ncpus}"
%{cargo_build}

%cargo_license_summary
%{cargo_license} > LICENSE.dependencies
%cargo_vendor_manifest
chmod 0644 LICENSE.dependencies cargo-vendor.txt

%install
render_template() {
  sed -e 's|@bindir@|%{_bindir}|g' "$1" | install -Dpm 0644 /dev/stdin "$2"
}

install -Dpm 0755 target/rpm/agora %{buildroot}%{_bindir}/agora

install -Dpm 0644 data/%{app_id}.desktop \
  %{buildroot}%{_datadir}/applications/%{app_id}.desktop
install -Dpm 0644 data/%{app_id}.metainfo.xml \
  %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml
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
# Clear inherited setgid or default ACL bits on staged directories.
find %{buildroot} -type d -exec chmod 00755 {} +

%post
%systemd_user_post agora-updates.timer

%preun
%systemd_user_preun agora-updates.timer

%postun
%systemd_user_postun agora-updates.timer

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstreamcli validate --no-net --pedantic %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml
test -x %{buildroot}%{_bindir}/agora

%files -f %{name}.lang
%license LICENSE
%license LICENSE.dependencies
%license cargo-vendor.txt
%doc README.md docs
%{_bindir}/agora
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
%{_datadir}/icons/hicolor/symbolic/apps/%{app_id}-symbolic.svg
%{_datadir}/dbus-1/services/%{app_id}.service
%{_userunitdir}/agora-updates.service
%{_userunitdir}/agora-updates.timer
%{_userpresetdir}/90-agora.preset

%changelog
* Fri Jan 01 2027 sachesi <xsachesi@pm.me> - 0.3.2-1
- Build against meridian-toolkit and meridian crates 0.12.1 with zbus 6.12
- Add openSUSE OBS and Arch AUR packaging

* Wed Dec 30 2026 sachesi <xsachesi@pm.me> - 0.3.1-1
- Build against meridian-toolkit and meridian crates 0.11.2

* Wed Dec 30 2026 sachesi <xsachesi@pm.me> - 0.3.0-1
- Publish Packages, View, and Go menus through the global menu bar with Preferences in the application menu
- Build against meridian-toolkit, meridian-desktop, meridian-dirs, meridian-loop, meridian-style, meridian-time, and meridian-i18n 0.11.0 with zbus 6.11

* Tue Dec 29 2026 sachesi <xsachesi@pm.me> - 0.2.4-1
- Abort PackageKit transactions on daemon exit, discard stale search queries, and clear the system search spinner on filter or backend switch
- Cancel stalled Flatpak workers and multi-package upgrades cleanly and authenticate the worker socket
- Reduce allocations across AppStream icon loading, catalog sorting, and search views
- Build against meridian-toolkit, meridian-desktop, meridian-dirs, meridian-loop, meridian-style, meridian-time, and meridian-i18n 0.10.0 with zbus 6.9

* Sat Dec 26 2026 sachesi <xsachesi@pm.me> - 0.2.3-1
- Confirm removing unused Flatpak runtimes with runtime count and reclaimable space
- Cut AppStream record cloning on cold catalog load and remove polling from Flatpak worker handshakes
- Bound state, timer override, power-supply, and PackageKit prepared-update file reads
- Build against meridian-toolkit, meridian-desktop, meridian-dirs, meridian-loop, meridian-style, meridian-time, and meridian-i18n 0.9.0

* Thu Dec 24 2026 sachesi <xsachesi@pm.me> - 0.2.2-1
- Build against meridian-toolkit, meridian-desktop, meridian-dirs, meridian-loop, meridian-style, meridian-time, and meridian-i18n 0.8.3

* Thu Dec 24 2026 sachesi <xsachesi@pm.me> - 0.2.1-1
- Display the localized application title on desktop notifications
- Read narrow root bottom scroll clearance from meridian-toolkit
- Build against meridian-toolkit, meridian-desktop, meridian-dirs, meridian-loop, meridian-style, meridian-time, and meridian-i18n 0.8.2

* Thu Dec 24 2026 sachesi <xsachesi@pm.me> - 0.2.0-1
- Send desktop notifications on completed operations, fingerprint Flatpak update checks by commit, and enable the update timer on install and startup
- Switch application ID to org.hexmoss.Agora and show the localized Software name
- Build against meridian-toolkit, meridian-desktop, meridian-dirs, meridian-loop, meridian-style, meridian-time, and meridian-i18n 0.8.1

* Tue Dec 22 2026 sachesi <xsachesi@pm.me> - 0.1.0-1
- Release 0.1.0 against meridian 0.7.0 crates
