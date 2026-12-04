// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

mod common;

use common::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use unclone_core::model::SkipReason;
use unclone_core::scan::{scan, ScanError, ScanEvent};

#[test]
fn identical_files_with_different_names_form_a_group() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "foto.jpg", &bytes(5000, 1));
    write(d.path(), "sub/IMG-2.jpg", &bytes(5000, 1));
    write(d.path(), "lain.jpg", &bytes(5000, 2));
    let r = run(&options(d.path()));
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.groups[0].files.len(), 2);
    assert_eq!(r.scanned_count, 3);
    assert_eq!(r.potential_saving(), 5000);
}

#[test]
fn same_size_different_last_byte() {
    for len in [5000, 100_000] {
        let d = tempfile::tempdir().unwrap();
        let mut data = bytes(len, 1);
        write(d.path(), "a", &data);
        data[len - 1] ^= 1;
        write(d.path(), "b", &data);
        assert!(run(&options(d.path())).groups.is_empty(), "{len}");
    }
}

#[test]
fn same_size_different_middle_is_caught_by_full_hash() {
    let d = tempfile::tempdir().unwrap();
    let mut data = bytes(3 * 1024 * 1024, 1);
    write(d.path(), "a", &data);
    write(d.path(), "c", &data);
    data[1_500_000] ^= 1;
    write(d.path(), "b", &data);
    let r = run(&options(d.path()));
    assert_eq!(names(&r), vec![vec!["a".to_string(), "c".to_string()]]);
}

#[test]
fn boundary_sizes_around_sample_limit() {
    for len in [32 * 1024 - 1, 32 * 1024, 32 * 1024 + 1] {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "a", &bytes(len, 3));
        write(d.path(), "b", &bytes(len, 3));
        let r = run(&options(d.path()));
        assert_eq!(r.groups.len(), 1, "{len}");
        assert_eq!(
            r.groups[0].hash,
            *blake3::hash(&bytes(len, 3)).as_bytes(),
            "{len}"
        );
    }
}

#[test]
fn hardlinks_are_not_duplicates() {
    let d = tempfile::tempdir().unwrap();
    let a = write(d.path(), "a", &bytes(4000, 1));
    std::fs::hard_link(&a, d.path().join("b")).unwrap();
    assert!(run(&options(d.path())).groups.is_empty());
    // Ditambah salinan asli: hanya satu perwakilan hardlink yang dihitung.
    write(d.path(), "c", &bytes(4000, 1));
    let r = run(&options(d.path()));
    assert_eq!(names(&r), vec![vec!["a".to_string(), "c".to_string()]]);
}

#[cfg(unix)]
fn link_dir(target: &std::path::Path, link: &std::path::Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// Junction tidak memerlukan hak administrator.
#[cfg(windows)]
fn link_dir(target: &std::path::Path, link: &std::path::Path) {
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn links_are_not_followed_and_link_roots_are_rejected() {
    let d = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    write(outside.path(), "luar.bin", &bytes(3000, 1));
    write(d.path(), "dalam.bin", &bytes(3000, 1));
    let link = d.path().join("pintasan");
    link_dir(outside.path(), &link);
    #[cfg(unix)]
    std::os::unix::fs::symlink(d.path().join("dalam.bin"), d.path().join("tautan.bin")).unwrap();
    let r = run(&options(d.path()));
    assert!(r.groups.is_empty(), "{:?}", names(&r));
    assert_eq!(r.scanned_count, 1);
    assert_eq!(
        unclone_core::safety::validate_root(&link),
        Err(unclone_core::safety::RootError::Link)
    );
}

#[test]
fn empty_and_small_files_are_skipped() {
    let d = tempfile::tempdir().unwrap();
    for n in ["a", "b"] {
        write(d.path(), &format!("kosong-{n}"), b"");
        write(d.path(), &format!("kecil-{n}"), &bytes(100, 1));
    }
    let mut o = options(d.path());
    o.min_size = 0;
    assert_eq!(run(&o).scanned_count, 2, "file 0 byte selalu dilewati");
    o.min_size = 1024;
    assert_eq!(run(&o).scanned_count, 0);
}

#[test]
fn unicode_names_and_spaces() {
    let d = tempfile::tempdir().unwrap();
    for n in [
        "skripsi_é.docx",
        "ファイル.txt",
        "nama dengan spasi.txt",
        "emoji 🎉.txt",
    ] {
        write(d.path(), n, &bytes(2000, 9));
    }
    let r = run(&options(d.path()));
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.groups[0].files.len(), 4);
}

#[test]
fn very_long_paths() {
    let d = tempfile::tempdir().unwrap();
    let deep = ["folder-dengan-nama-yang-cukup-panjang"; 9].join("/");
    let a = write(d.path(), &format!("{deep}/a.bin"), &bytes(40_000, 4));
    write(d.path(), &format!("{deep}/b.bin"), &bytes(40_000, 4));
    assert!(a.as_os_str().len() > 300);
    let r = run(&options(d.path()));
    assert_eq!(r.groups.len(), 1);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
}

#[test]
fn overlapping_roots_count_files_once() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "sub/a", &bytes(2000, 1));
    let mut o = options(d.path());
    o.roots.push(d.path().join("sub"));
    o.roots.push(d.path().to_path_buf());
    let r = run(&o);
    assert_eq!(r.scanned_count, 1);
    assert!(r.groups.is_empty());
}

