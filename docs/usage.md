# Using Agora

## Launching

    agora                    # open on Explore
    agora --updates          # open directly on Updates
    agora appstream://ID     # open an application's details page
    agora package.flatpakref # inspect and install a local package file
    agora --check-updates    # run a oneshot background update check

Agora also registers as the handler for `appstream://` URIs and local `.flatpakref`, `.flatpakrepo`, `.flatpak`, `.rpm`, and `.deb` files.

## Browsing and searching

The top switcher moves between three views:

- Explore shows curated featured picks, software categories, and additional catalog highlights. Clicking a category opens a filterable grid of every application in that category.
- Installed lists installed Flatpak and native applications, active install or removal jobs, and installed Flatpak runtimes with a one-click cleanup action for unused runtimes.
- Updates lists available application updates and groups native distribution package updates together. Flatpak updates apply live; native updates can either be downloaded and staged for installation on restart (the default) or applied live when offline updates are turned off in Preferences.

Press `Ctrl+F` or click the search button to filter the AppStream catalog by name, summary, identifier, or developer. When "Show system packages in search" is enabled in Preferences, Agora also queries PackageKit for non-AppStream command-line packages and lists them in a secondary section below application matches.

## Application details

Each application page merges all available Flatpak remotes and native distribution repositories for that application into a single entry. When more than one source exists, use the source picker beside the action button to switch between them.

Before installing, Agora shows screenshots (click any screenshot to open the lightbox), the formatted AppStream description, a human-readable summary of Flatpak sandbox permissions (or an unsandboxed warning for native packages), version, size, license, age rating, project links, and recent release notes.

Clicking Cancel during an installation stops the operation immediately. When removing a native package, Agora checks installed reverse dependencies first and lists any packages that would be removed alongside it. When removing a Flatpak application, you can optionally delete its `~/.var/app/<app-id>` data directory.

## Software sources and preferences

Open Software Sources or Preferences (`Ctrl+,`) from the menu bar or window menu:

- Software Sources lists configured Flatpak remotes (User and System) and native repositories. You can enable or disable sources, add a Flatpak remote by HTTPS URL or `.flatpakrepo` link, or remove user/system Flatpak remotes.
- Preferences sets the preferred source (Flatpak or System Package), default Flatpak scope (User or System), whether secondary system packages appear in search, whether native updates stage offline for restart, and background update check intervals (daily, weekly, or disabled, with an option to skip metered connections).

## Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Search | `Ctrl+F` |
| Clear or close search | `Escape` |
| Explore | `Ctrl+1` |
| Installed | `Ctrl+2` |
| Updates | `Ctrl+3` |
| Check for updates | `Ctrl+R`, `F5` |
| Go back | `Alt+Left`, `Escape` |
| Menu bar, or window menu when no global menu is shown | `F10` |
| Previous or next screenshot in lightbox | `Left`, `Right` |
| Preferences | `Ctrl+,` |
| Keyboard shortcuts | `Ctrl+?` |
| Close window | `Ctrl+W` |
| Quit | `Ctrl+Q` |

## Configuration and environment

Preferences are managed through `meridian-toolkit` settings under `$XDG_CONFIG_HOME/org.hexmoss.Agora/`. Catalog snapshots and downloaded icons and screenshots are cached in `$XDG_CACHE_HOME/agora/`. Background update notifications deduplicate state in `$XDG_STATE_HOME/agora/`. Set `RUST_LOG=agora=debug` to enable diagnostic logging on stderr.
