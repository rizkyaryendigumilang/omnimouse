<div align="center">

<img src="assets/omnimouse.png" alt="OmniMouse Studio Icon" width="76" />

# OmniMouse Studio

**100% Native Rust Cross-Platform Mouse Customization, Physics & Cross-Device KVM Engine**

[![Build & Release](https://github.com/rizkyaryendigumilang/omnimouse/actions/workflows/build-and-release.yml/badge.svg)](https://github.com/rizkyaryendigumilang/omnimouse/actions/workflows/build-and-release.yml)
[![Latest Release](https://img.shields.io/github/v/release/rizkyaryendigumilang/omnimouse?label=Release&color=0A84FF)](https://github.com/rizkyaryendigumilang/omnimouse/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-222226)](#platform-support-matrix)
[![License: MIT](https://img.shields.io/badge/License-MIT-30D158.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Built%20with-Rust%202021-orange.svg)](https://www.rust-lang.org/)

[English](README.md) · [Bahasa Indonesia](README.id.md) · [Master Testing & Cheatsheet](OmniMouse_Master_Cheatsheet_Complete.md) · [Download Latest Release](https://github.com/rizkyaryendigumilang/omnimouse/releases/latest)

</div>

OmniMouse Studio combines per-application button remapping (**XMBC-style 24 built-in profiles** + window-title matching), kinetic free-spin scroll physics, productivity superpowers, borderless game cursor overlays, and **3-Device TCP/UDP Cross-Device KVM** in a single native Rust binary — zero Python, Electron, or WebView2 overhead.

---

## Platform Support Matrix

| Capability | Windows (`x64`) | macOS (`arm64` / Universal) | Linux (`x64`) |
| :--- | :---: | :---: | :---: |
| **Native Studio UI** | Win32 + GDI+ (`< 3 MB` active, `< 1 MB` in tray) | `eframe` / OpenGL | `eframe` / OpenGL |
| **Low-Level Mouse Hook (`WH_MOUSE_LL`), 24 Profiles, Scroll Physics, Core Superpowers & Game Bypass** | **Full** | — *(syncs `OmniMouse.json`)* | — *(syncs `OmniMouse.json`)* |
| **KVM Host (Outbound pointer routing)** | **Full** (`NMOVE` / clicks / `X1`/`X2` / wheel) | — | — |
| **KVM Receiver (Inbound control via TCP `15100`)** | **Full** (`SendInput` + `X1`/`X2`) | **Full** (`CoreGraphics` + Accessibility) | **Full** (`xdotool` X11 / `ydotool` Wayland) |
| **System Tray & Floating OSD** | **Full** | — | — |

---

## Screenshots

### 1. Buttons & Profile Remapping (24 Auto-Adjust Profiles + Title Matching)
![Buttons & Profile Remapping](assets/screenshots/01-buttons-remap.png)

### 2. Core Superpowers (12 Modules + Behavior & Sensitivity Controls)
![Core Superpowers](assets/screenshots/02-core-superpowers.png)

### 3. Scroll Physics & Dynamics (Virtual MagSpeed & Natural Scroll)
![Scroll Physics & Dynamics](assets/screenshots/03-scroll-physics.png)

### 4. Cross-Device Pointer Routing (3-Device KVM over Wi-Fi / LAN / Bluetooth PAN)
![Cross-Device Pointer Routing](assets/screenshots/04-cross-device-kvm.png)

### 5. Competitive Game Passthrough & Custom Cursor Overlay
![Competitive Game Passthrough](assets/screenshots/05-game-bypass.png)

---

## Installation

Download the latest installers and binaries from [**GitHub Releases (Latest)**](https://github.com/rizkyaryendigumilang/omnimouse/releases/latest).

### Windows 10 / 11 (`x64`)
1. **Installer (Recommended):** Download and run `omnimouse-v*-windows-x64-setup.exe`. Installs to `%LOCALAPPDATA%\OmniMouse` with Start Menu shortcuts, optional Desktop icon, optional Windows Auto-Start, and uninstaller.
2. **Portable:** Download `omnimouse-v*-windows-x64-portable.exe` and run it directly from any writable folder (`OmniMouse.json` is saved next to the executable, or falls back to `%LOCALAPPDATA%\OmniMouse\OmniMouse.json`).

> **Windows SmartScreen Notice:** Because release binaries are currently unsigned, Windows Defender SmartScreen may show *"Windows protected your PC"*. Click **More info → Run anyway** (and feel free to verify hashes against `SHA256SUMS.txt` or build from source below).
>
> **UIPI / Elevated Windows:** To remap input inside elevated Administrator windows (e.g. Task Manager), run `OmniMouse.exe` **as Administrator**. The sidebar automatically warns you (`⚠ Elevated App Focused`) whenever an elevated window blocks non-elevated injection.

### macOS (`Apple Silicon` & `Intel` Universal)
1. Download and open `omnimouse-v*-macos-universal.dmg`.
2. Drag **OmniMouse Studio.app** to **Applications**.
3. Clear Gatekeeper quarantine for unsigned builds:
   ```bash
   xattr -cr "/Applications/OmniMouse Studio.app"
   ```
4. Grant **Accessibility** permission in *System Settings → Privacy & Security* so the KVM receiver can move and click the cursor.

### Linux (`x64`)
- **Debian / Ubuntu / Mint / Pop!_OS:**
  ```bash
  sudo apt install ./omnimouse-v*-linux-x64.deb
  ```
- **Universal Tarball (Arch / Fedora / openSUSE / others):**
  ```bash
  tar -xzf omnimouse-v*-linux-x64.tar.gz
  cd omnimouse-v*-linux-x64
  ./install.sh
  ```
  Installs to `~/.local/bin/omnimouse` (ensure `~/.local/bin` is in `$PATH`). Also install `xdotool` (X11/XWayland) or `ydotool` (Wayland) for incoming KVM control.

### Verify Checksums (`SHA-256`)
```powershell
# Windows (PowerShell)
Get-FileHash .\omnimouse-v*-windows-x64-setup.exe -Algorithm SHA256
```
```bash
# macOS / Linux
shasum -a 256 -c --ignore-missing SHA256SUMS.txt || sha256sum -c --ignore-missing SHA256SUMS.txt
```

---

## Feature Guide (Windows Runtime)

### 1. Buttons & 24 Application Profiles (`Buttons & Remap`)
- Toggle **`⚡ Auto-Follow`** so the studio highlights the active foreground app profile automatically.
- Click **`Edit`** to rename a profile or target either an executable (`Code.exe`) or window title (`title:Figma`), **`+ New Profile`** to add one, or **`Reset Defaults`** to restore factory configuration.
- Supports both standard clicks and **Button 4/5 Long Press** (`250 ms` default), plus **`Custom Keystroke...`** with instant key-combo validation (e.g., `Ctrl+Shift+K`, `Alt+F4`).
- Click **`Apply Changes`** to save immediately to `OmniMouse.json`.

### 2. Core Superpowers (12 Modules + Sensitivity Controls)

| Feature | Trigger | Behavior |
| :--- | :--- | :--- |
| **Smart Button Remapping** | Mapped mouse buttons | Per-app profiles + `Button 4/5` Long-Press actions via atomic `SendInput`. |
| **Kinetic Smooth Scrolling** | Scroll wheel | Smooth momentum glide (`2.4x` boost on fast flicks); zero CPU wakeup when idle. |
| **Anywhere Window Drag & Resize** | Hold `Alt` + Left / Right Click | Drag or resize any standard window from anywhere inside it. |
| **360° Drag Canvas Pan** | Hold `Button 4` + Drag (`>= 6 px`) | Horizontal + vertical canvas panning without moving the OS cursor. |
| **Taskbar Hover Volume** | Scroll over Windows Taskbar | Adjusts system volume (`1x–10x` step configurable in UI). |
| **Title Bar Pin Always-on-Top** | Middle-click window title bar | Pins or unpins a window as *Always on Top*. |
| **Universal Meeting Mic Mute** | `Shift` + Middle Click | Broadcasts global `WM_APPCOMMAND` mic mute with HUD toast feedback. |
| **Multi-Monitor Cursor Teleport** | `Ctrl` + Middle Click | Warps the cursor to the center of the next connected display. |
| **3-Device Screen Switcher (KVM)** | Hold Middle Click (`> 260 ms`) | Opens the floating 3-device KVM capsule; scroll to pick Target 1–3 and release. |
| **Logi AI Action Ring** | Double-click `Button 5` | Opens quick AI prompt palette (*Summarize*, *Polish*, *Translate*, *Explain Code*), copies selection via `Ctrl+C`, and prepends the selected prompt template to your clipboard. |
| **Profile Switch Toast Notification** | Switching apps | Shows a brief HUD banner when active app profiles change. |
| **Shake-to-Find Cursor Spotlight** | Rapid back-and-forth shake | Renders an `850 ms` click-through spotlight ring around the cursor (`30–200 px` configurable threshold). |

### 3. Cross-Device KVM (`Cross-Device KVM`)
Routes normalized pointer coordinates (`NMOVE`), clicks (`L/M/R/X1/X2`), and scroll events over TCP (with automatic release of held buttons on disconnect/target switch; keyboard input is not forwarded).
1. Ensure **3-Device Screen Switcher (KVM)** is enabled on all machines (defaults to **TCP `15100`** and **UDP Discovery `15101`**).
2. Set the same **KVM Pairing Key (Optional)** across devices—or leave blank so only listed Target IPs are authorized.
3. Click **`🔍 Auto-Detect Devices`** (supports Wi-Fi, LAN, and direct **Bluetooth PAN** via `ncpa.cpl`) or enter Target IPs manually and test with **`⚡ Ping`**.
4. Click **`Save Devices Configuration`**.

### 4. Competitive Game Bypass & Custom Cursor Overlay (`Game Bypass`)
1. Add game executables (one per line, e.g., `valorant.exe`, `cs2.exe`, `pointblank.exe`) and click **`Save Blacklist`**.
2. Enable **Custom Game Cursor Overlay** to draw a zero-hook-delay, 32-bit alpha per-pixel layered cursor/crosshair above **Borderless Windowed / Windowed** games (**8 models**, custom colors, `26–52 px` sizes, *Follow Cursor* or *Center Screen Crosshair*).

See [OmniMouse_Master_Cheatsheet_Complete.md](OmniMouse_Master_Cheatsheet_Complete.md) for the complete 12-item test matrix.

---

## Building from Source

```powershell
# Run unit tests
cargo test

# Portable Windows binary
cargo build --release
# Output: target\release\OmniMouse.exe

# Windows release + Inno Setup 6 installer + SHA256SUMS.txt
.\build.bat
```

```bash
# macOS Universal / Single-Arch DMG
./installers/macos/package_dmg.sh v2.0.0 target/aarch64-apple-darwin/release/OmniMouse

# Linux (.deb + .tar.gz)
cargo build --release
./installers/linux/package_linux.sh v2.0.0 target/release/OmniMouse
```

---

## Automated Releases & Security

- **Automated CI Releases:** Pushing to `main` (without an existing `v*` tag on `HEAD`) triggers [build-and-release.yml](.github/workflows/build-and-release.yml) to test, build all 3 platforms, generate `SHA256SUMS.txt`, and publish a GitHub Release. Run `.\release.ps1 [patch|minor|major|vX.Y.Z]` for explicit version tags.
- **Anti-Cheat & Privacy:** OmniMouse uses only documented user-mode APIs (`WH_MOUSE_LL` + `SendInput` — **no** `WH_KEYBOARD_LL`, **no** kernel drivers). See [SECURITY.md](SECURITY.md) and [CONTRIBUTING.md](CONTRIBUTING.md) for details.
- **License:** Distributed under the [MIT License](LICENSE).
