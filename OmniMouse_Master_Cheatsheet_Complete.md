# OmniMouse Studio — Panduan Pengujian & Cheatsheet Lengkap

Panduan ini merangkum lokasi berkas standar, prasyarat pengujian, matriks pengujian fitur **Windows Runtime**, serta perilaku latar belakang **OmniMouse Studio**.

> **Catatan Platform:** Seluruh modul *mouse hook* (`Buttons & Remap`, `Scroll Physics`, `Core Superpowers`, `Game Bypass`, `System Tray`, dan `OSD`) berjalan secara penuh di **Windows 10/11**. Di **macOS** dan **Linux**, OmniMouse Studio berfungsi sebagai editor konfigurasi `OmniMouse.json` dan **KVM Receiver** (memerlukan izin Accessibility di macOS atau `xdotool`/`ydotool` di Linux).

---

## 1. Lokasi Berkas Konfigurasi & Biner (Lintas Platform)

| Komponen | Windows (Setup Installer) | Windows (Portable) | macOS / Linux |
| :--- | :--- | :--- | :--- |
| **Aplikasi Utama** | `%LOCALAPPDATA%\OmniMouse\OmniMouse.exe` | `<folder-ekstrak>\OmniMouse.exe` | `/Applications/OmniMouse Studio.app` (macOS)<br>`/usr/bin/omnimouse` atau `~/.local/bin/omnimouse` (Linux) |
| **File Konfigurasi** | `%LOCALAPPDATA%\OmniMouse\OmniMouse.json` | `<folder-ekstrak>\OmniMouse.json` | `~/.config/omnimouse/OmniMouse.json` (atau `$XDG_CONFIG_HOME/omnimouse/OmniMouse.json`) |
| **Auto-Start** | Registry Key `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`<br>Value Name: `OmniMouse` | Sama (jika `start_with_windows: true`) | `~/Library/LaunchAgents/com.omnimouse.studio.plist` (macOS)<br>`~/.config/autostart/omnimouse.desktop` (Linux) |
| **Shortcut Desktop** | `%USERPROFILE%\Desktop\OmniMouse Studio.lnk` *(opsional saat wizard Setup)* | — | Launcher aplikasi sistem |

---

## 2. Prasyarat Sebelum Menguji (Windows)

1. Pastikan toggle modul terkait dalam keadaan **ON** di tab **Core Superpowers** pada aplikasi `OmniMouse Studio` sebelum menguji.
2. Siapkan mouse dengan **tombol samping (`Button 4` & `Button 5`)** untuk menguji fitur *Canvas Pan*, *Dual-Action Hold*, dan *Logi AI Action Ring*.
3. Siapkan **2+ monitor** untuk menguji *Multi-Monitor Cursor Teleport*, dan **PC ke-2** di jaringan Wi-Fi/LAN/Bluetooth PAN yang sama untuk menguji *Cross-Device KVM*.
4. Verifikasi instalasi & lokasi konfigurasi dari terminal jika perlu:
   ```powershell
   # Cek apakah OmniMouse berjalan dan membaca konfigurasi di folder aktif
   Get-Process OmniMouse -ErrorAction SilentlyContinue
   Test-Path .\OmniMouse.json
   ```

---

## 3. Matriks Pengujian Lengkap (Windows Low-Level Hook `WH_MOUSE_LL`)

OmniMouse menggunakan *user-mode low-level mouse hook* Windows (`WH_MOUSE_LL` via `SetWindowsHookExW`), **bukan** driver kernel.

