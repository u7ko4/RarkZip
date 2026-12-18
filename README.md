<div align="center">

# RarkZip

A fast, modern archive manager for Windows, powered by a native Rust engine and a GPUI desktop interface.

[![Windows Build](https://github.com/u7ko4/RarkZip/actions/workflows/windows-build.yml/badge.svg)](https://github.com/u7ko4/RarkZip/actions/workflows/windows-build.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

[English](README.md) · [简体中文](README_CN.md)

</div>

RarkZip combines everyday archive browsing and editing with smart extraction, nested archive handling, password management, hashing, file and text encryption, OpenPGP signatures, and Windows Explorer integration.

## Screenshots

| Light | Dark |
| --- | --- |
| ![Archive browsing — light theme](docs/screenshots/en/browser-light.png) | ![Archive browsing — dark theme](docs/screenshots/en/browser-dark.png) |

## Features

### Archive management

- **Archive browsing and editing** — open, browse, extract, test, and edit ZIP archives with list and icon views, folder tree, image preview, and comments.
- **Smart extraction** — automatically chooses the right destination, handles name collisions, and supports selective extraction.
- **Nested archives** — detects archives inside extracted files and expands them recursively, reusing an already verified password across layers.
- **Create and split** — create ZIP, 7z, TAR, TAR.GZ, TAR.BZ2, TAR.XZ, TAR.ZST, GZ, BZ2, XZ, ZST, and SFX ZIP archives, including multi-volume sets.
- **Password support** — password book protected with Windows DPAPI, quick password verification, automatic retry, and password recovery.

### Tools and workspaces

- **Hash workspace** — MD5, SHA-1, SHA-256, SHA-512, SHA3-256, BLAKE3, xxHash64, and CRC32; batch hashing, verification, clipboard actions, and checksum export.
- **Encryption workspace** — an independent window for file and folder encryption, text encryption, and JPEG steganography, with nine cipher choices, Argon2id key derivation, and compatible legacy containers.
- **Signature workspace** — GnuPG-compatible signature creation and verification with local public and private keyrings; supports detached and clearsigned files.

### Safety, integration, and automation

- **Safety first** — path traversal protection, unsafe link filtering, Mark-of-the-Web propagation, recycle-bin deletion, and optional AMSI scanning.
- **Explorer integration** — file associations, per-format file icons, single- and multi-selection context menus, and optional preview and archive thumbnail handlers.
- **Native desktop UI** — light and dark themes with Mica backgrounds, accent colors, multiple windows, 20 interface languages, and high-DPI support.
- **Headless CLI** — the same engine is available through `bx.exe` for scripts and automation.

## Supported Formats

| Operation | Formats |
| --- | --- |
| Browse / extract | ZIP, ZIPX, 7z, TAR, TAR.GZ, TAR.BZ2, TAR.XZ, TAR.ZST, GZ, BZ2, XZ, ZST, RAR (read-only), ISO, LZH, ZPAQ, WIM, CAB, ARJ, ASAR |
| Create | ZIP, 7z, TAR, TAR.GZ, TAR.BZ2, TAR.XZ, TAR.ZST, GZ, BZ2, XZ, ZST, SFX ZIP |
| Split / multi-volume | `.zip.001`, `.7z.001`, `.part1.rar`, `.r00`, and related formats |
| Encryption | ZIP AES-256 and compatible ZipCrypto, 7z AES-256 with optional header encryption |
| File/text encryption | `.enc` v4 (reads v2/v3), text v3 (reads v2), JPEG F5 steganography |

> WIM, CAB, ARJ, and ASAR support requires 7-Zip or NanaZip to be installed.

## Download

Prebuilt Windows x64 packages are published on the [Releases](https://github.com/u7ko4/RarkZip/releases) page. Each package contains `rarkzip.exe`, `bx.exe`, `rarkzip_shell.dll`, both READMEs, and the license.

## Requirements

- Windows 10 or Windows 11 (x64)
- Rust stable with the MSVC toolchain
- Visual Studio Build Tools (MSVC C++ tools and Windows SDK)
- Internet access for the first dependency download

## Build

```powershell
git clone <repository-url>
cd RarkZip
cargo build --release --workspace
```

Build outputs:

- `target\release\rarkzip.exe` — desktop application
- `target\release\bx.exe` — headless command-line interface
- `target\release\rarkzip_shell.dll` — optional Explorer preview/thumbnail/context-menu extension

To use Explorer integration, keep `rarkzip_shell.dll` in the same directory as `rarkzip.exe`.

## Usage

### Desktop application

Launch the desktop application:

```powershell
target\release\rarkzip.exe
```

You can also open an archive directly:

```powershell
target\release\rarkzip.exe path\to\archive.zip
```

### Command line

Common CLI commands:

```powershell
bx.exe l archive.zip
bx.exe x archive.zip -o output
bx.exe a archive.zip file1 folder2
bx.exe t archive.zip
bx.exe h file1 file2
bx.exe repair archive.zip
bx.exe recover archive.zip --mask ?l?l?d?d
```

### Explorer integration

Enable or update Explorer integration (context menu, preview handler, archive thumbnails, and per-format file icons) from **Settings → File Associations / System Integration**, or run:

```powershell
rarkzip.exe --cli shell install
```

## Project Structure

```text
crates/
  rarkzip-engine/   Archive engine, extraction, encryption, hashing, recovery
  rarkzip-gui/      GPUI desktop application
  rarkzip-cli/      bx command-line interface
  rarkzip-shell/    Windows Explorer context menu, preview, thumbnail handlers and file-type icons
```

## Testing

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## License

MIT. See [LICENSE](LICENSE).
