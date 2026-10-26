---
title: Getting started
description: How can I contribute to Fewrinth?
sidebar:
  order: 1
---

# Contributing to Fewrinth

Fewrinth is an open-source project and contributions are welcome. The launcher, its frontend, the documentation, and
the inherited Modrinth-compatible services all live in the [Fewrinth monorepo][github].

## Before You Start

### Open an issue or discussion first

For new features, significant codebase changes, or UI and design changes, open an issue or discussion before writing
code. This avoids duplicated work and makes sure the change fits the project.

### Don't get discouraged

Pull requests may be declined or take time to review. Fewrinth is maintained in spare time, so please be patient. A
declined pull request is not a judgement of your work, and smaller, focused contributions are easier to review and
merge.

### Code isn't the only way to contribute

You do not need to know how to program to help. Testing builds, reporting bugs with clear reproduction steps,
improving documentation, and suggesting features are all valuable contributions.

Security issues should not be reported in public issues. Use the
[GitHub security advisory form](https://github.com/shuriv/fewrinth/security/advisories/new) instead.

## Project-Specific Details

Most of Fewrinth is written in [Rust](https://www.rust-lang.org), with Vue and TypeScript for the user interfaces. The
monorepo is powered by [Turborepo](https://turborepo.org).

Follow the project-specific instructions below to get started:

- [The Fewrinth desktop app (Theseus)](/contributing/theseus)
- [The web frontend (Knossos)](/contributing/knossos)
- [Labrinth (Modrinth-compatible API)](/contributing/labrinth)
- [Daedalus (metadata service)](/contributing/daedalus)
- [Documentation](/contributing/docs)

[github]: https://github.com/shuriv/fewrinth
