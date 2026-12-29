app-title = Software
about-summary = Browse, install, and update applications and system packages
translator-credits = translator-credits

tab-explore = Explore
tab-installed = Installed
tab-updates = Updates
tab-updates-count = Updates ({ $count })
tab-updates-overflow = Updates (99+)

menu-software-sources = Software Sources
menu-preferences = Preferences
menu-packages = Packages
menu-view = View
menu-go = Go
menu-back = Back
menu-remove-unused-runtimes = Remove Unused Runtimes
menu-source-filter = Source Filter

shortcut-section-navigation = Navigation
shortcut-section-general = General
shortcut-search = Search
shortcut-refresh = Check for Updates
shortcut-explore = Explore
shortcut-installed = Installed
shortcut-updates = Updates
shortcut-preferences = Preferences

action-add = Add
action-add-remote = Add Remote…
action-add-source = Add Source
action-cancel = Cancel
action-check-updates = Check for Updates
action-clear-search = Clear Search
action-close = Close
action-download-prepare = Download and Prepare
action-install = Install
action-next-screenshot = Next Screenshot
action-open = Open
action-open-updates = Open Updates
action-previous-screenshot = Previous Screenshot
action-remove = Remove
action-remove-remote = Remove Remote
action-remove-unused = Remove Unused
action-restart = Restart
action-restart-update = Restart and Update
action-search = Search
action-uninstall = Uninstall
action-update = Update
action-update-all = Update All
action-update-system = Update System

loading-catalog = Loading software catalog…
search-placeholder = Search apps and packages
search-applications = Applications
search-system-packages = System Packages
search-system-packages-desc = Command-line tools and libraries from distribution repositories
search-system-loading = Searching system packages…

filter-all = All
filter-all-sources = All Sources
filter-installed = Installed
source-flatpak = Flatpak
source-native = System
scope-user = User
scope-system = System

badge-installed = Installed
badge-security = Security
badge-unused = Unused
badge-verified = Verified

banner-offline = Offline. Connect to the internet to check for updates or install software
banner-offline-ready = { $count ->
    [one] 1 system update is ready to install on restart
   *[other] { $count } system updates are ready to install on restart
}
banner-offline-completed = System updates installed
banner-offline-failed = System updates failed: { $detail }
offline-update-failed-fallback = Offline update did not complete
banner-native-unavailable = System package management is unavailable on this system; showing Flatpak software only
banner-flatpak-unavailable = Flatpak is unavailable on this system; showing system packages only
banner-no-backends = Neither PackageKit nor Flatpak is available on this system

explore-featured = Featured
explore-categories = Categories
explore-more = More Applications

cat-audio-video = Audio and Video
cat-create = Create
cat-develop = Develop
cat-games = Games
cat-graphics = Graphics
cat-network = Network
cat-office = Office
cat-science = Science
cat-system = System
cat-utilities = Utilities
category-app-count = { $count ->
    [one] 1 app
   *[other] { $count } apps
}

empty-catalog-title = No Software Available
empty-catalog-body = Enable a Flatpak remote or distribution repository to browse software.
empty-category-title = No Applications in Category
empty-category-body = Try switching sources or checking your software repositories.
empty-search-title = No Matching Software
empty-search-body = Try a different search term or check your enabled sources.
empty-installed-title = No Installed Applications
empty-installed-body = Applications you install show here.

installed-active-jobs = Active Operations
installed-applications = Installed Applications
installed-runtimes = Runtimes and Add-ons
runtimes-summary = { $count ->
    [one] 1 shared runtime or add-on
   *[other] { $count } shared runtimes and add-ons
}
runtimes-unused-title = { $count ->
    [one] 1 Unused Runtime
   *[other] { $count } Unused Runtimes
}
runtimes-unused-size = Free up { $size } of disk space
runtime-kind-addon = Add-on
runtime-kind-runtime = Runtime

updates-available-heading = Updates Available
updates-applications = Application Updates
updates-system-group = System Updates
updates-summary-count = { $count ->
    [one] 1 update ready
   *[other] { $count } updates ready
}
updates-summary-size = { $count ->
    [one] 1 update ready · { $size }
   *[other] { $count } updates ready · { $size }
}
updates-system-summary = { $count ->
    [one] 1 system package
   *[other] { $count } system packages
}
updates-system-summary-size = { $count ->
    [one] 1 system package · { $size }
   *[other] { $count } system packages · { $size }
}
updates-disabled-offline = Connect to the internet to download updates
updates-checking = Checking for updates…
updates-in-progress = Updating software…
updates-offline-explain = Downloads packages and installs them cleanly on restart
updates-prepared-explain = Downloaded and ready to install on restart
updates-live-explain = Installs system packages immediately without restarting
updates-system-prepared-title = Ready to Restart
updates-system-prepare-title = Offline System Update
updates-system-live-title = System Package Update
updates-up-to-date-title = Software Is Up to Date
updates-up-to-date-checked = Last checked { $when }. All applications and system packages are current.
updates-never-checked = Check for updates to see what is new.
updates-check-failed-title = Could Not Check for Updates
updates-check-failed-body = Check your network connection or software sources and try again.

