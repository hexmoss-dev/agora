about-summary = Browse, install, and update applications and system packages
translator-credits = translator-credits

tab-explore = Explore
tab-installed = Installed
tab-updates = Updates
tab-updates-count = Updates ({ $count })
tab-updates-overflow = Updates (99+)

menu-software-sources = Software Sources
menu-preferences = Preferences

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
banner-offline-completed = System updates installed successfully
banner-offline-failed = System updates failed: { $detail }
banner-native-unavailable = Native package management is unavailable on this system; showing Flatpak software only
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
updates-live-explain = Installs system packages immediately without restarting
updates-up-to-date-title = Software Is Up to Date
updates-up-to-date-checked = Last checked { $when }. All applications and system packages are current.
updates-never-checked = Check for updates to see what is new.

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
local-native-unavailable = Native package installation is unavailable on this system
local-flatpak-unavailable = Flatpak is unavailable on this system

dialog-software-sources = Software Sources
dialog-add-remote = Add Flatpak Remote
dialog-preferences = Preferences

sources-flatpak-section = Flatpak Remotes
sources-native-section = System Repositories
sources-no-flatpak-remotes = No Flatpak Remotes Configured
sources-no-flatpak-remotes-body = Add a remote repository to browse Flatpak applications
sources-native-unavailable-title = Native Repositories Unavailable
sources-flatpak-unavailable-title = Flatpak Unavailable
sources-no-native-repos = No System Repositories Found

remote-name-label = Name
remote-url-label = Repository URL
remote-url-hint = Enter a remote name and an https:// repository URL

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
pref-native-offline-desc = Download native updates and install them safely during restart
interval-6h = Every 6 Hours
interval-daily = Daily
interval-weekly = Weekly

job-queued = Queued
job-authorizing = Waiting for authorization…
job-canceling = Canceling…
job-working = Working…
job-cannot-cancel = Cannot cancel during this step

alert-uninstall-title = Uninstall { $name }?
alert-uninstall-body = You can reinstall this application at any time.
alert-uninstall-dependents = Removing this package will also remove dependent packages: { $packages }.
uninstall-delete-data = Delete application data and settings
alert-remove-remote-title = Remove { $name }?
alert-remove-remote-body = Applications from this remote will stop receiving updates.
alert-restart-title = Restart and Install Updates?
alert-restart-body = { $count ->
    [one] Your computer will restart to install 1 prepared system update.
   *[other] Your computer will restart to install { $count } prepared system updates.
}

toast-operation-canceled = Operation canceled
toast-auth-canceled = Authorization canceled
toast-sources-updated = Software sources updated
toast-restarting-for-updates = Restarting to install updates…
toast-app-not-found = Could not find application { $id }
toast-launch-failed = Could not open { $name }
toast-invalid-link = Blocked link with unsupported scheme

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
    [one] 1 update ready, including { $security } security update.
   *[other] { $count } updates ready, including { $security } security updates.
}
