---
title: Portable Mode
description: Run Fewrinth and all of its data from a USB drive or any folder.
sidebar:
  order: 2
---

Fewrinth supports **portable mode**, which lets you run the launcher from any location without installing it to system
directories. In portable mode, all application data is stored alongside the executable, making it useful for USB
drives, shared computers, and self-contained setups.

## What Portable Mode Changes

Instead of storing data in the system data directory:

- `%APPDATA%\Fewrinth` (Windows)
- `~/Library/Application Support/Fewrinth` (macOS)
- `~/.local/share/Fewrinth` (Linux)

Fewrinth stores everything in a `FewrinthData` folder next to the executable.

## Enabling Portable Mode

1. Place the Fewrinth executable in a writable folder.
2. Create an empty file named `portable.txt` in the same folder as the executable.
3. Start Fewrinth.

The app detects `portable.txt` on launch and creates `FewrinthData` automatically.

```text
Fewrinth/
├── Fewrinth (or Fewrinth.exe)
├── portable.txt
└── FewrinthData/        # Created on first launch
```

## Directory Structure

```text
YourPortableFolder/
├── Fewrinth              # The application executable (Fewrinth.exe on Windows)
├── portable.txt          # Enables portable mode
└── FewrinthData/         # All launcher data
    ├── profiles/         # Minecraft instances
    ├── caches/           # Downloaded files and icons
    ├── meta/             # Minecraft metadata
    ├── launcher_logs/    # Launcher logs
    └── app.db            # Launcher database
```

## Creating a Portable Installation

### From a Release

1. Download the Fewrinth executable from the [releases page](https://github.com/shuriv/fewrinth/releases).
2. Place it in the folder you want to use.
3. Create an empty `portable.txt` file next to it.
4. Launch Fewrinth.

### From Source

1. Build the application with `pnpm app:build`.
2. Copy the executable from `target/release/` into your portable folder.
3. Create an empty `portable.txt` file next to it.
4. Launch the app.

## Use Cases

### USB Drive

Keep your launcher, instances, and settings together on a USB drive:

```text
USB_Drive/
└── Fewrinth/
    ├── Fewrinth.exe
    ├── portable.txt
    └── FewrinthData/
```

### Shared Computers

Use your own setup on a shared computer without installing anything or affecting other users.

### Testing

Try different Fewrinth versions or configurations without changing your main installation.

### Migration

Move your entire Minecraft setup to another computer by copying the portable folder.

## Switching Between Modes

### Regular Installation to Portable

1. Create a portable folder containing the executable and `portable.txt`.
2. Copy your existing data from the system data directory into `FewrinthData/`.
3. Launch the portable version.

### Portable to Regular Installation

1. Install Fewrinth normally.
2. Copy the contents of `FewrinthData/` into the system data directory.
3. Remove `portable.txt` and the portable folder.

## Technical Notes

- **Detection:** Portable mode is enabled only by the presence of `portable.txt` next to the executable.
- **Config Directory:** Fewrinth sets the `THESEUS_CONFIG_DIR` environment variable automatically so that all components
  use the portable data directory.
- **Platform Support:** Windows, macOS, and Linux.
- **File Permissions:** Make sure the portable folder is writable.

## Troubleshooting

### Portable Mode Is Not Detected

- Confirm `portable.txt` is in the same folder as the executable.
- Check that the file is named exactly `portable.txt` and is not a directory.
- Verify the launcher has permission to read the folder.

### Data Is Not Saving

- Make sure the portable folder is writable.
- Check that antivirus software is not blocking file creation.
- Confirm there is enough free disk space.

### Performance Issues

Portable mode does not change performance. If you use a USB drive, prefer USB 3.0 or newer for reasonable read and
write speeds.

## Security

- Store portable installations in a location you control.
- Consider encrypting removable drives that contain account data.
- Back up your portable folder regularly.
