// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Keadaan aplikasi dan kerangka jendela.

use crate::paths::Paths;
use crate::teks;
use crate::theme::{self, size, space};
use crate::views::{history, quarantining, results, scanning, select, settings};
use crate::worker::{self, WorkerEvent};
use egui::{Key, Modifiers, RichText, ViewportCommand};
use std::path::Path;
use std::sync::Arc;
use unclone_core::quarantine::{self, restore};
use unclone_core::select::Selection;
use unclone_core::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Scan,
    History,
    Settings,
}

pub enum Stage {
    Select,
    Scanning(Box<scanning::State>),
    Results(Box<results::State>),
    Quarantining(Box<quarantining::State>),
    Done(Box<quarantining::Done>),
    Failed {
        title: &'static str,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub level: Level,
    pub text: String,
}

#[derive(Default)]
pub struct Notices(pub Vec<Notice>);

impl Notices {
    fn push(&mut self, level: Level, text: String) {
        // Pesan yang sama tidak ditumpuk.
        self.0.retain(|n| n.text != text);
        self.0.push(Notice { level, text });
        if self.0.len() > 6 {
            self.0.remove(0);
        }
    }

    pub fn info(&mut self, text: String) {
        self.push(Level::Info, text);
    }

    pub fn warning(&mut self, text: String) {
        self.push(Level::Warning, text);
    }

    pub fn error(&mut self, text: String) {
        tracing::warn!("{text}");
        self.push(Level::Error, text);
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        let mut close = None;
        for (i, n) in self.0.iter().enumerate() {
            ui.horizontal(|ui| {
                let color = match n.level {
                    Level::Info => p.text,
                    Level::Warning => p.warning,
                    Level::Error => p.danger,
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(teks::CLOSE).clicked() {
                        close = Some(i);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&n.text).color(color)).wrap());
                    });
                });
            });
        }
        if let Some(i) = close {
            self.0.remove(i);
        }
    }
}

/// Konteks bersama yang dibutuhkan tiap layar.
pub struct Env {
    pub paths: Paths,
    pub settings: Settings,
    pub notices: Notices,
}

impl Env {
    pub fn quarantine_config(&self) -> quarantine::Config {
        quarantine::Config {
            home: self.paths.home.clone(),
            custom_dir: self.settings.quarantine_dir.clone(),
            data_dir: self.paths.data_dir.clone(),
            force_copy: false,
        }
    }
}

/// Perpindahan layar yang diminta sebuah tampilan.
pub enum Go {
    Stay,
    StartScan,
    ToSelect,
    CancelScan,
    Quarantine,
    BackToResults,
    History,
}

