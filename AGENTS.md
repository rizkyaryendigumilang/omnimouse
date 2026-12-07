# AGENTS.md — OmniMouse Studio Conventions

Read only what matches your task:

- **Platform scope:** `WH_MOUSE_LL` hooks, 24-profile remap, Scroll Physics, Core Superpowers, OSD, Tray, and KVM Host control are **Windows-only** (`src/platform/windows/`). macOS (`src/platform/macos/mod.rs`) and Linux (`src/platform/linux/mod.rs`) only run `unix_gui` config sync and the incoming KVM TCP/UDP receiver.
- **Schema compatibility (`OmniMouse.json`):** Keep `#[serde(default)]` on every `AppConfig` struct (`src/core/config.rs`) so older `OmniMouse.json` files keep deserializing cleanly; run `cargo test` after any config or hook change. Never commit personal hostnames/IPs or paths into `default_devices()` or installers.
- **Windows build coupling:** `.\build.bat` builds release AND executes `installers\windows\build_installer.ps1` (requires Inno Setup 6 `ISCC.exe` and kills running `OmniMouse.exe` first). Run `cargo build --release` alone for portable-only builds.
- **Automated CI releases:** Any push to `main` without a `v*` tag on `HEAD` triggers an automatic patch release in `.github/workflows/build-and-release.yml`. Run `.\release.ps1 [patch|minor|major|vX.Y.Z]` for explicit tagged releases.
- **Historical specs:** Files under `docs/superpowers/` are completed historical records; inspect live code before relying on them.
