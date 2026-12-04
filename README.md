# Unclone

[![CI](https://github.com/rhmt25/Unclone/actions/workflows/ci.yml/badge.svg)](https://github.com/rhmt25/Unclone/actions/workflows/ci.yml)

Aplikasi desktop untuk menemukan file duplikat berdasarkan **isi** (bukan nama), meninjaunya lewat checklist dan laporan Markdown, lalu memindahkannya ke **karantina** yang bisa dipulihkan. Unclone tidak pernah menghapus file Anda secara permanen.

Berjalan di Windows 10/11, macOS 12+, dan Linux (X11/Wayland). Antarmuka berbahasa Indonesia.

![Layar hasil: grup duplikat dengan checklist](docs/gambar/hasil.png)

## Fitur

- Memindai satu atau beberapa folder tanpa antarmuka macet; bisa dibatalkan kapan saja.
- Duplikat persis untuk semua jenis file.
- Hasil per grup. Setiap grup **selalu** menyisakan minimal satu file.
- Pencarian, saring menurut jenis dan ukuran, urut menurut potensi hemat.
- Laporan Markdown yang bisa disalin atau disimpan.
- Karantina dengan catatan lengkap, riwayat, dan pemulihan ke tempat asal.
- Tema terang dan gelap, seluruh aksi utama bisa lewat keyboard.

## Cara kerja

| Tahap | Yang dilakukan |
|---|---|
| Persiapan | Menjelajah folder dan mencatat ukuran tiap file |
| 1 | Mengelompokkan menurut ukuran; ukuran yang hanya dimiliki satu file langsung gugur |
| 2 | Membandingkan hash BLAKE3 dari 16 KiB awal dan 16 KiB akhir |
| 3 | Membandingkan hash BLAKE3 seluruh isi |

Hardlink (satu file dengan dua nama) tidak dianggap duplikat. Symlink dan junction tidak diikuti.

File yang **disimpan** dipilih otomatis dengan urutan: berada di folder prioritas, namanya tidak seperti salinan (`(1)`, `- Copy`, `-WA0004`, dan sejenisnya), path paling dangkal, lalu paling lama. Pilihan ini bisa diubah per grup.

## Keamanan karantina

- File dipindah ke folder `Unclone Karantina` di drive yang sama (atau lokasi pilihan Anda), dengan path asli dicerminkan.
- Sebelum memindah, Unclone memeriksa ulang bahwa file yang disimpan masih ada dan tidak berubah. Bila berubah, seluruh grup dilewati.
- Setiap pemindahan dicatat di `manifest.json` **sebelum** dilakukan. Bila aplikasi tertutup paksa, catatan dirapikan saat dibuka lagi.
- Antar drive: file disalin, salinannya diperiksa dengan BLAKE3, baru asli dihapus.
- Memindah dan memulihkan tidak pernah menimpa file yang sudah ada. Bila nama terisi, file dipulihkan sebagai `nama (dipulihkan).ext`.
- Membuang isi karantina hanya ke Tempat Sampah / Recycle Bin sistem, setelah konfirmasi.

![Dialog konfirmasi sebelum memindahkan](docs/gambar/konfirmasi.png)

## Memasang

Unduh dari halaman [Releases](https://github.com/rhmt25/Unclone/releases).

| Sistem | Berkas | Catatan |
|---|---|---|
| Windows | `.msi` atau `.zip` | Paket belum ditandatangani, jadi SmartScreen memberi peringatan. Pilih **More info → Run anyway**. |
| macOS | `.dmg` (Apple Silicon dan Intel) | Belum dinotarisasi. Seret ke Applications, lalu klik kanan → **Open** saat pertama kali. Bila macOS tetap menolak: **System Settings → Privacy & Security → Open Anyway**. |
| Linux | `.AppImage` atau `.tar.gz` | `chmod +x Unclone-*.AppImage`, lalu jalankan. |

## Pintasan keyboard

| Tombol | Aksi |
|---|---|
| `Ctrl/Cmd + O` | Tambah folder |
| `Ctrl/Cmd + Enter` | Mulai pindai |
| `Esc` | Batalkan pindai atau tutup dialog |
| `↑` `↓` | Pindah baris |
| `←` `→` | Lipat atau buka grup |
| `Spasi` | Centang atau lepas centang |
| `K` | Jadikan baris ini yang disimpan |
| `Ctrl/Cmd + F` | Cari |
| `Ctrl/Cmd + S` | Simpan laporan |
| `Ctrl/Cmd + Shift + Q` | Pindahkan ke karantina |

`Tab` dan `Shift + Tab` berpindah antar kontrol.

## Lokasi data

| | Pengaturan | Indeks sesi dan log |
|---|---|---|
| Windows | `%APPDATA%\Unclone\config` | `%LOCALAPPDATA%\Unclone\data` |
| macOS | `~/Library/Application Support/Unclone` | `~/Library/Application Support/Unclone` |
| Linux | `~/.config/unclone` | `~/.local/share/unclone` |

Variabel lingkungan `UNCLONE_DATA_DIR` memindahkan semuanya ke satu folder (misalnya untuk mode portabel). Menghapus data aplikasi tidak menghapus file di karantina.

## Batasan versi 1

- Hanya duplikat persis. Gambar atau dokumen yang "mirip" belum dideteksi.
- File yang hanya ada di cloud (OneDrive dan sejenisnya) hanya terdeteksi di Windows. Di macOS dan Linux, masukkan nama foldernya ke daftar yang dilewati bila perlu.
- Belum ada cache antar sesi; setiap pindai membaca ulang.
- File yang namanya bukan Unicode valid (mungkin terjadi di Linux) ditampilkan, tetapi tidak dipindahkan ke karantina.
- Saat memindah antar drive, isi, waktu ubah, dan izin dasar dipertahankan; atribut tambahan (xattr, NTFS alternate data stream) tidak.
- Aksara dan simbol di luar font bawaan mengandalkan font sistem; emoji tampil hitam putih.

## Membangun dari sumber

Perlu Rust 1.95 atau lebih baru. Di Linux pasang juga pustaka pengembangan `libxkbcommon`, `libwayland`, `gtk3`, dan `libxcb`.

```
cargo run --release -p unclone-gui
cargo test --workspace
```

## Berkontribusi

Lihat [CONTRIBUTING.md](CONTRIBUTING.md). Celah keamanan dilaporkan secara privat, lihat [SECURITY.md](SECURITY.md).

## Lisensi

Hak cipta (C) 2026 Rahmat Hidayat.

Program ini adalah perangkat lunak bebas: Anda dapat mendistribusikan ulang dan/atau mengubahnya di bawah ketentuan
[GNU General Public License](LICENSE) versi 3, atau (sesuai pilihan Anda) versi yang lebih baru, sebagaimana diterbitkan
oleh Free Software Foundation. Program ini didistribusikan dengan harapan akan berguna, tetapi **TANPA JAMINAN APA PUN**.

Font [Inter](https://github.com/rsms/inter) dan [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) berlisensi SIL Open Font License 1.1.

`SPDX-License-Identifier: GPL-3.0-or-later`
