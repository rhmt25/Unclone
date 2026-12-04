// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Riwayat karantina: pulihkan atau buang ke Tempat Sampah.

use crate::app::{Env, Go};
use crate::teks;
use crate::theme::{self, size, space};
use crate::widgets::path_label;
use crate::worker::{self, Worker, WorkerEvent};
use egui::RichText;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use unclone_core::format;
use unclone_core::quarantine::manifest::{Manifest, Status};
use unclone_core::quarantine::restore::{self, SessionInfo, SessionStatus};

pub struct State {
    pub sessions: Vec<SessionInfo>,
    pub selected: Option<PathBuf>,
    pub checked: HashSet<usize>,
    pub confirm_trash: bool,
    pub worker: Option<Worker>,
    /// Pembuang ke Tempat Sampah; diganti saat diuji.
    pub trasher: fn(&Path) -> Result<(), String>,
}

impl Default for State {
    fn default() -> Self {
        State {
            sessions: Vec::new(),
            selected: None,
            checked: HashSet::new(),
            confirm_trash: false,
            worker: None,
            trasher: restore::system_trash,
        }
    }
}

fn status_text(s: SessionStatus) -> &'static str {
    match s {
        SessionStatus::Active => teks::STATUS_ACTIVE,
        SessionStatus::PartlyRestored => teks::STATUS_PARTLY,
        SessionStatus::Done => teks::STATUS_DONE,
        SessionStatus::Unavailable => teks::STATUS_UNAVAILABLE,
    }
}

