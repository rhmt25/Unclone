// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Pindai → pilih → karantina → pulihkan, seluruhnya di folder sementara.

mod common;

use chrono::Local;
use common::*;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use unclone_core::model::ScanResult;
use unclone_core::quarantine::fsops::Method;
use unclone_core::quarantine::manifest::{Index, Manifest, Status};
use unclone_core::quarantine::restore::{self, Recovery, SessionStatus};
use unclone_core::quarantine::{destinations, run, Config, Outcome};
use unclone_core::select::Selection;

struct Lab {
    _dir: tempfile::TempDir,
    scan_root: PathBuf,
    cfg: Config,
}

impl Lab {
    fn new(force_copy: bool) -> Lab {
        let dir = tempfile::tempdir().unwrap();
        let scan_root = dir.path().join("data");
        std::fs::create_dir_all(&scan_root).unwrap();
        let cfg = Config {
            home: dir.path().join("rumah"),
            custom_dir: None,
            data_dir: dir.path().join("aplikasi"),
            force_copy,
        };
        std::fs::create_dir_all(&cfg.home).unwrap();
        Lab {
            _dir: dir,
            scan_root,
            cfg,
        }
    }

    /// Dua grup: tiga file 100 KB dan dua file kecil.
    fn standard(force_copy: bool) -> Lab {
        let lab = Lab::new(force_copy);
        let r = &lab.scan_root;
        write(r, "skripsi/video.mp4", &bytes(100_000, 1));
        write(r, "unduhan/video (1).mp4", &bytes(100_000, 1));
        write(
            r,
            "unduhan/dalam/lagi/VID-20261102-WA0004.mp4",
            &bytes(100_000, 1),
        );
        write(r, "foto.jpg", &bytes(2000, 2));
        write(r, "unduhan/foto - Copy ファイル.jpg", &bytes(2000, 2));
        lab
    }

    fn scan(&self) -> (ScanResult, Selection) {
        let r = run_scan(&self.scan_root);
        let s = Selection::new(&r, None);
        (r, s)
    }

    fn quarantine(&self, r: &ScanResult, s: &Selection) -> Outcome {
        run(
            r,
            s,
            &self.cfg,
            Local::now(),
            &|_, _, _| {},
            &AtomicBool::new(false),
        )
        .unwrap()
    }
}

fn run_scan(root: &Path) -> ScanResult {
    common::run(&options(root))
}

/// Isi seluruh folder: path relatif → isi.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.insert(
                    p.strip_prefix(base).unwrap().to_path_buf(),
                    std::fs::read(&p).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn all_indices(m: &Manifest) -> Vec<usize> {
    (0..m.entries.len()).collect()
}

