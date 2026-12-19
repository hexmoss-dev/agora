# Contributing

Bugs and ideas go to the [issue tracker](https://github.com/meridian-de/agora/issues).

Before a change goes in:

- `just check` and `just test` pass. CI runs both on Fedora 44, along with `rpmlint` on the Fedora spec and `cargo deny check` on dependencies, for every push and pull request.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/): `fix:`, `feat:`, `perf:`, `docs:`, and so on, with a subject that says what changed for someone using Agora.
- Every string the user sees goes through `tr!` backed by Fluent catalogs in `locale/<lang>/agora.ftl`. `just test` checks catalog parity and variable sets across languages, so a change that adds strings brings their translations along.
- Behavior described in `docs/` changes with the code that implements it.

## Where things are

    src/main.rs                    entry point, CLI flags (--check-updates, --updates, --flatpak-worker)
    src/app.rs                     application state, navigation stack, modals, and message routing
    src/app/events.rs              backend event application, cache carryover, and media/permission updates
    src/app/launch.rs              search index, Explore ranking, category indexing, and desktop app launch
    src/backend.rs                 backend command/event contract and handle
    src/backend/live.rs            live coordinator wiring AppStream, Flatpak, PackageKit, and watchers
    src/backend/live/catalog_sync.rs  phased catalog loading, disk cache reuse, and background update checks
    src/backend/live/jobs.rs       per-scope Flatpak and native job queues and cancellation
    src/backend/live/media_queue.rs   bounded concurrent remote icon, screenshot, and permission fetches
    src/backend/flatpak.rs         Flatpak inspection, remote management, and transaction setup
    src/backend/flatpak_dl.rs      runtime dynamic loading of libflatpak.so.0 via libloading
    src/backend/flatpak_worker.rs  isolated subprocess worker for responsive Flatpak download cancellation
    src/backend/packagekit.rs      PackageKit D-Bus client, dependency simulation, and offline updates
    src/backend/permissions.rs     Flatpak sandbox metadata parser and risk classification
    src/backend/local.rs           local .flatpakref, .flatpakrepo, .flatpak, .rpm, and .deb inspector
    src/backend/power.rs           NetworkManager connectivity, metered check, and systemd timer sync
    src/backend/fake.rs            in-memory backend behind the demo feature for tests
    src/catalog.rs                 source merging, deduplication, featured picks, and in-place reconciliation
    src/catalog/appstream.rs       AppStream pool loading and desktop icon resolution
    src/catalog/cache.rs           bounded binary catalog snapshot cache under XDG_CACHE_HOME
    src/catalog/media.rs           HTTPS validation, bounded downloads, and LRU disk media cache
    src/ui.rs                      window chrome, tabbed root stack, navigation pages, and modals
    src/ui/*.rs                    Explore, Category, Details, Installed, Updates, Search, Sources, Preferences
    src/updates_check.rs           oneshot --check-updates runner and desktop notifications
    tests/catalog.rs               Fluent catalog key and variable parity checks
    tests/ui.rs                    end-to-end UI flow tests using meridian-toolkit testing driver

Agora runs on `meridian-toolkit`, loads `libflatpak.so.0` dynamically at runtime so systems without Flatpak still work in native-only mode, and decodes icons and screenshots through `meridian-picture-loader`.

## Running

    just run [ARGS]     # debug build, uninstalled, with translations and icons from this tree
    just check          # rustfmt, clippy -D warnings, desktop and metainfo validation
    just test           # unit, UI, and catalog parity tests
    just deny           # advisories, licenses, and sources of dependencies
    just build          # release build
    just clean          # remove build artifacts

Warnings go to stderr; set `RUST_LOG=debug` for verbose logging.

## Localization

User-visible strings go through `tr!` from `src/i18n.rs`, backed by `meridian-i18n` and the Fluent catalogs in `locale/<lang>/agora.ftl`. English (`locale/en-US/agora.ftl`) is compiled into the binary as the fallback; other languages are loaded at runtime from `locale/<lang>/agora.ftl` under the XDG data folders. Pass dynamic values as named variables (`tr!("toast-installed", name = name)`) so translations can reorder them, and pass numeric counts directly so Fluent selects plural forms. Desktop entry and AppStream metadata translations live inline in `data/io.github.meridian_de.agora.desktop` and `data/io.github.meridian_de.agora.metainfo.xml`.
