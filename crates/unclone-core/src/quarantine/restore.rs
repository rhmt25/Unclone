// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Riwayat sesi, pemulihan, pembuangan ke Tempat Sampah, dan perapian setelah crash.

use super::fsops::{self, MoveError};
use super::manifest::{Entry, Index, Manifest, Status, FILES_DIR, MANIFEST_FILE};
use crate::scan::hash;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    Active,
    PartlyRestored,
    Done,
    Unavailable,
}

#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub dir: PathBuf,
    /// `None` bila folder atau manifest tidak bisa dibaca (mis. flashdisk dicabut).
    pub manifest: Option<Manifest>,
    pub error: Option<String>,
}

impl SessionInfo {
    pub fn status(&self) -> SessionStatus {
        let Some(m) = &self.manifest else {
            return SessionStatus::Unavailable;
        };
        let held = m
            .entries
            .iter()
            .filter(|e| matches!(e.status, Status::Moved | Status::Pending))
            .count();
        if held == 0 {
            SessionStatus::Done
        } else if held < m.entries.len() {
            SessionStatus::PartlyRestored
        } else {
            SessionStatus::Active
        }
    }

    /// (jumlah, byte) file yang masih ada di karantina.
    pub fn held(&self) -> (u64, u64) {
        self.manifest.as_ref().map_or((0, 0), |m| {
            m.entries
                .iter()
                .filter(|e| matches!(e.status, Status::Moved | Status::Pending))
                .fold((0, 0), |(n, b), e| (n + 1, b + e.size))
        })
    }
}

/// Semua sesi yang tercatat, terbaru dulu.
pub fn list(data_dir: &Path) -> io::Result<Vec<SessionInfo>> {
    let mut out: Vec<SessionInfo> = Index::new(data_dir)
        .sessions()?
        .into_iter()
        .map(|dir| match Manifest::load(&dir) {
            Ok(m) => SessionInfo {
                dir,
                manifest: Some(m),
                error: None,
            },
            Err(e) => SessionInfo {
                dir,
                manifest: None,
                error: Some(e.to_string()),
            },
        })
        .collect();
    out.sort_by(|a, b| b.dir.file_name().cmp(&a.dir.file_name()));
    Ok(out)
}

fn hash_matches(path: &Path, entry: &Entry) -> Result<bool, io::Error> {
    match hash::full(path, &AtomicBool::new(false), |_| {}) {
        Ok((h, _)) => Ok(entry.hash() == Some(h)),
        Err(hash::HashError::Io(e)) => Err(e),
        Err(hash::HashError::Cancelled) => Ok(false),
    }
}

/// Hapus folder sesi bila tidak ada lagi file yang dititipkan di dalamnya.
/// Hanya manifest dan folder kosong yang dibuang; berkas lain membuat sesi dipertahankan.
pub(crate) fn cleanup_session(dir: &Path, m: &Manifest, index: &Index) {
    if m.entries
        .iter()
        .any(|e| matches!(e.status, Status::Moved | Status::Pending))
    {
        return;
    }
    fsops::remove_empty_dirs(&dir.join(FILES_DIR));
    let only_manifest = std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .all(|e| e.file_name().to_string_lossy().starts_with(MANIFEST_FILE))
    });
    if !only_manifest {
        return;
    }
    let _ = std::fs::remove_file(dir.join(format!("{MANIFEST_FILE}.tmp")));
    if std::fs::remove_file(dir.join(MANIFEST_FILE)).is_ok() && std::fs::remove_dir(dir).is_ok() {
        if let Err(e) = index.remove(dir) {
            tracing::error!("indeks sesi tidak bisa diperbarui: {e}");
        }
    }
}

