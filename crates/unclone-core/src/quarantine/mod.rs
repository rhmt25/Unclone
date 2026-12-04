// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Pemindahan ke karantina dengan manifest.
//!
//! Urutan per file: periksa file Simpan, periksa file yang dipindah, tulis entri
//! `pending`, pindahkan, tandai `moved`. Untuk sesi besar penulisan manifest
//! dikelompokkan; entri `pending` selalu tersimpan sebelum filenya dipindah.

pub mod fsops;
pub mod manifest;
pub mod restore;
pub mod volume;

use crate::format;
use crate::model::{hex, FileEntry, FileId, ScanResult};
use crate::scan::hash;
use crate::select::Selection;
use chrono::{DateTime, Local, SecondsFormat};
use fsops::Method;
use manifest::{Entry, Index, Manifest, Status};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone)]
pub struct Config {
    pub home: PathBuf,
    /// Lokasi karantina pilihan pengguna.
    pub custom_dir: Option<PathBuf>,
    /// Folder data aplikasi tempat indeks sesi disimpan.
    pub data_dir: PathBuf,
    /// Selalu salin-verifikasi-hapus; dipakai untuk menguji jalur lintas volume.
    pub force_copy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub base: PathBuf,
    pub count: u64,
    pub bytes: u64,
    /// Jumlah file yang harus disalin lalu dihapus.
    pub cross_volume: u64,
}

/// Tujuan karantina untuk tiap file tercentang.
fn targets(
    result: &ScanResult,
    selection: &Selection,
    cfg: &Config,
) -> Vec<(FileId, volume::Target)> {
    let mut cache: Vec<(PathBuf, volume::Target)> = Vec::new();
    selection
        .checked_files()
        .into_iter()
        .map(|id| {
            let path = &result.file(id).path;
            let root = volume::volume_root(path);
            let t = match cache.iter().find(|(r, _)| *r == root) {
                Some((_, t)) => t.clone(),
                None => {
                    let t = volume::target(path, &cfg.home, cfg.custom_dir.as_deref());
                    cache.push((root, t.clone()));
                    t
                }
            };
            (id, t)
        })
        .collect()
}

