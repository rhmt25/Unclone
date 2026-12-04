// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Orkestrasi pemindaian: kumpulkan, kelompok ukuran, hash sampel, hash penuh.

pub mod hash;
pub mod walk;

use crate::model::{DuplicateGroup, FileEntry, FileId, GroupId, ScanResult, SkipReason, Skipped};
use hash::HashError;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use walk::Candidate;

pub const DEFAULT_SKIP: [&str; 5] = [".git", "node_modules", "target", "__pycache__", ".venv"];

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub roots: Vec<PathBuf>,
    pub min_size: u64,
    pub include_hidden: bool,
    /// Nama folder yang dilewati; akhiran `*` berarti awalan.
    pub skip_patterns: Vec<String>,
    /// Path yang tidak boleh dimasuki (mis. lokasi karantina pilihan pengguna).
    pub excluded: Vec<PathBuf>,
    pub hdd_mode: bool,
    pub skip_cloud: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions {
            roots: Vec::new(),
            min_size: 1024,
            include_hidden: false,
            skip_patterns: DEFAULT_SKIP.iter().map(|s| s.to_string()).collect(),
            excluded: Vec::new(),
            hdd_mode: false,
            skip_cloud: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Collect,
    Size,
    Sample,
    Full,
}

#[derive(Debug, Clone)]
pub enum ScanEvent {
    Phase {
        phase: Phase,
        total_files: u64,
        total_bytes: u64,
    },
    Progress {
        files: u64,
        bytes: u64,
        current: PathBuf,
    },
    /// Tahap selesai beserta angkanya (file terkumpul, kandidat, atau diperiksa).
    PhaseDone { phase: Phase, count: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("Pemindaian dibatalkan.")]
    Cancelled,
    #[error("Tidak bisa menyiapkan thread pemindaian: {0}")]
    Pool(String),
}

impl From<Cancelled> for ScanError {
    fn from(_: Cancelled) -> Self {
        ScanError::Cancelled
    }
}

const INTERVAL: Duration = Duration::from_millis(50);

/// Membatasi event progres menjadi paling banyak 20 per detik.
struct Progress<'a> {
    emit: &'a (dyn Fn(ScanEvent) + Sync),
    last: Mutex<Option<Instant>>,
    files: AtomicU64,
    bytes: AtomicU64,
}

impl<'a> Progress<'a> {
    fn new(emit: &'a (dyn Fn(ScanEvent) + Sync)) -> Self {
        Progress {
            emit,
            last: Mutex::new(None),
            files: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
        }
    }

    fn phase(&self, phase: Phase, total_files: u64, total_bytes: u64) {
        self.files.store(0, Ordering::Relaxed);
        self.bytes.store(0, Ordering::Relaxed);
        (self.emit)(ScanEvent::Phase {
            phase,
            total_files,
            total_bytes,
        });
    }

    fn done(&self, phase: Phase, count: u64) {
        (self.emit)(ScanEvent::PhaseDone { phase, count });
    }

    fn report(&self, current: &Path) {
        // Thread lain sedang melapor: lewati saja.
        let Ok(mut last) = self.last.try_lock() else {
            return;
        };
        if last.is_none_or(|t| t.elapsed() >= INTERVAL) {
            *last = Some(Instant::now());
            (self.emit)(ScanEvent::Progress {
                files: self.files.load(Ordering::Relaxed),
                bytes: self.bytes.load(Ordering::Relaxed),
                current: current.to_path_buf(),
            });
        }
    }
}

#[cfg(unix)]
fn identity(path: &Path) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path)?;
    Ok((m.dev(), m.ino()))
}

#[cfg(not(unix))]
fn identity(path: &Path) -> std::io::Result<same_file::Handle> {
    same_file::Handle::from_path(path)
}

