// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

use chrono::{NaiveDate, NaiveDateTime};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};
use unclone_core::model::*;
use unclone_core::report::{default_file_name, generate};
use unclone_core::select::Selection;

fn when() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 4)
        .unwrap()
        .and_hms_opt(15, 30, 0)
        .unwrap()
}

fn result(groups: usize, with_skipped: bool) -> ScanResult {
    let mut files = Vec::new();
    let mut out = Vec::new();
    for g in 0..groups {
        let names = [
            format!("/data/kuliah/video{g}.mp4"),
            format!("/data/unduhan/video{g} (1).mp4"),
            format!("/data/unduhan/aneh`{g}|x.mp4"),
        ];
        let mut ids = Vec::new();
        for n in names {
            let id = FileId(files.len());
            files.push(FileEntry {
                id,
                group: GroupId(g),
                path: PathBuf::from(n),
                size: 245 * 1024 * 1024,
                modified: SystemTime::UNIX_EPOCH,
            });
            ids.push(id);
        }
        out.push(DuplicateGroup {
            id: GroupId(g),
            size: 245 * 1024 * 1024,
            hash: [0x9f; 32],
            files: ids,
        });
    }
    ScanResult {
        roots: vec![
            PathBuf::from("/data/kuliah"),
            PathBuf::from("/data/unduhan"),
        ],
        files,
        groups: out,
        skipped: if with_skipped {
            vec![Skipped {
                path: PathBuf::from("/data/arsip|lama.zip"),
                reason: SkipReason::PermissionDenied,
            }]
        } else {
            Vec::new()
        },
        scanned_count: 8412,
        started: SystemTime::UNIX_EPOCH,
        duration: Duration::ZERO,
    }
}

#[test]
fn file_name() {
    assert_eq!(
        default_file_name(when()),
        "laporan-unclone-2026-12-04-1530.md"
    );
}

#[test]
fn small_report() {
    let r = result(1, false);
    let mut s = Selection::new(&r, None);
    s.toggle(&r, FileId(2)).unwrap();
    insta::assert_snapshot!("kecil", generate(&r, &s, when(), None));
}

#[test]
fn report_with_skipped() {
    let r = result(2, true);
    let s = Selection::new(&r, None);
    insta::assert_snapshot!("dilewati", generate(&r, &s, when(), None));
}

#[test]
fn report_without_duplicates() {
    let r = result(0, false);
    let s = Selection::new(&r, None);
    insta::assert_snapshot!("kosong", generate(&r, &s, when(), None));
}

#[test]
fn preview_is_limited_but_totals_are_complete() {
    let r = result(1204, false);
    let s = Selection::new(&r, None);
    let preview = generate(&r, &s, when(), Some(200));
    assert!(preview.contains("Pratinjau menampilkan 200 dari 1.204 grup."));
    assert_eq!(preview.matches("\n## Grup ").count(), 200);
    assert!(preview.contains("**Dipilih untuk karantina:** 2.408 file"));
    let full = generate(&r, &s, when(), None);
    assert_eq!(full.matches("\n## Grup ").count(), 1204);
    assert!(!full.contains("Pratinjau"));
}

/// Isi laporan harus cocok 1:1 dengan checklist.
#[test]
fn checklist_matches_selection_exactly() {
    let r = result(30, false);
    let mut s = Selection::new(&r, None);
    for i in 0..r.files.len() {
        if i % 4 == 0 {
            let _ = s.toggle(&r, FileId(i));
        }
    }
    s.set_keep(&r, GroupId(3), FileId(11)).unwrap();
    let text = generate(&r, &s, when(), None);
    let line = |prefix: &str, f: &FileEntry| {
        let p = f.path.to_string_lossy();
        if p.contains('`') {
            format!("{prefix}`` {p} ``")
        } else {
            format!("{prefix}`{p}`")
        }
    };
    let (mut checked, mut kept) = (0, 0);
    for f in &r.files {
        let expected = if s.is_kept(&r, f.id) {
            kept += 1;
            line("- **Simpan:** ", f)
        } else if s.is_checked(f.id) {
            checked += 1;
            line("- [x] ", f)
        } else {
            line("- [ ] ", f)
        };
        assert!(text.lines().any(|l| l == expected), "{expected}");
    }
    assert_eq!(
        text.lines().filter(|l| l.starts_with("- [x] ")).count(),
        checked
    );
    assert_eq!(kept, 30);
    assert_eq!(s.totals(&r).0, checked as u64);
}
