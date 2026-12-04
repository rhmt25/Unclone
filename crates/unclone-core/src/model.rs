// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Model data inti.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// Indeks file di `ScanResult::files`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub usize);

/// Indeks grup di `ScanResult::groups`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupId(pub usize);

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub id: FileId,
    pub group: GroupId,
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub id: GroupId,
    /// Ukuran per file.
    pub size: u64,
    /// Hash BLAKE3 seluruh isi.
    pub hash: [u8; 32],
    /// Selalu dua atau lebih, diurutkan menurut path.
    pub files: Vec<FileId>,
}

impl DuplicateGroup {
    /// Ruang yang bisa dihemat bila hanya satu file disimpan.
    pub fn potential_saving(&self) -> u64 {
        self.size * (self.files.len() as u64).saturating_sub(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    PermissionDenied,
    NotFound,
    InUse,
    CloudPlaceholder,
    Changed,
    Other(String),
}

impl SkipReason {
    pub fn from_io(e: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        // 32 dan 33: berkas dipakai atau terkunci di Windows.
        if cfg!(windows) && matches!(e.raw_os_error(), Some(32) | Some(33)) {
            return SkipReason::InUse;
        }
        match e.kind() {
            ErrorKind::PermissionDenied => SkipReason::PermissionDenied,
            ErrorKind::NotFound => SkipReason::NotFound,
            ErrorKind::ResourceBusy => SkipReason::InUse,
            _ => SkipReason::Other(e.to_string()),
        }
    }
}

impl std::fmt::Display for SkipReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkipReason::PermissionDenied => f.write_str("Izin akses ditolak"),
            SkipReason::NotFound => f.write_str("File tidak ditemukan"),
            SkipReason::InUse => f.write_str("File sedang dipakai program lain"),
            SkipReason::CloudPlaceholder => f.write_str("Hanya ada di cloud (belum diunduh)"),
            SkipReason::Changed => f.write_str("File berubah saat dipindai"),
            SkipReason::Other(s) => write!(f, "Gagal dibaca: {s}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Skipped {
    pub path: PathBuf,
    pub reason: SkipReason,
}

#[derive(Debug, Clone)]
pub struct ScanResult {
    pub roots: Vec<PathBuf>,
    /// Hanya file anggota grup duplikat.
    pub files: Vec<FileEntry>,
    pub groups: Vec<DuplicateGroup>,
    pub skipped: Vec<Skipped>,
    pub scanned_count: u64,
    pub started: SystemTime,
    pub duration: Duration,
}

impl ScanResult {
    pub fn file(&self, id: FileId) -> &FileEntry {
        &self.files[id.0]
    }

    pub fn group(&self, id: GroupId) -> &DuplicateGroup {
        &self.groups[id.0]
    }

    pub fn potential_saving(&self) -> u64 {
        self.groups
            .iter()
            .map(DuplicateGroup::potential_saving)
            .sum()
    }

    /// Salinan hasil tanpa file tertentu (mis. yang sudah dikarantina). Grup yang tinggal
    /// satu file ikut dibuang. Nilai kedua memetakan ID lama ke ID baru.
    pub fn without(&self, removed: &HashSet<FileId>) -> (ScanResult, Vec<Option<FileId>>) {
        let mut files = Vec::new();
        let mut groups = Vec::new();
        let mut map = vec![None; self.files.len()];
        for g in &self.groups {
            let rest: Vec<FileId> = g
                .files
                .iter()
                .copied()
                .filter(|f| !removed.contains(f))
                .collect();
            if rest.len() < 2 {
                continue;
            }
            let gid = GroupId(groups.len());
            let mut ids = Vec::with_capacity(rest.len());
            for old in rest {
                let id = FileId(files.len());
                let mut e = self.file(old).clone();
                e.id = id;
                e.group = gid;
                files.push(e);
                map[old.0] = Some(id);
                ids.push(id);
            }
            groups.push(DuplicateGroup {
                id: gid,
                size: g.size,
                hash: g.hash,
                files: ids,
            });
        }
        let result = ScanResult {
            roots: self.roots.clone(),
            files,
            groups,
            skipped: self.skipped.clone(),
            scanned_count: self.scanned_count,
            started: self.started,
            duration: self.duration,
        };
        (result, map)
    }
}

pub fn hex(hash: &[u8; 32]) -> String {
    blake3::Hash::from_bytes(*hash).to_hex().to_string()
}

/// `9f2c…a41e`
pub fn short_hex(hash: &[u8; 32]) -> String {
    let h = hex(hash);
    format!("{}…{}", &h[..4], &h[h.len() - 4..])
}
