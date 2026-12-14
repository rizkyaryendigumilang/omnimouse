# OmniMouse Studio (100% Native Rust — Windows, macOS & Linux)

Aplikasi utilitas mouse serba guna (*all-in-one native mouse engine*) yang menggabungkan kustomisasi per-aplikasi (**XMBC**), fisika guliran inersia, dan **Cross-Device KVM** lintas komputer dalam satu biner native Rust tanpa Python, Electron, atau WebView2.

## Matriks Dukungan Platform

| Kemampuan | Windows (`x64`) | macOS (`arm64`/`Universal`) | Linux (`x64`) |
| :--- | :---: | :---: | :---: |
| **Native UI Studio (`OmniMouse Studio`)** | Win32 + GDI+ (`< 3 MB` aktif, `< 1 MB` di tray) | `eframe`/OpenGL | `eframe`/OpenGL |
| **Low-Level Mouse Hook (`WH_MOUSE_LL`), 24 Profil, Scroll Physics, Core Superpowers & Game Bypass** | **Penuh** | — *(edit & sinkron `OmniMouse.json` saja)* | — *(edit & sinkron `OmniMouse.json` saja)* |
| **KVM Host (Kendali keluar ke PC target)** | **Penuh** (`NMOVE`/`WHEEL`/klik) | — | — |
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

### 5. Competitive Game Passthrough (0% Input Lag Hook Bypass)
![Competitive Game Passthrough](assets/screenshots/05-game-bypass.png)

---

## Prasyarat (Prerequisites)

- **Pengguna Akhir:**
  - **Windows:** Windows 10 / 11 (x64). Untuk mengendalikan aplikasi Administrator (*elevated*), jalankan OmniMouse sebagai Administrator.
  - **macOS:** macOS 12.0+ (`Apple Silicon` / `Intel`). Izinkan **Accessibility** di *System Settings → Privacy & Security* agar KVM receiver dapat menggerakkan kursor.
  - **Linux:** Pasang `xdotool` (`sudo apt install xdotool`) untuk sesi X11/XWayland, atau `ydotool` untuk Wayland murni.
