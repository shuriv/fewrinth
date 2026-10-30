---
title: Backups & Health
description: Save and restore full instance snapshots, and check an instance for common problems.
sidebar:
  order: 4
---

Every instance has a **Backups & health** tab in its settings, and a **Back up now** action in its menu.

## Snapshots

A snapshot is a full copy of an instance's game files: mods, configs, worlds, resource packs, shader packs, and so on.
Logs, crash reports, and existing backups are skipped, and already-compressed files are stored as-is to keep snapshots
fast.

- **Create** a snapshot at any time, or let Fewrinth create one automatically before changing a modpack version or
  running a Repair.
- **Restore** a snapshot to replace the instance with the saved copy. Fewrinth creates a safety snapshot of the current
  state first, and refuses to restore while the instance is running.
- **Keep latest 10** deletes older snapshots once you have more than ten.
- **Delete all** removes every snapshot for the instance.

Snapshots are stored outside the instance folder, so restoring an instance never deletes your snapshots. Deleting an
instance deletes its snapshots.

## Health check

The health check looks for common problems without sending anything to any server:

- Incomplete installations
- Missing loader versions
- A configured Java path that no longer exists
- Duplicate mod files
- Mods installed on a vanilla instance

Issues that point at a settings area include a button that takes you straight there.

## Diagnostics

**Export diagnostics** writes a plain-text report with the launcher build, your operating system, instance details, the
health check results, the snapshot list, and the last 100 lines of both the Minecraft and launcher logs. Share it when
you ask for help.
