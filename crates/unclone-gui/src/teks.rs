// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Semua teks antarmuka. Tombol memakai kata kerja; angka selalu nyata.

use std::path::Path;
use unclone_core::format::{number, size};
use unclone_core::listing::{Category, SortBy};
use unclone_core::scan::Phase;
use unclone_core::settings::ThemeChoice;

pub const APP: &str = "Unclone";
pub const NAV_SCAN: &str = "Pindai";
pub const NAV_HISTORY: &str = "Riwayat";
pub const NAV_SETTINGS: &str = "Pengaturan";
pub const BACK: &str = "Kembali";
pub const CLOSE: &str = "Tutup";

pub const ALREADY_RUNNING: &str =
    "Unclone sudah terbuka. Pakai jendela yang ada, atau tutup dulu sebelum membuka lagi.";

pub fn startup_failed(e: &str) -> String {
    format!("Unclone tidak bisa dibuka. {e}")
}

// Pilih folder
pub const FOLDERS_TITLE: &str = "Folder yang dipindai";
pub const NO_FOLDERS: &str = "Belum ada folder. Tambahkan folder atau seret ke jendela ini.";
pub const ADD_FOLDER: &str = "Tambah folder…";
pub const DROP_HINT: &str = "atau seret folder ke sini";
pub const PRIORITY: &str = "Prioritas";
pub const PRIORITY_HINT: &str = "File di folder prioritas dipilih sebagai file yang disimpan";
pub const REMOVE: &str = "Hapus";
pub const REMOVE_HINT: &str = "Keluarkan folder dari daftar (isi folder tidak disentuh)";
pub const SCAN_OPTIONS: &str = "Opsi pindai";
pub const MIN_SIZE_KB: &str = "Ukuran minimum (KB)";
pub const INCLUDE_HIDDEN: &str = "Sertakan file tersembunyi";
pub const SKIP_PATTERNS: &str = "Folder yang dilewati (pisahkan dengan koma)";
pub const HDD_MODE: &str = "Mode disk lambat / HDD (baca satu file sekaligus)";
pub const START_SCAN: &str = "Mulai pindai";

pub fn options_summary(min: u64, folders: usize, hidden: bool, hdd: bool) -> String {
    let mut s = format!("ukuran min {} · {folders} folder dilewati", size(min));
    if hidden {
        s.push_str(" · file tersembunyi ikut");
    }
    if hdd {
        s.push_str(" · mode HDD");
    }
    s
}

pub fn cannot_add(path: &Path, reason: &str) -> String {
    format!("Tidak bisa menambahkan {}. {reason}", path.display())
}

pub fn merged(child: &Path, parent: &Path) -> String {
    format!(
        "{} sudah termasuk dalam {}, jadi digabung.",
        child.display(),
        parent.display()
    )
}

pub fn already_listed(path: &Path) -> String {
    format!("{} sudah ada di daftar.", path.display())
}

// Memindai
pub const CANCEL: &str = "Batalkan";
pub const CANCELLING: &str = "Membatalkan…";

pub fn scanning_title(folders: usize) -> String {
    format!("Memindai {folders} folder")
}

pub fn phase_label(p: Phase) -> &'static str {
    match p {
        Phase::Collect => "Persiapan · Mengumpulkan file",
        Phase::Size => "Tahap 1 dari 3 · Mengelompokkan ukuran",
        Phase::Sample => "Tahap 2 dari 3 · Hash sampel",
        Phase::Full => "Tahap 3 dari 3 · Hash penuh",
    }
}

pub fn phase_done(p: Phase, count: u64) -> String {
    let n = number(count);
    match p {
        Phase::Collect => format!("Selesai: mengumpulkan file · {n} file"),
        Phase::Size => format!("Selesai: mengelompokkan ukuran · {n} kandidat"),
        Phase::Sample => format!("Selesai: hash sampel · {n} diperiksa"),
        Phase::Full => format!("Selesai: hash penuh · {n} file"),
    }
}

pub fn collecting(files: u64, bytes: u64) -> String {
    format!("{} file · {}", number(files), size(bytes))
}

