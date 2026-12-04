// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Pengaturan yang disimpan sebagai TOML.

use crate::quarantine::fsops;
use crate::scan::{ScanOptions, DEFAULT_SKIP};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Kosong berarti lokasi bawaan per drive.
    pub quarantine_dir: Option<PathBuf>,
    pub min_size: u64,
    pub skip_patterns: Vec<String>,
    pub include_hidden: bool,
    pub skip_cloud: bool,
    pub hdd_mode: bool,
    pub theme: ThemeChoice,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            quarantine_dir: None,
            min_size: 1024,
            skip_patterns: DEFAULT_SKIP.iter().map(|s| s.to_string()).collect(),
            include_hidden: false,
            skip_cloud: true,
            hdd_mode: false,
            theme: ThemeChoice::System,
        }
    }
}

impl Settings {
    /// Muat pengaturan. Berkas rusak atau tidak ada menghasilkan nilai bawaan;
    /// berkas rusak disalin ke `*.rusak` dan alasannya dikembalikan.
    pub fn load(path: &Path) -> (Settings, Option<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (Settings::default(), None)
            }
            Err(e) => return (Settings::default(), Some(e.to_string())),
        };
        match toml::from_str(&text) {
            Ok(s) => (s, None),
            Err(e) => {
                let _ = std::fs::copy(path, path.with_extension("toml.rusak"));
                (Settings::default(), Some(e.to_string()))
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        fsops::write_atomic(path, text.as_bytes())
    }

    pub fn scan_options(&self, roots: Vec<PathBuf>) -> ScanOptions {
        ScanOptions {
            roots,
            min_size: self.min_size,
            include_hidden: self.include_hidden,
            skip_patterns: self.skip_patterns.clone(),
            excluded: self.quarantine_dir.iter().cloned().collect(),
            hdd_mode: self.hdd_mode,
            skip_cloud: self.skip_cloud,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_missing_and_corrupt() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub").join("pengaturan.toml");
        assert_eq!(Settings::load(&p), (Settings::default(), None));
        let s = Settings {
            quarantine_dir: Some(dir.path().join("q")),
            min_size: 4096,
            theme: ThemeChoice::Dark,
            hdd_mode: true,
            ..Settings::default()
        };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), (s, None));
        std::fs::write(&p, "min_size = \"rusak\"").unwrap();
        let (loaded, warn) = Settings::load(&p);
        assert_eq!(loaded, Settings::default());
        assert!(warn.is_some());
        assert!(p.with_extension("toml.rusak").exists());
    }

    #[test]
    fn partial_file_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("pengaturan.toml");
        std::fs::write(&p, "hdd_mode = true\n").unwrap();
        let (s, warn) = Settings::load(&p);
        assert!(warn.is_none());
        assert!(s.hdd_mode);
        assert_eq!(s.min_size, 1024);
    }
}
