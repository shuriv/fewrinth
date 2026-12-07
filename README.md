<div align="center">
  <img src=".github/assets/Fewrinth/logo.gif" alt="Fewrinth logo" width="160" />
  <h1>Fewrinth</h1>
  <p><strong>A modern, open-source Minecraft launcher built around privacy, offline play, and a clean experience.</strong></p>
  <p>
    <a href="https://github.com/shuriv/fewrinth/releases/latest"><img src="https://img.shields.io/github/v/release/shuriv/fewrinth?color=f5a623&label=latest%20release&style=for-the-badge" alt="Latest release" /></a>
    <a href="apps/app/LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-f5a623?style=for-the-badge" alt="GPL-3.0 license" /></a>
    <a href="https://github.com/shuriv/fewrinth/commits/main"><img src="https://img.shields.io/github/last-commit/shuriv/fewrinth?color=f5a623&label=last%20commit&style=for-the-badge" alt="Last commit" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-f5a623?style=for-the-badge" alt="Windows, macOS and Linux" />
  </p>
  <p>
    <a href="#why-fewrinth">Why Fewrinth</a> &middot;
    <a href="#download">Download</a> &middot;
    <a href="#portable-mode">Portable mode</a> &middot;
    <a href="#build-from-source">Build from source</a> &middot;
    <a href="#contributing">Contributing</a>
  </p>
</div>

