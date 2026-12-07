# Desain Otomatisasi GitHub Releases OmniMouse Studio

> **Status:** Selesai & terimplementasi pada `.github/workflows/build-and-release.yml`, `release.ps1`, dan `README.md`. Dokumen ini disimpan sebagai catatan keputusan desain.

## Tujuan & Latar Belakang
Menyesuaikan otomatisasi build & GitHub Releases OmniMouse agar setiap *development* baru (`git commit` + `git push` ke `main`), build lintas OS dan rilis baru otomatis terbuat—sekaligus tetap mendukung rilis via skrip lokal `patch`/`minor`/`major` maupun tombol manual `Run workflow` dengan catatan kustom—untuk target desktop (**Windows**, **macOS**, **Linux**) beserta `SHA256SUMS.txt` dan changelog otomatis.

## Cakupan & Batasan
- **Target Desktop Saja:** Membangun installer/biner **Windows** (`-setup.exe` & `-portable.exe`), **macOS** (`.dmg`), dan **Linux** (`.deb` & `.tar.gz`), serta `SHA256SUMS.txt` menggunakan GitHub Actions YAML, PowerShell 5.1+, dan git CLI.
- **Pemicu & Anti-Duplikasi:** Mendukung `push: tags: ['v*']`, `push: branches: [main]`, dan `workflow_dispatch`. Push ke `main` di-skip oleh job `prepare` (`should_run=false`) bila `HEAD` sudah bertag semver (`^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$`), sehingga hanya satu rilis terbit per push.
- **Sumber Tunggal Implementasi:** Detail mekanika versi, changelog, dan tag merujuk langsung ke [build-and-release.yml](../../../.github/workflows/build-and-release.yml) dan [release.ps1](../../../release.ps1).
