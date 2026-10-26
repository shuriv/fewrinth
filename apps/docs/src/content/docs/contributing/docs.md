---
title: Docs
description: Guide for contributing to Fewrinth's documentation
---

This project is part of the [Fewrinth monorepo](https://github.com/shuriv/fewrinth). You can find it in the
`apps/docs` directory.

These docs are the site you are looking at right now. They help users, developers, and contributors work with
Fewrinth and the Modrinth API.

To set up a development environment, install [pnpm] and run:

```bash
pnpm install
pnpm docs:dev
```

The site runs on port 4321 with hot reloading enabled.

#### Ready to open a PR?

There is no linting requirement for documentation changes, but please check your writing and run `pnpm docs:build`
before submitting a pull request.

[docs]: https://github.com/shuriv/fewrinth/tree/main/apps/docs
[pnpm]: https://pnpm.io
