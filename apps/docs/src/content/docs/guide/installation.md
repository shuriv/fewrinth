---
title: Installation
description: Download, install, and update Fewrinth.
sidebar:
  order: 1
---

Fewrinth is available for Windows, macOS, and Linux. The latest builds are published on the
[GitHub releases page](https://github.com/shuriv/fewrinth/releases).

## Requirements

- A 64-bit operating system: Windows 10 or newer, macOS 11 or newer, or a modern Linux distribution
- A Microsoft account to play online, or an offline account for single-player and local play
- An internet connection for downloading Minecraft, mods, and modpacks
- Java is detected and managed automatically by the launcher, but you can also point Fewrinth at an existing Java
  installation in **Settings → Java installations**

## Windows

1. Download the `.exe` installer from the latest release.
2. Run the installer and follow the prompts.
3. Start Fewrinth from the Start menu or the desktop shortcut.

## macOS

1. Download the `.dmg` from the latest release.
2. Open the disk image and drag Fewrinth into the **Applications** folder.
3. Start Fewrinth from Launchpad or Spotlight.

If macOS blocks the app because it was downloaded from the internet, open **System Settings → Privacy & Security** and
allow Fewrinth to run.

## Linux

Download the `.AppImage` or `.deb` package from the latest release.

For the AppImage:

```bash
chmod +x Fewrinth_*.AppImage
./Fewrinth_*.AppImage
```

For Debian and Ubuntu:

```bash
sudo dpkg -i Fewrinth_*.deb
sudo apt-get install -f
```

## First Launch

On first launch, Fewrinth asks you to sign in with a Microsoft account or continue with an offline account. You can
change your account later from the account menu in the sidebar.

## Updating

Fewrinth checks for updates automatically. When an update is available, use the update notification to download and
install it. Portable installations are updated by downloading the latest release and replacing the executable.

:::note
Package-managed Linux installations should be updated through the package manager instead of the in-app updater.
:::

## Uninstalling

- **Windows:** uninstall Fewrinth from **Settings → Apps**.
- **macOS:** quit Fewrinth and move it from **Applications** to the Trash.
- **Linux:** remove the package with your package manager, or delete the AppImage file.

Your instances and settings are stored separately. See [portable mode](/guide/portable-mode) for details about data
locations.