fn round_trip(force_copy: bool) {
    let lab = Lab::standard(force_copy);
    let before = snapshot(&lab.scan_root);
    let (r, s) = lab.scan();
    let plan = destinations(&r, &s, &lab.cfg);
    assert_eq!(plan.len(), 1);
    assert_eq!((plan[0].count, plan[0].bytes), (3, 202_000));
    assert!(!plan[0].base.exists());

    let out = lab.quarantine(&r, &s);
    assert_eq!(out.moved.len(), 3, "{:?}", out.skipped);
    assert_eq!(out.moved_bytes, 202_000);
    assert_eq!(out.sessions.len(), 1);
    assert_eq!(snapshot(&lab.scan_root).len(), 2);

    let session = &out.sessions[0];
    let m = Manifest::load(session).unwrap();
    assert_eq!(m.entries.len(), 3);
    for e in &m.entries {
        assert_eq!(e.status, Status::Moved);
        assert_eq!(
            e.method,
            if force_copy {
                Method::CopyVerifyDelete
            } else {
                Method::Rename
            }
        );
        let original = e.original_path().unwrap();
        assert!(!original.exists());
        let data = std::fs::read(e.stored_path(session).unwrap()).unwrap();
        assert_eq!(blake3::hash(&data).to_hex().to_string(), e.blake3);
        assert!(Path::new(&e.kept_copy).exists());
        assert!(e.stored.starts_with("files/"));
    }
    assert_eq!(
        Index::new(&lab.cfg.data_dir).sessions().unwrap(),
        out.sessions
    );

    // Sesi bertahan setelah "aplikasi dibuka ulang": dibaca lagi dari disk.
    let list = restore::list(&lab.cfg.data_dir).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].status(), SessionStatus::Active);
    assert_eq!(list[0].held(), (3, 202_000));

    // Pulihkan sebagian.
    let first = m
        .entries
        .iter()
        .position(|e| e.original.ends_with("video (1).mp4"))
        .unwrap();
    let report = restore::restore(&lab.cfg.data_dir, session, &[first], force_copy).unwrap();
    assert_eq!(report.restored.len(), 1);
    assert!(!report.restored[0].renamed());
    assert_eq!(
        restore::list(&lab.cfg.data_dir).unwrap()[0].status(),
        SessionStatus::PartlyRestored
    );

    // Folder asal dibuat ulang bila sudah hilang.
    let deep = lab.scan_root.join("unduhan").join("dalam");
    std::fs::remove_dir(deep.join("lagi")).unwrap();
    std::fs::remove_dir(&deep).unwrap();
    let m = Manifest::load(session).unwrap();
    let report =
        restore::restore(&lab.cfg.data_dir, session, &all_indices(&m), force_copy).unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(snapshot(&lab.scan_root), before);
    assert!(!session.exists(), "folder sesi dibuang setelah kosong");
    assert!(restore::list(&lab.cfg.data_dir).unwrap().is_empty());
}

#[test]
fn quarantine_and_restore_by_rename() {
    round_trip(false);
}

#[test]
fn quarantine_and_restore_by_copy_verify_delete() {
    round_trip(true);
}

#[test]
fn many_files_use_batched_manifest_and_stay_complete() {
    let lab = Lab::new(false);
    for i in 0..700 {
        write(&lab.scan_root, &format!("f{i}.bin"), &bytes(1500, 5));
    }
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    assert_eq!(out.moved.len(), 699);
    let m = Manifest::load(&out.sessions[0]).unwrap();
    assert_eq!(m.entries.len(), 699);
    assert!(m.entries.iter().all(|e| e.status == Status::Moved));
}

#[test]
fn changed_file_is_skipped() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let target = lab.scan_root.join("unduhan").join("video (1).mp4");
    std::fs::write(&target, bytes(100_000, 7)).unwrap();
    let out = lab.quarantine(&r, &s);
    assert_eq!(out.moved.len(), 2);
    assert_eq!(out.skipped.len(), 1);
    assert!(out.skipped[0].1.contains("berubah sejak dipindai"));
    assert_eq!(std::fs::read(&target).unwrap(), bytes(100_000, 7));
}

#[test]
fn touched_but_identical_file_is_still_moved() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    for f in &r.files {
        let h = std::fs::OpenOptions::new()
            .write(true)
            .open(&f.path)
            .unwrap();
        h.set_times(std::fs::FileTimes::new().set_modified(std::time::SystemTime::UNIX_EPOCH))
            .unwrap();
    }
    assert_eq!(lab.quarantine(&r, &s).moved.len(), 3);
}

fn keeper_case(damage: impl Fn(&Path)) {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let group = r.groups.iter().find(|g| g.size == 100_000).unwrap().id;
    damage(&r.file(s.keep_of(group).unwrap()).path);
    let out = lab.quarantine(&r, &s);
    assert_eq!(out.moved.len(), 1, "hanya grup foto");
    assert_eq!(out.skipped.len(), 2);
    assert!(out
        .skipped
        .iter()
        .all(|(p, why)| { why.contains("seluruh grup dilewati") && p.exists() }));
}

#[test]
fn missing_keeper_skips_whole_group() {
    keeper_case(|p| std::fs::remove_file(p).unwrap());
}

#[test]
fn changed_keeper_skips_whole_group() {
    keeper_case(|p| std::fs::write(p, bytes(100_000, 9)).unwrap());
}

