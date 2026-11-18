# OmniMouse Studio

Aplikasi utilitas mouse serba guna (*all-in-one native mouse engine*) untuk Windows yang menggabungkan fitur canggih mouse premium (Logitech Master / LinearMouse) dengan fleksibilitas kustomisasi tombol ala X-Mouse Button Control (XMBC).

Dikembangkan dengan arsitektur Python murni & Windows API ctypes tanpa dependensi berat, mengonsumsi RAM sangat rendah (< 10 MB) dan 0.0% idle CPU.

---

## 📂 Struktur Direktori Proyek

| Berkas / Direktori | Keterangan |
| :--- | :--- |
| **`OmniMouse.exe`** | Biner portabel tunggal (*single executable*) hasil kompilasi siap pakai. |
| **`main.py`** | Entry point utama aplikasi (menginisialisasi hook, GUI, tray, OSD). |
| **`gui.py`** | Antarmuka pengguna modern bergaya Apple/macOS Sequoia (Segmented Control & AppleToggle). |
| **`hook.py`** | Low-Level Mouse Hook Engine (`WH_MOUSE_LL` 64-bit) dengan filter bypass game instan. |
| **`config.py`** | Manajemen konfigurasi profil aplikasi dan sinkronisasi Windows Startup Registry. |
| **`network_kvm.py`** | Modul KVM Device Switcher berbasis TCP socket untuk beralih kendali antar perangkat. |
| **`osd.py`** | Heads-Up Display (OSD) mengambang transparan (HUD Toasts, Spotlight Ring, AI Ring). |
| **`tray.py`** | Integrasi System Tray Windows agar aplikasi tetap bekerja hening di background. |
| **`test_suite.py`** | Automated diagnostic test suite mencakup 7 subsystem. |
| **`build.bat`** | Skrip otomatis untuk mengompilasi biner tunggal `OmniMouse.exe` menggunakan PyInstaller. |
| **`OmniMouse.json`** | Berkas penyimpanan konfigurasi profil aplikasi dan status toggle modul. |
| **`OmniMouse_Master_Cheatsheet_Complete.md`** | Cheatsheet lengkap cara penggunaan dan matriks pengetesan tiap fitur. |

---

## 🚀 Menjalankan Aplikasi

### Opsi 1: Menjalankan Biner Portabel Langsung
Cukup jalankan berkas:
```powershell
.\OmniMouse.exe
```
Atau melalui pintasan Desktop: `OmniMouse Studio.lnk`.

### Opsi 2: Menjalankan dari Kode Sumber (Python)
Pastikan Python 3.10+ terpasang, lalu jalankan:
```powershell
python main.py
```

---

## 🛠️ Kompilasi Ulang (.exe)
Untuk membuat biner tunggal `.exe` mandiri baru:
```cmd
build.bat
```

---

## 🧪 Pengujian Diagnostik
Untuk memverifikasi seluruh subsistem (Config, Registry, KVM, Kinetic Scroll, OSD, Mouse Hook, Process):
```powershell
python test_suite.py
```
Semua 7 modul akan diuji secara deterministik dengan keluaran PASS/FAIL yang jelas.
