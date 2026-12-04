// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

use proptest::prelude::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use unclone_core::model::{DuplicateGroup, FileEntry, FileId, GroupId, ScanResult};
use unclone_core::select::{choose_keep, is_copy_name, Selection};

/// Hasil buatan: tiap grup berisi pasangan (path, umur dalam detik).
fn result(groups: &[Vec<(&str, u64)>]) -> ScanResult {
    let mut files = Vec::new();
    let mut out = Vec::new();
    for (g, members) in groups.iter().enumerate() {
        let mut ids = Vec::new();
        for (path, time) in members {
            let id = FileId(files.len());
            files.push(FileEntry {
                id,
                group: GroupId(g),
                path: PathBuf::from(path),
                size: 100 * (g as u64 + 1),
                modified: SystemTime::UNIX_EPOCH + Duration::from_secs(*time),
            });
            ids.push(id);
        }
        out.push(DuplicateGroup {
            id: GroupId(g),
            size: 100 * (g as u64 + 1),
            hash: [g as u8; 32],
            files: ids,
        });
    }
    ScanResult {
        roots: vec![PathBuf::from("/d")],
        files,
        groups: out,
        skipped: Vec::new(),
        scanned_count: 0,
        started: SystemTime::UNIX_EPOCH,
        duration: Duration::ZERO,
    }
}

fn kept(r: &ScanResult, priority: Option<&str>) -> PathBuf {
    r.file(choose_keep(r, GroupId(0), priority.map(Path::new)))
        .path
        .clone()
}

#[test]
fn copy_names() {
    for yes in [
        "foto (1).jpg",
        "foto (99).jpg",
        "Dokumen - Copy.docx",
        "Dokumen - SALINAN.docx",
        "Copy of data.xlsx",
        "Salinan dari data.xlsx",
        "data copy.txt",
        "data Copy 2.txt",
        "VID-20261102-WA0004.mp4",
    ] {
        assert!(is_copy_name(Path::new(yes)), "{yes}");
    }
    for no in [
        "foto.jpg",
        "laporan (2026).pdf",
        "foto (0).jpg",
        "copyright.txt",
        "data copyright.txt",
        "x-water.txt",
        "(1)/foto.jpg",
    ] {
        assert!(!is_copy_name(Path::new(no)), "{no}");
    }
}

#[test]
fn keep_rules_in_order() {
    // 1. folder prioritas mengalahkan semuanya
    let r = result(&[vec![("/d/a.jpg", 1), ("/d/x/y/z/a (1).jpg", 9)]]);
    assert_eq!(kept(&r, Some("/d/x")), PathBuf::from("/d/x/y/z/a (1).jpg"));
    // 2. bukan salinan mengalahkan path dangkal
    let r = result(&[vec![("/d/a (1).jpg", 1), ("/d/x/y/a.jpg", 9)]]);
    assert_eq!(kept(&r, None), PathBuf::from("/d/x/y/a.jpg"));
    // 3. path paling dangkal mengalahkan umur
    let r = result(&[vec![("/d/x/a.jpg", 1), ("/d/b.jpg", 9)]]);
    assert_eq!(kept(&r, None), PathBuf::from("/d/b.jpg"));
    // 4. paling lama
    let r = result(&[vec![("/d/a.jpg", 9), ("/d/b.jpg", 1)]]);
    assert_eq!(kept(&r, None), PathBuf::from("/d/b.jpg"));
    // 5. alfabetis, tidak bergantung urutan masukan
    for r in [
        result(&[vec![("/d/b.jpg", 1), ("/d/a.jpg", 1)]]),
        result(&[vec![("/d/a.jpg", 1), ("/d/b.jpg", 1)]]),
    ] {
        assert_eq!(kept(&r, None), PathBuf::from("/d/a.jpg"));
    }
}

fn sample() -> ScanResult {
    result(&[
        vec![("/d/a", 1), ("/d/x/a", 5), ("/d/x/y/a", 3)],
        vec![("/d/b", 7), ("/d/x/b", 2)],
    ])
}

