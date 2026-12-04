# Unclone

Aplikasi desktop untuk menemukan file duplikat berdasarkan **isi** (bukan nama), meninjaunya lewat checklist dan laporan Markdown, lalu memindahkannya ke **karantina** yang selalu bisa dipulihkan. Unclone tidak pernah menghapus file secara permanen.

> **Status:** dalam pengembangan, belum ada rilis.

## Rencana fitur v1

- Pindai satu atau beberapa folder tanpa GUI macet; bisa dibatalkan kapan saja.
- Deteksi duplikat persis untuk semua jenis file (kelompok ukuran → hash sampel → hash penuh BLAKE3).
- Hasil per grup dengan checklist; setiap grup selalu menyisakan minimal satu file.
- Laporan Markdown yang bisa disalin atau disimpan.
- Karantina dengan manifest, riwayat, dan pemulihan; pembuangan hanya lewat Tempat Sampah sistem.
- Windows, macOS, dan Linux. Antarmuka berbahasa Indonesia.

Dibangun dengan Rust dan [egui](https://github.com/emilk/egui).

## Berkontribusi

Lihat [CONTRIBUTING.md](CONTRIBUTING.md). Celah keamanan dilaporkan secara privat, lihat [SECURITY.md](SECURITY.md).

## Lisensi

Hak cipta (C) 2026 Rahmat Hidayat.

Program ini adalah perangkat lunak bebas: Anda dapat mendistribusikan ulang dan/atau mengubahnya di bawah ketentuan
[GNU General Public License](LICENSE) versi 3, atau (sesuai pilihan Anda) versi yang lebih baru, sebagaimana diterbitkan
oleh Free Software Foundation. Program ini didistribusikan dengan harapan akan berguna, tetapi **TANPA JAMINAN APA PUN**.

`SPDX-License-Identifier: GPL-3.0-or-later`