pub struct App {
    pub env: Env,
    pub page: Page,
    pub stage: Stage,
    pub select: select::State,
    pub history: history::State,
    pub settings_ui: settings::State,
    /// Dialog "tutup saat karantina berjalan".
    pub ask_close: bool,
    close_when_done: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, paths: Paths) -> App {
        theme::install(ctx);
        let (loaded, warning) = Settings::load(&paths.settings_file);
        theme::apply_choice(ctx, loaded.theme);
        let mut notices = Notices::default();
        if let Some(w) = warning {
            notices.error(teks::settings_corrupt(&w));
        }
        match restore::recover(&paths.data_dir) {
            Ok(r) if r != restore::Recovery::default() => {
                notices.warning(teks::recovered(r.completed, r.reverted, r.missing));
            }
            Ok(_) => {}
            Err(e) => notices.error(teks::history_error(&e.to_string())),
        }
        App {
            select: select::State::new(&loaded),
            settings_ui: settings::State::new(&loaded),
            history: history::State::default(),
            env: Env {
                paths,
                settings: loaded,
                notices,
            },
            page: Page::Scan,
            stage: Stage::Select,
            ask_close: false,
            close_when_done: false,
        }
    }

    pub fn add_folder(&mut self, path: &Path) {
        self.select.add(path, &mut self.env.notices);
    }

    fn busy(&self) -> bool {
        matches!(self.stage, Stage::Scanning(_) | Stage::Quarantining(_))
    }

    pub fn go(&mut self, ctx: &egui::Context, go: Go) {
        match go {
            Go::Stay => {}
            Go::StartScan => {
                let Some(options) = self.select.options(&self.env.settings) else {
                    return;
                };
                let folders = options.roots.len();
                let w = worker::scan_job(ctx.clone(), options);
                self.stage = Stage::Scanning(Box::new(scanning::State::new(
                    w,
                    folders,
                    self.select.priority.clone(),
                )));
                self.env.notices.0.clear();
            }
            Go::CancelScan => {
                if let Stage::Scanning(s) = &self.stage {
                    s.worker.cancel();
                }
            }
            Go::ToSelect => self.stage = Stage::Select,
            Go::Quarantine => {
                let stage = std::mem::replace(&mut self.stage, Stage::Select);
                match stage {
                    Stage::Results(mut r) => {
                        r.confirm = None;
                        let w = worker::quarantine_job(
                            ctx.clone(),
                            Arc::clone(&r.result),
                            r.selection.clone(),
                            self.env.quarantine_config(),
                        );
                        self.stage = Stage::Quarantining(Box::new(quarantining::State::new(w, r)));
                    }
                    other => self.stage = other,
                }
            }
            Go::BackToResults => {
                let stage = std::mem::replace(&mut self.stage, Stage::Select);
                if let Stage::Done(d) = stage {
                    if let Some(r) = d.results {
                        self.stage = Stage::Results(r);
                    }
                }
            }
            Go::History => self.open_page(Page::History),
        }
    }

    pub fn open_page(&mut self, page: Page) {
        if self.busy() {
            return;
        }
        if page == Page::History {
            self.history.refresh(&mut self.env);
        }
        if page == Page::Settings {
            self.settings_ui = settings::State::new(&self.env.settings);
        }
        self.page = page;
    }

    /// Ambil pesan dari thread kerja.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let mut next = None;
        match &mut self.stage {
            Stage::Scanning(s) => {
                while let Ok(e) = s.worker.events.try_recv() {
                    match e {
                        WorkerEvent::Scan(e) => s.apply(e),
                        WorkerEvent::ScanDone(r) => {
                            let r = Arc::new(*r);
                            let selection = Selection::new(&r, s.priority.as_deref());
                            next = Some(Stage::Results(Box::new(results::State::new(
                                r,
                                selection,
                                s.priority.clone(),
                            ))));
                        }
                        WorkerEvent::Cancelled => next = Some(Stage::Select),
                        WorkerEvent::Failed(m) => {
                            tracing::error!("pindai gagal: {m}");
                            next = Some(Stage::Failed {
                                title: teks::SCAN_FAILED,
                                message: m,
                            });
                        }
                        _ => {}
                    }
                }
            }
            Stage::Quarantining(q) => {
                while let Ok(e) = q.worker.events.try_recv() {
                    match e {
                        WorkerEvent::QuarantineProgress {
                            done,
                            total,
                            current,
                        } => {
                            q.done = done;
                            q.total = total;
                            q.current = current;
                        }
                        WorkerEvent::QuarantineDone(o) => {
                            next = Some(Stage::Done(Box::new(quarantining::Done::new(
                                *o, &q.results,
                            ))));
                        }
                        WorkerEvent::Failed(m) => {
                            tracing::error!("karantina gagal: {m}");
                            next = Some(Stage::Failed {
                                title: teks::QUARANTINE_FAILED,
                                message: m,
                            });
                        }
                        _ => {}
                    }
                }
                if q.worker.cancelling() {
                    ctx.request_repaint();
                }
            }
            _ => {}
        }
        if let Some(stage) = next {
            self.stage = stage;
            if self.close_when_done && !self.busy() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        self.history.poll(&mut self.env);
        if self.busy() || self.history.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Jangan biarkan jendela tertutup diam-diam saat file sedang dipindah.
    fn guard_close(&mut self, ctx: &egui::Context) {
        let moving = matches!(self.stage, Stage::Quarantining(_)) || self.history.busy();
        if moving && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.ask_close = true;
        }
        if !moving {
            self.ask_close = false;
        }
        if !self.ask_close {
            return;
        }
        let r = egui::Modal::new(egui::Id::unique("tutup")).show(ctx, |ui| {
            ui.set_width(size::DIALOG_WIDTH);
            ui.label(RichText::new(teks::CLOSE_TITLE).font(theme::section()));
            ui.label(teks::CLOSE_BODY);
            ui.add_space(space::M);
            let mut answer = None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::danger(ui, true, teks::STOP_AND_CLOSE).clicked() {
                    answer = Some(true);
                }
                if ui.button(teks::KEEP_RUNNING).clicked() {
                    answer = Some(false);
                }
            });
            answer
        });
        match r.inner {
            Some(true) => {
                if let Stage::Quarantining(q) = &self.stage {
                    q.worker.cancel();
                }
                self.close_when_done = true;
                self.ask_close = false;
            }
            Some(false) => self.ask_close = false,
            None => {
                if r.should_close() {
                    self.ask_close = false;
                }
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let mut open = None;
        egui::Panel::top("bilah-atas")
            .exact_size(size::TOP_BAR)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(space::S);
                    ui.label(RichText::new(teks::APP).font(theme::section()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(space::S);
                        for (page, text) in [
                            (Page::Settings, teks::NAV_SETTINGS),
                            (Page::History, teks::NAV_HISTORY),
                            (Page::Scan, teks::NAV_SCAN),
                        ] {
                            let enabled = !self.busy() || page == Page::Scan;
                            let button = egui::Button::selectable(self.page == page, text);
                            if ui.add_enabled(enabled, button).clicked() {
                                open = Some(page);
                            }
                        }
                    });
                });
            });
        if let Some(p) = open {
            self.open_page(p);
        }
    }

    /// Gambar satu frame. Dipisah dari `eframe::App` agar bisa diuji tanpa jendela.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.top_bar(ui);
        if !self.env.notices.0.is_empty() {
            egui::Panel::top("pemberitahuan")
                .resizable(false)
                .show(ui, |ui| self.env.notices.show(ui));
        }
        let go = match self.page {
            Page::History => self.history.show(ui, &mut self.env),
            Page::Settings => {
                if self.settings_ui.show(ui, &mut self.env) {
                    self.select.apply_defaults(&self.env.settings);
                }
                Go::Stay
            }
            Page::Scan => match &mut self.stage {
                Stage::Select => self.select.show(ui, &mut self.env),
                Stage::Scanning(s) => s.show(ui),
                Stage::Results(r) => r.show(ui, &mut self.env),
                Stage::Quarantining(q) => q.show(ui),
                Stage::Done(d) => d.show(ui, &mut self.env),
                Stage::Failed { title, message } => failed(ui, title, message),
            },
        };
        self.go(&ctx, go);
        self.guard_close(&ctx);
    }
}

fn failed(ui: &mut egui::Ui, title: &str, message: &str) -> Go {
    let mut go = Go::Stay;
    egui::CentralPanel::default()
        .frame(theme::page(ui))
        .show(ui, |ui| {
            ui.add_space(space::L);
            ui.heading(title);
            ui.colored_label(theme::palette(ui).danger, message);
            ui.add_space(space::M);
            if ui.button(teks::BACK).clicked()
                || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                go = Go::ToSelect;
            }
        });
    go
}

impl eframe::App for App {
    /// Celah satu piksel antar panel pada skala pecahan harus sewarna panel.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}