/// Buang hardlink: path yang menunjuk file yang sama hanya dihitung sekali.
fn merge_hardlinks(mut group: Vec<Candidate>) -> Vec<Candidate> {
    group.sort_by(|a, b| a.path.cmp(&b.path));
    let mut seen = HashSet::new();
    group.retain(|c| match identity(&c.path) {
        Ok(id) => seen.insert(id),
        // Tidak bisa diperiksa: biarkan, tahap hash akan mencatat galatnya.
        Err(_) => true,
    });
    group
}

/// `Err(None)` berarti dibatalkan.
type Hashed = Result<(Candidate, [u8; 32]), Option<Skipped>>;

fn skip(c: &Candidate, reason: SkipReason) -> Option<Skipped> {
    Some(Skipped {
        path: c.path.clone(),
        reason,
    })
}

fn split(results: Vec<Hashed>, skipped: &mut Vec<Skipped>) -> Vec<(Candidate, [u8; 32])> {
    let mut ok = Vec::with_capacity(results.len());
    for r in results {
        match r {
            Ok(x) => ok.push(x),
            Err(Some(s)) => skipped.push(s),
            Err(None) => {}
        }
    }
    ok
}

type Bucket = (u64, [u8; 32], Vec<Candidate>);

/// Kelompokkan menurut (ukuran, hash) dan buang kelompok berisi satu file.
fn regroup(items: Vec<(Candidate, [u8; 32])>) -> Vec<Bucket> {
    let mut map: HashMap<(u64, [u8; 32]), Vec<Candidate>> = HashMap::new();
    for (c, h) in items {
        map.entry((c.size, h)).or_default().push(c);
    }
    map.into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|((s, h), v)| (s, h, v))
        .collect()
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), Cancelled> {
    if cancel.load(Ordering::Relaxed) {
        Err(Cancelled)
    } else {
        Ok(())
    }
}

fn hash_full(c: Candidate, cancel: &AtomicBool, progress: &Progress) -> Hashed {
    let result = hash::full(&c.path, cancel, |n| {
        progress.bytes.fetch_add(n, Ordering::Relaxed);
        progress.report(&c.path);
    });
    progress.files.fetch_add(1, Ordering::Relaxed);
    progress.report(&c.path);
    match result {
        Ok((h, read)) if read == c.size => Ok((c, h)),
        Ok(_) => Err(skip(&c, SkipReason::Changed)),
        Err(HashError::Cancelled) => Err(None),
        Err(HashError::Io(e)) => Err(skip(&c, SkipReason::from_io(&e))),
    }
}

fn hash_sample(c: Candidate, cancel: &AtomicBool, progress: &Progress) -> Hashed {
    if cancel.load(Ordering::Relaxed) {
        return Err(None);
    }
    if c.size <= hash::SMALL_FILE {
        return hash_full(c, cancel, progress);
    }
    let result = hash::sample(&c.path, c.size);
    progress.files.fetch_add(1, Ordering::Relaxed);
    progress
        .bytes
        .fetch_add(hash::SMALL_FILE, Ordering::Relaxed);
    progress.report(&c.path);
    match result {
        Ok(h) => Ok((c, h)),
        Err(e) => Err(skip(&c, SkipReason::from_io(&e))),
    }
}

