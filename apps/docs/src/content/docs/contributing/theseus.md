---
title: Theseus (Fewrinth App)
description: Guide for contributing to the Fewrinth desktop app
---

This project is part of the [Fewrinth monorepo](https://github.com/shuriv/fewrinth). You can find it in the `apps/app`
directory.

Theseus is the Tauri-based launcher that lets users play modded and vanilla Minecraft. It uses Rust for the backend and
Vue.js for the frontend. To get started, install [pnpm], [Rust], and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. Then run:

```bash
pnpm install
pnpm app:dev
```

Once the commands finish, a Tauri window opens with Vue hot reloading enabled.

Use `pnpm lint` to check for ESLint problems and `pnpm fix` to fix the ones that can be fixed automatically.

### Theseus Architecture

Theseus is split into three parts:

- `apps/app-frontend`: The Vue.js frontend for the app
- `packages/app-lib`: The library holding the core launcher logic
- `apps/app`: The Tauri-based Rust app, which wraps the library with Tauri-specific logic

The app's internal database is stored in SQLite. For production builds, `app.db` is stored in the Fewrinth data
directory. When running SQLx commands, set the `DATABASE_URL` environment variable to the path of that database.

You can change the app's data directory with the `THESEUS_CONFIG_DIR` environment variable. See
[portable mode](/guide/portable-mode) for a self-contained setup.

#### Ready to open a PR?

If you are preparing a pull request, make sure you have:

- Run `pnpm fix` to address fixable issues automatically.
- Run `cargo fmt` to format Rust code.
- Run `cargo clippy` to validate Rust code.
- Run `cargo sqlx prepare --package theseus` if you changed any SQL.

[theseus]: https://github.com/shuriv/fewrinth/tree/main/apps/app
[Rust]: https://www.rust-lang.org/tools/install
[pnpm]: https://pnpm.io
