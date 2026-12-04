// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Alat bantu tes. Semua berkas dibuat di folder sementara.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use unclone_core::model::ScanResult;
use unclone_core::scan::{scan, ScanOptions};

pub fn write(root: &Path, rel: &str, data: &[u8]) -> PathBuf {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, data).unwrap();
    p
}

/// Data semu yang deterministik.
pub fn bytes(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u64).wrapping_mul(31).wrapping_add(seed as u64 * 17) as u8)
        .collect()
}

pub fn options(root: &Path) -> ScanOptions {
    ScanOptions {
        roots: vec![root.to_path_buf()],
        min_size: 1,
        ..ScanOptions::default()
    }
}

pub fn run(opts: &ScanOptions) -> ScanResult {
    scan(opts, &|_| {}, &AtomicBool::new(false)).unwrap()
}

pub fn names(result: &ScanResult) -> Vec<Vec<String>> {
    result
        .groups
        .iter()
        .map(|g| {
            g.files
                .iter()
                .map(|&f| {
                    result
                        .file(f)
                        .path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        })
        .collect()
}