#[test]
fn stop_leaves_remaining_files_in_place() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let stop = AtomicBool::new(false);
    let out = run(
        &r,
        &s,
        &lab.cfg,
        Local::now(),
        &|done, _, _| {
            if done == 0 {
                stop.store(true, Ordering::Relaxed);
            }
        },
        &stop,
    )
    .unwrap();
    assert!(out.stopped);
    assert_eq!(out.moved.len(), 1);
    let m = Manifest::load(&out.sessions[0]).unwrap();
    assert_eq!(m.entries.len(), 1);
    assert_eq!(snapshot(&lab.scan_root).len(), 4);
}

#[test]
fn unusable_destination_skips_files_without_touching_them() {
    let mut lab = Lab::standard(false);
    let blocker = write(&lab.cfg.home, "bukan-folder", b"x");
    lab.cfg.custom_dir = Some(blocker);
    let before = snapshot(&lab.scan_root);
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    assert!(out.moved.is_empty() && out.sessions.is_empty());
    assert_eq!(out.skipped.len(), 3);
    assert_eq!(snapshot(&lab.scan_root), before);
}

#[cfg(windows)]
#[test]
fn locked_file_is_skipped_with_reason() {
    use std::os::windows::fs::OpenOptionsExt;
    for force_copy in [false, true] {
        let lab = Lab::standard(force_copy);
        let (r, s) = lab.scan();
        let target = lab.scan_root.join("unduhan").join("video (1).mp4");
        // Boleh dibaca program lain, tetapi tidak boleh dihapus atau diganti nama.
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x1 | 0x2)
            .open(&target)
            .unwrap();
        let out = lab.quarantine(&r, &s);
        drop(lock);
        assert_eq!(out.moved.len(), 2, "{:?}", out.skipped);
        assert_eq!(out.skipped.len(), 1);
        assert!(target.exists());
        let m = Manifest::load(&out.sessions[0]).unwrap();
        assert_eq!(m.entries.len(), 2);
        let stored: Vec<_> = snapshot(&out.sessions[0]).into_keys().collect();
        assert_eq!(stored.len(), 3, "2 file + manifest, tanpa sisa: {stored:?}");
    }
}

#[test]
fn restore_never_overwrites() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    let session = &out.sessions[0];
    let m = Manifest::load(session).unwrap();
    let i = m
        .entries
        .iter()
        .position(|e| e.original.ends_with("video (1).mp4"))
        .unwrap();
    let original = m.entries[i].original_path().unwrap();
    std::fs::write(&original, b"file baru milik pengguna").unwrap();
    std::fs::write(
        original.with_file_name("video (1) (dipulihkan).mp4"),
        b"juga ada",
    )
    .unwrap();
    let report = restore::restore(&lab.cfg.data_dir, session, &[i], false).unwrap();
    assert_eq!(
        report.restored[0].restored_to,
        original.with_file_name("video (1) (dipulihkan 2).mp4")
    );
    assert_eq!(
        std::fs::read(&original).unwrap(),
        b"file baru milik pengguna"
    );
    assert_eq!(
        std::fs::read(&report.restored[0].restored_to).unwrap(),
        bytes(100_000, 1)
    );
}

#[test]
fn tampered_or_missing_quarantine_file_is_reported() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    let session = &out.sessions[0];
    let m = Manifest::load(session).unwrap();
    let tampered = m.entries[0].stored_path(session).unwrap();
    std::fs::write(&tampered, b"diubah").unwrap();
    std::fs::remove_file(m.entries[1].stored_path(session).unwrap()).unwrap();
    let report = restore::restore(&lab.cfg.data_dir, session, &all_indices(&m), false).unwrap();
    assert_eq!(report.restored.len(), 1);
    assert_eq!(report.failed.len(), 2);
    assert!(tampered.exists());
    assert!(!m.entries[0].original_path().unwrap().exists());
    let after = Manifest::load(session).unwrap();
    assert!(after.entries[0].note.is_some() && after.entries[1].note.is_some());
}

