// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Saring dan urutkan grup untuk ditampilkan.

use crate::model::{GroupId, ScanResult};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Other,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Image,
        Category::Video,
        Category::Audio,
        Category::Document,
        Category::Archive,
        Category::Other,
    ];

    pub fn of(path: &Path) -> Category {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "heic" | "heif"
            | "svg" | "raw" | "cr2" | "nef" | "arw" | "dng" | "ico" | "avif" => Category::Image,
            "mp4" | "mkv" | "mov" | "avi" | "wmv" | "webm" | "flv" | "m4v" | "mpg" | "mpeg"
            | "3gp" | "ts" => Category::Video,
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" => Category::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "txt" | "md" | "rtf" | "csv" | "epub" => Category::Document,
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "iso" | "cab" => {
                Category::Archive
            }
            _ => Category::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Saving,
    Size,
    Count,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Dicocokkan ke path lengkap, tidak peka huruf besar/kecil.
    pub query: String,
    pub category: Option<Category>,
    pub min_size: u64,
    pub sort: SortBy,
}

impl Filter {
    /// Grup yang punya minimal satu file cocok, sudah diurutkan.
    pub fn apply(&self, result: &ScanResult) -> Vec<GroupId> {
        let query = self.query.trim().to_lowercase();
        let mut out: Vec<GroupId> = result
            .groups
            .iter()
            .filter(|g| g.size >= self.min_size)
            .filter(|g| {
                g.files.iter().any(|&f| {
                    let p = &result.file(f).path;
                    self.category.is_none_or(|c| Category::of(p) == c)
                        && (query.is_empty() || p.to_string_lossy().to_lowercase().contains(&query))
                })
            })
            .map(|g| g.id)
            .collect();
        out.sort_by_key(|&id| {
            let g = result.group(id);
            let key = match self.sort {
                SortBy::Saving => g.potential_saving(),
                SortBy::Size => g.size,
                SortBy::Count => g.files.len() as u64,
            };
            (std::cmp::Reverse(key), id)
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DuplicateGroup, FileEntry, FileId};
    use std::time::{Duration, SystemTime};

    fn result() -> ScanResult {
        let mut files = Vec::new();
        let mut groups = Vec::new();
        for (g, (size, names)) in [
            (100u64, vec!["/a/Foto.JPG", "/b/foto.jpg"]),
            (50, vec!["/a/x.mp4", "/b/x.mp4", "/c/x.mp4", "/d/x.mp4"]),
            (500, vec!["/a/laporan.pdf", "/b/laporan.pdf"]),
        ]
        .into_iter()
        .enumerate()
        {
            let mut ids = Vec::new();
            for n in names {
                let id = FileId(files.len());
                files.push(FileEntry {
                    id,
                    group: GroupId(g),
                    path: n.into(),
                    size,
                    modified: SystemTime::UNIX_EPOCH,
                });
                ids.push(id);
            }
            groups.push(DuplicateGroup {
                id: GroupId(g),
                size,
                hash: [0; 32],
                files: ids,
            });
        }
        ScanResult {
            roots: vec![],
            files,
            groups,
            skipped: vec![],
            scanned_count: 8,
            started: SystemTime::UNIX_EPOCH,
            duration: Duration::ZERO,
        }
    }

    fn ids(f: Filter) -> Vec<usize> {
        f.apply(&result()).into_iter().map(|g| g.0).collect()
    }

    #[test]
    fn filter_and_sort() {
        assert_eq!(ids(Filter::default()), vec![2, 1, 0]);
        let by = |sort| Filter {
            sort,
            ..Filter::default()
        };
        assert_eq!(ids(by(SortBy::Size)), vec![2, 0, 1]);
        assert_eq!(ids(by(SortBy::Count)), vec![1, 0, 2]);
        assert_eq!(
            ids(Filter {
                query: "FOTO".into(),
                ..Filter::default()
            }),
            vec![0]
        );
        assert_eq!(
            ids(Filter {
                category: Some(Category::Video),
                ..Filter::default()
            }),
            vec![1]
        );
        assert_eq!(
            ids(Filter {
                min_size: 100,
                ..Filter::default()
            }),
            vec![2, 0]
        );
    }
}