#[test]
fn special_hidden_and_pattern_folders() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "asli.bin", &bytes(2000, 1));
    for folder in [
        "$RECYCLE.BIN",
        "Unclone Karantina",
        "System Volume Information",
        ".Trash-1000",
        "node_modules",
        ".rahasia",
    ] {
        write(d.path(), &format!("{folder}/salinan.bin"), &bytes(2000, 1));
    }
    write(d.path(), ".tersembunyi.bin", &bytes(2000, 1));
    let mut o = options(d.path());
    assert_eq!(run(&o).scanned_count, 1);
    o.include_hidden = true;
    o.skip_patterns.clear();
    // node_modules, .rahasia, dan file tersembunyi ikut; folder khusus tetap dilewati.
    assert_eq!(run(&o).scanned_count, 4);
    o.excluded.push(d.path().join("node_modules"));
    assert_eq!(run(&o).scanned_count, 3);
}

#[test]
fn cancelled_scan_returns_no_partial_result() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..50 {
        write(d.path(), &format!("f{i}"), &bytes(2000, 1));
    }
    let r = scan(&options(d.path()), &|_| {}, &AtomicBool::new(true));
    assert!(matches!(r, Err(ScanError::Cancelled)));
    // Dibatalkan di tengah, dari dalam event.
    let cancel = AtomicBool::new(false);
    let r = scan(
        &options(d.path()),
        &|e| {
            if matches!(
                e,
                ScanEvent::Phase {
                    phase: unclone_core::scan::Phase::Sample,
                    ..
                }
            ) {
                cancel.store(true, Ordering::Relaxed);
            }
        },
        &cancel,
    );
    assert!(matches!(r, Err(ScanError::Cancelled)));
}

#[cfg(unix)]
#[test]
fn unreadable_file_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let a = write(d.path(), "a", &bytes(2000, 1));
    write(d.path(), "b", &bytes(2000, 1));
    write(d.path(), "c", &bytes(2000, 1));
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(&a).is_ok() {
        return; // dijalankan sebagai root
    }
    let r = run(&options(d.path()));
    assert_eq!(r.groups[0].files.len(), 2);
    assert_eq!(r.skipped.len(), 1);
    assert_eq!(r.skipped[0].reason, SkipReason::PermissionDenied);
}

#[cfg(windows)]
#[test]
fn locked_file_is_reported() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = tempfile::tempdir().unwrap();
    let a = write(d.path(), "a", &bytes(2000, 1));
    write(d.path(), "b", &bytes(2000, 1));
    write(d.path(), "c", &bytes(2000, 1));
    let _lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&a)
        .unwrap();
    let r = run(&options(d.path()));
    assert_eq!(r.groups[0].files.len(), 2);
    assert_eq!(r.skipped.len(), 1);
    assert_eq!(r.skipped[0].reason, SkipReason::InUse);
}