/// Pindai folder. Folder sebaiknya sudah lolos `safety::validate_root`.
pub fn scan(
    opts: &ScanOptions,
    emit: &(dyn Fn(ScanEvent) + Sync),
    cancel: &AtomicBool,
) -> Result<ScanResult, ScanError> {
    let started = SystemTime::now();
    let clock = Instant::now();
    let (roots, _) = crate::safety::merge_roots(&opts.roots);
    let progress = Progress::new(emit);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(if opts.hdd_mode { 1 } else { 0 })
        .build()
        .map_err(|e| ScanError::Pool(e.to_string()))?;

    // Tahap 0: kumpulkan.
    progress.phase(Phase::Collect, 0, 0);
    let (found, mut skipped) = walk::collect(&roots, opts, cancel, |files, bytes, path| {
        progress.files.store(files, Ordering::Relaxed);
        progress.bytes.store(bytes, Ordering::Relaxed);
        progress.report(path);
    })?;
    let scanned_count = found.len() as u64;
    progress.done(Phase::Collect, scanned_count);

    // Tahap 1: kelompok ukuran, lalu gabungkan hardlink pada kandidat saja.
    progress.phase(Phase::Size, scanned_count, 0);
    let mut by_size: BTreeMap<u64, Vec<Candidate>> = BTreeMap::new();
    for c in found {
        by_size.entry(c.size).or_default().push(c);
    }
    let mut candidates = Vec::new();
    for (_, group) in by_size {
        check_cancel(cancel)?;
        if group.len() < 2 {
            continue;
        }
        let group = merge_hardlinks(group);
        if group.len() < 2 {
            continue;
        }
        progress
            .files
            .fetch_add(group.len() as u64, Ordering::Relaxed);
        progress.report(&group[0].path);
        candidates.extend(group);
    }
    progress.done(Phase::Size, candidates.len() as u64);

    // Tahap 2: hash sampel. File kecil langsung di-hash penuh.
    let total = candidates.len() as u64;
    let bytes: u64 = candidates
        .iter()
        .map(|c| c.size.min(hash::SMALL_FILE))
        .sum();
    progress.phase(Phase::Sample, total, bytes);
    let results: Vec<Hashed> = pool.install(|| {
        candidates
            .into_par_iter()
            .map(|c| hash_sample(c, cancel, &progress))
            .collect()
    });
    check_cancel(cancel)?;
    let sampled = regroup(split(results, &mut skipped));
    progress.done(Phase::Sample, total);

    // Tahap 3: hash penuh untuk file besar yang sampelnya sama.
    let mut finished = Vec::new();
    let mut pending = Vec::new();
    for (size, h, files) in sampled {
        if size <= hash::SMALL_FILE {
            finished.push((size, h, files));
        } else {
            pending.extend(files);
        }
    }
    pending.sort_by(|a, b| a.path.cmp(&b.path));
    let total = pending.len() as u64;
    let bytes: u64 = pending.iter().map(|c| c.size).sum();
    progress.phase(Phase::Full, total, bytes);
    let results: Vec<Hashed> = pool.install(|| {
        pending
            .into_par_iter()
            .map(|c| {
                if cancel.load(Ordering::Relaxed) {
                    return Err(None);
                }
                hash_full(c, cancel, &progress)
            })
            .collect()
    });
    check_cancel(cancel)?;
    finished.extend(regroup(split(results, &mut skipped)));
    progress.done(Phase::Full, total);

    let (files, groups) = build_groups(finished);
    skipped.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(ScanResult {
        roots,
        files,
        groups,
        skipped,
        scanned_count,
        started,
        duration: clock.elapsed(),
    })
}

/// Susun grup, urut potensi hemat menurun.
fn build_groups(mut raw: Vec<Bucket>) -> (Vec<FileEntry>, Vec<DuplicateGroup>) {
    for (_, _, files) in &mut raw {
        files.sort_by(|a, b| a.path.cmp(&b.path));
    }
    raw.sort_by(|a, b| {
        let sa = a.0 * (a.2.len() as u64 - 1);
        let sb = b.0 * (b.2.len() as u64 - 1);
        sb.cmp(&sa).then_with(|| a.2[0].path.cmp(&b.2[0].path))
    });
    let mut files = Vec::new();
    let mut groups = Vec::with_capacity(raw.len());
    for (gi, (size, h, members)) in raw.into_iter().enumerate() {
        let gid = GroupId(gi);
        let mut ids = Vec::with_capacity(members.len());
        for c in members {
            let id = FileId(files.len());
            files.push(FileEntry {
                id,
                group: gid,
                path: c.path,
                size: c.size,
                modified: c.modified,
            });
            ids.push(id);
        }
        groups.push(DuplicateGroup {
            id: gid,
            size,
            hash: h,
            files: ids,
        });
    }
    (files, groups)
}