/// `nama (dipulihkan).ext`, `nama (dipulihkan 2).ext`, dan seterusnya.
pub fn conflict_name(original: &Path, n: u32) -> PathBuf {
    let stem = original.file_stem().unwrap_or_default();
    let mut name = stem.to_os_string();
    if n <= 1 {
        name.push(" (dipulihkan)");
    } else {
        name.push(format!(" (dipulihkan {n})"));
    }
    if let Some(ext) = original.extension() {
        name.push(".");
        name.push(ext);
    }
    original.with_file_name(name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    pub original: PathBuf,
    pub restored_to: PathBuf,
}

impl Restored {
    pub fn renamed(&self) -> bool {
        self.original != self.restored_to
    }
}

#[derive(Debug, Clone, Default)]
pub struct RestoreReport {
    pub restored: Vec<Restored>,
    pub failed: Vec<(PathBuf, String)>,
}

fn restore_one(dir: &Path, entry: &Entry, force_copy: bool) -> Result<Restored, String> {
    let original = entry
        .original_path()
        .ok_or("path asli di manifest tidak aman")?;
    let stored = entry
        .stored_path(dir)
        .ok_or("path karantina di manifest tidak aman")?;
    let expected = entry.hash().ok_or("hash di manifest rusak")?;
    let meta = std::fs::symlink_metadata(&stored)
        .map_err(|_| "file tidak ada di karantina".to_string())?;
    if !meta.is_file() {
        return Err("isi karantina bukan file biasa".into());
    }
    if !hash_matches(&stored, entry).map_err(|e| e.to_string())? {
        return Err("isi file di karantina tidak sama dengan catatan; tidak dipulihkan".into());
    }
    let mut target = original.clone();
    for n in 1..1000 {
        if !fsops::exists(&target) {
            match fsops::move_file(&stored, &target, &expected, force_copy) {
                Ok(_) => {
                    return Ok(Restored {
                        original,
                        restored_to: target,
                    })
                }
                Err(MoveError::DestinationExists) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        target = conflict_name(&original, n);
    }
    Err("terlalu banyak file bernama sama di folder asal".into())
}

/// Pulihkan entri pada indeks `selected`.
pub fn restore(
    data_dir: &Path,
    dir: &Path,
    selected: &[usize],
    force_copy: bool,
) -> io::Result<RestoreReport> {
    let mut m = Manifest::load(dir)?;
    let mut report = RestoreReport::default();
    for &i in selected {
        let Some(entry) = m.entries.get(i).cloned() else {
            continue;
        };
        if !matches!(entry.status, Status::Moved | Status::Pending) {
            continue;
        }
        match restore_one(dir, &entry, force_copy) {
            Ok(r) => {
                m.entries[i].status = Status::Restored;
                m.entries[i].note = None;
                report.restored.push(r);
            }
            Err(reason) => {
                m.entries[i].note = Some(reason.clone());
                report.failed.push((PathBuf::from(&entry.original), reason));
            }
        }
        m.save(dir)?;
    }
    cleanup_session(dir, &m, &Index::new(data_dir));
    Ok(report)
}

/// Pindahkan isi sesi ke Tempat Sampah sistem.
pub fn system_trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| e.to_string())
}

/// Buang isi sesi lewat `trasher` (biasanya `system_trash`). Mengembalikan jumlah file.
pub fn trash_session(
    data_dir: &Path,
    dir: &Path,
    trasher: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<u64, String> {
    let mut m = Manifest::load(dir).map_err(|e| e.to_string())?;
    let files = dir.join(FILES_DIR);
    if !fsops::exists(&files) {
        return Err("isi sesi tidak ditemukan".into());
    }
    trasher(&files)?;
    let mut n = 0;
    for e in &mut m.entries {
        if matches!(e.status, Status::Moved | Status::Pending) {
            e.status = Status::Trashed;
            n += 1;
        }
    }
    m.save(dir).map_err(|e| e.to_string())?;
    cleanup_session(dir, &m, &Index::new(data_dir));
    Ok(n)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recovery {
    /// Entri `pending` yang ternyata sudah dipindah.
    pub completed: u64,
    /// Entri yang dibatalkan karena file masih di tempat asal.
    pub reverted: u64,
    /// Entri yang filenya tidak ditemukan di mana pun.
    pub missing: u64,
}

enum Fix {
    Keep,
    Set(Status),
    Drop,
}

fn reconcile(dir: &Path, entry: &mut Entry, report: &mut Recovery) -> Fix {
    let (Some(original), Some(stored)) = (entry.original_path(), entry.stored_path(dir)) else {
        return Fix::Keep;
    };
    let at_origin = fsops::exists(&original);
    let at_store = fsops::exists(&stored);
    let linked =
        at_origin && at_store && same_file::is_same_file(&original, &stored).unwrap_or(false);
    match entry.status {
        Status::Pending => {
            // Salinan setengah jadi hanya dibuang selama asli masih ada.
            if at_origin {
                let partial = fsops::partial_path(&stored);
                if fsops::exists(&partial) {
                    let _ = std::fs::remove_file(partial);
                }
            }
            match (at_origin, at_store) {
                (false, true) => {
                    report.completed += 1;
                    Fix::Set(Status::Moved)
                }
                (true, false) => {
                    report.reverted += 1;
                    Fix::Drop
                }
                (true, true) => {
                    // Buang salinan karantina hanya bila asli terbukti utuh.
                    if (linked || hash_matches(&original, entry).unwrap_or(false))
                        && std::fs::remove_file(&stored).is_ok()
                    {
                        report.reverted += 1;
                        Fix::Drop
                    } else {
                        report.completed += 1;
                        Fix::Set(Status::Moved)
                    }
                }
                (false, false) => {
                    report.missing += 1;
                    entry.note = Some("file tidak ditemukan setelah aplikasi tertutup".into());
                    Fix::Keep
                }
            }
        }
        // Tertutup di tengah pemulihan.
        Status::Moved if linked && std::fs::remove_file(&stored).is_ok() => {
            Fix::Set(Status::Restored)
        }
        Status::Moved if at_origin && !at_store => {
            if hash_matches(&original, entry).unwrap_or(false) {
                Fix::Set(Status::Restored)
            } else {
                Fix::Keep
            }
        }
        _ => Fix::Keep,
    }
}

/// Rapikan semua sesi yang bisa dibaca. Dipanggil saat aplikasi dibuka.
pub fn recover(data_dir: &Path) -> io::Result<Recovery> {
    let index = Index::new(data_dir);
    let mut report = Recovery::default();
    for dir in index.sessions()? {
        let Ok(mut m) = Manifest::load(&dir) else {
            continue;
        };
        let before = m.clone();
        let mut kept = Vec::with_capacity(m.entries.len());
        for mut e in std::mem::take(&mut m.entries) {
            match reconcile(&dir, &mut e, &mut report) {
                Fix::Keep => kept.push(e),
                Fix::Set(s) => {
                    e.status = s;
                    kept.push(e);
                }
                Fix::Drop => {}
            }
        }
        m.entries = kept;
        if m != before {
            m.save(&dir)?;
        }
        cleanup_session(&dir, &m, &index);
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_names() {
        let p = Path::new("/a/nama.ext");
        assert_eq!(
            conflict_name(p, 1),
            PathBuf::from("/a/nama (dipulihkan).ext")
        );
        assert_eq!(
            conflict_name(p, 2),
            PathBuf::from("/a/nama (dipulihkan 2).ext")
        );
        assert_eq!(
            conflict_name(Path::new("/a/tanpa"), 1),
            PathBuf::from("/a/tanpa (dipulihkan)")
        );
    }
}
