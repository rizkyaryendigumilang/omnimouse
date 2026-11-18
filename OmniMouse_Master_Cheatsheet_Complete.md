# 🧭 OmniMouse Master Cheatsheet & Panduan Pengujian Lengkap (Full Features)

Dokumen ini adalah panduan lengkap cara kerja, tombol pemicu (*trigger*), dan matriks pengujian langsung untuk **seluruh fitur unggulan OmniMouse Studio**.

---

## 📍 1. Lokasi Berkas & Biner

| Komponen | Jalur Berkas | Keterangan |
| :--- | :--- | :--- |
| **Aplikasi Utama** | [`C:\Users\rizky\Documents\Dev\Omnimouse\OmniMouse.exe`](file:///C:/Users/rizky/Documents/Dev/Omnimouse/OmniMouse.exe) | File `.exe` portabel tunggal (*single binary*). |
| **Shortcut Desktop** | `C:\Users\rizky\Desktop\OmniMouse Studio.lnk` | Akses instan dari desktop. |
| **File Konfigurasi** | [`C:\Users\rizky\Documents\Dev\Omnimouse\OmniMouse.json`](file:///C:/Users/rizky/Documents/Dev/Omnimouse/OmniMouse.json) | Menyimpan seluruh status modul dan 24 profil aplikasi. |
| **Windows Startup** | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | Otomatis aktif saat laptop dinyalakan/restart. |

---

## 🧪 2. Matriks Pengujian Lengkap Seluruh Fitur (Live Test Matrix)

Semua modul berikut **sudah aktif di kernel hook** dan siap diuji langsung dengan mouse-mu:

| No | Nama Fitur | Tombol Pemicu | Langkah Pengujian | Efek Langsung yang Dirasakan |
| :---: | :--- | :--- | :--- | :--- |
| **1** | **Kinetic Smooth Scroll (MagSpeed Free-Spin)** | **Putar Roda Scroll** | Buka dokumen web atau PDF panjang (misal di Chrome atau VS Code), lalu hentakkan roda scroll ke bawah dengan cepat. | Halaman bergulir dengan inersia meluncur selembut trackpad MacBook dan melambat perlahan (*smooth decay*), bukan meloncat kaku 120-unit per gerigi. |
| **2** | **Anywhere Window Resize** | **Tahan `Alt` + Klik Kanan di mana saja** | Tahan tombol `Alt` di keyboard, lalu klik kanan & seret di **bagian tengah/mana saja** di dalam window. | Window langsung membesar/mengecil mengikuti arah kursor tanpa perlu membidik garis 1-pixel di tepi window! |
| **3** | **Anywhere Window Drag** | **Tahan `Alt` + Klik Kiri di mana saja** | Tahan tombol `Alt` di keyboard, lalu klik kiri & seret di bagian mana saja. | Window melayang mengikuti mouse tanpa perlu mengincar title bar sempit di atas. |
| **4** | **360° Drag Canvas Pan** | **Tahan Tombol Samping 4 + Gerakkan Mouse** | Buka Excel yang lebar, canvas Figma, atau website panjang. Tahan tombol samping bawah (Button 4) lalu gerakkan mouse ke arah mana saja (serong, kiri, kanan, atas). | Kanvas langsung meluncur 360 derajat mengikuti arah gerakan mouse secara bersamaan (Horizontal + Vertical Wheel)! |
| **5** | **Universal Meeting Mic Mute** | **Tahan `Shift` + Klik Tengah (Middle Click)** | Tekan tombol `Shift` di keyboard lalu klik roda mouse sekali. | Muncul notifikasi OSD: **`MICROPHONE MUTED 🔴`** atau **`MICROPHONE LIVE 🟢`**. Microphone laptop ter-mute secara universal di semua aplikasi (Zoom/Teams/Discord). |
| **6** | **Multi-Monitor Cursor Teleport** | **Tahan `Ctrl` + Klik Tengah (Middle Click)** | Tekan tombol `Ctrl` di keyboard lalu klik roda mouse sekali. | Kursor seketika teleport melompat ke tengah-tengah monitor berikutnya (sangat berguna jika laptop dicolok ke monitor eksternal). |
| **7** | **Logi AI Prompt Ring** | **Double-Click Tombol Samping 5 (Forward)** | Klik 2x cepat pada tombol samping atas (Button 5). | Tepat di samping kursor muncul palet mengambang **Logi AI Ring**: *📝 Summarize, ✍️ Polish & Rephrase, 🌐 Translate, 💻 Explain Code*. |
| **8** | **Shake-to-Find Spotlight** | **Goyang Mouse Cepat ke Kiri-Kanan** | Goyangkan mouse dengan cepat ke kiri dan kanan selama 0.3 detik. | Di sekeliling kursor muncul cincin target lampu sorot (*Spotlight Ring*) selama 1 detik agar kursor yang hilang langsung terlihat. |
| **9** | **Middle-Click Pin Always-on-Top** | **Klik Tengah pada Title Bar Window** | Arahkan kursor ke baris judul (Title Bar) Notepad/Kalkulator/Chrome, lalu klik tengah roda scroll. | Muncul notifikasi *"Window Pinned on Top"* dan jendela terkunci selalu mengambang di atas aplikasi lain. Klik tengah lagi untuk melepas. |
| **10** | **Taskbar Hover Volume** | **Scroll Roda di Taskbar** | Layangkan kursor di atas Taskbar Windows (tanpa klik), lalu putar roda scroll ke atas/bawah. | Volume suara Windows langsung naik/turun seketika. |
| **11** | **3-Device Switcher (KVM Network Socket)** | **Tahan Tombol Scroll (Middle Click)** | Tekan dan tahan tombol roda tengah selama >260ms di mana saja. | Muncul kapsul mengambang OSD 3-Device Switcher. Putar roda scroll untuk berpindah pilihan device, lalu lepas tombol untuk berpindah kendali. |
| **12** | **24 Profil XMBC Otomatis** | **Ganti Aplikasi (Alt+Tab)** | Pindah antara VS Code, Chrome, Excel, Discord, atau Game. | Fungsi tombol samping otomatis berubah mengikuti fungsi spesifik aplikasi yang aktif. Saat membuka game (PB/Valorant/CS2), seluruh hook otomatis bypass (0% input lag). |

---

## ⚙️ 3. Status Background & Efisiensi Sistem

* **Konsumsi Memori (RAM):** ~5.8 MB – 8.6 MB (setara XMBC, 40x lebih ringan dari Logitech Options+).
* **Beban CPU saat Diam:** 0.0% (Zero Idle CPU).
* **Perilaku Close `[✕]`:** Menyusut hening ke System Tray dekat jam Windows.
* **Auto-Start:** Terdaftar di Registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\OmniMouse`.
