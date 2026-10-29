# Changelog for Fewrinth

All notable changes to Fewrinth are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Builds track the corresponding upstream Modrinth App
version with a Fewrinth suffix.

Upstream Modrinth App release notes are available on the
[Modrinth changelog](https://modrinth.com/news/changelog?filter=app).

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