pub fn progress_line(files: u64, total: u64, bytes: u64, total_bytes: u64) -> String {
    let mut s = format!("{} dari {} file", number(files), number(total));
    if total_bytes > 0 {
        s.push_str(&format!(" · {} dari {}", size(bytes), size(total_bytes)));
    }
    s
}

pub const SCAN_FAILED: &str = "Pemindaian gagal";

// Hasil
pub fn summary(scanned: u64, groups: usize, saving: u64) -> String {
    format!(
        "{} file dipindai · {} grup duplikat · bisa hemat {}",
        number(scanned),
        number(groups as u64),
        size(saving)
    )
}

pub fn skipped_link(n: usize) -> String {
    format!("{} dilewati", number(n as u64))
}

pub const SKIPPED_TITLE: &str = "File yang dilewati";

pub fn no_duplicates(scanned: u64) -> String {
    format!(
        "Tidak ada duplikat di {} file yang dipindai.",
        number(scanned)
    )
}

pub const SCAN_OTHER: &str = "Pindai folder lain";
pub const NEW_SCAN: &str = "Pindai baru";
pub const SEARCH_HINT: &str = "Cari nama atau path…";
pub const KIND: &str = "Jenis";
pub const SORT: &str = "Urut";
pub const ALL_KINDS: &str = "Semua";
pub const MIN_GROUP_MB: &str = "Min. MB";
pub const SELECT_MENU: &str = "Pilih";
pub const CHECK_ALL: &str = "Centang semua (kecuali yang disimpan)";
pub const UNCHECK_ALL: &str = "Hapus semua centang";
pub const KEEP_NEWEST: &str = "Simpan yang terbaru di setiap grup";
pub const KEEP_OLDEST: &str = "Simpan yang terlama di setiap grup";
pub const NO_MATCH: &str = "Tidak ada grup yang cocok dengan pencarian atau saringan.";
pub const KEEP: &str = "Simpan";
pub const COL_NAME: &str = "Nama";
pub const COL_FOLDER: &str = "Folder";
pub const COL_SIZE: &str = "Ukuran";
pub const COL_DATE: &str = "Diubah";
pub const COL_MOVE: &str = "Pindahkan";
pub const KEEP_HINT: &str = "File ini disimpan dan tidak akan dipindahkan";
pub const MAKE_KEEP_HINT: &str = "Jadikan file ini yang disimpan (K)";
pub const CHECK_HINT: &str = "Pindahkan file ini ke karantina (Spasi)";
pub const EXPAND_HINT: &str = "Buka atau lipat grup (← →)";

pub fn category(c: Category) -> &'static str {
    match c {
        Category::Image => "Gambar",
        Category::Video => "Video",
        Category::Audio => "Audio",
        Category::Document => "Dokumen",
        Category::Archive => "Arsip",
        Category::Other => "Lainnya",
    }
}

pub fn sort_by(s: SortBy) -> &'static str {
    match s {
        SortBy::Saving => "Potensi hemat",
        SortBy::Size => "Ukuran",
        SortBy::Count => "Jumlah file",
    }
}

pub fn group_title(index: usize, files: usize) -> String {
    format!("Grup {} · {} file", number(index as u64), files)
}

pub fn group_sizes(each: u64, saving: u64) -> String {
    format!("{} per file · hemat {}", size(each), size(saving))
}

pub const TAB_DETAIL: &str = "Detail";
pub const TAB_REPORT: &str = "Laporan";
pub const NO_ROW: &str = "Pilih satu baris untuk melihat detailnya.";
pub const HASH: &str = "BLAKE3";
pub const OPEN_FILE: &str = "Buka file";
pub const SHOW_IN_FOLDER: &str = "Tampilkan di folder";
pub const COPY_HASH: &str = "Salin hash";
pub const COPY_REPORT: &str = "Salin laporan";
pub const REPORT_COPIED: &str = "Laporan disalin ke clipboard.";
pub const SAVE_REPORT: &str = "Simpan laporan…";
pub const QUARANTINE: &str = "Pindahkan ke karantina…";
pub const MARKDOWN: &str = "Markdown";

pub fn chosen(count: u64, bytes: u64) -> String {
    format!("{} file dipilih · {}", number(count), size(bytes))
}

pub fn report_saved(path: &Path) -> String {
    format!("Laporan disimpan ke {}.", path.display())
}