/// Ringkasan tujuan untuk dialog konfirmasi. Tidak membuat apa pun di disk.
pub fn destinations(result: &ScanResult, selection: &Selection, cfg: &Config) -> Vec<Destination> {
    let mut out: Vec<Destination> = Vec::new();
    for (id, t) in targets(result, selection, cfg) {
        let size = result.file(id).size;
        let i = match out.iter().position(|d| d.base == t.base) {
            Some(i) => i,
            None => {
                out.push(Destination {
                    base: t.base.clone(),
                    count: 0,
                    bytes: 0,
                    cross_volume: 0,
                });
                out.len() - 1
            }
        };
        out[i].count += 1;
        out[i].bytes += size;
        out[i].cross_volume += u64::from(t.cross_volume);
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub moved: Vec<FileId>,
    pub moved_bytes: u64,
    pub skipped: Vec<(PathBuf, String)>,
    pub sessions: Vec<PathBuf>,
    /// Dihentikan pengguna sebelum semua file diproses.
    pub stopped: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum QuarantineError {
    #[error("{0}")]
    Selection(#[from] crate::select::SelectionError),
}

/// Pastikan file masih sama dengan saat dipindai. Hash ulang hanya bila waktu ubah beda.
fn unchanged(f: &FileEntry, expected: &[u8; 32]) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(&f.path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "sudah tidak ada".to_string(),
        _ => e.to_string(),
    })?;
    if !meta.is_file() {
        return Err("bukan file biasa lagi".into());
    }
    if meta.len() != f.size {
        return Err("berubah sejak dipindai".into());
    }
    if meta.modified().ok() == Some(f.modified) {
        return Ok(());
    }
    match hash::full(&f.path, &AtomicBool::new(false), |_| {}) {
        Ok((h, _)) if h == *expected => Ok(()),
        Ok(_) => Err("berubah sejak dipindai".into()),
        Err(hash::HashError::Io(e)) => Err(format!("tidak bisa dibaca ulang: {e}")),
        Err(hash::HashError::Cancelled) => Err("pemeriksaan dibatalkan".into()),
    }
}

fn create_session(base: &Path, now: DateTime<Local>) -> std::io::Result<(String, PathBuf)> {
    std::fs::create_dir_all(base)?;
    let stamp = now.format("%Y-%m-%d_%H%M%S").to_string();
    for n in 1..1000 {
        let name = if n == 1 {
            stamp.clone()
        } else {
            format!("{stamp}_{n}")
        };
        let dir = base.join(&name);
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok((name, dir)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other(
        "terlalu banyak sesi pada waktu yang sama",
    ))
}

struct Job {
    id: FileId,
    dst: PathBuf,
    entry: Entry,
}

fn prepare(
    result: &ScanResult,
    selection: &Selection,
    id: FileId,
    session: &Path,
    cross_volume: bool,
) -> Result<Job, String> {
    let f = result.file(id);
    let g = result.group(f.group);
    let keep = selection.keep_of(g.id).ok_or("pilihan tidak lengkap")?;
    // Manifest berbentuk teks: nama yang bukan Unicode valid tidak bisa dipulihkan.
    let original = f
        .path
        .to_str()
        .ok_or("nama file tidak bisa dicatat di manifest")?;
    let stored = manifest::stored_relative(original).ok_or("path tidak bisa dipetakan")?;
    let entry = Entry {
        original: original.to_string(),
        stored,
        size: f.size,
        modified: DateTime::<Local>::from(f.modified).to_rfc3339_opts(SecondsFormat::AutoSi, false),
        blake3: hex(&g.hash),
        kept_copy: result.file(keep).path.to_string_lossy().into_owned(),
        status: Status::Pending,
        method: if cross_volume {
            Method::CopyVerifyDelete
        } else {
            Method::Rename
        },
        note: None,
    };
    let dst = entry
        .stored_path(session)
        .ok_or("path tidak bisa dipetakan")?;
    Ok(Job { id, dst, entry })
}

/// Periksa lalu pindahkan satu file.
fn move_one(
    result: &ScanResult,
    selection: &Selection,
    job: &Job,
    force_copy: bool,
) -> Result<Method, String> {
    let f = result.file(job.id);
    let g = result.group(f.group);
    let keep = result.file(selection.keep_of(g.id).ok_or("pilihan tidak lengkap")?);
    unchanged(keep, &g.hash).map_err(|e| {
        format!(
            "file yang disimpan {e}, seluruh grup dilewati ({})",
            keep.path.display()
        )
    })?;
    unchanged(f, &g.hash)?;
    if same_file::is_same_file(&keep.path, &f.path).unwrap_or(false) {
        return Err("sama dengan file yang disimpan".into());
    }
    fsops::move_file(&f.path, &job.dst, &g.hash, force_copy).map_err(|e| e.to_string())
}

/// Pindahkan file tercentang. `progress(selesai, total, path)` dipanggil sebelum tiap file.
pub fn run(
    result: &ScanResult,
    selection: &Selection,
    cfg: &Config,
    now: DateTime<Local>,
    progress: &dyn Fn(u64, u64, &Path),
    stop: &AtomicBool,
) -> Result<Outcome, QuarantineError> {
    selection.validate(result)?;
    let planned = targets(result, selection, cfg);
    let total = planned.len() as u64;
    let mut done = 0u64;
    let mut out = Outcome::default();
    let index = Index::new(&cfg.data_dir);

    let mut bases: Vec<PathBuf> = Vec::new();
    for (_, t) in &planned {
        if !bases.contains(&t.base) {
            bases.push(t.base.clone());
        }
    }
    for base in bases {
        let files: Vec<&(FileId, volume::Target)> =
            planned.iter().filter(|(_, t)| t.base == base).collect();
        if stop.load(Ordering::Relaxed) {
            out.stopped = true;
            break;
        }
        // Sesi dan indeks harus tercatat sebelum file pertama dipindah.
        let opened = create_session(&base, now).and_then(|(name, dir)| {
            let m = Manifest {
                format: manifest::FORMAT,
                app_version: env!("CARGO_PKG_VERSION").to_string(),
                session: name,
                created_at: now.to_rfc3339_opts(SecondsFormat::Secs, false),
                entries: Vec::new(),
            };
            m.save(&dir)?;
            index.add(&dir)?;
            Ok((dir, m))
        });
        let (dir, mut m) = match opened {
            Ok(x) => x,
            Err(e) => {
                for (id, _) in files {
                    done += 1;
                    out.skipped.push((
                        result.file(*id).path.clone(),
                        format!(
                            "folder karantina {} tidak bisa dipakai: {e}",
                            base.display()
                        ),
                    ));
                }
                continue;
            }
        };
        let batch = (files.len() / 200).clamp(1, 100);
        for chunk in files.chunks(batch) {
            if stop.load(Ordering::Relaxed) {
                out.stopped = true;
                break;
            }
            let mut jobs = Vec::with_capacity(chunk.len());
            for (id, t) in chunk {
                match prepare(
                    result,
                    selection,
                    *id,
                    &dir,
                    t.cross_volume || cfg.force_copy,
                ) {
                    Ok(j) => jobs.push(j),
                    Err(e) => {
                        done += 1;
                        out.skipped.push((result.file(*id).path.clone(), e));
                    }
                }
            }
            let first = m.entries.len();
            m.entries.extend(jobs.iter().map(|j| j.entry.clone()));
            if let Err(e) = m.save(&dir) {
                m.entries.truncate(first);
                for j in &jobs {
                    done += 1;
                    out.skipped.push((
                        result.file(j.id).path.clone(),
                        format!("manifest tidak bisa ditulis: {e}"),
                    ));
                }
                continue;
            }
            let mut finished = Vec::with_capacity(jobs.len());
            for j in &jobs {
                let path = &result.file(j.id).path;
                if stop.load(Ordering::Relaxed) {
                    out.stopped = true;
                    break;
                }
                progress(done, total, path);
                done += 1;
                match move_one(result, selection, j, cfg.force_copy) {
                    Ok(method) => {
                        let mut e = j.entry.clone();
                        e.status = Status::Moved;
                        e.method = method;
                        finished.push(e);
                        out.moved.push(j.id);
                        out.moved_bytes += result.file(j.id).size;
                    }
                    Err(reason) => out.skipped.push((path.clone(), reason)),
                }
            }
            m.entries.truncate(first);
            m.entries.extend(finished);
            if let Err(e) = m.save(&dir) {
                // Entri `pending` di disk akan dirapikan saat aplikasi dibuka lagi.
                tracing::error!("manifest {} tidak bisa ditulis: {e}", dir.display());
            }
        }
        if m.entries.is_empty() {
            restore::cleanup_session(&dir, &m, &index);
        } else {
            out.sessions.push(dir);
        }
    }
    progress(done, total, Path::new(""));
    tracing::info!(
        "karantina selesai: {} dipindah ({}), {} dilewati",
        out.moved.len(),
        format::size(out.moved_bytes),
        out.skipped.len()
    );
    Ok(out)
}
