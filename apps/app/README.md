# Fewrinth

Fewrinth is a desktop Minecraft launcher built with [Tauri](https://tauri.app/) and [Vue](https://vuejs.org/). It
manages instances, mods, modpacks, resource packs, and shaders from Modrinth, and supports offline accounts.

If you are not a developer, download the latest release from the
[Fewrinth releases page](https://github.com/shuriv/fewrinth/releases).

## Development

### Prerequisites

- [Node.js](https://nodejs.org/)
- [pnpm](https://pnpm.io/)
- [Rust](https://www.rust-lang.org/tools/install)
- [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

### Setup

```bash
pnpm install
pnpm app:dev
```

A development build of Fewrinth opens with hot reloading enabled. Changes to the frontend refresh automatically.