pub fn report_failed(path: &Path, e: &str) -> String {
    format!(
        "Tidak bisa menyimpan laporan ke {}. {e}. Pilih lokasi lain.",
        path.display()
    )
}

pub fn open_failed(path: &Path, e: &str) -> String {
    format!("Tidak bisa membuka {}. {e}", path.display())
}

// Konfirmasi
pub fn confirm_title(count: u64) -> String {
    format!("Pindahkan {} file ke karantina?", number(count))
}

pub fn confirm_body(bytes: u64) -> String {
    format!(
        "Total {}. File bisa dipulihkan kapan saja dari Riwayat.",
        size(bytes)
    )
}

pub const DESTINATION: &str = "Tujuan";

pub fn destination_count(n: u64) -> String {
    format!("{} file", number(n))
}

pub fn cross_volume(n: u64) -> String {
    format!(
        "Perhatian: {} file berada di drive lain dari tujuan, sehingga disalin, diperiksa, lalu \
         dihapus dari asalnya. Ini lebih lambat.",
        number(n)
    )
}

pub fn confirm_move(count: u64) -> String {
    format!("Pindahkan {} file", number(count))
}

// Karantina berjalan dan selesai
pub const MOVING_TITLE: &str = "Memindahkan ke karantina";
pub const STOP: &str = "Hentikan";
pub const STOPPING: &str = "Menghentikan setelah file ini…";
pub const CLOSE_TITLE: &str = "Karantina sedang berjalan";
pub const CLOSE_BODY: &str =
    "Bila ditutup sekarang, pemindahan dihentikan setelah file yang sedang diproses. File yang \
     sudah dipindah tetap bisa dipulihkan dari Riwayat.";
pub const KEEP_RUNNING: &str = "Lanjutkan pemindahan";
pub const STOP_AND_CLOSE: &str = "Hentikan lalu tutup";
pub const DONE_TITLE: &str = "Karantina selesai";
pub const DONE_STOPPED: &str = "Pemindahan dihentikan";
pub const OPEN_QUARANTINE: &str = "Buka folder karantina";
pub const SEE_HISTORY: &str = "Lihat riwayat";
pub const BACK_TO_RESULTS: &str = "Kembali ke hasil";

pub fn done_moved(count: u64, bytes: u64) -> String {
    format!(
        "{} file ({}) dipindahkan ke karantina.",
        number(count),
        size(bytes)
    )
}

pub fn done_skipped(n: usize) -> String {
    format!("{} file dilewati:", number(n as u64))
}

pub const QUARANTINE_FAILED: &str = "Karantina gagal";

// Riwayat
pub const HISTORY_TITLE: &str = "Riwayat karantina";
pub const HISTORY_EMPTY: &str =
    "Belum ada sesi karantina. File yang Anda pindahkan akan tercatat di sini.";
pub const HISTORY_PICK: &str = "Pilih sesi di kiri untuk melihat isinya.";
pub const REFRESH: &str = "Muat ulang";
pub const STATUS_ACTIVE: &str = "aktif";
pub const STATUS_PARTLY: &str = "sebagian dipulihkan";
pub const STATUS_DONE: &str = "selesai";
pub const STATUS_UNAVAILABLE: &str = "tidak tersedia";
pub const RESTORE_SELECTED: &str = "Pulihkan terpilih";
pub const RESTORE_ALL: &str = "Pulihkan semua";
pub const TRASH: &str = "Buang ke Tempat Sampah…";
pub const TRASH_CONFIRM_TITLE: &str = "Buang isi sesi ke Tempat Sampah?";
pub const ENTRY_RESTORED: &str = "dipulihkan";
pub const ENTRY_TRASHED: &str = "dibuang";
pub const ENTRY_PENDING: &str = "belum pasti";
pub const WORKING: &str = "Sedang bekerja…";

/// Nama aksesibilitas kotak centang satu entri.
pub fn pick_entry(path: &str) -> String {
    format!("Pilih {path}")
}

pub fn session_line(count: u64, bytes: u64, status: &str) -> String {
    format!("{} file · {} · {status}", number(count), size(bytes))
}

