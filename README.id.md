<div align="center">

<img src="assets/omnimouse.png" alt="OmniMouse Studio Icon" width="76" />

# OmniMouse Studio

**Utilitas Kustomisasi Mouse, Fisika Guliran & Cross-Device KVM 100% Native Rust**

[![Build & Release](https://github.com/rizkyaryendigumilang/omnimouse/actions/workflows/build-and-release.yml/badge.svg)](https://github.com/rizkyaryendigumilang/omnimouse/actions/workflows/build-and-release.yml)
[![Latest Release](https://img.shields.io/github/v/release/rizkyaryendigumilang/omnimouse?label=Release&color=0A84FF)](https://github.com/rizkyaryendigumilang/omnimouse/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-222226)](#matriks-dukungan-platform)
[![License: MIT](https://img.shields.io/badge/License-MIT-30D158.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Built%20with-Rust%202021-orange.svg)](https://www.rust-lang.org/)

[English](README.md) · [Bahasa Indonesia](README.id.md) · [Cheatsheet & Matriks Uji](OmniMouse_Master_Cheatsheet_Complete.md) · [Unduh Rilis Terbaru](https://github.com/rizkyaryendigumilang/omnimouse/releases/latest)

</div>

Aplikasi utilitas mouse serba guna (*all-in-one native mouse engine*) yang menggabungkan kustomisasi per-aplikasi (**24 profil XMBC** + pencocokan judul jendela `title:`), fisika guliran inersia, modul produktivitas, *Game Cursor Overlay*, dan **Cross-Device KVM** lintas komputer dalam satu biner native Rust tanpa Python, Electron, atau WebView2.

## Matriks Dukungan Platform

| Kemampuan | Windows (`x64`) | macOS (`arm64`/`Universal`) | Linux (`x64`) |
| :--- | :---: | :---: | :---: |
| **Native UI Studio (`OmniMouse Studio`)** | Win32 + GDI+ (`< 3 MB` aktif, `< 1 MB` di tray) | `eframe`/OpenGL | `eframe`/OpenGL |
| **Low-Level Mouse Hook (`WH_MOUSE_LL`), 24 Profil, Scroll Physics, Core Superpowers & Game Bypass** | **Penuh** | — *(edit & sinkron `OmniMouse.json` saja)* | — *(edit & sinkron `OmniMouse.json` saja)* |
| **KVM Host (Kendali keluar ke PC target)** | **Penuh** (`NMOVE`/`WHEEL`/klik `X1`/`X2`) | — | — |
| **KVM Receiver (Menerima kendali masuk via TCP `15100`)** | **Penuh** (`SendInput` + X1/X2) | **Penuh** (`CoreGraphics` + Accessibility + X1/X2) | **Penuh** (`xdotool`/`ydotool` + X1/X2) |
| **System Tray & OSD Mengambang** | **Penuh** | — | — |

---

## Tangkapan Layar (Screenshots)

### 1. Buttons & Profile Remapping (24 Profil Aplikasi Otomatis)
![Buttons & Profile Remapping](assets/screenshots/01-buttons-remap.png)

### 2. Core Superpowers (12 Modul + Pengaturan Perilaku Umum)
![Core Superpowers](assets/screenshots/02-core-superpowers.png)

### 3. Scroll Physics & Dynamics (Inersia MagSpeed & Natural Scroll)
![Scroll Physics & Dynamics](assets/screenshots/03-scroll-physics.png)

### 4. Cross-Device Pointer Routing (3-Device KVM via Wi-Fi / LAN / Bluetooth PAN)
![Cross-Device Pointer Routing](assets/screenshots/04-cross-device-kvm.png)

### 5. Competitive Game Passthrough & Custom Cursor Overlay
![Competitive Game Passthrough](assets/screenshots/05-game-bypass.png)

---

## Panduan Pemasangan (Installation)

Unduh berkas rilis terbaru dari [**GitHub Releases (Latest)**](https://github.com/rizkyaryendigumilang/omnimouse/releases/latest).

### Windows 10 / 11 (`x64`) — 2 Skema
1. **Skema Full Install (Direkomendasikan):**
   - Unduh dan jalankan `omnimouse-v*-windows-x64-setup.exe`.
   - Memasang ke `%LOCALAPPDATA%\OmniMouse`, membuat shortcut **Start Menu**, opsi **Desktop Shortcut**, **Auto-Start Windows**, serta **Uninstaller** resmi.
2. **Skema Portable (Tanpa Instalasi):**
   - Unduh `omnimouse-v*-windows-x64-portable.exe` lalu jalankan langsung (`OmniMouse.json` dibuat di sebelah `.exe`, atau di `%LOCALAPPDATA%\OmniMouse\OmniMouse.json` jika folder read-only).

> **Peringatan Windows SmartScreen:** Karena biner rilis belum ditandatangani sertifikat komersial (*unsigned*), Windows SmartScreen mungkin menampilkan *"Windows protected your PC"*. Klik **More info → Run anyway** (Anda dapat memverifikasi hash file lewat `SHA256SUMS.txt` atau build langsung dari kode sumber).
>
> **Aplikasi Elevated (Admin):** Jika jendela aktif berjalan sebagai Administrator, sidebar studio menampilkan lencana **`⚠ Elevated App Focused`** — jalankan `OmniMouse.exe` sebagai Administrator agar hook tetap bekerja di jendela tersebut.

### macOS (`Apple Silicon` & `Intel` Universal)
1. Unduh dan buka `omnimouse-v*-macos-universal.dmg`, lalu tarik **OmniMouse Studio.app** ke **Applications**.
2. Hapus atribut karantina Gatekeeper untuk aplikasi *unsigned*:
   ```bash
   xattr -cr "/Applications/OmniMouse Studio.app"
   ```
3. Izinkan **Accessibility** di *System Settings → Privacy & Security* agar KVM receiver dapat menggerakkan kursor.

### Linux (`x64`)
- **Ubuntu / Debian / Mint / Pop!_OS:**
  ```bash
  sudo apt install ./omnimouse-v*-linux-x64.deb
  ```
- **Distro Lainnya (Arsip Universal):**
  ```bash
  tar -xzf omnimouse-v*-linux-x64.tar.gz
  cd omnimouse-v*-linux-x64
  ./install.sh
  ```
  Pasang `xdotool` (X11/XWayland) atau `ydotool` (Wayland) untuk KVM receiver.

### Verifikasi Integritas (`SHA-256`)
```powershell
# Windows (PowerShell)
Get-FileHash .\omnimouse-v*-windows-x64-setup.exe -Algorithm SHA256
```
```bash
# Linux / macOS
shasum -a 256 -c --ignore-missing SHA256SUMS.txt || sha256sum -c --ignore-missing SHA256SUMS.txt
```

---

## Tutorial Penggunaan Fitur (Windows Runtime)

### 1. Remapping Tombol & 24 Profil Otomatis (`Buttons & Remap`)
1. Aktifkan **`⚡ Auto-Follow`** agar UI mengikuti jendela aktif. Klik **`Edit`** untuk mengubah nama/target profil (mendukung nama `.exe` seperti `Code.exe` maupun `title:Figma`), **`+ New Profile`** untuk menambah baru, atau **`Reset Defaults`** untuk kembali ke pengaturan pabrik.
2. Atur aksi tiap tombol (`Tap` maupun `Button 4/5 (Long Press)` default `250 ms`), atau pilih **`Custom Keystroke...`** dengan validasi otomatis (mis. `Ctrl+Shift+K`, `Ctrl+=`).
3. Klik **`Apply Changes`** untuk menyimpan ke `OmniMouse.json`.

### 2. Core Superpowers (12 Modul + Pengaturan Perilaku)

| Fitur | Tombol Pemicu (*Trigger*) | Cara Kerja |
| :--- | :--- | :--- |
| **Smart Button Remapping** | Semua tombol terpetakan | Mengaktifkan profil per-aplikasi dan *dual-action hold* pada `Button 4/5` via `SendInput`. |
| **Kinetic Smooth Scrolling** | Putar roda scroll | Guliran halus ber-inersia (`MagSpeed Free-Spin` aktif saat flick cepat); 0% CPU saat idle. |
| **Anywhere Window Drag & Resize** | Tahan `Alt` + Klik Kiri / Kanan | Seret atau ubah ukuran jendela dari titik mana saja. |
| **360° Drag Canvas Pan** | Tahan `Button 4` + Geser (`>= 6 px`) | Panning 360° tanpa menggeser kursor OS; tetap aktif walau Smart Remap mati. |
| **Taskbar Hover Volume** | Scroll di atas Taskbar | Mengatur volume sistem (`1x–10x` step). |
| **Title Bar Pin Always-on-Top** | Klik Tengah pada Title Bar (`< 350 ms`) | Mengunci/melepas status *Always on Top* jendela. |
| **Universal Meeting Mic Mute** | `Shift` + Klik Tengah | Mengirim `WM_APPCOMMAND` mic toggle global disertai toast OSD. |
| **Multi-Monitor Cursor Teleport** | `Ctrl` + Klik Tengah | Memindahkan kursor ke titik tengah monitor berikutnya. |
| **3-Device Screen Switcher (KVM)** | Tahan Klik Tengah (`> 260 ms`) | Membuka kapsul OSD **3-Device Switcher**; scroll untuk pilih Target 1–3 lalu lepas. |
| **Logi AI Action Ring** | Klik 2x cepat `Button 5` | Palet cepat (*Summarize*, *Polish*, *Translate*, *Explain Code*); menyalin teks via `Ctrl+C` dan menempelkan awalan prompt ke clipboard. |
| **Profile Switch Toast Notification** | Pindah antar-aplikasi | Menampilkan toast HUD saat profil otomatis berganti. |
| **Shake-to-Find Cursor Spotlight** | Goyang mouse cepat kiri-kanan | Menampilkan cincin sorot *click-through* `850 ms` (sensitivitas `30–200 px`, default `80 px`). |

### 3. Tutorial Setup Cross-Device KVM (`Cross-Device KVM`)
1. Aktifkan **3-Device Screen Switcher (KVM)** di semua komputer (TCP `15100` & UDP Discovery `15101`).
2. Isi **KVM Pairing Key (Optional)** yang sama—atau kosongkan bila hanya memakai whitelist Target IP.
3. Klik **`🔍 Auto-Detect Devices`** (mendukung Wi-Fi, LAN, dan **Bluetooth PAN** via `ncpa.cpl`) atau isi manual lalu uji **`⚡ Ping`**, kemudian klik **`Save Devices Configuration`**.

### 4. Mode Game Kompetitif & Custom Cursor Overlay (`Game Bypass`)
Tambahkan nama `.exe` game di tab **Game Bypass** → klik **`Save Blacklist`**, lalu aktifkan **Custom Game Cursor Overlay** bila ingin menampilkan kursor/reticle transparan (*32-bit alpha overlay*, 8 model) di atas game *Borderless/Windowed*.

Lihat matriks pengujian lengkap di [OmniMouse_Master_Cheatsheet_Complete.md](OmniMouse_Master_Cheatsheet_Complete.md).

---

## Kompilasi Lokal & Rilis

```powershell
cargo test                # Jalankan unit test
cargo build --release     # Biner portabel Windows: target\release\OmniMouse.exe
.\build.bat               # Biner + Inno Setup 6 Installer + SHA256SUMS.txt
```

Pipeline [build-and-release.yml](.github/workflows/build-and-release.yml) otomatis merilis installer Windows/macOS/Linux + `SHA256SUMS.txt` ke GitHub Releases. Lihat [SECURITY.md](SECURITY.md), [CONTRIBUTING.md](CONTRIBUTING.md), dan [LICENSE](LICENSE).
