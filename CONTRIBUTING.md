# Contributing to OmniMouse Studio

Thank you for helping improve OmniMouse Studio!

## Development Prerequisites

- Rust `1.75+` (`edition = "2021"`)
- **Windows:** MinGW-w64 (`windres`) or MSVC + Windows SDK (`rc.exe`), and optionally [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe`) for installer packaging.
- **macOS:** Xcode Command Line Tools.
- **Linux:** `pkg-config`, `libx11-dev`, `libxcb-render0-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libgl1-mesa-dev`, `dpkg-dev`.

## Project Conventions

1. **Platform Scope:** Windows hooks (`WH_MOUSE_LL`), OSD, Tray, Scroll Physics, Core Superpowers, and KVM host routing live in `src/platform/windows/`. macOS and Linux implementations provide `unix_gui` config sync and the incoming KVM TCP/UDP receiver.
2. **Schema Compatibility (`OmniMouse.json`):** Keep `#[serde(default)]` on every `AppConfig` struct in `src/core/config.rs` so existing `OmniMouse.json` configs remain backward compatible.
3. **Privacy:** Never commit personal IPs, hostnames, pairing keys, or local paths in `OmniMouse.json`, screenshots, or code defaults.
4. **Verification:** Always run before opening a PR:
   ```bash
   cargo test
   cargo build --release
   ```
5. **Anti-Cheat Safety:** Do **not** add `WH_KEYBOARD_LL` hooks or kernel drivers; OmniMouse intentionally uses user-mode `WH_MOUSE_LL` + `SendInput` and Game Bypass passthrough.
