# Desain Otomatisasi GitHub Releases OmniMouse Studio

## Tujuan & Latar Belakang
Menyesuaikan otomatisasi build & GitHub Releases OmniMouse agar setiap ada *development* baru (`git commit` + `git push` ke `main`), build lintas OS dan rilis baru otomatis terbuat—sekaligus tetap mendukung rilis via skrip lokal `patch`/`minor`/`major` maupun tombol manual `Run workflow` dengan catatan kustom—untuk seluruh target desktop (**Windows**, **macOS**, **Linux**) beserta `SHA256SUMS.txt` dan changelog otomatis.

## Cakupan (Goals & Non-Goals)
- **Goals:**
  - Mendukung pemicu tag `push: tags: ['v*']` di samping `push: branches: [main]` dan `workflow_dispatch`.
  - Mencegah rilis ganda saat commit + tag dikirim bersamaan (push ke `main` di-skip jika commit `HEAD` sudah bertag `v*`).
  - Menyediakan skrip lokal `release.ps1` (`patch`, `minor`, `major`, atau versi eksplisit) untuk bump versi `Cargo.toml`, commit, tag `vX.Y.Z`, dan `git push --follow-tags`.
  - Memastikan ukuran file di tabel rilis dinamis (mengganti teks statis `~582 KB`) dan memperbarui panduan Cara 1–3 di `README.md`.
- **Non-Goals:**
  - Tidak membangun APK/IPA (OmniMouse adalah aplikasi desktop Rust) dan tidak menambah tool/dependensi CLI eksternal (`cargo-release`).
  - Tidak mengubah konfigurasi installer Windows/macOS/Linux yang sudah berjalan (`installers/`).

## Kendala & Batasan
- Proyek menggunakan Rust (`Cargo.toml`), bukan Node.js (`package.json`).
- Repo lokal belum memiliki remote `origin`; `release.ps1` harus memvalidasi kebersihan working tree dan keberadaan remote `origin` sebelum commit/push.

## Pendekatan yang Dipilih
**Pendekatan 1 (Lengkapi Workflow yang Ada + `release.ps1`)** dipilih dibanding menginstal tool eksternal `cargo-release` (butuh tool tambahan) atau menduplikasi file YAML per trigger (~300 baris duplikasi) maupun menonaktifkan auto-release di `main` (tidak sesuai permintaan Cara 3).

## Rencana Perubahan Komponen
1. **`.github/workflows/build-and-release.yml`** — Pertahankan auto-build & release pada setiap `push` ke `main` (setiap development commit baru otomatis menghasilkan rilis patch berikutnya) + tambah trigger `tags: ['v*']`; pada job `prepare`, tangani tag push langsung (`github.ref_name`) dan keluarkan flag `should_run` agar trigger `main` skip bila `HEAD` sudah memiliki tag `vX.Y.Z` sehingga tidak terjadi build ganda; ganti teks ukuran statis `~582 KB` pada tabel rilis menjadi ukuran hasil build sebenarnya.
2. **`release.ps1`** — Skrip PowerShell ringkas di root (`patch` / `minor` / `major` / `X.Y.Z`) yang mengambil tag terbaru (`git fetch --tags`), memvalidasi status git bersih dan remote `origin`, menaikkan versi di atas tag/Cargo tertinggi, memperbarui `version` di `Cargo.toml`, membuat commit rilis + tag `vX.Y.Z`, lalu `git push --follow-tags`.
3. **`README.md`** — Memperbarui bagian *Cara Kerja Rilis Otomatis* agar mendokumentasikan Cara 1 (`.\release.ps1`), Cara 2 (`Run workflow`), dan Cara 3 (`git push origin main`).
4. **Lain-lain** — Tidak ada perubahan kode sumber Rust (`src/`) atau skema `OmniMouse.json`.
