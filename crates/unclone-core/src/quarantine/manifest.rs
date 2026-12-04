// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Manifest per sesi, indeks sesi, dan pemetaan path.

use super::fsops::{self, Method};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

pub const FORMAT: u32 = 1;
pub const MANIFEST_FILE: &str = "manifest.json";
pub const FILES_DIR: &str = "files";
pub const INDEX_FILE: &str = "sessions.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Moved,
    Restored,
    Trashed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub original: String,
    /// Path relatif terhadap folder sesi, selalu diawali `files/`.
    pub stored: String,
    pub size: u64,
    pub modified: String,
    pub blake3: String,
    pub kept_copy: String,
    pub status: Status,
    pub method: Method,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Entry {
    pub fn hash(&self) -> Option<[u8; 32]> {
        blake3::Hash::from_hex(&self.blake3)
            .ok()
            .map(|h| *h.as_bytes())
    }

    /// Path asli, bila aman dipakai (absolut dan tanpa `..`).
    pub fn original_path(&self) -> Option<PathBuf> {
        let p = PathBuf::from(&self.original);
        let safe = p.is_absolute()
            && !p
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir));
        safe.then_some(p)
    }

    /// Path di karantina, bila tetap berada di dalam folder `files/` sesi.
    pub fn stored_path(&self, session: &Path) -> Option<PathBuf> {
        let mut parts = self.stored.split('/');
        if parts.next() != Some(FILES_DIR) {
            return None;
        }
        let mut out = session.join(FILES_DIR);
        let mut any = false;
        for part in parts {
            if part.is_empty() || part == "." || part == ".." {
                return None;
            }
            if cfg!(windows) && (part.contains('\\') || part.contains(':')) {
                return None;
            }
            out.push(part);
            any = true;
        }
        any.then_some(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub app_version: String,
    pub session: String,
    pub created_at: String,
    pub entries: Vec<Entry>,
}

impl Manifest {
    pub fn load(session: &Path) -> io::Result<Manifest> {
        let bytes = std::fs::read(session.join(MANIFEST_FILE))?;
        let m: Manifest = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
        if m.format != FORMAT {
            return Err(io::Error::other(format!(
                "format manifest {} tidak dikenal",
                m.format
            )));
        }
        Ok(m)
    }

    pub fn save(&self, session: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        fsops::write_atomic(&session.join(MANIFEST_FILE), &bytes)
    }
}

/// Cerminan path asli di dalam `files/`:
/// `C:\a\b` → `files/C/a/b`, `\\server\share\a` → `files/UNC/server/share/a`,
/// `/home/x/a` → `files/home/x/a`.
pub fn stored_relative(original: &str) -> Option<String> {
    let bytes = original.as_bytes();
    let windows = original.starts_with(r"\\")
        || (bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':');
    let mut parts: Vec<String> = vec![FILES_DIR.to_string()];
    let rest = if windows {
        let mut s = original;
        if let Some(v) = s.strip_prefix(r"\\?\UNC\") {
            parts.push("UNC".into());
            s = v;
        } else if let Some(v) = s.strip_prefix(r"\\?\") {
            s = v;
        } else if let Some(v) = s.strip_prefix(r"\\") {
            parts.push("UNC".into());
            s = v;
        }
        let b = s.as_bytes();
        if b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            parts.push((b[0] as char).to_ascii_uppercase().to_string());
            s = &s[2..];
        }
        s.split(['\\', '/']).collect::<Vec<_>>()
    } else {
        original.strip_prefix('/')?.split('/').collect()
    };
    let mut any = false;
    for p in rest {
        if p.is_empty() {
            continue;
        }
        if p == "." || p == ".." || (windows && p.contains(':')) {
            return None;
        }
        parts.push(p.to_string());
        any = true;
    }
    any.then(|| parts.join("/"))
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct IndexData {
    sessions: Vec<PathBuf>,
}

/// Daftar folder sesi, agar sesi di drive lain tetap ditemukan.
pub struct Index {
    path: PathBuf,
}

impl Index {
    pub fn new(data_dir: &Path) -> Index {
        Index {
            path: data_dir.join(INDEX_FILE),
        }
    }

    pub fn sessions(&self) -> io::Result<Vec<PathBuf>> {
        match std::fs::read(&self.path) {
            Ok(b) => match serde_json::from_slice::<IndexData>(&b) {
                Ok(d) => Ok(d.sessions),
                Err(e) => {
                    // Simpan salinan sebelum indeks ditulis ulang.
                    let _ = std::fs::copy(&self.path, self.path.with_extension("json.rusak"));
                    tracing::error!("indeks sesi rusak: {e}");
                    Ok(Vec::new())
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    fn write(&self, sessions: Vec<PathBuf>) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(&IndexData { sessions }).map_err(io::Error::other)?;
        fsops::write_atomic(&self.path, &bytes)
    }

    pub fn add(&self, session: &Path) -> io::Result<()> {
        let mut s = self.sessions()?;
        if !s.iter().any(|p| p == session) {
            s.push(session.to_path_buf());
        }
        self.write(s)
    }

    pub fn remove(&self, session: &Path) -> io::Result<()> {
        let mut s = self.sessions()?;
        s.retain(|p| p != session);
        self.write(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_mapping() {
        assert_eq!(
            stored_relative(r"C:\Users\rafi\foto (1).jpg").unwrap(),
            "files/C/Users/rafi/foto (1).jpg"
        );
        assert_eq!(stored_relative(r"d:\a.txt").unwrap(), "files/D/a.txt");
        assert_eq!(
            stored_relative(r"\\server\share\a.txt").unwrap(),
            "files/UNC/server/share/a.txt"
        );
        assert_eq!(
            stored_relative(r"\\?\UNC\server\share\a.txt").unwrap(),
            "files/UNC/server/share/a.txt"
        );
        assert_eq!(stored_relative(r"\\?\C:\a\b").unwrap(), "files/C/a/b");
        assert_eq!(
            stored_relative("/home/x/a.txt").unwrap(),
            "files/home/x/a.txt"
        );
        assert_eq!(stored_relative(r"/tmp/a\b").unwrap(), r"files/tmp/a\b");
        assert_eq!(stored_relative("relatif/a"), None);
        assert_eq!(stored_relative("/a/../b"), None);
        assert_eq!(stored_relative(r"C:\"), None);
    }

    fn entry(stored: &str, original: &str) -> Entry {
        Entry {
            original: original.into(),
            stored: stored.into(),
            size: 1,
            modified: String::new(),
            blake3: "0".repeat(64),
            kept_copy: String::new(),
            status: Status::Moved,
            method: Method::Rename,
            note: None,
        }
    }

    #[test]
    fn rejects_paths_escaping_the_session() {
        let s = Path::new("sesi");
        assert!(entry("files/a/b", "x").stored_path(s).is_some());
        for bad in [
            "files/../x",
            "lain/x",
            "files",
            "files//x",
            "/etc/passwd",
            "files/./x",
        ] {
            assert!(entry(bad, "x").stored_path(s).is_none(), "{bad}");
        }
        assert!(entry("files/a", "relatif").original_path().is_none());
    }
}
