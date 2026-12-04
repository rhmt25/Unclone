// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Hash BLAKE3: sampel (awal + akhir) dan penuh.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub const SAMPLE: u64 = 16 * 1024;
/// File sebesar ini atau lebih kecil langsung di-hash penuh.
pub const SMALL_FILE: u64 = 2 * SAMPLE;
pub const BLOCK: usize = 1024 * 1024;

#[derive(Debug)]
pub enum HashError {
    Cancelled,
    Io(io::Error),
}

impl From<io::Error> for HashError {
    fn from(e: io::Error) -> Self {
        HashError::Io(e)
    }
}

/// Hash 16 KiB awal dan 16 KiB akhir. Hanya untuk file lebih besar dari `SMALL_FILE`.
pub fn sample(path: &Path, size: u64) -> io::Result<[u8; 32]> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; SAMPLE as usize];
    let mut h = blake3::Hasher::new();
    f.read_exact(&mut buf)?;
    h.update(&buf);
    f.seek(SeekFrom::Start(size.saturating_sub(SAMPLE)))?;
    f.read_exact(&mut buf)?;
    h.update(&buf);
    Ok(*h.finalize().as_bytes())
}

/// Hash seluruh isi per blok 1 MiB. `on_bytes` dipanggil setelah tiap blok.
/// Mengembalikan hash dan jumlah byte yang dibaca.
pub fn full(
    path: &Path,
    cancel: &AtomicBool,
    mut on_bytes: impl FnMut(u64),
) -> Result<([u8; 32], u64), HashError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(HashError::Cancelled);
    }
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut buf = vec![0u8; (len.min(BLOCK as u64) as usize).max(4096)];
    let mut h = blake3::Hasher::new();
    let mut total = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(HashError::Cancelled);
        }
        let n = match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        h.update(&buf[..n]);
        total += n as u64;
        on_bytes(n as u64);
    }
    Ok((*h.finalize().as_bytes(), total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_ignores_middle_but_full_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let mut data = vec![7u8; 100_000];
        let a = dir.path().join("a");
        std::fs::write(&a, &data).unwrap();
        data[50_000] = 8;
        let b = dir.path().join("b");
        std::fs::write(&b, &data).unwrap();
        let no = AtomicBool::new(false);
        assert_eq!(sample(&a, 100_000).unwrap(), sample(&b, 100_000).unwrap());
        assert_ne!(
            full(&a, &no, |_| {}).unwrap().0,
            full(&b, &no, |_| {}).unwrap().0
        );
    }

    #[test]
    fn cancel_stops_hashing() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        std::fs::write(&a, vec![1u8; 10]).unwrap();
        let yes = AtomicBool::new(true);
        assert!(matches!(full(&a, &yes, |_| {}), Err(HashError::Cancelled)));
    }
}
