# Changelog for Fewrinth

All notable changes to Fewrinth are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Builds track the corresponding upstream Modrinth App
version with a Fewrinth suffix.

Upstream Modrinth App release notes are available on the
[Modrinth changelog](https://modrinth.com/news/changelog?filter=app).

## [0.25.1] - 2026-12-11

### Added

- **Resizable & Collapsible Right Sidebar + Left-Sidebar Account Switcher**: drag the left border of the right sidebar to smoothly resize it (`220–440 px`, double-click to reset) or drag past the threshold / click the top-bar panel button to hide the right sidebar completely (`0 px`). When hidden, the Minecraft account switcher automatically moves into the left rail as an avatar icon with a full account-switching popover, and a right-edge handle lets you drag the sidebar back open anytime.
- **Full Modpack Comparison (`Modrinth` & `CurseForge`)**: instance comparison now includes linked Modrinth modpack items, imported CurseForge modpack items, and any unindexed files under `mods/`, `resourcepacks/`, `shaderpacks/`, and `datapacks/` so downloaded modpacks (such as Fabulously Optimized or CurseForge packs) can be diffed and transferred cleanly against any other instance.

### Changed

- **Redesigned Downloads Settings (Hidden by Default)**: the settings panel on `/downloads` is now collapsed by default and rebuilt with a clean two-card layout, native Modrinth `<Slider>` for concurrent downloads, cohesive inline bandwidth presets + custom `МБ/с` input, and localized units (`МБ/с`, `Б/с`).
- **"Recent" ("Недавнее") Collapsed by Default**: the Jump Back In / Recent section on the Home page now starts collapsed by default.

### Fixed

- **Reliable Russian News Translation**: switched the primary news translator to MyMemory API (with Google Translate fallback, gentle concurrency, HTML-entity decoding, warning filtering, and refreshed TanStack Query caching) so sidebar news articles translate cleanly even on VPN/shared IPs where Google returns HTTP 429 CAPTCHA responses.
- **Complete Russian Localization Pass**: localized remaining hardcoded English UI text across Browse sort options (`По релевантности`, `По загрузкам`, ...), project author prefix (`от`), filter pills (`Все`), loading indicators (`Загрузка`), console & logs (`Текущий лог`, search/filter/share/delete/terminal bubbles), instance header badges/tooltips/playtime units, JVM optimization presets & perf mod descriptions, CurseForge release tags (`Релиз`/`Бета`/`Альфа`), World Manager game modes (`Выживание`/`Творческий`/`Приключение`/`Наблюдатель`), toast error titles (`Произошла ошибка`), `ErrorModal`, `MinecraftAuthErrorModal`, `AddContentButton`, `URLConfirmModal`, window controls, feature-flag settings, and live RAM badge (`ГБ`).

## [0.25.0] - 2026-12-10

### Added

- **Unified Modrinth + CurseForge + Both Browse Experience**: CurseForge and combined **Both** modes now render natively inside the exact same Modrinth Browse layout, search bar, cards, sort controls, pagination, and right-hand filter sidebar — with automatic deduplication (`MR + CF` badge) and a compact inline **Modrinth | CurseForge | Оба** pill toggle next to the category tabs (replacing the old top `"источник:"` banner).
- **Russian News Translation**: News articles in the sidebar are automatically translated to Russian when the Russian locale is active (with local disk caching and graceful offline fallback).
- **Steam-style Downloads Screen (`/downloads`) & Bandwidth Controls**:
  - Dedicated Downloads tab in the left rail (plus quick expand button in the top-bar dropdown) with a live throughput SVG chart, current / peak / average speed, and total session transfer counters.
  - Real global bandwidth throttling (MB/s presets + custom value), configurable max concurrent downloads, **Pause downloads while playing Minecraft**, **Auto-clear completed**, and customizable metric toggles (graph, ETA, bytes, titlebar speed).
- **Mod Bisect («Поиск виновного мода»)**: binary-search crash finder persisted in `.fewrinth-bisect.json` that splits enabled mods in half, lets you launch Minecraft and mark Crashed / Worked fine, isolates the culprit in ~log2(N) steps, and restores all other mods. Accessible from the instance menu, Crash Diagnostics, Logs, and Maintenance.
- **Global CurseForge Mod Updater**: the global **Update all instances** tool now checks and updates both Modrinth and CurseForge mods side by side with platform indicator dots.
- **Smart Config Editor + JVM & Optimization Presets**:
  - Built-in two-pane `config/` editor (`.toml`, `.json`, `.json5`, `.properties`, `.cfg`, `.yaml`, `.snbt`) with search, `Ctrl+S` saving, automatic `.bak` backup creation, and 1-click revert.
  - 1-click JVM GC presets (ZGC Generational for Java 21+, Aikar's G1GC, Shenandoah GC, Reset) and 1-click performance mod pack installer (Fabric/Quilt: Sodium, Lithium, FerriteCore, ImmediatelyFast, Entity Culling, ModernFix; Forge/NeoForge: Embeddium, FerriteCore, ModernFix, Entity Culling, ImmediatelyFast).
- **Server Pack Generator («Экспорт в сервер»)**: inspects `fabric.mod.json`, `quilt.mod.json`, `mods.toml` / `neoforge.mods.toml`, and known client-only heuristics to auto-exclude client-only mods and export a server-ready folder or `.zip` with optional `config/` & world, `eula.txt`, `server.properties`, `start.bat`, `start.sh`, and `SERVER-README.txt`.
- **Cloud `fewrinth.json` Sync (Subscribe / Pull by URL)**: import instances directly from a remote `fewrinth.json` URL (GitHub Raw, Gist, WebDAV) via the new **From URL** tab in Pack Import, and check diffs (`+added / ~updated / -removed`) or pull updates in 1 click from Maintenance settings.
- **Worlds Manager Tools + Content Source Filter & CurseForge → Modrinth Migrator**:
  - Inspect gzipped `level.dat` NBT for every singleplayer world (Seed with 1-click copy, Game Mode, Hardcore badge, Day count, Minecraft version, folder size), export/import worlds as `.zip`, and copy worlds between instances.
  - Filter installed instance content by origin (`All | Modrinth | CurseForge | Local`) and migrate CurseForge mods to native Modrinth versions in bulk.
- **Live JVM Resource Monitor + Smart Logs Console**:
  - Live RAM (`used / allocated GB`) and CPU `%` pill in the top bar for running Minecraft instances, highlighting high RAM usage (>75% amber, >88% red) to warn about GC stutters.
  - Smart Logs Console with level filter chips (`All | Errors | Warnings | Info | Chat`) and auto-detected mod chips from errors/warnings that jump directly to that mod in the Content tab.

## [0.24.3] - 2026-12-10

### Added

- **Direct CurseForge integration in Browse**: switch between **Modrinth** and **CurseForge** directly on the Discover / Add Content page for Mods, Modpacks, Resource Packs, Data Packs, and Shaders, with MC version / loader filters, sort options, version picker, 1-click install, automatic required dependency installation, CurseForge modpack installation, and manual download fallback for author-restricted mods.
- **Mod source badges in instance Content list**: displays clear **Modrinth**, **CurseForge** (clickable to open the project page), and **Local** badges right next to every installed item, enriched with CurseForge icons, titles, and authors persisted in `.fewrinth-sources.json` (and `fewrinth.json`).
- **Optional CurseForge API key setting**: works out of the box via `api.curse.tools` with zero setup, plus an optional field in **Settings → Resources** to use a personal CurseForge Core API key directly against `api.curseforge.com`.

### Fixed

- **Fixed blurry Windows taskbar icon**: reordered `apps/app/icons/icon.ico` largest-first (`256×256` at index 0) so Tauri v2's `CachedIcon::new_ico` no longer decodes the `16×16` frame for `default_window_icon`, tightened the vector feather framing for sharp small-size legibility, and wired native Win32 DPI-exact `LoadImageW(32512)` + `WM_SETICON` (`ICON_BIG` & `ICON_SMALL`) in `apps/app/src/main.rs`.

## [0.24.2] - 2026-12-10

### Added

- **Built-in Ely.by skin manager window**: opens `https://ely.by/skins` directly inside Fewrinth with persistent session cookies and automatically refreshes the 3D skin preview and sidebar avatar when closed.
- **Manual Modrinth sign-in callback fallback**: paste a copied `modrinth://auth?...` link directly into the sign-in modal if a browser blocks custom URI redirects.
- **Instance version/loader comparison strip**: shows side-by-side Minecraft version & loader badges and lets you select mismatched mod versions for transfer in the Compare Instances modal.

### Changed

- **Crisp vector-rendered Fewrinth app icons**: regenerated the full icon set from a 4× supersampled vector master (`1024×1024` PNG, `.icns`, favicons, and a Windows-standard multi-DPI `icon.ico` with uncompressed 32-bit BGRA BMP/DIB frames from `16×16` to `128×128` plus `256×256` PNG).
- **Removed "Get started" onboarding checklist** from the right sidebar so the account card and friends list stay visible immediately without clutter.

### Fixed

- **Fixed Tauri v2 ACL permissions** in `apps/app/build.rs` and `apps/app/capabilities/plugins.json` for all 19 commands added in `v0.24.1` (instance diff/transfer, global bulk updater, CAS & `fewrinth.json` manifest commands, pack import, auto-snapshot policies, crash diagnostics, and offline skin resource pack export).
- **Fixed Modrinth browser-to-app login redirect**: automatically registers the `modrinth://` protocol handler to the running `Fewrinth.exe` on Windows/Linux at startup and before sign-in, adds `Access-Control-Allow-Private-Network` / `OPTIONS` CORS preflight headers to the loopback callback listener, and reliably unminimizes and focuses the main window.
- **Fixed Ely.by and Offline account detection in `auth.js`**: aligned `isElyByAccount` (`elyby:` prefix) and `isOfflineAccount` (`offline_token_` / `offline_refresh_` prefixes) with the Rust credential format.
- **Localized remaining English strings**: translated the `Skin selector` breadcrumb (`Выбор скина`) and the 3D skin viewer's `Drag to rotate` (`Потяните для вращения`) / `Loading...` (`Загрузка...`) labels.

## [0.24.1] - 2026-12-07

### Added

- **CAS deduplication & `fewrinth.json` UI**: storage savings dashboard, one-click deduplication across instances, and manual CAS garbage collection in **Settings → Resources**, plus portable `fewrinth.json` export, indexing, and sync in instance **Maintenance**.
- **CurseForge `.zip` / `fewrinth.json` / `.mrpack` importer with live `cf_watch`**: step-by-step import modal with automatic detection of author-restricted CurseForge mods from the user's Downloads folder, "Open all remaining" browser links, and live per-file completion progress.
- **Automatic snapshots & retention policy**: configurable global and per-instance pre-launch or scheduled auto-snapshots with retention pruning that only prunes automatic snapshots while preserving manual backups.
- **Offline skin wardrobe & live Ely.by skin preview**: local PNG skin upload/management and optional singleplayer resource pack export (`fewrinth-offline-skin.zip`) for offline profiles, plus live 3D preview, cape, and sidebar avatar rendering for Ely.by accounts.
- **Instance comparison, file transfer & global bulk updater**: diff mods and `config/` files between any two instances with bidirectional transfer (`A → B` / `B → A`), and one-click Modrinth mod updates across all installed instances from the Library toolbar.
- **Automated crash diagnostics**: parses `crash-reports/` and `latest.log` for OOM, wrong Java version, missing dependencies, duplicate mods, Mixin / suspected mods, and GPU driver crashes, offering one-click RAM increase, mod disabling, and redacted report copying on crash and from Logs / Maintenance.
- **Optional Modrinth Hosting toggle**: hidden from the sidebar and background prefetching by default, with a toggle in **Settings → Features → Sidebar** to re-enable it anytime.

### Changed

- Redesigned the Microsoft / Ely.by / Offline account login modal into a wider, modern 3-column `subgrid` chooser with two-column live-preview forms and deferred validation.
- Completed 100% Russian (`ru-RU`) localization for Sandboxing and all new app and UI strings.

### Fixed

- Fixed modal close buttons failing with `release_ads_window_hold is not defined` by removing leftover ad-window hold callbacks from `provideModalBehavior` in `App.vue`.
- Exposed `hide()` on `ShareModal` and guarded `navigator.canShare`.
- Preserved non-zero Minecraft exit codes on crash reports so crash diagnostics trigger reliably.

## [0.24.0] - 2026-12-07

### Added

- Synced with upstream **Modrinth App v0.24.0**: new Surface System UI, process sandboxing, screenshots manager & image editor, game options syncing, instance groups, and updated loader/API support.
- Content-addressed store (CAS) and `fewrinth.json` manifest backend in `packages/app-lib` with SHA-512/SHA-1 verification, garbage collection, and multi-source/CurseForge watcher support.
- Quick **Back up now** action in the instance header menu and automatic safety snapshots before modpack version updates.
- Non-zero Minecraft process exit crash notifications in the title-bar action bar.
- Portable-mode guards for app updates, window state persistence, and the app directory settings panel.

### Changed

- Redesigned the Microsoft / Ely.by / Offline login modal with Surface System step-based navigation, semantic card controls, and proper form submission.
- Modernized the **Backups & health** instance settings tab to `@modrinth/ui` v0.24 components, live process state tracking, locale-aware date/byte formatting, Windows-safe export filenames, and TanStack Query cache invalidation after snapshot restore.
- Refined Fewrinth amber/gold theming across Light, Dark, OLED, and Retro modes for WCAG AA contrast, replaced leftover green accent states and magenta focus rings, themed the splash screen and progress bar, and fixed rounded scrollbars and font smoothing.
- Replaced Modrinth CDN font and default avatar URLs with locally bundled assets.

### Fixed

- Prevented Ely.by tokens from being sent to Mojang skin endpoints and stopped infinite offline skin retry loops.
- Fixed Ely.by offline profile fallback on network errors, strict UUID parsing, URL-encoded usernames, and authlib-injector sandboxing (`read_only_paths` + cached SHA-256 verification).
- Hardened snapshot creation, import, and restore with atomic `.zip.tmp` staging, SHA-256 directory disambiguation, 64 GiB decompression cap, Windows reserved filename checks, and post-restore file/screenshot sync.
- Fixed duplicate-mod health checks ignoring `.disabled` files, bounded diagnostic log reads, and redaction of sensitive tokens/IPs in diagnostics exports.
- Initialized the Rustls crypto provider inside the CAS download client so unit tests and standalone fetches never panic.

### Removed

- Permanently stripped PostHog analytics, Sentry error reporting, ad windows & consent banners, Intercom widgets, Discord Rich Presence, surveys, and Modrinth+ promotional upsells.

## [Unreleased]

### Added

- Fewrinth branding across the launcher, installer, documentation, and repository assets.
- Yellow accent theme as the default Fewrinth color.
- Fewrinth documentation for installation, portable mode, and contributing.

### Performance

- Lazy-loaded application routes and moved 3D skin rendering into an on-demand chunk, cutting the initial JavaScript bundle by roughly 45%.
- Bundled the Inter font family and default avatar/gallery artwork locally instead of loading them from Modrinth's CDN.
- Kept the development-only render tracker out of production builds.

### Changed

- Rebranded the project from Migurinth to Fewrinth.
- Replaced inherited application, tray, and installer icons with the Fewrinth feather logo.
- Renamed the portable data directory and default application data directory to `FewrinthData` and `Fewrinth`.
- Rewrote the README and project documentation for Fewrinth.
- Updated the application user agent, repository links, and update endpoints for Fewrinth.

### Removed

- Telemetry, analytics, and Sentry crash reporting.
- Ads and the personalized ads settings UI; Fewrinth always runs with the ad-free Modrinth+ layout.
- Discord Rich Presence, which relied on upstream Modrinth credentials.
- Upstream and Migurinth branding assets that are not part of Fewrinth.

### Fixed

- Corrected the desktop application identifier and bundle metadata.
- Corrected update notification links for Fewrinth releases and its changelog.

## [0.10.16-136] - 2025-10-31

_Inherited from Migurinth before the Fewrinth rebrand._

### Changed

- Updated the base project (Modrinth App) to 0.10.16.

## [0.10.15-136] - 2025-10-27

_Inherited from Migurinth before the Fewrinth rebrand._

### Changed

- Updated the base project (Modrinth App) to 0.10.15.

## [0.10.10-136] - 2025-10-05

_Inherited from Migurinth before the Fewrinth rebrand._

### Added

- Added a changelog file.
- Added separate changelog buttons for the upstream Modrinth App and the fork.
- Updated the portable-mode update notification to use the new update toast.

## [0.10.10-135] - 2025-10-05

_Inherited from Migurinth before the Fewrinth rebrand._

### Fixed

- Fixed an issue where the error modal would not be shown correctly.

### Changed

- Updated the base project (Modrinth App) to 0.10.10.
