// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Pilihan checklist dan aturan file yang disimpan.
//!
//! Invarian: di setiap grup, file berstatus Simpan tidak pernah tercentang,
//! sehingga minimal satu file selalu tersisa.

use crate::model::{FileId, GroupId, ScanResult};
use crate::safety;
use regex::Regex;
use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

fn copy_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(\(([1-9]|[1-9][0-9])\)| - copy| - salinan|copy of|salinan dari| copy\b|-wa[0-9]{4})",
        )
        .expect("pola salinan valid")
    })
}

/// `true` bila nama file terlihat seperti salinan.
pub fn is_copy_name(path: &Path) -> bool {
    path.file_stem()
        .is_some_and(|s| copy_pattern().is_match(&s.to_string_lossy()))
}

/// Pilih file yang disimpan: folder prioritas, nama bukan salinan, path paling dangkal,
/// waktu ubah paling lama, lalu urutan path.
pub fn choose_keep(result: &ScanResult, group: GroupId, priority: Option<&Path>) -> FileId {
    let g = result.group(group);
    *g.files
        .iter()
        .min_by_key(|&&id| {
            let f = result.file(id);
            let outside = !priority.is_some_and(|p| safety::is_within(&f.path, p));
            (
                outside,
                is_copy_name(&f.path),
                f.path.components().count(),
                f.modified,
                f.path.clone(),
            )
        })
        .expect("grup tidak pernah kosong")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionError {
    /// File yang disimpan tidak bisa dicentang.
    IsKept,
    /// File bukan anggota grup itu, atau ID tidak dikenal.
    Unknown,
    /// Pilihan tidak cocok dengan hasil pindai.
    Inconsistent,
}

impl std::fmt::Display for SelectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SelectionError::IsKept => "File yang disimpan tidak bisa dicentang.",
            SelectionError::Unknown => "File tidak dikenal.",
            SelectionError::Inconsistent => "Pilihan tidak cocok dengan hasil pindai.",
        })
    }
}

impl std::error::Error for SelectionError {}

/// Status checklist, terpisah dari hasil pindai.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    /// File Simpan per grup, diindeks `GroupId`.
    keep: Vec<FileId>,
    checked: HashSet<FileId>,
}

impl Selection {
    /// Pilihan awal: file Simpan menurut aturan, sisanya tercentang.
    pub fn new(result: &ScanResult, priority: Option<&Path>) -> Self {
        let keep = result
            .groups
            .iter()
            .map(|g| choose_keep(result, g.id, priority))
            .collect();
        let mut s = Selection {
            keep,
            checked: HashSet::new(),
        };
        s.check_all(result);
        s
    }

    pub fn keep_of(&self, g: GroupId) -> Option<FileId> {
        self.keep.get(g.0).copied()
    }

    pub fn is_kept(&self, result: &ScanResult, f: FileId) -> bool {
        result
            .files
            .get(f.0)
            .is_some_and(|e| self.keep_of(e.group) == Some(f))
    }

    pub fn is_checked(&self, f: FileId) -> bool {
        self.checked.contains(&f)
    }

    /// Jadikan `f` file Simpan di grup `g`; centangnya dilepas.
    pub fn set_keep(
        &mut self,
        result: &ScanResult,
        g: GroupId,
        f: FileId,
    ) -> Result<(), SelectionError> {
        if result.files.get(f.0).is_none_or(|e| e.group != g) || g.0 >= self.keep.len() {
            return Err(SelectionError::Unknown);
        }
        self.keep[g.0] = f;
        self.checked.remove(&f);
        Ok(())
    }

    /// Balik centang. Mengembalikan status baru.
    pub fn toggle(&mut self, result: &ScanResult, f: FileId) -> Result<bool, SelectionError> {
        if self.checked.remove(&f) {
            return Ok(false);
        }
        let Some(e) = result.files.get(f.0) else {
            return Err(SelectionError::Unknown);
        };
        if self.keep_of(e.group) == Some(f) {
            return Err(SelectionError::IsKept);
        }
        self.checked.insert(f);
        Ok(true)
    }

    /// Centang semua kecuali yang disimpan.
    pub fn check_all(&mut self, result: &ScanResult) {
        self.checked = result
            .files
            .iter()
            .filter(|f| self.keep_of(f.group) != Some(f.id))
            .map(|f| f.id)
            .collect();
    }

    pub fn clear(&mut self) {
        self.checked.clear();
    }

    pub fn keep_newest(&mut self, result: &ScanResult) {
        self.keep_by(result, |a, b| {
            let (fa, fb) = (result.file(a), result.file(b));
            fb.modified
                .cmp(&fa.modified)
                .then_with(|| fa.path.cmp(&fb.path))
        });
    }

    pub fn keep_oldest(&mut self, result: &ScanResult) {
        self.keep_by(result, |a, b| {
            let (fa, fb) = (result.file(a), result.file(b));
            fa.modified
                .cmp(&fb.modified)
                .then_with(|| fa.path.cmp(&fb.path))
        });
    }

    fn keep_by(
        &mut self,
        result: &ScanResult,
        order: impl Fn(FileId, FileId) -> std::cmp::Ordering,
    ) {
        for g in &result.groups {
            if let Some(best) = g.files.iter().copied().min_by(|&a, &b| order(a, b)) {
                self.keep[g.id.0] = best;
            }
        }
        self.check_all(result);
    }

    pub fn validate(&self, result: &ScanResult) -> Result<(), SelectionError> {
        if self.keep.len() != result.groups.len() {
            return Err(SelectionError::Inconsistent);
        }
        for g in &result.groups {
            let k = self.keep[g.id.0];
            if !g.files.contains(&k) || self.checked.contains(&k) {
                return Err(SelectionError::Inconsistent);
            }
        }
        if self.checked.iter().any(|f| f.0 >= result.files.len()) {
            return Err(SelectionError::Inconsistent);
        }
        Ok(())
    }

    /// (jumlah file tercentang, total byte).
    pub fn totals(&self, result: &ScanResult) -> (u64, u64) {
        let bytes = self
            .checked
            .iter()
            .filter_map(|f| result.files.get(f.0))
            .map(|f| f.size)
            .sum();
        (self.checked.len() as u64, bytes)
    }

    /// File tercentang, urut menurut ID.
    pub fn checked_files(&self) -> Vec<FileId> {
        let mut v: Vec<FileId> = self.checked.iter().copied().collect();
        v.sort_unstable();
        v
    }

    /// Pindahkan pilihan ke hasil baru setelah sebagian file dibuang
    /// (lihat `ScanResult::without`). File Simpan yang hilang dipilih ulang.
    pub fn remap(
        &self,
        new: &ScanResult,
        map: &[Option<FileId>],
        priority: Option<&Path>,
    ) -> Selection {
        let checked: HashSet<FileId> = self
            .checked
            .iter()
            .filter_map(|f| map.get(f.0).copied().flatten())
            .collect();
        let old_keep: HashSet<FileId> = self
            .keep
            .iter()
            .filter_map(|f| map.get(f.0).copied().flatten())
            .collect();
        let keep: Vec<FileId> = new
            .groups
            .iter()
            .map(|g| {
                g.files
                    .iter()
                    .copied()
                    .find(|f| old_keep.contains(f))
                    .unwrap_or_else(|| choose_keep(new, g.id, priority))
            })
            .collect();
        let mut s = Selection { keep, checked };
        for k in s.keep.clone() {
            s.checked.remove(&k);
        }
        s
    }
}
