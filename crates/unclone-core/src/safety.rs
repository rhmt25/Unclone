// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Folder terlarang, folder yang selalu dilewati, dan atribut file.

use std::fs::Metadata;
use std::path::{Component, Path, PathBuf};

/// Nama folder karantina bawaan.
pub const QUARANTINE_DIR_NAME: &str = "Unclone Karantina";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootError {
    NotFound,
    NotADirectory,
    SystemFolder,
    Link,
    Quarantine,
    Unreadable(String),
}

impl std::fmt::Display for RootError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RootError::NotFound => f.write_str("Folder tidak ditemukan."),
            RootError::NotADirectory => f.write_str("Itu file, bukan folder. Pilih folder."),
            RootError::SystemFolder => f.write_str(
                "Folder sistem tidak bisa dipindai karena memindahkan isinya bisa merusak komputer.",
            ),
            RootError::Link => f.write_str(
                "Folder itu pintasan (symlink atau junction). Pilih folder tujuannya langsung.",
            ),
            RootError::Quarantine => f.write_str("Folder karantina tidak bisa dipindai."),
            RootError::Unreadable(e) => write!(f, "Folder tidak bisa dibaca: {e}"),
        }
    }
}

impl std::error::Error for RootError {}

/// Komponen path yang bisa dibandingkan; tidak peka huruf besar/kecil di Windows.
pub fn comparable(path: &Path) -> Vec<String> {
    path.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .map(|c| {
            let s = c.as_os_str().to_string_lossy().into_owned();
            if cfg!(windows) {
                let s = s.to_lowercase();
                s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s)
            } else {
                s
            }
        })
        .collect()
}

/// `true` bila `child` sama dengan atau berada di dalam `parent`.
pub fn is_within(child: &Path, parent: &Path) -> bool {
    let c = comparable(child);
    let p = comparable(parent);
    c.len() >= p.len() && c[..p.len()] == p[..]
}

fn forbidden_list() -> &'static [Vec<String>] {
    static LIST: std::sync::OnceLock<Vec<Vec<String>>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let mut v: Vec<PathBuf> = Vec::new();
        if cfg!(windows) {
            let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
            for name in [
                "Windows",
                "Program Files",
                "Program Files (x86)",
                "ProgramData",
            ] {
                v.push(PathBuf::from(format!(r"{drive}\{name}")));
            }
            for key in [
                "SystemRoot",
                "ProgramFiles",
                "ProgramFiles(x86)",
                "ProgramData",
            ] {
                if let Some(p) = std::env::var_os(key) {
                    v.push(PathBuf::from(p));
                }
            }
        } else {
            for p in [
                "/usr", "/bin", "/sbin", "/etc", "/proc", "/sys", "/dev", "/boot",
            ] {
                v.push(PathBuf::from(p));
            }
            if cfg!(target_os = "macos") {
                for p in ["/System", "/Library", "/private/etc"] {
                    v.push(PathBuf::from(p));
                }
            }
        }
        v.iter().map(|p| comparable(p)).collect()
    })
}

/// Folder sistem yang tidak boleh dipindai maupun dimasuki.
pub fn is_forbidden(path: &Path) -> bool {
    let c = comparable(path);
    forbidden_list()
        .iter()
        .any(|f| c.len() >= f.len() && c[..f.len()] == f[..])
}

/// Folder yang selalu dilewati, apa pun pengaturannya.
pub fn is_always_skipped(name: &str) -> bool {
    let n = name.to_lowercase();
    n == QUARANTINE_DIR_NAME.to_lowercase()
        || n == "$recycle.bin"
        || n == "system volume information"
        || n == ".spotlight-v100"
        || n.starts_with(".trash")
}

pub fn is_hidden(name: &str, meta: &Metadata) -> bool {
    name.starts_with('.') || windows_attributes(meta) & 0x2 != 0
}

/// File yang isinya hanya ada di cloud; membacanya akan memicu unduhan.
/// Hanya terdeteksi di Windows.
pub fn is_cloud_placeholder(meta: &Metadata) -> bool {
    is_cloud_attributes(windows_attributes(meta))
}