- **Pengembang / Build Lokal:**
  - Rust toolchain `1.75+` (`edition = "2021"`), `cargo --version`, dan `git --version`.
  - **Windows Build & Installer:** `windres` (MinGW/GNU) atau Windows SDK `rc.exe` (MSVC), plus [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe`) bila menjalankan `.\build.bat` atau `build_installer.ps1`.
  - **Linux Build:** `pkg-config`, `libx11-dev`, `libxcb-*-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libgl1-mesa-dev`, `dpkg-dev`.
  - **macOS Build:** Xcode Command Line Tools (`lipo`, `sips`, `iconutil`, `codesign`, `hdiutil`).

---

## Panduan Pemasangan (Installation)

Unduh berkas rilis terbaru dari [**GitHub Releases**](https://github.com/rizkyaryendigumilang/omnimouse/releases) (contoh di bawah memakai `v2.0.0` sesuai tag rilis):

### Windows 10 / 11 (x64) — 2 Skema
1. **Skema Full Install (Direkomendasikan):**
   - Unduh dan jalankan `omnimouse-v2.0.0-windows-x64-setup.exe`.
   - Wizard pemasangan memasang aplikasi ke `%LOCALAPPDATA%\OmniMouse`, membuat shortcut **Start Menu**, serta opsi bawaan **Desktop Shortcut** dan **Auto-Start Windows** (plus **Uninstaller** resmi). `OmniMouse.json` bersih dibuat otomatis saat pertama kali dijalankan.
2. **Skema Portable (Tanpa Instalasi):**
   - Unduh `omnimouse-v2.0.0-windows-x64-portable.exe` (atau gunakan `OmniMouse.exe` hasil build lokal).
   - Simpan di folder apa pun yang memiliki izin tulis lalu jalankan langsung; `OmniMouse.json` tersimpan di sebelah `.exe` (atau di `%LOCALAPPDATA%\OmniMouse\OmniMouse.json` jika folder tidak dapat ditulisi).

### macOS
1. Unduh dan buka `omnimouse-v2.0.0-macos-universal.dmg`.
2. Tarik **OmniMouse Studio.app** ke folder **Applications**.
3. Jika muncul peringatan Gatekeeper karena aplikasi *unsigned*, bersihkan atribut karantina lewat Terminal:
   ```bash
   xattr -cr "/Applications/OmniMouse Studio.app"
   ```

### Linux (x64)
- **Ubuntu / Debian / Mint / Pop!_OS:**
  ```bash
  VERSION=v2.0.0
  sudo apt install ./omnimouse-${VERSION}-linux-x64.deb
  ```
- **Distro Lainnya (Arsip Universal):**
  ```bash
  VERSION=v2.0.0
  tar -xzf omnimouse-${VERSION}-linux-x64.tar.gz
  cd omnimouse-${VERSION}-linux-x64
  ./install.sh
  ```
  `install.sh` memasang biner ke `~/.local/bin/omnimouse` (pastikan `~/.local/bin` ada di `$PATH`). Untuk menghapus instalasi tarball, jalankan `./uninstall.sh` (atau `sudo apt remove omnimouse` untuk paket `.deb`).

### Verifikasi Integritas Berkas (SHA-256)
- **Windows (PowerShell):**
  ```powershell
  Get-FileHash .\omnimouse-v2.0.0-windows-x64-setup.exe -Algorithm SHA256
  ```
- **Linux:**
  ```bash
  sha256sum -c --ignore-missing SHA256SUMS.txt
  ```
- **macOS:**
  ```bash
  shasum -a 256 -c --ignore-missing SHA256SUMS.txt
  ```

---

## Tutorial Penggunaan Fitur (Windows Runtime)

### 1. Remapping Tombol & 24 Profil Otomatis (`Buttons & Remap`)
1. Pilih profil aplikasi pada dropdown atau aktifkan **`⚡ Auto-Follow`** agar UI mengikuti jendela aktif. Klik **`Edit`** untuk mengubah nama/target profil (mendukung nama proses seperti `code` maupun pencocokan judul jendela seperti `title:Figma`), **`+ New Profile`** untuk membuat baru, atau **`Reset Defaults`** untuk mengembalikan pengaturan pabrik.
2. Atur aksi tiap tombol (`Tap` maupun `Button 4/5 (Long Press)` dengan ambang default `250 ms`), atau pilih **`Custom Keystroke...`** untuk kombinasi tombol sendiri (mis. `Ctrl+Shift+K`, `Ctrl+=`) dengan validasi kombinasi otomatis.
3. Klik **`Apply Changes`** untuk menyimpan ke `OmniMouse.json`.
- **Catatan Game Bypass:** Jika nama proses masuk daftar `Game Bypass` dan toggle **Automatic Game Bypass** aktif, seluruh remap dan efek dilewati otomatis (`0%` overhead).
- **Catatan UIPI Windows:** Jika aplikasi fokus berjalan sebagai Administrator sedangkan OmniMouse berjalan sebagai user biasa, sidebar akan menampilkan lencana peringatan **`⚠ Elevated App Focused`** (jalankan OmniMouse *Run as Administrator* agar hook menjangkau jendela tersebut).

### 2. Core Superpowers (12 Modul + Pengaturan Perilaku)

| Fitur | Tombol Pemicu (*Trigger*) | Cara Kerja |
| :--- | :--- | :--- |
| **Smart Button Remapping** | Semua tombol terpetakan | Mengaktifkan profil per-aplikasi dan *dual-action hold* pada `Button 4/5`. |
| **Kinetic Smooth Scrolling** | Putar roda scroll | Guliran halus ber-inersia (`MagSpeed Free-Spin` aktif saat hentakan cepat); menghemat CPU dengan thread idle 0 wakeup. |
| **Anywhere Window Drag & Resize** | Tahan `Alt` + Klik Kiri / Kanan | Seret atau ubah ukuran jendela dari titik mana saja (kecuali Taskbar/Desktop). *Resize* dapat diaktifkan/dimatikan terpisah di bagian **General Behavior & Sensitivity**. |
| **360° Drag Canvas Pan** | Tahan `Button 4` + Geser (`>= 6 px`) | Panning 360° (horizontal + vertikal) tanpa menggeser kursor OS; tetap aktif walau Smart Remap mati. |
| **Taskbar Hover Volume** | Scroll di atas Taskbar | Mengatur volume sistem saat kursor berada di taskbar (langkah volume `1x–10x` dapat diatur di tab **Core Superpowers**). |
| **Title Bar Pin Always-on-Top** | Klik Tengah pada Title Bar (`< 350 ms`) | Mengunci/melepas status *Always on Top* jendela. |
| **Universal Meeting Mic Mute** | `Shift` + Klik Tengah | Mengirim `WM_APPCOMMAND` mic toggle global disertai toast `MICROPHONE MUTED` / `MICROPHONE LIVE`. |
| **Multi-Monitor Cursor Teleport** | `Ctrl` + Klik Tengah | Memindahkan kursor ke titik tengah monitor berikutnya. |
| **3-Device Screen Switcher (KVM)** | Tahan Klik Tengah (`> hold_threshold_ms`, default `260 ms`) | Membuka kapsul OSD **3-Device Switcher**. Putar scroll memilih Target 1–3, lalu lepas tombol. |
| **Logi AI Action Ring** | Klik 2x cepat `Button 5` | Memunculkan palet cepat (*Summarize Text*, *Polish & Rephrase*, *Instant Translate*, *Explain Code Logic*), menyalin teks terpilih via `Ctrl+C`, dan langsung menempelkan awalan prompt sesuai mode yang dipilih ke clipboard. |
| **Profile Switch Toast Notification** | Pindah antar-aplikasi | Menampilkan toast HUD saat profil otomatis berganti. |
| **Shake-to-Find Cursor Spotlight** | Goyang mouse cepat kiri-kanan | Menampilkan cincin sorot *click-through* selama `850 ms` di sekitar kursor (sensitivitas `30–200 px`, default `80 px`). |

Pada kartu **General Behavior & Sensitivity** di tab **Core Superpowers**, Anda juga dapat mengatur **Start with Windows**, **Minimize to System Tray on Close**, **KVM Device Switch Toast**, **Anywhere Window Resize**, **Automatic Game Bypass**, **Side Button Long-Press Hold Threshold (`100–1500 ms`)**, **Taskbar Volume Step (`1x–10x`)**, dan **Shake-to-Find Trigger Threshold (`30–200 px`)**.

### 3. Scroll Physics (`Scroll Physics`)
- Aktifkan **Virtual MagSpeed Free-Spin** untuk akselerasi flick cepat (`2.4x`), **Natural Scroll Direction (macOS)** untuk membalik arah scroll vertikal/horizontal tanpa mengubah Registry, dan atur **Momentum Decay (`0.70` – `0.96`)**.

### 4. Tutorial Setup Cross-Device KVM (`Cross-Device KVM`)
KVM meneruskan pergerakan kursor (`NMOVE` ternormalisasi lintas resolusi), klik kiri/tengah/kanan/`X1`/`X2`, roda scroll, serta otomatis melepas tombol tertahan saat terputus atau berpindah target (input keyboard tidak diteruskan).
1. Pastikan toggle **3-Device Screen Switcher (KVM)** aktif di kedua/ketiga komputer (secara default mendengarkan di **TCP `15100`** / port Target 1 dan **UDP Discovery `15101`**).
2. Untuk keamanan jaringan lokal, isi **KVM Pairing Key (Optional)** yang sama di semua komputer—atau biarkan kosong dan pastikan IP PC pengendali juga terdaftar di slot Target PC penerima.
3. Di tab **Cross-Device KVM**, klik **`🔍 Auto-Detect Devices`** — atau isi **Name**, **IP**, dan **Port** Target 1–3 secara manual lalu uji dengan **`⚡ Ping`**.
4. Klik **`Save Devices Configuration`**.
5. Tahan **Klik Tengah** (`> 260 ms`) → putar scroll memilih target → lepas tombol untuk memindahkan kendali.

**Bluetooth PAN (Tanpa Router Wi-Fi):**
1. Pasangkan (*pair*) kedua laptop melalui Bluetooth Settings.
2. Buka `Win + R` → ketik `ncpa.cpl` → klik kanan **Bluetooth Network Connection** → **View Bluetooth Network Devices** → klik kanan perangkat tujuan → **Connect using > Direct connection (PAN)**.
3. Klik **`🔍 Auto-Detect Devices`** di OmniMouse untuk mendeteksi IP PAN secara otomatis.

### 5. Mode Game Kompetitif & Custom Cursor Overlay (`Game Bypass`)
1. Tambahkan nama file `.exe` game (satu per baris, mis. `pointblank.exe`, `valorant.exe`, `cs2.exe`) di tab **Game Bypass** dan klik **`Save Blacklist`**.
2. Aktifkan **Enable Custom Game Cursor Overlay** untuk merender kursor/reticle transparan (*32-bit layered alpha overlay*, `0%` delay hook) saat mode **Blacklisted Games Only** atau **Always On (All Apps)**. Anda bisa memilih posisi (*Follow Mouse Cursor* / *Center Screen Crosshair*), 8 preset model kursor/reticle, warna kontras tinggi, dan ukuran (`26 px` – `52 px`).
   *(Catatan: kompatibel untuk mode Borderless Windowed / Windowed game).*

---

## Kompilasi & Pembuatan Installer Lokal

```powershell
# 1. Jalankan seluruh unit test Rust
cargo test

# 2. Build biner portabel Windows saja (tanpa memerlukan Inno Setup 6)
cargo build --release
# Output: target\release\OmniMouse.exe

# 3. Build biner + bunuh instance lama + kemas Installer Windows & SHA256SUMS.txt (membutuhkan Inno Setup 6)
.\build.bat
```

Untuk build lokal **macOS** dan **Linux**:
```bash
# macOS (Single arch atau Universal setelah target arm64 + x86_64 dibuild)
./installers/macos/package_dmg.sh v2.0.0 target/aarch64-apple-darwin/release/OmniMouse

# Linux (.deb + .tar.gz)
cargo build --release
./installers/linux/package_linux.sh v2.0.0 target/release/OmniMouse
```

---

## Cara Kerja Rilis Otomatis (GitHub Releases)

Pipeline CI ([build-and-release.yml](file:///c:/Users/rizky/Documents/Dev/Omnimouse/.github/workflows/build-and-release.yml)) menjalankan `cargo test`, membangun installer Windows/macOS/Linux, menghasilkan `SHA256SUMS.txt` tanpa BOM, dan menerbitkan rilis:
1. **Cara 1 — Skrip Lokal (`.\release.ps1`):**
   ```powershell
   .\release.ps1 patch   # contoh: v2.0.0 -> v2.0.1
   .\release.ps1 minor   # contoh: v2.0.0 -> v2.1.0
   .\release.ps1 major   # contoh: v2.0.0 -> v3.0.0
   .\release.ps1 v2.1.0  # versi eksplisit
   ```
   Memvalidasi working tree bersih, non-detached `HEAD`, remote `origin`, dan sinkronisasi branch, lalu memperbarui `Cargo.toml` + `Cargo.lock`, membuat commit + annotated tag, dan `git push origin <branch> --follow-tags`.
2. **Cara 2 — Manual di GitHub Actions:** Buka **Actions → Build & Release Desktop Apps → Run workflow** untuk mengisi Tag Versi opsional, Catatan Rilis kustom, dan opsi `prerelease`.
3. **Cara 3 — Otomatis saat Push ke `main`:** Setiap commit push biasa ke `main` (yang belum memiliki tag `v*` pada `HEAD`) otomatis menaikkan patch dari tag semver tertinggi dan menerbitkan GitHub Release baru.

---

## Pemecahan Masalah (Troubleshooting)

| Gejala / Pesan Error | Penyebab Kemungkinan | Solusi |
| :--- | :--- | :--- |
| `Inno Setup 6 (ISCC.exe) not found` saat menjalankan `.\build.bat` | `build.bat` memanggil `build_installer.ps1`, namun Inno Setup 6 belum terpasang | Pasang Inno Setup 6, atau jalankan `cargo build --release` jika hanya butuh `OmniMouse.exe` portabel |
| `windres failed` / `rc.exe not found` saat kompilasi | Resource compiler MinGW (`windres`) atau Windows SDK `rc.exe` tidak tersedia di `PATH` | Pasang `mingw-w64` (`windres`) atau Windows 10/11 SDK agar ikon & manifest ikut tertanam |
| Hook / remap tidak berfungsi saat fokus ke jendela Administrator (mis. Task Manager / installer) | Pembatasan UIPI Windows mencegah hook non-elevated menyuntikkan input ke proses elevated | Jalankan `OmniMouse.exe` sebagai Administrator bila ingin hook bekerja di jendela elevated |
| `⚡ Ping` atau `🔍 Auto-Detect` gagal padahal satu Wi-Fi/LAN | Profil jaringan Windows masih **Public** atau TCP `15100` / UDP `15101` diblokir Firewall | Ubah jaringan ke **Private** dan izinkan port TCP `15100` & UDP `15101` di Windows Defender Firewall |
| Indikator KVM bertuliskan `● Port 15100 Busy` | Ada instance OmniMouse lain atau proses lain yang memakai TCP port `15100` | Tutup instance ganda lewat System Tray → **Quit** lalu buka kembali OmniMouse Studio |
| Kontrol kursor KVM tidak bergerak di Linux / macOS | `xdotool` belum terpasang (Linux X11), Wayland membatasi injeksi, atau izin Accessibility macOS belum aktif | Pasang `xdotool`/`ydotool` di Linux, atau centang OmniMouse di *Privacy & Security → Accessibility* di macOS |
| `release.ps1` menolak berjalan (`Working tree belum bersih` / `Remote 'origin' belum diatur`) | Masih ada perubahan belum di-commit atau remote GitHub belum disambungkan | Jalankan `git status -s`, commit perubahan Anda, dan pastikan `git remote -v` mengarah ke `origin` |

---

## Struktur Direktori Proyek

```text
Omnimouse/
├── .github/workflows/build-and-release.yml  # Pipeline CI/CD 3-OS & GitHub Releases otomatis
├── assets/                                  # Ikon (.ico/.png), app.manifest (Per-Monitor V2), screenshots
├── docs/superpowers/                        # Spesifikasi & catatan rencana historis GitHub Releases
├── installers/                              # Skrip installer Windows (.iss/.ps1), macOS (.dmg), Linux (.deb/.tar.gz)
├── src/
│   ├── main.rs                              # Entry point lintas OS (dispatch platform::current::run)
│   ├── core/
│   │   ├── config.rs                        # 24 profil, skema AppConfig, save atomik + .bak recovery, autostart per OS
│   │   └── network_kvm.rs                   # TCP KVM (port dinamis) + async channel + UDP Discovery 15101
│   └── platform/
│       ├── unix_gui.rs                      # UI Sequoia Solid Dark (eframe) & sinkron config untuk macOS/Linux
│       ├── windows/                         # Win32 + GDI+ GUI, WH_MOUSE_LL hook, OSD, System Tray
│       ├── macos/                           # CoreGraphics CGEvent KVM receiver + drag/scroll/display scaling
│       └── linux/                           # Linux xdotool/ydotool KVM receiver
├── AGENTS.md                                # Konvensi singkat workspace untuk AI coding agents
├── build.rs                                 # Link gdiplus/dwmapi/psapi + embed ikon & app.manifest Windows
├── build.bat                                # Helper build Release + Installer Windows (butuh Inno Setup 6)
├── release.ps1                              # CLI bump versi Cargo.toml/Cargo.lock + tag anotasi + push
├── Cargo.toml
└── OmniMouse.json                           # Contoh konfigurasi lengkap (skema v2.0.0)
```
