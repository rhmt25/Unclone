// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Lokasi data aplikasi.

use std::path::{Path, PathBuf};

/// Variabel lingkungan untuk memindahkan semua data aplikasi (mode portabel dan uji).
pub const DATA_ENV: &str = "UNCLONE_DATA_DIR";

#[derive(Debug, Clone)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub settings_file: PathBuf,
    pub lock_file: PathBuf,
    pub home: PathBuf,
}

impl Paths {
    pub fn under(base: &Path, home: PathBuf) -> Paths {
        Paths {
            data_dir: base.join("data"),
            log_dir: base.join("log"),
            settings_file: base.join("config").join("pengaturan.toml"),
            lock_file: base.join("data").join("unclone.lock"),
            home,
        }
    }

    pub fn detect() -> anyhow::Result<Paths> {
        let home = directories::BaseDirs::new()
            .map(|b| b.home_dir().to_path_buf())
            .ok_or_else(|| anyhow::anyhow!("Folder pengguna tidak ditemukan."))?;
        if let Some(base) = std::env::var_os(DATA_ENV) {
            return Ok(Paths::under(&PathBuf::from(base), home));
        }
        let dirs = directories::ProjectDirs::from("", "", "Unclone")
            .ok_or_else(|| anyhow::anyhow!("Folder data aplikasi tidak ditemukan."))?;
        let data = dirs.data_local_dir().to_path_buf();
        Ok(Paths {
            log_dir: data.join("log"),
            lock_file: data.join("unclone.lock"),
            settings_file: dirs.config_dir().join("pengaturan.toml"),
            data_dir: data,
            home,
        })
    }
}
