// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Operasi berkas yang aman: tulis atomik dan pindah tanpa menimpa.
//!
//! Satu-satunya penghapusan di sini adalah sumber yang sudah dipindahkan dengan
//! selamat (tautan kedua atau salinan terverifikasi) dan sisa salinan setengah jadi.

use crate::scan::hash;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Rename,
    CopyVerifyDelete,
}

#[derive(Debug, thiserror::Error)]
pub enum MoveError {
    #[error("Tujuan sudah berisi file lain")]
    DestinationExists,
    #[error("Disk tujuan penuh")]
    DiskFull,
    #[error("Isi file tidak sama dengan saat dipindai")]
    Mismatch,
    #[error("File sedang dipakai program lain")]
    InUse,
    #[error("Izin akses ditolak")]
    Permission,
    #[error("File tidak ditemukan")]
    NotFound,
    #[error("{0}")]
    Io(io::Error),
}

impl From<io::Error> for MoveError {
    fn from(e: io::Error) -> Self {
        if cfg!(windows) && matches!(e.raw_os_error(), Some(32) | Some(33)) {
            return MoveError::InUse;
        }
        match e.kind() {
            io::ErrorKind::AlreadyExists => MoveError::DestinationExists,
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => MoveError::DiskFull,
            io::ErrorKind::PermissionDenied => MoveError::Permission,
            io::ErrorKind::NotFound => MoveError::NotFound,
            io::ErrorKind::ResourceBusy => MoveError::InUse,
            _ => MoveError::Io(e),
        }
    }
}

pub fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn suffixed(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

pub fn partial_path(dst: &Path) -> PathBuf {
    suffixed(dst, ".partial")
}

/// Tulis lewat berkas sementara lalu `rename`, sehingga isi lama tidak pernah setengah.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = suffixed(path, ".tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    // Windows kadang menolak sesaat bila antivirus sedang membaca berkas lama.
    let mut tries = 0;
    loop {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(e) => return Err(e),
        }
    }
}

