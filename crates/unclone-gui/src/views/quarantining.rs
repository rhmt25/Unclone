// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Layar pemindahan berjalan dan layar selesai.

use super::results;
use crate::app::{Env, Go};
use crate::teks;
use crate::theme::{self, size, space};
use crate::widgets::path_label;
use crate::worker::Worker;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use unclone_core::quarantine::Outcome;

pub struct State {
    pub worker: Worker,
    pub results: Box<results::State>,
    pub done: u64,
    pub total: u64,
    pub current: PathBuf,
}

impl State {
    pub fn new(worker: Worker, results: Box<results::State>) -> State {
        let total = results.selection.totals(&results.result).0;
        State {
            worker,
            results,
            done: 0,
            total,
            current: PathBuf::new(),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) -> Go {
        egui::CentralPanel::default()
            .frame(theme::page(ui))
            .show(ui, |ui| {
                ui.add_space(space::L);
                ui.vertical(|ui| {
                    ui.set_max_width(size::FORM_WIDTH.min(ui.available_width()));
                    ui.heading(teks::MOVING_TITLE);
                    let f = if self.total == 0 {
                        0.0
                    } else {
                        self.done as f32 / self.total as f32
                    };
                    let accent = theme::palette(ui).accent;
                    ui.add(
                        egui::ProgressBar::new(f)
                            .fill(accent)
                            .desired_height(space::S),
                    );
                    ui.label(teks::progress_line(self.done, self.total, 0, 0));
                    let width = ui.available_width();
                    path_label::show(ui, &self.current, width);
                    ui.add_space(space::L);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let waiting = self.worker.cancelling();
                        let text = if waiting { teks::STOPPING } else { teks::STOP };
                        if ui.add_enabled(!waiting, egui::Button::new(text)).clicked() {
                            self.worker.cancel();
                        }
                    });
                });
            });
        Go::Stay
    }
}

pub struct Done {
    pub outcome: Outcome,
    /// Hasil pindai tanpa file yang sudah dipindah, bila masih ada grup.
    pub results: Option<Box<results::State>>,
}

impl Done {
    pub fn new(outcome: Outcome, before: &results::State) -> Done {
        let removed: HashSet<_> = outcome.moved.iter().copied().collect();
        let (result, map) = before.result.without(&removed);
        let results = (!result.groups.is_empty()).then(|| {
            let selection = before
                .selection
                .remap(&result, &map, before.priority.as_deref());
            Box::new(results::State::new(
                Arc::new(result),
                selection,
                before.priority.clone(),
            ))
        });
        Done { outcome, results }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, env: &mut Env) -> Go {
        let mut go = Go::Stay;
        egui::CentralPanel::default()
            .frame(theme::page(ui))
            .show(ui, |ui| {
                ui.add_space(space::L);
                ui.vertical(|ui| {
                    ui.set_max_width(size::FORM_WIDTH.min(ui.available_width()));
                    let o = &self.outcome;
                    ui.heading(if o.stopped {
                        teks::DONE_STOPPED
                    } else {
                        teks::DONE_TITLE
                    });
                    ui.label(teks::done_moved(o.moved.len() as u64, o.moved_bytes));
                    if !o.skipped.is_empty() {
                        ui.add_space(space::S);
                        ui.colored_label(
                            theme::palette(ui).warning,
                            teks::done_skipped(o.skipped.len()),
                        );
                        egui::ScrollArea::vertical()
                            .max_height(size::DIALOG_LIST)
                            .auto_shrink([false, true])
                            .show_rows(ui, size::ROW, o.skipped.len(), |ui, range| {
                                for (path, reason) in &o.skipped[range] {
                                    ui.horizontal(|ui| {
                                        ui.set_height(size::ROW);
                                        path_label::show(ui, path, size::FORM_WIDTH * 0.5);
                                        ui.add(egui::Label::new(reason).truncate())
                                            .on_hover_text(reason);
                                    });
                                }
                            });
                    }
                    ui.add_space(space::L);
                    ui.horizontal_wrapped(|ui| {
                        if let Some(session) = o.sessions.first() {
                            if ui.button(teks::OPEN_QUARANTINE).clicked() {
                                let folder = session.parent().unwrap_or(session);
                                if let Err(e) = opener::open(folder) {
                                    env.notices.error(teks::open_failed(folder, &e.to_string()));
                                }
                            }
                        }
                        if ui.button(teks::SEE_HISTORY).clicked() {
                            go = Go::History;
                        }
                        if self.results.is_some() && ui.button(teks::BACK_TO_RESULTS).clicked() {
                            go = Go::BackToResults;
                        }
                        if theme::primary(ui, true, teks::NEW_SCAN).clicked() {
                            go = Go::ToSelect;
                        }
                    });
                });
            });
        go
    }
}
