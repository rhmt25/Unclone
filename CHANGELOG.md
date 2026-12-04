# Catatan Perubahan

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/); versi mengikuti
[Semantic Versioning](https://semver.org/lang/id/) dan `version` di `Cargo.toml`.

## [Belum dirilis]

## [1.0.0]

Rilis pertama.

### Ditambahkan
- Pemindaian duplikat persis: kelompok ukuran, hash sampel, dan hash penuh BLAKE3; hardlink digabung, symlink dan
  junction tidak diikuti; folder sistem ditolak; file yang hanya ada di cloud dilewati (Windows).
- Hasil per grup dengan checklist, pemilihan otomatis file yang disimpan, folder prioritas, pencarian, saring, urut,
  dan aksi massal. Setiap grup selalu menyisakan minimal satu file.
- Laporan Markdown: pratinjau, salin, dan simpan.
- Karantina dengan manifest per sesi, pemeriksaan ulang sebelum memindah, verifikasi salinan antar drive, dan
  perapian setelah aplikasi tertutup paksa.
- Riwayat: pulihkan sebagian atau semua tanpa menimpa, dan buang ke Tempat Sampah sistem.
- Pengaturan tersimpan, tema terang dan gelap, pintasan keyboard.
- Paket Windows (`.msi`, `.zip`), macOS universal (`.dmg`), dan Linux (`.AppImage`, `.tar.gz`).
- Lisensi GNU GPL v3.0 atau yang lebih baru.
