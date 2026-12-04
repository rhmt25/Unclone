// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Layar memindai.

use crate::app::Go;
use crate::teks;
use crate::theme::{self, size, space};
use crate::widgets::path_label;
use crate::worker::Worker;
use egui::{Key, Modifiers};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use unclone_core::format;
use unclone_core::scan::{Phase, ScanEvent};

pub struct State {
    pub worker: Worker,
    pub folders: usize,
    pub priority: Option<PathBuf>,
    pub phase: Phase,
    pub total_files: u64,
    pub total_bytes: u64,
    pub files: u64,
    pub bytes: u64,
    pub current: PathBuf,
    pub finished: Vec<(Phase, u64)>,
    phase_started: Instant,
}

impl State {
    pub fn new(worker: Worker, folders: usize, priority: Option<PathBuf>) -> State {
        State {
            worker,
            folders,
            priority,
            phase: Phase::Collect,
            total_files: 0,
            total_bytes: 0,
            files: 0,
            bytes: 0,
            current: PathBuf::new(),
            finished: Vec::new(),
            phase_started: Instant::now(),
        }
    }

    pub fn apply(&mut self, event: ScanEvent) {
        match event {
            ScanEvent::Phase {
                phase,
                total_files,
                total_bytes,
            } => {
                self.phase = phase;
                self.total_files = total_files;
                self.total_bytes = total_bytes;
                self.files = 0;
                self.bytes = 0;
                self.phase_started = Instant::now();
            }
            ScanEvent::Progress {
                files,
                bytes,
                current,
            } => {
                self.files = files;
                self.bytes = bytes;
                self.current = current;
            }
            ScanEvent::PhaseDone { phase, count } => self.finished.push((phase, count)),
        }
    }

    pub fn fraction(&self) -> Option<f32> {
        let (done, total) = if self.total_bytes > 0 {
            (self.bytes, self.total_bytes)
        } else {
            (self.files, self.total_files)
        };
        (total > 0).then(|| (done as f32 / total as f32).clamp(0.0, 1.0))
    }

    /// Hanya di tahap hash penuh, setelah dua detik berjalan.
    pub fn remaining(&self, elapsed: Duration) -> Option<Duration> {
        if self.phase != Phase::Full || elapsed < Duration::from_secs(2) || self.bytes == 0 {
            return None;
        }
        let left = self.total_bytes.saturating_sub(self.bytes) as f64;
        Some(elapsed.mul_f64(left / self.bytes as f64))
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> Go {
        let mut cancel = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        egui::CentralPanel::default()
            .frame(theme::page(ui))
            .show(ui, |ui| {
                ui.add_space(space::L);
                ui.vertical(|ui| {
                    ui.set_max_width(size::FORM_WIDTH.min(ui.available_width()));
                    ui.heading(teks::scanning_title(self.folders));
                    ui.label(
                        egui::RichText::new(teks::phase_label(self.phase)).font(theme::section()),
                    );
                    match (self.phase, self.fraction()) {
                        (Phase::Collect, _) | (_, None) => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(teks::collecting(self.files, self.bytes));
                            });
                        }
                        (_, Some(f)) => {
                            let accent = theme::palette(ui).accent;
                            ui.add(
                                egui::ProgressBar::new(f)
                                    .fill(accent)
                                    .desired_height(space::S),
                            );
                            let mut line = format!("{}%  ·  ", (f * 100.0).floor() as u32);
                            line.push_str(&teks::progress_line(
                                self.files,
                                self.total_files,
                                self.bytes,
                                self.total_bytes,
                            ));
                            if let Some(left) = self.remaining(self.phase_started.elapsed()) {
                                line.push_str(" · ");
                                line.push_str(&format::remaining(left));
                            }
                            ui.label(line);
                        }
                    }
                    let width = ui.available_width();
                    path_label::show(ui, &self.current, width);
                    ui.add_space(space::M);
                    for &(phase, count) in &self.finished {
                        ui.weak(teks::phase_done(phase, count));
                    }
                    ui.add_space(space::L);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let waiting = self.worker.cancelling();
                        let text = if waiting {
                            teks::CANCELLING
                        } else {
                            teks::CANCEL
                        };
                        cancel |= ui.add_enabled(!waiting, egui::Button::new(text)).clicked();
                    });
                });
            });
        if cancel {
            Go::CancelScan
        } else {
            Go::Stay
        }
    }
}