#[test]
fn manipulated_manifest_cannot_escape_the_session() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    let session = &out.sessions[0];
    let victim = write(&lab.cfg.home, "korban.txt", b"jangan disentuh");
    let mut m = Manifest::load(session).unwrap();
    m.entries[0].stored = "files/../../../korban.txt".into();
    m.entries[0].blake3 = blake3::hash(b"jangan disentuh").to_hex().to_string();
    m.save(session).unwrap();
    let report = restore::restore(&lab.cfg.data_dir, session, &[0], false).unwrap();
    assert_eq!(report.failed.len(), 1);
    assert!(victim.exists());
}

#[test]
fn trashing_a_session_uses_the_system_trash_hook() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    let session = out.sessions[0].clone();
    // Gagal membuang: tidak ada yang berubah.
    let failing = |_: &Path| -> Result<(), String> { Err("Tempat Sampah tidak tersedia".into()) };
    assert!(restore::trash_session(&lab.cfg.data_dir, &session, &failing).is_err());
    assert!(Manifest::load(&session)
        .unwrap()
        .entries
        .iter()
        .all(|e| e.status == Status::Moved));
    let bin = lab.cfg.home.join("tempat-sampah");
    let called = Cell::new(0);
    let fake = |p: &Path| -> Result<(), String> {
        called.set(called.get() + 1);
        std::fs::rename(p, &bin).map_err(|e| e.to_string())
    };
    assert_eq!(
        restore::trash_session(&lab.cfg.data_dir, &session, &fake).unwrap(),
        3
    );
    assert_eq!(called.get(), 1);
    assert_eq!(snapshot(&bin).len(), 3, "isi utuh di tempat sampah");
    assert!(!session.exists());
    assert!(restore::list(&lab.cfg.data_dir).unwrap().is_empty());
}

/// Uji Tempat Sampah sistem sungguhan:
/// `cargo test -p unclone-core --test quarantine -- --ignored real_system_trash`
#[test]
#[ignore = "memakai Tempat Sampah sistem"]
fn real_system_trash() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    restore::trash_session(&lab.cfg.data_dir, &out.sessions[0], &restore::system_trash).unwrap();
    assert!(!out.sessions[0].exists());
}

#[test]
fn unavailable_session_is_listed() {
    let lab = Lab::standard(false);
    let (r, s) = lab.scan();
    let out = lab.quarantine(&r, &s);
    let hidden = out.sessions[0].with_file_name("dicabut");
    std::fs::rename(&out.sessions[0], &hidden).unwrap();
    let list = restore::list(&lab.cfg.data_dir).unwrap();
    assert_eq!(list[0].status(), SessionStatus::Unavailable);
    assert!(list[0].error.is_some());
    restore::recover(&lab.cfg.data_dir).unwrap();
    assert_eq!(Index::new(&lab.cfg.data_dir).sessions().unwrap().len(), 1);
}

