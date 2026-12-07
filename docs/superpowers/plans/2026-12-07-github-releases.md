# Otomatisasi GitHub Releases OmniMouse Implementation Plan

> **Status: Completed (Historical Reference Only)** — Seluruh tugas telah diimplementasikan dan diverifikasi. Jangan mengeksekusi ulang rencana ini secara langsung; rujuk [build-and-release.yml](../../../.github/workflows/build-and-release.yml) dan [release.ps1](../../../release.ps1) sebagai sumber kebenaran saat ini.

**Spec:** [2026-12-07-github-releases-design.md](../specs/2026-12-07-github-releases-design.md) *(baca hanya jika membutuhkan rasional desain & alternatif yang ditolak).*

## Checklist Implementasi (Selesai)

### Task 1: `.github/workflows/build-and-release.yml`
- [x] **Step 1:** Menambahkan trigger `tags: ['v*']` dan output `should_run` di job `prepare` (`should_run=false` bila push branch `main` sudah memiliki tag rilis pada `HEAD`).
- [x] **Step 2:** Menambahkan kondisi `if: needs.prepare.outputs.should_run == 'true'` di `build-windows`, `build-macos`, `build-linux`, serta `publish-release`, dan memakai ukuran dinamis `$(size_of "$WIN_PORTABLE")`.
- [x] **Step 3:** Memverifikasi struktur workflow YAML dan ekspresi kondisi.

### Task 2: `release.ps1`
- [x] **Step 1:** Menyiapkan verifikasi disposable bare-repo untuk batas gagal & sukses.
- [x] **Step 2:** Mengimplementasikan `release.ps1` (`patch` / `minor` / `major` / `vX.Y.Z`) dengan validasi working tree bersih, non-detached `HEAD`, remote `origin`, sinkronisasi `Cargo.lock`, tag anotasi (`git tag -a`), dan `git push origin <branch> --follow-tags`.
- [x] **Step 3:** Menjalankan pengujian skrip rilis pada bare-repo sementara serta membersihkan folder uji.

### Task 3: Dokumentasi & Pengujian Crate
- [x] **Step 1:** Memperbarui panduan Cara 1–3 rilis otomatis pada `README.md`.
- [x] **Step 2:** Menjalankan `cargo test` dan memeriksa `git status -s` dalam keadaan bersih sebelum commit.
