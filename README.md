# VNSync

VNSync is an open-source tool for syncing Visual Novel and RPG save files across devices.

<img width="1349" alt="vnsync_YppzdbcNQ0" src="https://github.com/user-attachments/assets/d30f50b4-9616-441d-8048-4a5b0b9ba5ff" />

## Features

- Cross-platform save syncing (Windows, macOS, and Linux / Steam Deck with Wine & Proton)
- Automatic save folder detection for Ren'Py, RPG Maker, Kirikiri, and Unity games
- Compressed save snapshots with version history, rollback, and conflict resolution
- Flexible storage backends: S3-compatible (Cloudflare R2, AWS S3, Backblaze B2, Garage), WebDAV, local/shared folders, or self-hosted server
- Game metadata and cover art lookup via VNDB
- Built-in game launcher with playtime tracking, automatic sync on launch/exit, and per-game locale emulation
- Optional app lock with PIN and Windows Hello

## Installation

1. Download VNsync from [Releases](https://github.com/nyt92/vnsync/releases) and install it on your devices.
2. Open **Settings** and pick a storage backend (S3, WebDAV, a shared folder, or your own VNSync Server). Click **Test Connection**, then **Save Backend**.
3. Set a **Device Name** (for example, `Desktop-Win11` or `Steam-Deck`) so you can tell snapshots apart.
4. Click **Add Game**, pick the game executable, and click **Detect** to find the save folder.
5. Open the game and click **Sync Saves**. Repeat on the other device, and VNSync downloads the save.

> Use the same storage backend settings on every device. Each device must point to the same bucket, WebDAV folder, shared folder, or server.

## Documentation

You can find the documentation for VNSync on [VNSync Docs](https://vnsync.nsdev.eu.org/docs).

## Development

### Prerequisites
- **Rust** (stable toolchain via `rustup`)
- **Bun** (v1.2+)

### Setup & Run
```bash
# Install frontend dependencies
cd frontend
bun install

# Run Rust backend unit tests
cd ../src-tauri
cargo test

# Launch Tauri desktop app in development mode
cargo tauri dev
```


## Caution

This app is still in development and 90% vibe-coded with the user guided manual. With this proof and working concept, we might build the actual app with many more feature based on my own plan. Use it or not it up to you because the app still have some bug in code to be fixed.

## License

GPL-3.0
