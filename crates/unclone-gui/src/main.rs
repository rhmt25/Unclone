// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod paths;
mod teks;
mod theme;
mod views;
mod widgets;
mod worker;

#[cfg(test)]
mod app_tests;

use paths::Paths;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Arc;
use tracing_appender::rolling::{RollingFileAppender, Rotation};

fn message(text: &str) {
    rfd::MessageDialog::new()
        .set_title(teks::APP)
        .set_description(text)
        .set_level(rfd::MessageLevel::Warning)
        .show();
}

/// Log harian di folder data, tujuh berkas terakhir disimpan.
fn init_log(paths: &Paths) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    std::fs::create_dir_all(&paths.log_dir).ok()?;
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("unclone")
        .filename_suffix("log")
        .max_log_files(7)
        .build(&paths.log_dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .try_init()
        .ok()?;
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        previous(info);
    }));
    Some(guard)
}

/// Kunci satu instance. Kunci dipegang selama proses hidup.
fn lock_instance(paths: &Paths) -> anyhow::Result<bool> {
    if let Some(dir) = paths.lock_file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&paths.lock_file)?;
    let lock = Box::leak(Box::new(fd_lock::RwLock::new(file)));
    match lock.try_write() {
        Ok(guard) => {
            std::mem::forget(guard);
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn run() -> anyhow::Result<()> {
    let paths = Paths::detect()?;
    if !lock_instance(&paths)? {
        message(teks::ALREADY_RUNNING);
        return Ok(());
    }
    let _log = init_log(&paths);
    tracing::info!("Unclone {} dibuka", env!("CARGO_PKG_VERSION"));

    // Folder yang diseret ke ikon aplikasi langsung masuk daftar.
    let folders: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();

    let icon = egui::IconData {
        rgba: include_bytes!("../assets/icon/unclone-64.rgba").to_vec(),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(teks::APP)
            .with_app_id("unclone")
            .with_inner_size(theme::size::WINDOW)
            .with_min_inner_size(theme::size::WINDOW_MIN)
            .with_icon(Arc::new(icon))
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        teks::APP,
        options,
        Box::new(move |cc| {
            let mut app = app::App::new(&cc.egui_ctx, paths);
            for f in &folders {
                app.add_folder(f);
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn main() {
    if let Err(e) = run() {
        tracing::error!("gagal: {e:#}");
        message(&teks::startup_failed(&format!("{e:#}")));
        std::process::exit(1);
    }
}