/// Keadaan yang tersisa bila aplikasi tertutup paksa di tiap titik pemindahan.
#[test]
fn recovery_after_crash() {
    #[derive(Clone, Copy)]
    enum Crash {
        BeforeMove,
        AfterMove,
        HalfCopy,
        CopiedNotDeleted,
        OriginalReplaced,
        BothGone,
    }
    use Crash::*;
    for crash in [
        BeforeMove,
        AfterMove,
        HalfCopy,
        CopiedNotDeleted,
        OriginalReplaced,
        BothGone,
    ] {
        let lab = Lab::standard(false);
        let (r, s) = lab.scan();
        let out = lab.quarantine(&r, &s);
        let session = &out.sessions[0];
        let mut m = Manifest::load(session).unwrap();
        let original = m.entries[0].original_path().unwrap();
        let stored = m.entries[0].stored_path(session).unwrap();
        let data = std::fs::read(&stored).unwrap();
        m.entries[0].status = Status::Pending;
        m.save(session).unwrap();
        match crash {
            BeforeMove => std::fs::rename(&stored, &original).unwrap(),
            AfterMove => {}
            HalfCopy => {
                std::fs::rename(&stored, &original).unwrap();
                let mut partial = stored.clone().into_os_string();
                partial.push(".partial");
                std::fs::write(PathBuf::from(partial), &data[..10]).unwrap();
            }
            CopiedNotDeleted => std::fs::write(&original, &data).unwrap(),
            OriginalReplaced => std::fs::write(&original, b"isi baru").unwrap(),
            BothGone => std::fs::remove_file(&stored).unwrap(),
        }
        let report = restore::recover(&lab.cfg.data_dir).unwrap();
        let after = Manifest::load(session).unwrap();
        let entry = after
            .entries
            .iter()
            .find(|e| e.original == m.entries[0].original);
        match crash {
            BeforeMove | HalfCopy | CopiedNotDeleted => {
                assert_eq!(
                    report,
                    Recovery {
                        reverted: 1,
                        ..Recovery::default()
                    }
                );
                assert!(entry.is_none());
                assert_eq!(std::fs::read(&original).unwrap(), data);
                assert!(!stored.exists());
                assert_eq!(snapshot(session).len(), 3, "tanpa sisa .partial");
            }
            AfterMove => {
                assert_eq!(report.completed, 1);
                assert_eq!(entry.unwrap().status, Status::Moved);
                assert_eq!(std::fs::read(&stored).unwrap(), data);
            }
            OriginalReplaced => {
                assert_eq!(entry.unwrap().status, Status::Moved);
                assert_eq!(std::fs::read(&stored).unwrap(), data, "data tidak hilang");
                assert_eq!(std::fs::read(&original).unwrap(), b"isi baru");
            }
            BothGone => {
                assert_eq!(report.missing, 1);
                assert!(entry.unwrap().note.is_some(), "tetap tercatat");
            }
        }
        // Menjalankan perapian dua kali tidak mengubah apa pun lagi.
        let again = Manifest::load(session).unwrap();
        restore::recover(&lab.cfg.data_dir).unwrap();
        assert_eq!(Manifest::load(session).unwrap(), again);
    }
}

#[test]
fn recovery_after_crash_during_restore() {
    for linked in [true, false] {
        let lab = Lab::standard(false);
        let (r, s) = lab.scan();
        let out = lab.quarantine(&r, &s);
        let session = &out.sessions[0];
        let m = Manifest::load(session).unwrap();
        let original = m.entries[0].original_path().unwrap();
        let stored = m.entries[0].stored_path(session).unwrap();
        if linked {
            std::fs::hard_link(&stored, &original).unwrap();
        } else {
            std::fs::rename(&stored, &original).unwrap();
        }
        restore::recover(&lab.cfg.data_dir).unwrap();
        let after = Manifest::load(session).unwrap();
        assert_eq!(after.entries[0].status, Status::Restored);
        assert!(original.exists() && !stored.exists());
    }
}

/// Lintas volume sungguhan. Arahkan `UNCLONE_UJI_VOLUME2` ke folder uji di drive lain.
#[test]
fn real_cross_volume() {
    let Some(other) = std::env::var_os("UNCLONE_UJI_VOLUME2") else {
        return;
    };
    let other = PathBuf::from(other);
    std::fs::create_dir_all(&other).unwrap();
    let keep_here = tempfile::tempdir_in(&other).unwrap();
    let mut lab = Lab::standard(false);
    lab.cfg.custom_dir = Some(keep_here.path().join("karantina"));
    let before = snapshot(&lab.scan_root);
    let (r, s) = lab.scan();
    assert_eq!(destinations(&r, &s, &lab.cfg)[0].cross_volume, 3);
    let out = lab.quarantine(&r, &s);
    assert_eq!(out.moved.len(), 3, "{:?}", out.skipped);
    let m = Manifest::load(&out.sessions[0]).unwrap();
    assert!(m
        .entries
        .iter()
        .all(|e| e.method == Method::CopyVerifyDelete));
    let report =
        restore::restore(&lab.cfg.data_dir, &out.sessions[0], &all_indices(&m), false).unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(snapshot(&lab.scan_root), before);
    println!("lintas volume nyata lulus: {}", other.display());
}