| No | Nama Fitur | Tombol Pemicu (*Trigger*) | Langkah Pengujian | Hasil yang Diharapkan |
| :---: | :--- | :--- | :--- | :--- |
| **1** | **Kinetic Smooth Scrolling** | Putar roda scroll | Putar roda scroll dengan hentakan cepat di browser atau editor panjang. | Guliran meluncur dengan inersia halus (*MagSpeed Free-Spin* aktif saat flick cepat) lalu melambat bertahap sesuai faktor `0.70–0.96`. |
| **2** | **Anywhere Window Drag & Resize** | Tahan `Alt` + Klik Kiri (Drag) / Klik Kanan (Resize) | Tahan `Alt`, seret klik kiri atau klik kanan dari area dalam jendela *(tidak berlaku di Taskbar/Desktop)*. | Jendela berpindah atau berubah ukuran mengikuti kursor (otomatis *restore* terlebih dahulu bila sedang *maximized*). Fitur resize dapat di-toggle di **General Behavior**. |
| **3** | **360° Drag Canvas Pan** | Tahan `Button 4` + Geser mouse | Tahan `Button 4` (Samping Bawah) di Excel, Figma, atau halaman lebar, lalu geser ke segala arah. | Kanvas meluncur 360° via *horizontal + vertical wheel* sementara kursor OS tetap bertahan di titik awal; tetap aktif walau `Smart Button Remapping` dimatikan. |
| **4** | **Taskbar Hover Volume** | Putar roda scroll di atas Taskbar | Arahkan kursor tepat ke atas Taskbar Windows lalu putar scroll ke atas/bawah. | Volume suara sistem naik/turun sesuai *Volume Step* (`1x–10x`, default `2x`). |
| **5** | **Title Bar Pin Always-on-Top** | Klik Tengah di Title Bar (`< 350 ms`) | Arahkan kursor ke Title Bar jendela (mis. Notepad) dan klik tengah cepat sebelum ambang `hold_threshold_ms` KVM (`260 ms`). | Muncul toast **`Window Pinned on Top`** (`Window Unpinned` saat diklik ulang) dan jendela tetap mengambang di atas jendela lain. |
| **6** | **Universal Meeting Mic Mute** | `Shift` + Klik Tengah | Tekan `Shift` lalu klik tengah sekali. | OmniMouse mengirim siaran `WM_APPCOMMAND` mic toggle dan menampilkan OSD **`MICROPHONE MUTED`** / **`MICROPHONE LIVE`**. *(Dukungan bergantung pada aplikasi meeting/driver audio Anda).* |
| **7** | **Multi-Monitor Cursor Teleport** | `Ctrl` + Klik Tengah | Tekan `Ctrl` lalu klik tengah sekali saat memakai 2+ monitor. | Kursor berpindah seketika ke titik tengah monitor berikutnya (`Cursor Teleported`). Jika hanya 1 monitor, muncul toast **`Single Monitor Active`**. |
| **8** | **Logi AI Action Ring** | Klik 2x cepat `Button 5` (`< 320 ms`) | Blok teks apa saja lalu klik 2x cepat `Button 5` (Samping Atas). | Palet **LOGI AI PROMPT RING** muncul di samping kursor (*Summarize Text*, *Polish & Rephrase*, *Instant Translate*, *Explain Code Logic*). Mengklik salah satu item menjalankan `Ctrl+C` dan menyisipkan awalan prompt sesuai aksi ke clipboard siap ditempel ke alat AI pilihan Anda. |
| **9** | **Shake-to-Find Spotlight** | Goyang mouse cepat kiri-kanan | Goyang mouse kiri-kanan cepat (ambang default `80 px`, dapat diatur `30–200 px`, 3x balik arah dalam `0.45 s`). | Cincin sorot biru *click-through* tampil di sekitar kursor selama **`850 ms`**. |
| **10** | **3-Device Screen Switcher (KVM)** | Tahan Klik Tengah (`> 260 ms`, dapat diatur `150–600 ms`) | Tahan klik tengah hingga kapsul **3-DEVICE SCREEN SWITCHER** muncul → putar scroll memilih Target → lepas tombol. | Pengendalian kursor, klik (`L/M/R/X1/X2`), dan scroll dialihkan ke PC target melalui TCP (tombol tertahan dilepas otomatis saat berpindah target); input lokal PC utama tertahan selama kendali remote aktif. *(Catatan: input keyboard tidak diteruskan).* |
| **11** | **24 Profil XMBC Otomatis** | Berpindah aplikasi (*Alt+Tab*) | Berpindah ke VS Code, Chrome, Excel, Terminal, dsb. (mendukung nama proses maupun `title:<subjudul>`). | Profil tombol menyesuaikan otomatis untuk jendela fokus. Jika mengaktifkan `Profile Switch Toast`, HUD notifikasi muncul `1300 ms`. |
| **12** | **Competitive Game Bypass & Custom Cursor** | Fokus ke jendela dalam `game_blacklist` | Buka game yang terdaftar di tab **Game Bypass** (mis. `pointblank.exe`, `valorant.exe`, `cs2.exe`). | Selama toggle **Enable Automatic Game Bypass** aktif, seluruh remap, scroll inersia, dan Superpowers otomatis dilewati tanpa *latency*. Jika **Custom Game Cursor Overlay** aktif, kursor/reticle alpha overlay tampil di atas jendela (*Borderless/Windowed*). |

---

## 4. Pemecahan Masalah Cepat (Troubleshooting)

| Masalah | Penyebab | Solusi |
| :--- | :--- | :--- |
| Fitur di matriks tidak merespons | Toggle modul mati atau aplikasi target berjalan sebagai Administrator | Cek tab **Core Superpowers**, atau jalankan `OmniMouse.exe` **Run as administrator**. |
| `Game Bypass` memblokir remap pada aplikasi/game tertentu | Nama proses masuk dalam `game_blacklist` | Buka tab **Game Bypass**, hapus nama `.exe` terkait atau matikan toggle **Enable Automatic Game Bypass**. |
| `Shift+MiddleClick` tidak membisukan Zoom/Discord | Beberapa aplikasi konferensi tidak merespons `WM_APPCOMMAND` | Petakan tombol samping/tengah ke shortcut mute aplikasi masing-masing (mis. Discord `Ctrl+Shift+M`, Zoom `Alt+A`). |

---

## 5. Efisiensi Sistem

- **Konsumsi Memori (Windows):** `< 3 MB` saat UI Studio aktif dan dipangkas hingga `< 1 MB` physical working set saat diminimalkan ke System Tray.
- **Polling Background:** Pemeriksa jendela fokus berjalan setiap `300 ms`; *Kinetic Scroll Engine* tidur sepenuhnya tanpa *timer wakeup* saat tidak ada momentum guliran.
- **Tombol Close `[✕]` (Windows):** Saat `minimize_to_tray_on_close: true`, jendela bersembunyi ke System Tray. Klik kanan ikon tray → **Quit** untuk menghentikan proses sepenuhnya.
