# Berkontribusi

Terima kasih sudah ingin membantu Unclone.

## Ringkas

1. Fork, lalu buat branch dari `master` (`feat/...`, `fix/...`).
2. Jalankan format, lint, dan uji sebelum membuka PR.
3. Buka Pull Request dengan deskripsi yang jelas.

## Sebelum mulai

- Cari issue yang sudah ada. Untuk perubahan besar, buka issue dulu agar arahnya disepakati.
- **Keamanan data pengguna nomor satu.** Perubahan pada pemindahan file, karantina, manifest, pemulihan, atau pembuangan
  wajib disertai tes dan penjelasan risikonya. Tidak boleh ada jalur kode yang menghapus file secara permanen.
- **Jangan pernah** meng-commit kredensial (`.env`, token, kunci). Aktifkan hook: `git config core.hooksPath tools/hooks`.

## Pengaturan lokal

```
git config core.hooksPath tools/hooks
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p unclone-gui
```

Tes yang memindah atau menghapus file hanya boleh memakai folder sementara (`tempfile`).

## Gaya

- Teks UI, komentar, dan dokumentasi berbahasa Indonesia; nama identifier Rust berbahasa Inggris. Ikuti gaya berkas di sekitarnya.
- Teks UI dikumpulkan di modul teks, warna dan ukuran di modul tema; jangan menulis literal di view.
- Setiap berkas sumber baru diawali:
  ```rust
  // SPDX-License-Identifier: GPL-3.0-or-later
  // Copyright (C) <tahun> <nama>
  ```
- Pesan commit: `<tipe>: <ringkasan>` dengan tipe `feat`, `fix`, `style`, `refactor`, `docs`, `test`, atau `chore`.
- Dependensi baru harus berlisensi yang kompatibel dengan GPL-3.0.

## Lisensi kontribusi

Dengan mengirim kontribusi, Anda setuju kontribusi Anda dilisensikan di bawah **GNU GPL v3.0 atau yang lebih baru**,
sama dengan proyek ini.
