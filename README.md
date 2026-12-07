# OmniMouse Studio (100% Native Rust — Windows, macOS & Linux)

Aplikasi utilitas mouse serba guna (*all-in-one native mouse engine*) yang menggabungkan fitur mouse flagship (**Logitech MX Master / LinearMouse**), kustomisasi per-aplikasi ala **X-Mouse Button Control (XMBC)**, serta **Cross-Device KVM** lintas komputer dalam satu biner super ringan.

Dibangun **100% Native Rust** tanpa Python, tanpa Electron, dan tanpa WebView2:
- **Windows (`x64`):** Pure Win32 API + GDI+ (**~618 KB** biner portabel, **~0.1–1.0 MB RAM** saat berjalan, latensi hook 0ms) + Installer Inno Setup (`-setup.exe`).
- **macOS (`Universal`):** Apple Silicon (M1–M4) & Intel dalam satu paket `.dmg` (`eframe` Sequoia Dark UI).
- **Linux (`x64`):** Paket `.deb` (Ubuntu/Debian) & arsip `.tar.gz` lengkap dengan `install.sh` / `uninstall.sh`.

---

## 📸 Tangkapan Layar (Screenshots)

### 1. Buttons & Profile Remapping (24 Profil Aplikasi Otomatis)
![Buttons & Profile Remapping](assets/screenshots/01-buttons-remap.png)

### 2. Core Superpowers (11 Modul Produktivitas)
![Core Superpowers](assets/screenshots/02-core-superpowers.png)

### 3. Scroll Physics & Dynamics (Inersia MagSpeed & Natural Scroll)
![Scroll Physics & Dynamics](assets/screenshots/03-scroll-physics.png)

### 4. Cross-Device Pointer Routing (3-Device KVM via Wi-Fi / LAN / Bluetooth PAN)
![Cross-Device Pointer Routing](assets/screenshots/04-cross-device-kvm.png)

### 5. Competitive Game Passthrough (0% Input Lag Hook Bypass)
![Competitive Game Passthrough](assets/screenshots/05-game-bypass.png)

---

## 📦 Panduan Pemasangan (Installation)