fn session_title(s: &SessionInfo) -> String {
    s.manifest
        .as_ref()
        .and_then(|m| chrono::DateTime::parse_from_rfc3339(&m.created_at).ok())
        .map(|t| format::date_time(t.naive_local()))
        .unwrap_or_else(|| {
            s.dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
}

fn held(status: Status) -> bool {
    matches!(status, Status::Moved | Status::Pending)
}

impl State {
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }

    pub fn refresh(&mut self, env: &mut Env) {
        match restore::list(&env.paths.data_dir) {
            Ok(s) => self.sessions = s,
            Err(e) => env.notices.error(teks::history_error(&e.to_string())),
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|d| !self.sessions.iter().any(|s| &s.dir == d))
        {
            self.selected = None;
        }
        if self.selected.is_none() {
            self.selected = self.sessions.first().map(|s| s.dir.clone());
        }
        self.checked.clear();
        self.confirm_trash = false;
    }

    pub fn poll(&mut self, env: &mut Env) {
        let Some(w) = &self.worker else {
            return;
        };
        let Ok(event) = w.events.try_recv() else {
            return;
        };
        self.worker = None;
        match event {
            WorkerEvent::Restored(Ok(r)) => {
                env.notices.info(teks::restored(r.restored.len()));
                for x in r.restored.iter().filter(|x| x.renamed()) {
                    env.notices
                        .warning(teks::restored_renamed(&x.original, &x.restored_to));
                }
                for (path, reason) in &r.failed {
                    env.notices.error(teks::restore_failed(path, reason));
                }
            }
            WorkerEvent::Restored(Err(e)) => env.notices.error(teks::history_error(&e)),
            WorkerEvent::Trashed(Ok(n)) => env.notices.info(teks::trashed(n)),
            WorkerEvent::Trashed(Err(e)) => env.notices.error(teks::trash_failed(&e)),
            WorkerEvent::Failed(e) => env.notices.error(teks::history_error(&e)),
            _ => {}
        }
        self.refresh(env);
    }

    pub fn restore(&mut self, ctx: &egui::Context, env: &Env, indices: Vec<usize>) {
        let Some(session) = self.selected.clone() else {
            return;
        };
        if self.busy() || indices.is_empty() {
            return;
        }
        self.worker = Some(worker::restore_job(
            ctx.clone(),
            env.paths.data_dir.clone(),
            session,
            indices,
        ));
    }

    pub fn trash(&mut self, ctx: &egui::Context, env: &Env) {
        let Some(session) = self.selected.clone() else {
            return;
        };
        self.confirm_trash = false;
        if !self.busy() {
            self.worker = Some(worker::trash_job(
                ctx.clone(),
                env.paths.data_dir.clone(),
                session,
                self.trasher,
            ));
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, env: &mut Env) -> Go {
        let mut reload = false;
        egui::Panel::left("daftar-sesi")
            .resizable(true)
            .default_size(size::HISTORY_LIST)
            .size_range(size::SIDE_PANEL_MIN..=size::SIDE_PANEL_MAX)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(teks::HISTORY_TITLE).font(theme::section()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        reload = ui
                            .add_enabled(!self.busy(), egui::Button::new(teks::REFRESH))
                            .clicked();
                    });
                });
                ui.separator();
                self.session_list(ui);
            });
        egui::CentralPanel::default()
            .frame(theme::page(ui))
            .show(ui, |ui| self.content(ui, env));
        if reload {
            self.refresh(env);
        }
        if self.confirm_trash {
            self.trash_dialog(ui.ctx(), env);
        }
        Go::Stay
    }

    fn session_list(&mut self, ui: &mut egui::Ui) {
        if self.sessions.is_empty() {
            ui.weak(teks::HISTORY_EMPTY);
            return;
        }
        let mut pick = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for s in &self.sessions {
                    let (n, bytes) = s.held();
                    let text = format!(
                        "{}\n{}",
                        session_title(s),
                        teks::session_line(n, bytes, status_text(s.status()))
                    );
                    let on = self.selected.as_ref() == Some(&s.dir);
                    let button = egui::Button::selectable(on, text)
                        .min_size(egui::vec2(ui.available_width(), size::ROW));
                    if ui.add(button).clicked() {
                        pick = Some(s.dir.clone());
                    }
                }
            });
        if let Some(dir) = pick {
            if self.selected.as_ref() != Some(&dir) {
                self.selected = Some(dir);
                self.checked.clear();
            }
        }
    }

    fn current(&self) -> Option<&SessionInfo> {
        let d = self.selected.as_ref()?;
        self.sessions.iter().find(|s| &s.dir == d)
    }

    fn content(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let Some(session) = self.current() else {
            if !self.sessions.is_empty() {
                ui.weak(teks::HISTORY_PICK);
            }
            return;
        };
        let dir = session.dir.clone();
        let Some(manifest) = session.manifest.clone() else {
            let error = session.error.clone().unwrap_or_default();
            ui.colored_label(theme::palette(ui).warning, teks::unavailable(&dir, &error));
            return;
        };
        let (count, _) = session.held();
        let width = ui.available_width();
        path_label::show(ui, &dir, width);
        let mut restore = None;
        let mut open = false;
        ui.horizontal_wrapped(|ui| {
            let idle = !self.busy();
            if ui
                .add_enabled(
                    idle && !self.checked.is_empty(),
                    egui::Button::new(teks::RESTORE_SELECTED),
                )
                .clicked()
            {
                let mut v: Vec<usize> = self.checked.iter().copied().collect();
                v.sort_unstable();
                restore = Some(v);
            }
            if theme::primary(ui, idle && count > 0, teks::RESTORE_ALL).clicked() {
                restore = Some((0..manifest.entries.len()).collect());
            }
            open = ui.button(teks::OPEN_QUARANTINE).clicked();
            if theme::danger(ui, idle && count > 0, teks::TRASH).clicked() {
                self.confirm_trash = true;
            }
            if !idle {
                ui.spinner();
                ui.weak(teks::WORKING);
            }
        });
        ui.separator();
        self.entries(ui, &manifest);
        if let Some(v) = restore {
            self.restore(ui.ctx(), env, v);
        }
        if open {
            if let Err(e) = opener::open(&dir) {
                env.notices.error(teks::open_failed(&dir, &e.to_string()));
            }
        }
    }

    fn entries(&mut self, ui: &mut egui::Ui, m: &Manifest) {
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            size::ROW,
            m.entries.len(),
            |ui, range| {
                for i in range {
                    let e = &m.entries[i];
                    ui.horizontal(|ui| {
                        ui.set_height(size::ROW);
                        let mut on = self.checked.contains(&i);
                        let r =
                            ui.add_enabled(held(e.status), egui::Checkbox::without_text(&mut on));
                        r.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::CheckBox,
                                held(e.status),
                                on,
                                teks::pick_entry(&e.original),
                            )
                        });
                        if r.changed() {
                            if on {
                                self.checked.insert(i);
                            } else {
                                self.checked.remove(&i);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(space::S);
                            ui.label(RichText::new(format::size(e.size)).monospace());
                            let state = match e.status {
                                Status::Moved => "",
                                Status::Pending => teks::ENTRY_PENDING,
                                Status::Restored => teks::ENTRY_RESTORED,
                                Status::Trashed => teks::ENTRY_TRASHED,
                            };
                            ui.weak(state);
                            if let Some(note) = &e.note {
                                let color = theme::palette(ui).warning;
                                ui.add(
                                    egui::Label::new(RichText::new(note).small().color(color))
                                        .truncate(),
                                )
                                .on_hover_text(note);
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let width = ui.available_width();
                                    path_label::show(ui, Path::new(&e.original), width);
                                },
                            );
                        });
                    });
                }
            },
        );
    }

    fn trash_dialog(&mut self, ctx: &egui::Context, env: &Env) {
        let (count, bytes) = self.current().map_or((0, 0), SessionInfo::held);
        let r = egui::Modal::new(egui::Id::unique("buang")).show(ctx, |ui| {
            ui.set_width(size::DIALOG_WIDTH);
            ui.label(RichText::new(teks::TRASH_CONFIRM_TITLE).font(theme::section()));
            ui.label(teks::trash_body(count, bytes));
            ui.add_space(space::M);
            let mut answer = None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::danger(ui, count > 0, &teks::trash_button(count)).clicked() {
                    answer = Some(true);
                }
                if ui.button(teks::BACK).clicked() {
                    answer = Some(false);
                }
            });
            answer
        });
        match r.inner {
            Some(true) => self.trash(ctx, env),
            Some(false) => self.confirm_trash = false,
            None => {
                if r.should_close() {
                    self.confirm_trash = false;
                }
            }
        }
    }
}
