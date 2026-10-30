<p align="center">
  <img src=".github/assets/Fewrinth/logo.png" alt="Fewrinth logo" width="140" />
</p>

<h1 align="center">Fewrinth</h1>

<p align="center">
  A modern, open-source Minecraft launcher with a focus on privacy, offline play, and a clean experience.
</p>

<p align="center">
  <a href="https://github.com/shuriv/fewrinth/releases">
    <img src="https://img.shields.io/github/v/release/shuriv/fewrinth?color=f5a623&label=latest%20release&style=for-the-badge" alt="Latest release" />
  </a>
  <a href="apps/app/LICENSE">
    <img src="https://img.shields.io/badge/license-GPL--3.0-f5a623?style=for-the-badge" alt="GPL-3.0 license" />
  </a>
  <a href="https://github.com/shuriv/fewrinth/commits/main">
    <img src="https://img.shields.io/github/last-commit/shuriv/fewrinth?color=f5a623&label=last%20commit&style=for-the-badge" alt="Last commit" />
  </a>
</p>

> [!NOTE]
> Fewrinth is an independent fork of [Migurinth](https://github.com/MiguVT/migurinth), which is itself a fork of the
> open-source [Modrinth App](https://github.com/modrinth/code). Fewrinth is **not affiliated with or endorsed by
> Modrinth or Rinth, Inc.** “Modrinth” is a trademark of Rinth, Inc. and is used here only to describe the platform
> and API that Fewrinth integrates with.

## Why Fewrinth?

- **No telemetry.** Fewrinth does not collect usage analytics or send crash reports to third parties.
- **No ads.** A clean launcher without promotional banners or tracking.
- **Instance snapshots.** Save a full copy of an instance before updates or repairs, then restore it in one click.
- **Built-in health checks.** Detect duplicate mods, missing Java, incomplete installs, and other common problems, with shortcuts to the relevant settings.
- **Shareable diagnostics.** Export a report with instance details, health results, snapshots, and recent logs when you need help.
- **Offline accounts.** Play Minecraft with an offline account alongside Microsoft accounts.
- **Ely.by accounts.** Sign in with an [Ely.by](https://ely.by) account to play with your Ely.by skin and cape, no Microsoft account required.
- **Portable mode.** Keep the launcher, instances, and settings on a USB drive or in any folder.
- **The full Modrinth catalog.** Browse and install mods, modpacks, resource packs, shaders, and datapacks from
  Modrinth.
- **All the essentials.** Vanilla, Fabric, Forge, NeoForge, Quilt, and many other loaders, with modpack import and
  export support.

## Download

Download the latest installer for your platform from the
[releases page](https://github.com/shuriv/fewrinth/releases).

| Platform | Package               |
| -------- | --------------------- |
| Windows  | `.exe` installer      |
| macOS    | `.dmg` (universal)    |
| Linux    | `.AppImage` or `.deb` |

### Installing on Linux

For the AppImage build:

```bash
chmod +x Fewrinth_*.AppImage
./Fewrinth_*.AppImage
```

## Portable Mode

Fewrinth supports a fully portable installation:

1. Place the Fewrinth executable in a writable folder.
2. Create an empty file named `portable.txt` next to the executable.
3. Start Fewrinth. All data is stored in a `FewrinthData` folder beside the executable.

See the [portable mode guide](apps/docs/src/content/docs/guide/portable-mode.md) for details.

## Building from Source

### Prerequisites

- [Node.js](https://nodejs.org/) 20 or newer
- [pnpm](https://pnpm.io/) 9
- [Rust](https://www.rust-lang.org/tools/install) (stable)
- The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform

### Development

```bash
pnpm install
pnpm app:dev
```

### Production Build

```bash
pnpm app:build
```

Build artifacts are written to `target/release/bundle/`.

### Documentation

The documentation site lives in [`apps/docs`](apps/docs). To run it locally:

```bash
pnpm docs:dev
```

## Project Structure

| Path                | Description                              |
| ------------------- | ---------------------------------------- |
| `apps/app`          | Tauri desktop application (Rust)         |
| `apps/app-frontend` | Desktop launcher interface (Vue)         |
| `apps/frontend`     | Modrinth platform web app                |
| `apps/labrinth`     | Modrinth-compatible backend              |
| `apps/docs`         | Documentation site                       |
| `packages/app-lib`  | Launcher library used by the desktop app |
| `packages/assets`   | Shared branding and assets               |
| `packages/ui`       | Shared Vue components                    |

## Contributing

Contributions are welcome. Before opening a pull request:

1. Read the [contributing guide](apps/docs/src/content/docs/contributing/getting-started.md).
2. Keep changes focused and consistent with the existing code style.
3. Run the relevant checks with `pnpm lint` and `pnpm test`.

For bug reports, use the [issue templates](https://github.com/shuriv/fewrinth/issues/new/choose). Please do not report
Fewrinth bugs to the Modrinth or Migurinth projects.

## Credits

Fewrinth exists thanks to the work of the projects and people below.

- **matthew** ([@shuriv](https://github.com/shuriv)) — creator and maintainer of Fewrinth.
- **[Modrinth App](https://github.com/modrinth/code)** by [Rinth, Inc.](https://modrinth.com) — the open-source
  launcher Fewrinth is built on.
- **[Migurinth](https://github.com/MiguVT/migurinth)** by [MiguVT](https://github.com/MiguVT) — the fork Fewrinth
  was originally derived from.
- All upstream contributors to Theseus, the Modrinth App frontend, and the wider Modrinth codebase.

## License

Fewrinth's source code is licensed under the [GNU General Public License, version 3](apps/app/LICENSE), unless a
specific file or package states otherwise.

The Fewrinth name, logo, and other branding assets are not covered by the GPL. See [COPYING.md](COPYING.md) for
details. Modrinth branding remains the property of Rinth, Inc. and is not included in this fork.