Unduh berkas rilis terbaru dari halaman [**GitHub Releases**](https://github.com/rizkyaryendigumilang/omnimouse/releases):

### 🪟 Windows 10 / 11 (x64) — 2 Skema Penggunaan
1. **Skema Full Install (Direkomendasikan)**
   - Unduh `omnimouse-vX.X.X-windows-x64-setup.exe`.
   - Jalankan installer dan ikuti wizard pemasangan hingga selesai.
   - Otomatis membuat shortcut **Start Menu**, opsi **Desktop Shortcut**, **Auto-Start Windows**, serta **Uninstaller** resmi di `%LOCALAPPDATA%\OmniMouse` (tanpa menimpa konfigurasi `OmniMouse.json` yang sudah ada).
2. **Skema Portable (Tanpa Instalasi)**
   - Unduh `omnimouse-vX.X.X-windows-x64-portable.exe` (atau gunakan `OmniMouse.exe` hasil build lokal).
   - Simpan di folder mana saja (termasuk flashdisk) dan klik dua kali untuk langsung dijalankan.
   - File `OmniMouse.json` akan tersimpan di folder yang sama dengan `.exe`.

### 🍎 macOS (Apple Silicon & Intel)
1. Unduh dan buka `omnimouse-vX.X.X-macos-universal.dmg`.
2. Tarik **OmniMouse Studio.app** ke folder **Applications**.
3. Karena aplikasi belum di-*notarize* Apple Developer, jalankan perintah ini sekali di Terminal jika muncul peringatan Gatekeeper:
   ```bash
   xattr -cr "/Applications/OmniMouse Studio.app"
   ```

### 🐧 Linux (x64)
- **Ubuntu / Debian / Mint / Pop!_OS:**
  ```bash
  sudo apt install ./omnimouse-vX.X.X-linux-x64.deb
  ```
- **Arch / Fedora / openSUSE / Distro Lainnya:**
  ```bash
  tar -xzf omnimouse-vX.X.X-linux-x64.tar.gz
  cd omnimouse-vX.X.X-linux-x64
  ./install.sh
  ```

### 🔒 Verifikasi Integritas Berkas (Opsional)
```bash
sha256sum -c SHA256SUMS.txt
```

---

## 🧭 Tutorial Penggunaan Fitur & Tombol Pemicu

### 1. Remapping Tombol & 24 Profil Otomatis (`Buttons & Remap`)
- Saat Anda berpindah aplikasi (*Alt+Tab* ke **VS Code**, **Chrome**, **Edge**, **Excel**, **Word**, **PowerPoint**, **Discord**, **OBS**, dll.), OmniMouse otomatis menyesuaikan fungsi tombol mouse mengikuti profil aplikasi tersebut.
- **Tap vs Long Press:** Tombol samping (`Button 4` dan `Button 5`) mendukung aksi berbeda antara tekan cepat dan tekan tahan (default *threshold* `250 ms`), misalnya tekan tahan Button 4 untuk `Win+V` (Clipboard History) dan tekan tahan Button 5 untuk `Win+Shift+S` (Screenshot).
- Aktifkan **`⚡ Auto-Follow`** agar daftar profil di GUI ikut berpindah otomatis mengikuti jendela aktif, atau klik **`+ New Profile`** / pilih **`Custom Keystroke...`** untuk kombinasi tombol buatan sendiri (mis. `Ctrl+Shift+K`, `Ctrl+=`, `Alt+F4`).
- Jangan lupa klik **`Apply Changes`** untuk menyimpan ke `OmniMouse.json`.

### 2. Matriks 11 Fitur *Core Superpowers*

| Fitur | Tombol Pemicu (*Trigger*) | Cara Kerja |
| :--- | :--- | :--- |
| **Kinetic Smooth Scrolling** | Putar roda scroll | Guliran halus ber-inersia ala trackpad macOS (`MagSpeed Free-Spin` aktif saat scroll cepat). |
| **Anywhere Window Drag & Resize** | Tahan `Alt` + Klik Kiri / Kanan | Seret atau ubah ukuran jendela dari titik mana saja di dalam jendela (tidak berlaku untuk Taskbar/Desktop). |
| **360° Drag Canvas Pan** | Tahan `Button 4` (Samping Bawah) + Geser | Panning kanvas 360° (horizontal + vertikal) di Excel, Figma, atau halaman lebar. Tetap berfungsi walau Smart Remap dimatikan. |
| **Taskbar Hover Volume** | Scroll di atas Taskbar | Mengatur volume sistem naik/turun langsung saat kursor berada di taskbar. |
| **Title Bar Pin Always-on-Top** | Klik Tengah (*Middle Click*) di Title Bar | Mengunci jendela agar selalu mengambang paling atas; klik tengah lagi untuk melepas. |
| **Universal Meeting Mic Mute** | `Shift` + Klik Tengah | Toggle mute mikrofon secara universal saat meeting (Zoom, Teams, Google Meet, Discord) disertai OSD status. |
| **Multi-Monitor Cursor Teleport** | `Ctrl` + Klik Tengah | Memindahkan kursor seketika ke titik tengah layar monitor berikutnya. |
| **3-Device Screen Switcher (KVM)** | Tahan Klik Tengah (`> 260 ms`) | Membuka kapsul OSD **3-Device Switcher**. Putar scroll untuk memilih PC target, lalu lepas untuk berpindah kendali. |
| **Logi AI Action Ring** | Klik 2x cepat `Button 5` (Samping Atas) | Memunculkan palet aksi mengambang (*Summarize*, *Polish*, *Translate*, *Explain Code*) dan menyalin teks ke clipboard. |
| **Shake-to-Find Spotlight** | Goyang mouse cepat kiri-kanan | Memunculkan cincin sorot *click-through* di sekitar kursor agar posisi kursor langsung terlihat. |
| **Profile Switch Toast** | Pindah antar-aplikasi | Menampilkan notifikasi HUD ringkas saat profil aplikasi otomatis berganti. |

### 3. Mengatur Fisika Guliran (`Scroll Physics`)
- **Virtual MagSpeed Free-Spin:** Hentakkan roda scroll dengan cepat untuk mengaktifkan peluncuran inersia panjang.
- **Natural Scroll Direction (macOS):** Membalik arah scroll secara instan tanpa menyentuh Windows Registry.
- **Momentum Decay / Inertia Factor (`0.70` – `0.96`):** Semakin besar angkanya, semakin jauh dan lama luncuran gulirannya (default `0.88`).

### 4. Tutorial Setup Cross-Device KVM (`Cross-Device KVM`)
Anda dapat mengendalikan hingga **3 komputer** dengan satu mouse lewat **Wi-Fi / LAN**, **Wi-Fi Hotspot**, atau **Bluetooth PAN langsung tanpa router**:
1. Jalankan **OmniMouse Studio** di kedua/ketiga PC. Secara bawaan OmniMouse langsung mendengarkan di **TCP Port `15100`** dan **UDP Discovery `15101`**.
2. Di tab **Cross-Device KVM**, klik **`🔍 Auto-Detect Devices`** untuk mengisi otomatis Nama & IP PC lain di jaringan yang sama — atau masukkan IP secara manual di baris `Target 2` / `Target 3`, lalu uji dengan **`⚡ Ping`**.
3. Klik **`Save Devices Configuration`**.
4. **Cara Pakai:** Tahan **Klik Tengah (Middle Click > `260 ms`)** di mana saja hingga muncul OSD switcher -> putar roda scroll untuk memilih Target 2/3 -> lepaskan tombol untuk mulai mengendalikan PC target. Lakukan hal yang sama ke `Target 1 (Local)` untuk kembali ke PC utama.

**Setup Bluetooth PAN (Tanpa Router Wi-Fi):**
1. Lakukan *Bluetooth pairing* antar kedua laptop di **Windows Settings**.
2. Tekan `Win + R`, ketik `ncpa.cpl`, lalu tekan Enter.
3. Klik kanan adaptor **Bluetooth Network Connection** → **View Bluetooth Network Devices** → klik kanan perangkat tujuan → **Connect using > Direct connection (PAN)**.
4. Windows otomatis memberi alamat IP lokal antar kedua laptop. Klik **`🔍 Auto-Detect Devices`** di OmniMouse untuk langsung terhubung.

### 5. Mode Game Kompetitif (`Game Bypass`)
Masukkan nama file proses game per baris (mis. `pointblank.exe`, `valorant.exe`, `cs2.exe`) di tab **Game Bypass** lalu klik **`Save Blacklist`**. Ketika game tersebut aktif di latar depan, hook mouse otomatis melakukan *bypass* penuh sehingga sensitivitas dan polling rate mouse tetap **0% lag**.

---

## ⚠️ Notes Penting (Troubleshooting & Perilaku Sistem)

- **Tombol Close `[✕]` vs Keluar Total:** Secara default (`minimize_to_tray_on_close: true`), menekan `[✕]` tidak mematikan aplikasi, melainkan menyembunyikan jendela ke **System Tray** dan mengompres penggunaan RAM menjadi `< 1 MB`. Untuk menutup total, klik kanan ikon mouse di System Tray → **Keluar (Quit)** (atau ubah `minimize_to_tray_on_close` ke `false` di `OmniMouse.json`).
- **Lokasi File Konfigurasi (`OmniMouse.json`):**
  - **Windows:** di folder yang sama dengan `OmniMouse.exe` (`OmniMouse.json` ditulis secara atomik lewat `.json.tmp` agar aman dari korupsi saat mati lampu/crash).
  - **macOS / Linux:** `~/.config/omnimouse/OmniMouse.json` (atau `$XDG_CONFIG_HOME/omnimouse/OmniMouse.json`).
- **Proteksi Profil Default:** Profil indeks pertama **`Default (Global)`** tidak dapat dihapus karena menjadi fallback universal seluruh aplikasi.
- **Firewall Windows untuk KVM:** Jika **`⚡ Ping`** atau **`🔍 Auto-Detect Devices`** gagal meski satu Wi-Fi/LAN, pastikan profil jaringan diset ke **Private** dan izinkan port **TCP `15100`** serta **UDP `15101`** di Windows Defender Firewall.
- **Catatan OS Non-Windows:**
  - Di **Linux**, fitur dispatch KVM remote (`MOVE`/klik di PC penerima) menggunakan `xdotool` (`sudo apt install xdotool`) pada sesi X11; di Wayland murni, kontrol kursor dari jarak jauh dibatasi oleh kompositor Wayland.
  - Di **macOS**, fitur *Launch on Startup* menulis LaunchAgent ke `~/Library/LaunchAgents/com.omnimouse.studio.plist`.

---

## 📂 Struktur Direktori Proyek

```text
Omnimouse/
├── .github/workflows/
│   └── build-and-release.yml              # CI/CD GitHub Actions (Windows, macOS, Linux + Releases)
├── assets/
│   ├── screenshots/                       # 5 tangkapan layar resmi UI OmniMouse Studio
│   ├── omnimouse.ico                      # Ikon multi-resolusi Windows (.exe, taskbar, tray, installer)
│   ├── omnimouse.png                      # Ikon aplikasi macOS (.icns) & Linux (hicolor PNG)
│   └── app.manifest                       # Windows Per-Monitor V2 HiDPI manifest
├── installers/
│   ├── windows/
│   │   ├── OmniMouse.iss                  # Skrip Inno Setup 6 (-setup.exe)
│   │   └── build_installer.ps1            # Builder lokal Portable + Setup Installer + SHA256SUMS
│   ├── macos/
│   │   └── package_dmg.sh                 # Packager macOS Universal .app + .icns + .dmg
│   └── linux/
│       └── package_linux.sh               # Packager Linux .deb + .tar.gz (install.sh/uninstall.sh)
├── src/
│   ├── main.rs                            # Entry point lintas OS (dispatch platform::current::run)
│   ├── core/
│   │   ├── config.rs                      # 24 profil, JSON atomik, FEATURE_SPECS, autostart per OS
│   │   └── network_kvm.rs                 # TCP KVM port 15100 + UDP Discovery 15101
│   └── platform/
│       ├── unix_gui.rs                    # UI Sequoia Solid Dark (eframe/egui) untuk macOS & Linux
│       ├── windows/                       # Windows native: Win32 + GDI+ + WH_MOUSE_LL + OSD + Tray
│       ├── macos/                         # macOS native stub/autostart
│       └── linux/                         # Linux xdotool KVM dispatch
├── build.rs                               # Build script lintas OS (embed ikon/manifest Windows)
├── build.bat                              # Kompilasi cepat biner release Windows (.exe)
├── release.ps1                            # Perintah cepat bump versi Cargo.toml + tag + push GitHub
├── Cargo.toml
└── OmniMouse.json
```

---

## 🚀 Cara Kerja Rilis Otomatis (GitHub Releases)

Setiap rilis otomatis menjalankan `cargo test`, mengompilasi biner & installer untuk **Windows** (`-setup.exe` + `-portable.exe`), **macOS** (`-macos-universal.dmg`), dan **Linux** (`-linux-x64.deb` + `-linux-x64.tar.gz`), menyertakan `SHA256SUMS.txt`, serta merangkum commit Git menjadi changelog.

### Cara 1: Perintah Singkat di Terminal (Bump Versi & Tag)
```powershell
# Rilis perbaikan bug kecil (contoh: v2.0.0 -> v2.0.1)
.\release.ps1 patch

# Rilis fitur baru (contoh: v2.0.0 -> v2.1.0)
.\release.ps1 minor
```
Skrip menaikkan versi di `Cargo.toml`, membuat commit + tag `vX.Y.Z`, lalu melakukan push ke GitHub agar rilis terbit sekali tanpa duplikasi.

### Cara 2: Tombol Manual di GitHub Actions (Catatan Kustom)
Buka tab **Actions** → **Build & Release Desktop Apps (Windows, macOS, Linux)** → klik **Run workflow**. Anda dapat mengisi **Tag Versi** (opsional) serta **Keterangan Perbaikan Bug / Fitur Baru (Markdown)**.

### Cara 3: Otomatis saat Development Baru (`git commit` & `git push` ke `main`)
```powershell
git add -A
git commit -m "feat: deskripsi perubahan"
git push origin main
```
Setiap ada push commit baru di branch `main` (yang belum bertag rilis), GitHub Actions otomatis menaikkan patch versi berikutnya dan menerbitkan build + **GitHub Releases** terbaru.

---

## 🛠️ Kompilasi & Pembuatan Installer Lokal

```powershell
# 1. Jalankan unit test Rust
cargo test

# 2. Build biner portabel Windows (OmniMouse.exe)
.\build.bat

# 3. Kemas Portable + Setup Installer + SHA256SUMS.txt (membutuhkan Inno Setup 6)
.\installers\windows\build_installer.ps1
```
