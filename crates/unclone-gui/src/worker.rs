// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Pekerjaan latar di thread terpisah, melapor lewat channel.

use chrono::Local;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use unclone_core::model::ScanResult;
use unclone_core::quarantine::{self, restore, Outcome};
use unclone_core::scan::{scan, ScanError, ScanEvent, ScanOptions};
use unclone_core::select::Selection;

pub enum WorkerEvent {
    Scan(ScanEvent),
    ScanDone(Box<ScanResult>),
    QuarantineProgress {
        done: u64,
        total: u64,
        current: PathBuf,
    },
    QuarantineDone(Box<Outcome>),
    Restored(Result<restore::RestoreReport, String>),
    Trashed(Result<u64, String>),
    Cancelled,
    Failed(String),
}

pub struct Worker {
    pub events: Receiver<WorkerEvent>,
    cancel: Arc<AtomicBool>,
}

impl Worker {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelling(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "galat tak terduga".into())
}

/// Jalankan `job` di thread baru. Panic ditangkap dan dikirim sebagai `Failed`.
pub fn spawn(
    ctx: egui::Context,
    job: impl FnOnce(&Sender<WorkerEvent>, &AtomicBool) -> WorkerEvent + Send + 'static,
) -> Worker {
    let (tx, rx) = unbounded();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let failed = tx.clone();
    let spawned = std::thread::Builder::new()
        .name("unclone-kerja".into())
        .spawn(move || {
            let last = catch_unwind(AssertUnwindSafe(|| job(&tx, &flag)))
                .unwrap_or_else(|p| WorkerEvent::Failed(panic_text(p)));
            // Penerima sudah hilang berarti aplikasi sedang ditutup.
            let _ = tx.send(last);
            ctx.request_repaint();
        });
    if let Err(e) = spawned {
        let _ = failed.send(WorkerEvent::Failed(e.to_string()));
    }
    Worker { events: rx, cancel }
}

pub fn scan_job(ctx: egui::Context, options: ScanOptions) -> Worker {
    spawn(ctx, move |tx, cancel| {
        let emit = |e: ScanEvent| {
            let _ = tx.send(WorkerEvent::Scan(e));
        };
        match scan(&options, &emit, cancel) {
            Ok(r) => WorkerEvent::ScanDone(Box::new(r)),
            Err(ScanError::Cancelled) => WorkerEvent::Cancelled,
            Err(e) => WorkerEvent::Failed(e.to_string()),
        }
    })
}

pub fn quarantine_job(
    ctx: egui::Context,
    result: Arc<ScanResult>,
    selection: Selection,
    config: quarantine::Config,
) -> Worker {
    spawn(ctx, move |tx, stop| {
        let last = std::cell::Cell::new(None::<Instant>);
        let progress = |done: u64, total: u64, current: &std::path::Path| {
            let due = last
                .get()
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(50));
            if due || done == total {
                last.set(Some(Instant::now()));
                let _ = tx.send(WorkerEvent::QuarantineProgress {
                    done,
                    total,
                    current: current.to_path_buf(),
                });
            }
        };
        match quarantine::run(&result, &selection, &config, Local::now(), &progress, stop) {
            Ok(o) => WorkerEvent::QuarantineDone(Box::new(o)),
            Err(e) => WorkerEvent::Failed(e.to_string()),
        }
    })
}

pub fn restore_job(
    ctx: egui::Context,
    data_dir: PathBuf,
    session: PathBuf,
    indices: Vec<usize>,
) -> Worker {
    spawn(ctx, move |_, _| {
        WorkerEvent::Restored(
            restore::restore(&data_dir, &session, &indices, false).map_err(|e| e.to_string()),
        )
    })
}

pub fn trash_job(
    ctx: egui::Context,
    data_dir: PathBuf,
    session: PathBuf,
    trasher: fn(&std::path::Path) -> Result<(), String>,
) -> Worker {
    spawn(ctx, move |_, _| {
        WorkerEvent::Trashed(restore::trash_session(&data_dir, &session, &trasher))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_becomes_failed() {
        let w = spawn(egui::Context::default(), |_, _| panic!("meledak"));
        match w.events.recv_timeout(Duration::from_secs(5)).unwrap() {
            WorkerEvent::Failed(m) => assert_eq!(m, "meledak"),
            _ => panic!("harus Failed"),
        }
    }
}