pub fn unavailable(dir: &Path, e: &str) -> String {
    format!(
        "Folder {} tidak bisa dibaca ({e}). Bila ada di flashdisk atau drive jaringan, pasang \
         kembali lalu tekan Muat ulang.",
        dir.display()
    )
}

pub fn trash_body(count: u64, bytes: u64) -> String {
    format!(
        "{} file ({}) akan masuk Tempat Sampah sistem. Setelah itu pemulihan hanya bisa lewat \
         Tempat Sampah, bukan dari Unclone.",
        number(count),
        size(bytes)
    )
}

pub fn trash_button(count: u64) -> String {
    format!("Buang {} file", number(count))
}

pub fn trashed(count: u64) -> String {
    format!("{} file dipindahkan ke Tempat Sampah.", number(count))
}

pub fn trash_failed(e: &str) -> String {
    format!("Tidak bisa membuang ke Tempat Sampah. {e}. File tetap ada di karantina.")
}

pub fn restored(n: usize) -> String {
    format!("{} file dipulihkan.", number(n as u64))
}

pub fn restored_renamed(original: &Path, now: &Path) -> String {
    format!(
        "{} sudah terisi file lain; dipulihkan sebagai {}.",
        original.display(),
        now.file_name().unwrap_or_default().to_string_lossy()
    )
}

pub fn restore_failed(path: &Path, reason: &str) -> String {
    format!("Tidak bisa memulihkan {}: {reason}.", path.display())
}

pub fn history_error(e: &str) -> String {
    format!("Riwayat tidak bisa dibaca. {e}")
}

pub fn recovered(completed: u64, reverted: u64, missing: u64) -> String {
    format!(
        "Pemindahan yang terputus dirapikan: {completed} sudah di karantina, {reverted} tetap di \
         tempat asal, {missing} tidak ditemukan."
    )
}

// Pengaturan
pub const SETTINGS_TITLE: &str = "Pengaturan";
pub const QUARANTINE_LOCATION: &str = "Lokasi karantina";
pub const QUARANTINE_LOCATION_HELP: &str =
    "Bawaan: folder \"Unclone Karantina\" di drive yang sama dengan file, agar pemindahan cepat.";
pub const DEFAULT_LOCATION: &str = "Lokasi bawaan per drive";
pub const CHANGE: &str = "Ubah…";
pub const USE_DEFAULT_LOCATION: &str = "Pakai lokasi bawaan";
pub const SCAN_DEFAULTS: &str = "Bawaan pindai";
pub const MIN_SIZE_HELP: &str = "File yang lebih kecil dari ini tidak diperiksa.";
pub const SKIP_HELP: &str = "Nama folder yang tidak dimasuki saat memindai.";
pub const HIDDEN_HELP: &str = "File dan folder tersembunyi ikut diperiksa.";
pub const SKIP_CLOUD: &str = "Lewati file yang hanya ada di cloud";
pub const SKIP_CLOUD_HELP: &str =
    "Mencegah OneDrive atau layanan serupa mengunduh file saat dipindai (terdeteksi di Windows).";
pub const HDD_HELP: &str = "Lebih cepat di hard disk putar; lebih lambat di SSD.";
pub const THEME: &str = "Tema";
pub const RESET: &str = "Kembalikan ke default";
pub const ABOUT: &str = "Tentang";
pub const SOURCE: &str = "Kode sumber";
pub const LICENSE_LINE: &str =
    "Perangkat lunak bebas di bawah GNU GPL versi 3 atau yang lebih baru, tanpa jaminan apa pun.";
pub const FONTS_LINE: &str = "Font Inter dan JetBrains Mono berlisensi SIL Open Font License 1.1.";

pub fn version(v: &str) -> String {
    format!("Unclone {v}")
}

pub fn theme_choice(t: ThemeChoice) -> &'static str {
    match t {
        ThemeChoice::System => "Ikuti sistem",
        ThemeChoice::Light => "Terang",
        ThemeChoice::Dark => "Gelap",
    }
}

pub fn settings_save_failed(e: &str) -> String {
    format!("Pengaturan tidak bisa disimpan. {e}")
}

pub fn settings_corrupt(e: &str) -> String {
    format!("Berkas pengaturan rusak, jadi nilai bawaan dipakai. Rincian: {e}")
}