details-title-fallback = Application
details-missing-title = Application Not Found
details-missing-body = This application is not in your enabled software sources.
details-no-source = No installable source is currently enabled
details-eol-notice = End of life: { $reason }
details-description = Description
details-permissions = Permissions
details-information = Details
details-whats-new = What's New
details-open-screenshot = View Screenshot
details-screenshot-unavailable = Screenshot unavailable
install-disabled-offline = Connect to the internet to install software

permissions-unsandboxed-title = Unsandboxed
permissions-unsandboxed-body = Installed as a system package with full access to your files and hardware
permissions-sandboxed-title = Sandboxed
permissions-sandboxed-body = Runs in an isolated Flatpak sandbox with no extra permissions
permissions-unknown-title = Permissions Not Loaded
permissions-unknown-body = Sandbox permissions could not be verified before installation

perm-host-fs-title = Full File System Access
perm-host-fs-body = Can read and modify files anywhere on the system
perm-host-fs-ro-title = Read-Only File System Access
perm-host-fs-ro-body = Can read files anywhere on the system
perm-home-fs-title = Home Folder Access
perm-home-fs-body = Can read and write files inside your home folder
perm-home-fs-ro-title = Read-Only Home Folder Access
perm-home-fs-ro-body = Can read files inside your home folder
perm-custom-fs-title = Specific Folder Access
perm-custom-fs-ro-title = Read-Only Folder Access
perm-sensitive-fs-title = Sensitive Folder Access
perm-network-title = Network Access
perm-network-body = Can connect to the internet and local network
perm-x11-title = Legacy X11 Windowing
perm-x11-body = Uses X11 directly without Wayland display isolation
perm-dbus-all-title = Unrestricted D-Bus Access
perm-dbus-all-body = Can talk to arbitrary system or session services
perm-ssh-auth-title = SSH Agent Access
perm-ssh-auth-body = Can use keys held by your SSH authentication agent
perm-gpg-agent-title = GPG Agent Access
perm-gpg-agent-body = Can sign or decrypt data using your GPG agent
perm-pcsc-title = Smart Card Access
perm-pcsc-body = Can communicate with smart cards and security keys
perm-cups-title = Printing Access
perm-cups-body = Can send print jobs to configured printers
perm-audio-title = Audio Access
perm-audio-body = Can play or record sound
perm-devices-all-title = Full Device Access
perm-devices-all-body = Can access cameras, input controllers, and USB devices
perm-gpu-title = GPU Acceleration
perm-gpu-body = Uses hardware graphics rendering
perm-kvm-title = Hardware Virtualization Access
perm-kvm-body = Can access KVM virtualization devices
perm-devel-title = Debugging and Process Tracing
perm-devel-body = Can attach debuggers and inspect other sandboxed processes
perm-host-exec-title = Host Command Execution
perm-host-exec-body = Can run commands outside the sandbox via Flatpak session helper
perm-session-bus-title = Session Service Access
perm-system-bus-title = System Service Access

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = System Package
origin-native-repo = System Package ({ $repo })
age-rating-all = All Ages

detail-version = Version
detail-download-size = Download Size
detail-installed-size = Installed Size
detail-source = Source
detail-license = License
detail-age-rating = Age Rating

link-website = Website
link-bugtracker = Bug Tracker
link-donate = Donate
link-source-code = Source Code

local-kind-flatpakref = Flatpak Application Reference
local-kind-flatpakrepo = Flatpak Repository Configuration
local-kind-flatpak-bundle = Flatpak Offline Bundle
local-kind-rpm = RPM System Package
local-kind-deb = Debian System Package
local-unsigned-warning = This package is not signed by a trusted software source. Install it only if you trust where it came from.
local-file-path = File
local-file-size = File Size
local-remote-url = Repository URL
flatpak-install-scope = Installation Scope
local-native-unavailable = System package installation is unavailable on this system
local-flatpak-unavailable = Flatpak is unavailable on this system
local-busy-wait = Wait for current operations to finish
local-bundle-origin = Origin: { $origin }
local-package-fallback = Package

dialog-software-sources = Software Sources
dialog-add-remote = Add Flatpak Remote
dialog-preferences = Preferences