/// Pindahkan dalam satu volume tanpa menimpa. `Ok(false)` berarti lintas volume.
fn move_same_volume(src: &Path, dst: &Path) -> Result<bool, MoveError> {
    let readonly = fs::metadata(src)?.permissions().readonly();
    if !readonly {
        // Tautan kedua gagal secara atomik bila tujuan sudah ada.
        match fs::hard_link(src, dst) {
            Ok(()) => {
                return match fs::remove_file(src) {
                    Ok(()) => Ok(true),
                    Err(e) => {
                        let _ = fs::remove_file(dst);
                        Err(e.into())
                    }
                };
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(MoveError::DestinationExists)
            }
            // Sistem berkas tanpa hardlink (FAT, exFAT) atau lintas volume.
            Err(_) => {}
        }
    }
    if exists(dst) {
        return Err(MoveError::DestinationExists);
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Salin ke `partial`, verifikasi isi sumber dan salinan terhadap `expected`.
fn copy_verified(src: &Path, partial: &Path, expected: &[u8; 32]) -> Result<(), MoveError> {
    let mut input = File::open(src)?;
    let meta = input.metadata()?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(partial)?;
    let mut buf = vec![0u8; hash::BLOCK];
    let mut hasher = blake3::Hasher::new();
    loop {
        let n = match input.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        hasher.update(&buf[..n]);
        output.write_all(&buf[..n])?;
    }
    if hasher.finalize().as_bytes() != expected {
        return Err(MoveError::Mismatch);
    }
    if let Ok(modified) = meta.modified() {
        output.set_times(FileTimes::new().set_modified(modified))?;
    }
    output.sync_all()?;
    drop(output);
    match hash::full(partial, &AtomicBool::new(false), |_| {}) {
        Ok((h, _)) if h == *expected => {}
        Ok(_) => return Err(MoveError::Mismatch),
        Err(hash::HashError::Io(e)) => return Err(e.into()),
        Err(hash::HashError::Cancelled) => return Err(MoveError::Mismatch),
    }
    fs::set_permissions(partial, meta.permissions())?;
    Ok(())
}

#[allow(clippy::permissions_set_readonly_false)]
fn make_writable(p: &Path) {
    if let Ok(m) = fs::metadata(p) {
        let mut perm = m.permissions();
        if cfg!(windows) && perm.readonly() {
            perm.set_readonly(false);
            let _ = fs::set_permissions(p, perm);
        }
    }
}

/// Buang berkas milik kita sendiri (salinan setengah jadi).
fn discard(p: &Path) {
    if exists(p) {
        make_writable(p);
        let _ = fs::remove_file(p);
    }
}

fn copy_then_delete(src: &Path, dst: &Path, expected: &[u8; 32]) -> Result<(), MoveError> {
    let partial = partial_path(dst);
    if exists(dst) || exists(&partial) {
        return Err(MoveError::DestinationExists);
    }
    let copied = copy_verified(src, &partial, expected).and_then(|()| {
        match move_same_volume(&partial, dst) {
            Ok(true) => Ok(()),
            Ok(false) => Err(MoveError::Io(io::Error::other("rename gagal"))),
            Err(e) => Err(e),
        }
    });
    if let Err(e) = copied {
        discard(&partial);
        return Err(e);
    }
    let readonly = fs::metadata(src).is_ok_and(|m| m.permissions().readonly());
    if readonly {
        make_writable(src);
    }
    if let Err(e) = fs::remove_file(src) {
        // Asli tidak bisa dibuang: batalkan salinan agar tidak ada file ganda.
        if readonly {
            if let Ok(m) = fs::metadata(dst) {
                let _ = fs::set_permissions(src, m.permissions());
            }
        }
        discard(dst);
        return Err(e.into());
    }
    Ok(())
}

/// Pindahkan `src` ke `dst` tanpa pernah menimpa. Bila lintas volume (atau `force_copy`):
/// salin, verifikasi BLAKE3 terhadap `expected`, baru buang asli.
pub fn move_file(
    src: &Path,
    dst: &Path,
    expected: &[u8; 32],
    force_copy: bool,
) -> Result<Method, MoveError> {
    if let Some(dir) = dst.parent() {
        fs::create_dir_all(dir)?;
    }
    if exists(dst) {
        return Err(MoveError::DestinationExists);
    }
    if !force_copy && move_same_volume(src, dst)? {
        return Ok(Method::Rename);
    }
    copy_then_delete(src, dst, expected)?;
    Ok(Method::CopyVerifyDelete)
}

/// Hapus folder kosong secara rekursif; folder berisi file dibiarkan.
pub fn remove_empty_dirs(dir: &Path) {
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                remove_empty_dirs(&e.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(b: &[u8]) -> [u8; 32] {
        *blake3::hash(b).as_bytes()
    }

    #[test]
    fn never_overwrites() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        fs::write(&a, "satu").unwrap();
        fs::write(&b, "dua").unwrap();
        for force in [false, true] {
            assert!(matches!(
                move_file(&a, &b, &digest(b"satu"), force),
                Err(MoveError::DestinationExists)
            ));
        }
        assert_eq!(fs::read_to_string(&a).unwrap(), "satu");
        assert_eq!(fs::read_to_string(&b).unwrap(), "dua");
    }

    #[test]
    fn copy_mismatch_keeps_source_and_leaves_nothing() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("x").join("b"));
        fs::write(&a, "isi").unwrap();
        assert!(matches!(
            move_file(&a, &b, &digest(b"lain"), true),
            Err(MoveError::Mismatch)
        ));
        assert!(a.exists() && !b.exists() && !partial_path(&b).exists());
    }

    #[test]
    fn moves_readonly_files_both_ways() {
        for force in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let (a, b) = (d.path().join("a"), d.path().join("b"));
            fs::write(&a, "isi").unwrap();
            let mut p = fs::metadata(&a).unwrap().permissions();
            p.set_readonly(true);
            fs::set_permissions(&a, p).unwrap();
            move_file(&a, &b, &digest(b"isi"), force).unwrap();
            assert!(!a.exists());
            assert_eq!(fs::read_to_string(&b).unwrap(), "isi");
            assert!(fs::metadata(&b).unwrap().permissions().readonly());
            make_writable(&b);
        }
    }

    #[test]
    fn copy_keeps_modified_time() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        fs::write(&a, "isi").unwrap();
        let before = fs::metadata(&a).unwrap().modified().unwrap();
        assert_eq!(
            move_file(&a, &b, &digest(b"isi"), true).unwrap(),
            Method::CopyVerifyDelete
        );
        assert_eq!(fs::metadata(&b).unwrap().modified().unwrap(), before);
    }
}
