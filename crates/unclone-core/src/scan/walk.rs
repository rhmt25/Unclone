// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Tahap 0: jelajah folder dan kumpulkan kandidat.

use super::{Cancelled, ScanOptions};
use crate::model::{SkipReason, Skipped};
use crate::safety;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;
use walkdir::{DirEntry, WalkDir};

#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
}

fn matches_pattern(name: &str, pattern: &str) -> bool {
    let (name, pattern) = if cfg!(windows) {
        (name.to_lowercase(), pattern.to_lowercase())
    } else {
        (name.to_string(), pattern.to_string())
    };
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => name == pattern,
    }
}

fn enter(entry: &DirEntry, opts: &ScanOptions) -> bool {
    // Folder yang dipilih pengguna selalu dimasuki.
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return true;
    }
    let name = entry.file_name().to_string_lossy();
    if safety::is_always_skipped(&name)
        || opts.skip_patterns.iter().any(|p| matches_pattern(&name, p))
        || opts
            .excluded
            .iter()
            .any(|x| safety::is_within(entry.path(), x))
        || safety::is_forbidden(entry.path())
    {
        return false;
    }
    if !opts.include_hidden {
        if let Ok(m) = entry.metadata() {
            if safety::is_hidden(&name, &m) {
                return false;
            }
        }
    }
    true
}

fn walk_error(e: &walkdir::Error, root: &Path) -> Skipped {
    Skipped {
        path: e.path().unwrap_or(root).to_path_buf(),
        reason: match e.io_error() {
            Some(io) => SkipReason::from_io(io),
            None => SkipReason::Other(e.to_string()),
        },
    }
}

pub fn collect(
    roots: &[PathBuf],
    opts: &ScanOptions,
    cancel: &AtomicBool,
    mut on_file: impl FnMut(u64, u64, &Path),
) -> Result<(Vec<Candidate>, Vec<Skipped>), Cancelled> {
    let mut found: Vec<Candidate> = Vec::new();
    let mut skipped = Vec::new();
    let mut bytes = 0u64;
    for root in roots {
        let walker = WalkDir::new(root)
            .follow_links(false)
            .follow_root_links(false)
            .into_iter()
            .filter_entry(|e| enter(e, opts));
        for item in walker {
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled);
            }
            let entry = match item {
                Ok(e) => e,
                Err(e) => {
                    skipped.push(walk_error(&e, root));
                    continue;
                }
            };
            // Symlink (file maupun folder) tidak dihitung.
            if !entry.file_type().is_file() {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    skipped.push(walk_error(&e, root));
                    continue;
                }
            };
            let name = entry.file_name().to_string_lossy();
            if !opts.include_hidden && safety::is_hidden(&name, &meta) {
                continue;
            }
            let size = meta.len();
            if size == 0 || size < opts.min_size {
                continue;
            }
            if opts.skip_cloud && safety::is_cloud_placeholder(&meta) {
                skipped.push(Skipped {
                    path: entry.path().to_path_buf(),
                    reason: SkipReason::CloudPlaceholder,
                });
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            bytes += size;
            let path = entry.into_path();
            on_file(found.len() as u64 + 1, bytes, &path);
            found.push(Candidate {
                path,
                size,
                modified,
            });
        }
    }
    Ok((found, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        assert!(matches_pattern("node_modules", "node_modules"));
        assert!(matches_pattern(".Trash-1000", ".Trash*"));
        assert!(!matches_pattern("targets", "target"));
    }
}