sources-flatpak-section = Flatpak Remotes
sources-native-section = System Repositories
sources-no-flatpak-remotes = No Flatpak Remotes Configured
sources-no-flatpak-remotes-body = Add a remote repository to browse Flatpak applications
sources-native-unavailable-title = System Repositories Unavailable
sources-flatpak-unavailable-title = Flatpak Unavailable
sources-no-native-repos = No System Repositories Found

remote-name-label = Name
remote-url-label = Repository URL
remote-url-hint = Enter a remote name and an https:// repository URL
remote-name-invalid = Remote name may contain only letters, digits, '.', '-', and '_'

pref-page-general = General
pref-page-updates = Updates
pref-section-sources = Sources and Search
pref-section-updates = Update Behavior
pref-preferred-source = Preferred Source
pref-preferred-source-desc = Default source when an app is available in both Flatpak and system repositories
pref-flatpak-scope = Default Flatpak Scope
pref-flatpak-scope-desc = Install new Flatpak apps for your user account or system-wide
pref-show-system-packages = System Packages in Search
pref-show-system-packages-desc = Include non-graphical command-line packages in a secondary search section
pref-auto-check = Check Automatically
pref-auto-check-desc = Run periodic background update checks via systemd user timer
pref-check-interval = Check Interval
pref-check-interval-desc = How often background checks look for new updates
pref-check-interval-disabled = Enable automatic checks to change the interval
pref-skip-metered = Skip Metered Connections
pref-skip-metered-desc = Avoid automatic checks over cellular or metered networks
pref-native-offline = Install System Updates Offline
pref-native-offline-desc = Download system updates and install them safely during restart
interval-6h = Every 6 Hours
interval-daily = Daily
interval-weekly = Weekly

job-queued = Queued
job-authorizing = Waiting for authorization…
job-canceling = Canceling…
job-working = Working…
job-cannot-cancel = Cannot cancel during this step
job-flatpak-updates = Flatpak Updates
job-flatpak-system-updates = Flatpak System Updates
job-unused-runtimes = Unused Runtimes
error-partial-update-failed = { $count ->
    [one] 1 update failed: { $detail }
   *[other] { $count } updates failed: { $detail }
}

alert-uninstall-title = Uninstall { $name }?
alert-uninstall-body-source = This removes { $source }. You can reinstall this application at any time.
alert-uninstall-dependents-source = Removing { $source } will also remove dependent packages: { $packages }.
uninstall-delete-data = Delete application data and settings
alert-remove-remote-title = Remove { $name }?
alert-remove-remote-body = Applications from this remote will stop receiving updates.
alert-restart-title = Restart and Install Updates?
alert-restart-body = { $count ->
    [one] Your computer will restart to install 1 prepared system update.
   *[other] Your computer will restart to install { $count } prepared system updates.
}
alert-remove-unused-title = { $count ->
    [one] Remove 1 Unused Runtime?
   *[other] Remove { $count } Unused Runtimes?
}
alert-remove-unused-body = { $count ->
    [one] This removes 1 unused runtime and frees { $size } of disk space. Applications that need it later will download it again.
   *[other] This removes { $count } unused runtimes and frees { $size } of disk space. Applications that need them later will download them again.
}

toast-operation-canceled = Operation canceled
toast-auth-canceled = Authorization canceled
toast-sources-updated = Software sources updated
toast-restarting-for-updates = Restarting to install updates…
toast-app-not-found = Could not find application { $id }
toast-launch-failed = Could not open { $name }
toast-invalid-link = Blocked link with unsupported scheme
toast-installed = { $name } installed
toast-uninstalled = { $name } uninstalled
toast-updated = { $name } updated
toast-already-up-to-date = { $name } is already up to date
toast-unused-removed = Unused runtimes removed
toast-offline-ready = System updates ready to install on restart
toast-remote-added = { $name } added

size-bytes = { $count ->
    [one] 1 byte
   *[other] { $count } bytes
}
size-kb = { $value } KB
size-mb = { $value } MB
size-gb = { $value } GB

notification-updates-title = Software Updates Available
notification-updates-body = { $count ->
    [one] 1 software update is ready to install.
   *[other] { $count } software updates are ready to install.
}
notification-updates-security-body = { $count ->
    [one] 1 update ready, including 1 security update.
   *[other] { $security ->
        [one] { $count } updates ready, including 1 security update.
       *[other] { $count } updates ready, including { $security } security updates.
    }
}
notification-install-complete-title = Installation Complete
notification-remove-complete-title = Uninstall Complete
notification-update-complete-title = Software Updated
notification-offline-ready-title = Restart to Install Updates