#[test]
fn groups_are_sorted_by_potential_saving_and_deterministic() {
    let d = tempfile::tempdir().unwrap();
    for n in 0..2 {
        write(d.path(), &format!("kecil{n}"), &bytes(1000, 1));
    }
    for n in 0..2 {
        write(d.path(), &format!("besar{n}"), &bytes(90_000, 2));
    }
    for n in 0..4 {
        write(d.path(), &format!("sedang{n}"), &bytes(40_000, 3));
    }
    let mut o = options(d.path());
    let r = run(&o);
    let savings: Vec<u64> = r.groups.iter().map(|g| g.potential_saving()).collect();
    assert_eq!(savings, vec![120_000, 90_000, 1000]);
    o.hdd_mode = true;
    assert_eq!(names(&run(&o)), names(&r));
}

#[test]
fn progress_is_throttled_and_phases_are_ordered() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..600 {
        write(d.path(), &format!("f{i}"), &bytes(2000, (i % 3) as u8));
    }
    let events = Mutex::new(Vec::new());
    let clock = Instant::now();
    scan(
        &options(d.path()),
        &|e| events.lock().unwrap().push(e),
        &AtomicBool::new(false),
    )
    .unwrap();
    let elapsed = clock.elapsed();
    let events = events.into_inner().unwrap();
    let progress = events
        .iter()
        .filter(|e| matches!(e, ScanEvent::Progress { .. }))
        .count();
    let max = elapsed.as_millis() / Duration::from_millis(50).as_millis() + 2;
    assert!(progress as u128 <= max, "{progress} > {max}");
    let phases: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            ScanEvent::PhaseDone { phase, count } => Some((*phase, *count)),
            _ => None,
        })
        .collect();
    use unclone_core::scan::Phase::*;
    assert_eq!(
        phases,
        vec![(Collect, 600), (Size, 600), (Sample, 600), (Full, 0)]
    );
}

/// Uji performa manual:
/// `UNCLONE_PERF_FILES=100000 cargo test --release -p unclone-core --test scan -- --ignored --nocapture`
/// `UNCLONE_PERF_SCALE` memperbesar ukuran file, `UNCLONE_PERF_DIR` memilih drive uji.
#[test]
#[ignore = "uji performa manual"]
fn performance() {
    let n: usize = std::env::var("UNCLONE_PERF_FILES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000);
    let scale: usize = std::env::var("UNCLONE_PERF_SCALE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let base = std::env::var_os("UNCLONE_PERF_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let d = tempfile::tempdir_in(base).unwrap();
    let clock = Instant::now();
    let mut written = 0u64;
    for i in 0..n {
        // 1 dari 10 file punya kembaran; ukuran 1–64 KiB, ditambah beberapa file besar.
        let seed = if i % 10 == 1 { i - 1 } else { i };
        let len = if seed % 2000 == 0 {
            4 * 1024 * 1024
        } else {
            (1024 + (seed * 37) % 60_000) * scale
        };
        let mut data = bytes(len, 0);
        data[..8].copy_from_slice(&(seed as u64).to_le_bytes());
        written += data.len() as u64;
        write(d.path(), &format!("{}/{i}.bin", i / 500), &data);
    }
    println!(
        "membuat {n} file ({}): {:?}",
        unclone_core::format::size(written),
        clock.elapsed()
    );
    for run_no in 1..=2 {
        let marks = Mutex::new(Vec::new());
        let clock = Instant::now();
        let r = scan(
            &options(d.path()),
            &|e| {
                if let ScanEvent::PhaseDone { phase, count } = e {
                    marks.lock().unwrap().push((phase, count, clock.elapsed()));
                }
            },
            &AtomicBool::new(false),
        )
        .unwrap();
        println!("pindai ke-{run_no}: {:?}", clock.elapsed());
        for m in marks.into_inner().unwrap() {
            println!("  {:?} {} selesai pada {:?}", m.0, m.1, m.2);
        }
        println!("  {} grup, {} dilewati", r.groups.len(), r.skipped.len());
        assert_eq!(r.scanned_count, n as u64);
    }
    // Waktu tanggap pembatalan.
    let cancel = AtomicBool::new(false);
    let mut asked = None;
    std::thread::scope(|s| {
        let h = s.spawn(|| scan(&options(d.path()), &|_| {}, &cancel));
        std::thread::sleep(Duration::from_millis(400));
        let t = Instant::now();
        cancel.store(true, Ordering::Relaxed);
        let _ = h.join();
        asked = Some(t.elapsed());
    });
    println!("pembatalan ditanggapi dalam {:?}", asked.unwrap());
}