> [!NOTE]
> Fewrinth is an independent fork of [Migurinth](https://github.com/MiguVT/migurinth), which is itself a fork of the
> open-source [Modrinth App](https://github.com/modrinth/code) (currently synced with **Modrinth App v0.24.0**).
> Fewrinth is **not affiliated with or endorsed by Modrinth or Rinth, Inc.** “Modrinth” is a trademark of Rinth, Inc.
> and is used here only to describe the platform and API that Fewrinth integrates with.

## Why Fewrinth?

Fewrinth keeps the power of the Modrinth ecosystem — including the v0.24.0 Surface System UI, instance sandboxing,
screenshots, options syncing, and full catalog integration — while removing tracking, ads, and unnecessary accounts,
and adding local snapshots, health checks, Ely.by & offline auth, and a content-addressed manifest store (`fewrinth.json`).

| Privacy and focus                                                                                                                                                                                                  | Power and convenience                                                                                                                                                                                                                                 |
| :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| <img src=".github/assets/Fewrinth/icons/telemetry.svg" width="18" height="18" alt="" align="absmiddle" /> **No telemetry**<br>No PostHog, no Sentry, no installation IDs, no Discord RPC, no Intercom scripts.       | <img src=".github/assets/Fewrinth/icons/snapshots.svg" width="18" height="18" alt="" align="absmiddle" /> **Instance snapshots**<br>Save a full atomic ZIP snapshot before updates or repairs, export/import, prune, and restore with a safety copy.  |
| <img src=".github/assets/Fewrinth/icons/ads.svg" width="18" height="18" alt="" align="absmiddle" /> **No ads**<br>Clean ad-free layout with no ad windows, consent popups, or Modrinth+ upsells.                   | <img src=".github/assets/Fewrinth/icons/health.svg" width="18" height="18" alt="" align="absmiddle" /> **Built-in health checks**<br>Detect duplicate mods, missing Java, incomplete installs, and jump straight to the right settings tab.           |
| <img src=".github/assets/Fewrinth/icons/accounts.svg" width="18" height="18" alt="" align="absmiddle" /> **Offline accounts**<br>Play with an offline account alongside your Microsoft accounts.                   | <img src=".github/assets/Fewrinth/icons/diagnostics.svg" width="18" height="18" alt="" align="absmiddle" /> **Shareable diagnostics**<br>Export redacted instance details, health results, snapshots, and bounded log tails for troubleshooting.      |
| <img src=".github/assets/Fewrinth/icons/elyby.svg" width="18" height="18" alt="" align="absmiddle" /> **Ely.by accounts**<br>Sign in with [Ely.by](https://ely.by) (including 2FA and authlib-injector), no Microsoft needed. | <img src=".github/assets/Fewrinth/icons/catalog.svg" width="18" height="18" alt="" align="absmiddle" /> **Full Modrinth catalog & CAS backend**<br>Browse/install mods, modpacks, shaders, resource packs, and deduplicated `fewrinth.json` manifests. |
| <img src=".github/assets/Fewrinth/icons/portable.svg" width="18" height="18" alt="" align="absmiddle" /> **Portable mode**<br>Keep the launcher, instances, and settings on a USB drive or in any folder.          | <img src=".github/assets/Fewrinth/icons/loaders.svg" width="18" height="18" alt="" align="absmiddle" /> **Modern launchers & sandboxing**<br>Vanilla, Fabric, Forge, NeoForge, Quilt, process sandboxing, screenshots, and synced game options.      |

## Download

<p align="center">
  <a href="https://github.com/shuriv/fewrinth/releases/latest"><img src="https://img.shields.io/badge/Download%20the%20latest%20release-f5a623?style=for-the-badge&logo=github&logoColor=white" alt="Download the latest release" /></a>
</p>

| Platform                                                                                                            | Package                            | Notes                                                                    |
| :------------------------------------------------------------------------------------------------------------------ | :--------------------------------- | :----------------------------------------------------------------------- |
| <img src=".github/assets/Fewrinth/icons/windows.svg" width="18" height="18" alt="" align="absmiddle" /> **Windows** | `.exe` installer or portable `.zip` | NSIS installer recommended; portable `.zip` includes `portable.txt`.     |
| <img src=".github/assets/Fewrinth/icons/macos.svg" width="18" height="18" alt="" align="absmiddle" /> **macOS**     | `.dmg` (universal) / build locally | Works on Apple Silicon and Intel Macs.                                   |
| <img src=".github/assets/Fewrinth/icons/linux.svg" width="18" height="18" alt="" align="absmiddle" /> **Linux**     | `.AppImage` / `.deb` / build locally | AppImage is portable; `.deb` is for Debian-based distros.                |

### Installing on Linux

For the AppImage build:

```bash
chmod +x Fewrinth_*.AppImage
./Fewrinth_*.AppImage
```

For the Debian package:

```bash
sudo apt install ./Fewrinth_*.deb
```

## Portable mode

Fewrinth can run completely from a USB drive or any writable folder:

1. Place the Fewrinth executable in a writable folder.
2. Create an empty file named `portable.txt` next to the executable.
3. Launch Fewrinth. Instances, settings, and logs are stored in a `FewrinthData` folder beside the executable.

> [!TIP]
> Keep `portable.txt` and the `FewrinthData` folder together when you move the launcher. See the
> [portable mode guide](apps/docs/src/content/docs/guide/portable-mode.md) for details.

## Build from source

### Prerequisites

| Tool                                                             | Version          |
| :--------------------------------------------------------------- | :--------------- |
| [Node.js](https://nodejs.org/)                                   | 24.15.0 or newer |
| [pnpm](https://pnpm.io/)                                         | 12               |
| [Rust](https://www.rust-lang.org/tools/install)                  | 1.95.0 or newer  |
| [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) | your platform    |

### Development

Copy the environment template before starting (`cp packages/app-lib/.env.prod packages/app-lib/.env`):

```bash
pnpm install
SQLX_OFFLINE=true pnpm app:dev
```

### Production build

```bash
SQLX_OFFLINE=true pnpm --filter=@modrinth/app run tauri build --bundles nsis
```

Build artifacts are written to `target/release/bundle/`.

### Documentation site

```bash
pnpm docs:dev
```

## Project structure

| Path                | Description                              |
| :------------------ | :--------------------------------------- |
| `apps/app`          | Tauri desktop application (Rust)         |
| `apps/app-frontend` | Desktop launcher interface (Vue)         |
| `apps/frontend`     | Modrinth platform web app                |
| `apps/labrinth`     | Modrinth-compatible backend              |
| `apps/docs`         | Documentation site                       |
| `packages/app-lib`  | Launcher library (`theseus`), snapshots, health, CAS & `fewrinth.json` |
| `packages/assets`   | Shared branding, themes, and local font assets                         |
| `packages/ui`       | Shared Vue component library (`@modrinth/ui`)                          |

## Contributing

Contributions of all sizes are welcome, from typo fixes to new features. Before opening a pull request:

1. Read the [contributing guide](apps/docs/src/content/docs/contributing/getting-started.md).
2. Keep changes focused and consistent with the existing code style.
3. Run the relevant checks: `pnpm prepr:frontend:app`, `pnpm prepr:frontend:lib`, `pnpm i18n:coverage`, and `SQLX_OFFLINE=true cargo test -p theseus --lib`.

For bug reports and feature requests, use the [issue templates](https://github.com/shuriv/fewrinth/issues/new/choose).
Please report Fewrinth bugs to this repository, not to the Modrinth or Migurinth projects.

## FAQ

<details>
<summary><strong>Does Fewrinth require a Microsoft account?</strong></summary>

No. Fewrinth supports offline accounts and [Ely.by](https://ely.by) accounts, so you can play without signing in to
Microsoft. Microsoft accounts are supported too if you want them.

</details>

<details>
<summary><strong>Is Fewrinth affiliated with Modrinth?</strong></summary>

No. Fewrinth is an independent fork of the open-source Modrinth App. It uses the public Modrinth API and catalog, but
it is not affiliated with or endorsed by Modrinth or Rinth, Inc.

</details>

<details>
<summary><strong>Does Fewrinth collect telemetry?</strong></summary>

No. Analytics, ads, and Sentry crash reporting have been removed. Fewrinth does not send usage data to third parties.

</details>

<details>
<summary><strong>Where are my instances stored?</strong></summary>

In the standard application data folder for your platform. In portable mode, everything stays in the `FewrinthData`
folder next to the executable.

</details>

## Credits

| Project or person                                                                           | Role                                                       |
| :------------------------------------------------------------------------------------------ | :--------------------------------------------------------- |
| **matthew** ([@shuriv](https://github.com/shuriv))                                          | Creator and maintainer of Fewrinth                         |
| **[Modrinth App](https://github.com/modrinth/code)** by [Rinth, Inc.](https://modrinth.com) | The open-source launcher Fewrinth is built on              |
| **[Migurinth](https://github.com/MiguVT/migurinth)** by [MiguVT](https://github.com/MiguVT) | The fork Fewrinth was originally derived from              |
| **Upstream contributors**                                                                   | Theseus, the Modrinth App frontend, and the wider codebase |

## License

Fewrinth's source code is licensed under the [GNU General Public License, version 3](apps/app/LICENSE), unless a
specific file or package states otherwise.

The Fewrinth name, logo, and other branding assets are not covered by the GPL. See [COPYING.md](COPYING.md) for
details. Modrinth branding remains the property of Rinth, Inc. and is not included in this fork.

---

<p align="center">
  <sub>Made with <img src=".github/assets/Fewrinth/icons/heart.svg" width="14" height="14" alt="love" align="absmiddle" /> by <a href="https://github.com/shuriv">matthew</a> and the Fewrinth contributors.</sub>
</p>