#[test]
fn default_selection_and_bulk_actions() {
    let r = sample();
    let mut s = Selection::new(&r, None);
    assert_eq!(s.totals(&r), (3, 100 + 100 + 200));
    assert!(s.toggle(&r, s.keep_of(GroupId(0)).unwrap()).is_err());
    s.clear();
    assert_eq!(s.totals(&r), (0, 0));
    s.keep_newest(&r);
    assert_eq!(s.keep_of(GroupId(0)), Some(FileId(1)));
    assert_eq!(s.keep_of(GroupId(1)), Some(FileId(3)));
    s.keep_oldest(&r);
    assert_eq!(s.keep_of(GroupId(0)), Some(FileId(0)));
    assert_eq!(s.keep_of(GroupId(1)), Some(FileId(4)));
    s.validate(&r).unwrap();
}

#[test]
fn changing_keep_unchecks_new_and_frees_old() {
    let r = sample();
    let mut s = Selection::new(&r, None);
    let old = s.keep_of(GroupId(0)).unwrap();
    assert!(s.is_checked(FileId(1)));
    s.set_keep(&r, GroupId(0), FileId(1)).unwrap();
    assert!(!s.is_checked(FileId(1)));
    assert!(!s.is_checked(old));
    assert!(s.toggle(&r, old).unwrap());
    assert!(s.set_keep(&r, GroupId(0), FileId(3)).is_err());
}

#[test]
fn remap_after_removal() {
    let r = sample();
    let mut s = Selection::new(&r, None);
    s.toggle(&r, FileId(2)).unwrap();
    let removed = [FileId(1), FileId(4)].into_iter().collect();
    let (new, map) = r.without(&removed);
    let s2 = s.remap(&new, &map, None);
    s2.validate(&new).unwrap();
    assert_eq!(new.groups.len(), 1);
    assert_eq!(new.files.len(), 2);
    assert_eq!(s2.totals(&new), (0, 0));
}

#[derive(Debug, Clone)]
enum Op {
    Toggle(usize),
    Keep(usize, usize),
    All,
    Clear,
    Newest,
    Oldest,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        5 => (0..40usize).prop_map(Op::Toggle),
        4 => (0..8usize, 0..40usize).prop_map(|(g, f)| Op::Keep(g, f)),
        1 => Just(Op::All),
        1 => Just(Op::Clear),
        1 => Just(Op::Newest),
        1 => Just(Op::Oldest),
    ]
}

proptest! {
    #[test]
    fn invariant_holds_after_any_operations(
        sizes in prop::collection::vec(2..6usize, 1..7),
        ops in prop::collection::vec(op(), 0..80),
    ) {
        let owned: Vec<Vec<String>> = sizes
            .iter()
            .enumerate()
            .map(|(g, &n)| (0..n).map(|i| format!("/d/{g}/{i}")).collect())
            .collect();
        let groups: Vec<Vec<(&str, u64)>> = owned
            .iter()
            .map(|v| v.iter().enumerate().map(|(i, p)| (p.as_str(), i as u64)).collect())
            .collect();
        let r = result(&groups);
        let mut s = Selection::new(&r, None);
        for o in ops {
            match o {
                Op::Toggle(f) => { let _ = s.toggle(&r, FileId(f)); }
                Op::Keep(g, f) => { let _ = s.set_keep(&r, GroupId(g), FileId(f)); }
                Op::All => s.check_all(&r),
                Op::Clear => s.clear(),
                Op::Newest => s.keep_newest(&r),
                Op::Oldest => s.keep_oldest(&r),
            }
            prop_assert!(s.validate(&r).is_ok());
            for g in &r.groups {
                let k = s.keep_of(g.id).unwrap();
                prop_assert!(g.files.contains(&k));
                prop_assert!(!s.is_checked(k));
                prop_assert!(g.files.iter().any(|&f| !s.is_checked(f)));
            }
        }
    }
}
