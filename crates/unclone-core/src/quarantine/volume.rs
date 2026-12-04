// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Deteksi volume dan lokasi karantina.

use crate::safety::{self, QUARANTINE_DIR_NAME};
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

/// Akar volume tempat `path` berada: `C:\`, `\\server\share\`, atau titik pasang di Unix.
#[cfg(windows)]
pub fn volume_root(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut root = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Prefix(p) => root.push(p.as_os_str()),
            Component::RootDir => {
                root.push(r"\");
                break;
            }
            _ => break,
        }
    }
    root
}

#[cfg(unix)]
pub fn volume_root(path: &Path) -> PathBuf {
    use std::os::unix::fs::MetadataExt;
    let Some(existing) = path.ancestors().find(|p| p.exists()) else {
        return PathBuf::from("/");
    };
    let Ok(dev) = std::fs::metadata(existing).map(|m| m.dev()) else {
        return PathBuf::from("/");
    };
    existing
        .ancestors()
        .take_while(|p| std::fs::metadata(p).is_ok_and(|m| m.dev() == dev))
        .last()
        .unwrap_or(existing)
        .to_path_buf()
}

pub fn same_volume(a: &Path, b: &Path) -> bool {
    safety::comparable(&volume_root(a)) == safety::comparable(&volume_root(b))
}

/// Bisakah folder `dir` (atau induk terdekat yang ada) ditulisi?
fn writable(dir: &Path) -> bool {
    let Some(existing) = dir.ancestors().find(|p| p.exists()) else {
        return false;
    };
    let probe = existing.join(format!(".unclone-uji-{}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(f) => {
            drop(f);
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Folder karantina (tempat folder sesi dibuat).
    pub base: PathBuf,
    /// Pemindahan harus lewat salin, verifikasi, lalu hapus.
    pub cross_volume: bool,
}

/// Lokasi karantina untuk file yang berada di volume `file`.
pub fn target(file: &Path, home: &Path, custom: Option<&Path>) -> Target {
    if let Some(dir) = custom {
        return Target {
            base: dir.to_path_buf(),
            cross_volume: !same_volume(file, dir),
        };
    }
    let home_base = home.join(QUARANTINE_DIR_NAME);
    if same_volume(file, home) {
        return Target {
            base: home_base,
            cross_volume: false,
        };
    }
    let local = volume_root(file).join(QUARANTINE_DIR_NAME);
    if writable(&local) {
        Target {
            base: local,
            cross_volume: false,
        }
    } else {
        Target {
            base: home_base,
            cross_volume: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn roots() {
        assert_eq!(volume_root(Path::new(r"C:\a\b")), PathBuf::from(r"C:\"));
        assert_eq!(
            volume_root(Path::new(r"\\server\share\a")),
            PathBuf::from(r"\\server\share\")
        );
        assert!(!same_volume(Path::new(r"C:\a"), Path::new(r"D:\a")));
        assert!(same_volume(Path::new(r"c:\a"), Path::new(r"C:\b")));
    }

    #[test]
    fn same_volume_uses_home_folder() {
        let d = tempfile::tempdir().unwrap();
        let t = target(&d.path().join("a"), d.path(), None);
        assert_eq!(t.base, d.path().join(QUARANTINE_DIR_NAME));
        assert!(!t.cross_volume);
        assert!(!t.base.exists(), "pratinjau tidak boleh membuat folder");
    }

    #[test]
    fn custom_directory_wins() {
        let d = tempfile::tempdir().unwrap();
        let custom = d.path().join("pilihan");
        let t = target(&d.path().join("a"), d.path(), Some(&custom));
        assert_eq!(t.base, custom);
    }
}