fn is_cloud_attributes(attributes: u32) -> bool {
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    attributes & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(windows)]
fn windows_attributes(meta: &Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes()
}

#[cfg(not(windows))]
fn windows_attributes(_meta: &Metadata) -> u32 {
    0
}

/// Periksa folder yang dipilih pengguna dan kembalikan path absolutnya.
pub fn validate_root(path: &Path) -> Result<PathBuf, RootError> {
    let abs = std::path::absolute(path).map_err(|e| RootError::Unreadable(e.to_string()))?;
    let meta = std::fs::symlink_metadata(&abs).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => RootError::NotFound,
        _ => RootError::Unreadable(e.to_string()),
    })?;
    if meta.file_type().is_symlink() {
        return Err(RootError::Link);
    }
    if !meta.is_dir() {
        return Err(RootError::NotADirectory);
    }
    if is_forbidden(&abs) {
        return Err(RootError::SystemFolder);
    }
    if abs.components().any(|c| {
        c.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(QUARANTINE_DIR_NAME)
    }) {
        return Err(RootError::Quarantine);
    }
    Ok(abs)
}

/// Gabungkan folder yang tumpang tindih; induk menang.
/// Mengembalikan (yang dipindai, pasangan (digabung, induknya)).
pub fn merge_roots(roots: &[PathBuf]) -> (Vec<PathBuf>, Vec<(PathBuf, PathBuf)>) {
    let mut order: Vec<usize> = (0..roots.len()).collect();
    order.sort_by_key(|&i| comparable(&roots[i]).len());
    let mut kept: Vec<usize> = Vec::new();
    let mut merged = Vec::new();
    for i in order {
        match kept.iter().find(|&&k| is_within(&roots[i], &roots[k])) {
            Some(&parent) => merged.push((roots[i].clone(), roots[parent].clone())),
            None => kept.push(i),
        }
    }
    // Pertahankan urutan pilihan pengguna.
    kept.sort_unstable();
    (kept.into_iter().map(|i| roots[i].clone()).collect(), merged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_roots_merge_into_parent() {
        let base = std::env::temp_dir().join("a");
        let child = base.join("b").join("c");
        let other = std::env::temp_dir().join("ab");
        let (kept, merged) =
            merge_roots(&[child.clone(), base.clone(), other.clone(), base.clone()]);
        assert_eq!(kept, vec![base.clone(), other]);
        assert_eq!(merged.len(), 2);
        assert!(merged.iter().any(|(c, p)| *c == child && *p == base));
    }

    #[test]
    fn system_folders_are_forbidden() {
        if cfg!(windows) {
            assert!(is_forbidden(Path::new(r"C:\Windows\System32")));
            assert!(is_forbidden(Path::new(r"c:\program files\App")));
            assert!(!is_forbidden(Path::new(r"C:\Windows-saya")));
        } else {
            assert!(is_forbidden(Path::new("/etc/ssh")));
            assert!(is_forbidden(Path::new("/usr")));
            assert!(!is_forbidden(Path::new("/usrdata")));
        }
        assert!(!is_forbidden(&std::env::temp_dir()));
    }

    #[test]
    fn always_skipped_names() {
        for n in [
            "$RECYCLE.BIN",
            "System Volume Information",
            ".Trashes",
            ".Trash-1000",
            "unclone karantina",
        ] {
            assert!(is_always_skipped(n), "{n}");
        }
        assert!(!is_always_skipped("Trash"));
    }

    #[test]
    fn cloud_attributes() {
        assert!(is_cloud_attributes(0x40_0000));
        assert!(is_cloud_attributes(0x1000));
        assert!(!is_cloud_attributes(0x20));
    }

    #[test]
    fn root_validation() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f.txt");
        std::fs::write(&file, "x").unwrap();
        assert!(validate_root(dir.path()).is_ok());
        assert_eq!(validate_root(&file), Err(RootError::NotADirectory));
        assert_eq!(
            validate_root(&dir.path().join("tidak-ada")),
            Err(RootError::NotFound)
        );
        let q = dir.path().join(QUARANTINE_DIR_NAME);
        std::fs::create_dir(&q).unwrap();
        assert_eq!(validate_root(&q), Err(RootError::Quarantine));
    }
}
