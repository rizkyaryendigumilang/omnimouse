# Otomatisasi GitHub Releases OmniMouse Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Melengkapi otomatisasi build lintas OS & GitHub Releases OmniMouse agar mendukung auto-release saat `git push` ke `main` (development baru), rilis lewat tag `v*` via `release.ps1`, dan rilis manual lewat `workflow_dispatch`.

**Architecture:** Mempertahankan pipeline 3-OS yang sudah ada di `.github/workflows/build-and-release.yml`, menambahkan pemicu tag `v*` dengan guard anti-dobel di job `prepare`, membuat satu skrip PowerShell minimal `release.ps1` untuk bump versi `Cargo.toml` + tag + push, serta memperbarui panduan di `README.md`.

**Tech Stack:** GitHub Actions YAML, PowerShell 5.1+, Cargo (`Cargo.toml`), Inno Setup / DMG / DEB scripts (existing).

**Spec:** [2026-12-07-github-releases-design.md](file:///c:/Users/rizky/Documents/Dev/Omnimouse/docs/superpowers/specs/2026-12-07-github-releases-design.md)

## Global Constraints

- Target rilis tetap mencakup 3 OS Desktop (**Windows** Portable & Setup, **macOS** Universal `.dmg`, **Linux** `.deb` & `.tar.gz`, + `SHA256SUMS.txt`).
- Tidak menambah dependensi CLI eksternal (`cargo-release` dll) dan tidak mengubah skrip `installers/` maupun kode Rust `src/`.
- Auto-build & release tetap otomatis jalan setiap kali ada `git commit` & `git push` development baru ke `main`.
- Setiap skrip lokal harus mengikuti prinsip `/ponytail`: minimal, jelas, validasi batas aman sebelum mutasi git.

## Review Focus

- Push commit + tag `vX.Y.Z` secara bersamaan memicu event `push` branch `main` dan tag `v*` — job `main` harus skip bila `HEAD` sudah bertag `v*` agar tidak terbit dua release.
- Push development biasa ke `main` tanpa tag tetap menaikkan patch otomatis (`LATEST_TAG` + 1 atau `Cargo.toml` bila lebih tinggi) dan menulis changelog yang akurat terhadap tag sebelumnya.
- `release.ps1` dijalankan saat working tree kotor atau tanpa remote `origin` — harus gagal lebih awal sebelum mengubah `Cargo.toml` atau membuat tag.
- Tag terbaru di remote sudah lebih tinggi dari `Cargo.toml` lokal (karena Cara 3 di GitHub Actions) — `release.ps1` harus `git fetch --tags` dan menghitung bump dari versi tertinggi antara `Cargo.toml` dan tag git.
- Input argumen versi tidak valid (`abc`) atau sudah ada tag dengan nama yang sama — `release.ps1` harus menolak sebelum melakukan `git commit`/`git push`.

---

### Task 1: Perbarui `.github/workflows/build-and-release.yml` (Tag Trigger & Anti-Dobel)

**Files:**
- Modify: `.github/workflows/build-and-release.yml:1-296`

**Interfaces:**
- Produces outputs on job `prepare`: `version_tag` (`vX.Y.Z`), `version_num` (`X.Y.Z`), `should_run` (`"true"` | `"false"`).

- [ ] **Step 1: Tambahkan pemicu `tags: ['v*']` dan output `should_run` pada `prepare`**

Ubah blok `on:` dan job `prepare` di `.github/workflows/build-and-release.yml`:
- Tambahkan `tags: ['v*']` di bawah `on.push`.
- Pada `prepare.outputs`, tambahkan `should_run: ${{ steps.ver.outputs.should_run }}`.
- Di langkah bash `Determine release version automatically`:
  - Jika `github.ref_type == 'tag'`, pakai `TAG="${GITHUB_REF_NAME}"` dan `should_run=true`.
  - Jika `github.event_name == 'push'` dan `github.ref_type == 'branch'` serta `git tag --points-at HEAD | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$'`, set `should_run=false` (mencegah rilis ganda saat push tag bersamaan).
  - Selain kondisi di atas (termasuk push development normal ke `main` & `workflow_dispatch`), set `should_run=true` dan lanjutkan resolusi versi otomatis (`LATEST_TAG` vs `Cargo.toml`).

- [ ] **Step 2: Pasang `if: needs.prepare.outputs.should_run == 'true'` di job build & publish, serta rapikan teks statis `~582 KB`**

- Tambahkan `if: needs.prepare.outputs.should_run == 'true'` pada `build-windows`, `build-macos`, `build-linux`, dan `publish-release`.
- Pada baris tabel `WIN_PORTABLE` di `release-notes.md`, ganti `(~582 KB, ~1 MB RAM)` menjadi `($(size_of "$WIN_PORTABLE"), ~1 MB RAM)`.

- [ ] **Step 3: Verifikasi struktur YAML workflow**

Jalankan perintah validasi di PowerShell (parse YAML bila `PyYAML`/Python tersedia, plus cek konsistensi indentasi, key `tags`, `should_run`, dan `if:` pada seluruh job) dan pastikan keluar kode `0`.

---

### Task 2: Buat Skrip Lokal `release.ps1` (Cara 1 untuk Rust)

**Files:**
- Create: `release.ps1`

**Interfaces:**
- CLI entrypoint: `.\release.ps1 [patch|minor|major|vX.Y.Z]` (default `"patch"`).
- Mutates: `Cargo.toml` (`version = "X.Y.Z"`), Git commit `"chore(release): vX.Y.Z"`, Git tag `vX.Y.Z`, `git push origin <branch> --follow-tags`.

- [ ] **Step 1: Tulis tes otomatis sementara (disposable bare-repo check) untuk memverifikasi perilaku `release.ps1`**

Buat perintah verifikasi yang mengetes `release.ps1` di repositori sementara (`$env:TEMP\omnimouse_release_test` dengan bare remote + clone + `Cargo.toml` dummy + `git tag v2.0.1` lebih tinggi dari `Cargo.toml 2.0.0`):
1. Reject saat working tree kotor.
2. Reject saat input versi invalid (`abc`).
3. Reject saat remote `origin` tidak ada.
4. Sukses `patch` -> menaikkan dari `v2.0.1` ke `2.0.2` (bukan `2.0.1`), menulis `Cargo.toml`, membuat commit + tag `v2.0.2`, dan push ke bare remote.

- [ ] **Step 2: Implementasikan `release.ps1`**

Pastikan urutan langkah di `release.ps1`:
1. Cek `git status --porcelain` bersih; gagal jika masih ada perubahan belum ter-commit.
2. Cek `git remote get-url origin`; gagal dengan pesan jelas jika belum diset.
3. Jalankan `git fetch --tags --quiet`, ambil versi tertinggi antara `[package] version` di `Cargo.toml` dan tag `vX.Y.Z` terbaru, hitung versi target (`patch`, `minor`, `major`, atau semver eksplisit).
4. Cek tag `v$TargetVer` belum ada di git.
5. Perbarui baris `version = "..."` pertama di `Cargo.toml` (tanpa mengubah isi lain), `git add Cargo.toml`, `git commit -m "chore(release): v$TargetVer"`, `git tag "v$TargetVer"`, lalu `git push origin $Branch --follow-tags`.

- [ ] **Step 3: Jalankan verifikasi `release.ps1` pada temp bare repo lalu hapus temp repo**

Expected: Ke-4 skenario uji lulus semua, dan workspace asli tetap bersih tanpa perubahan tak diinginkan.

---

### Task 3: Perbarui Dokumentasi Rilis di `README.md`

**Files:**
- Modify: `README.md:52-70`

- [ ] **Step 1: Perbarui bagian `Cara Kerja Rilis Otomatis (GitHub Actions)`**

Tambahkan panduan ringkas Cara 1 (`.\release.ps1 patch`, `.\release.ps1 minor`), Cara 2 (`Run workflow` manual dengan catatan kustom), dan Cara 3 (otomatis setiap `git commit` + `git push origin main` untuk development baru).

- [ ] **Step 2: Cek `cargo test` dan `git status`**

Run: `cargo test`
Expected: `13 passed; 0 failed` (tidak ada regresi pada crate Rust).
Run: `git status -s`
Expected: Hanya file yang direncanakan yang muncul.
