// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Pengaturan. Setiap perubahan langsung disimpan dan berlaku.

use super::select::parse_patterns;
use crate::app::Env;
use crate::teks;
use crate::theme::{self, size, space};
use crate::widgets::path_label;
use egui::RichText;
use unclone_core::safety;
use unclone_core::settings::{Settings, ThemeChoice};

pub struct State {
    patterns: String,
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(space::L);
    ui.label(RichText::new(title).font(theme::section()));
}

impl State {
    pub fn new(s: &Settings) -> State {
        State {
            patterns: s.skip_patterns.join(", "),
        }
    }

    /// Mengembalikan `true` bila pengaturan berubah.
    pub fn show(&mut self, ui: &mut egui::Ui, env: &mut Env) -> bool {
        let before = env.settings.clone();
        egui::CentralPanel::default()
            .frame(theme::page(ui))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.add_space(space::L);
                        ui.vertical(|ui| {
                            ui.set_max_width(size::FORM_WIDTH.min(ui.available_width()));
                            ui.heading(teks::SETTINGS_TITLE);
                            self.quarantine(ui, env);
                            self.scan_defaults(ui, &mut env.settings);
                            section(ui, teks::THEME);
                            ui.horizontal(|ui| {
                                for t in
                                    [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark]
                                {
                                    ui.radio_value(
                                        &mut env.settings.theme,
                                        t,
                                        teks::theme_choice(t),
                                    );
                                }
                            });
                            ui.add_space(space::L);
                            if ui.button(teks::RESET).clicked() {
                                env.settings = Settings::default();
                                *self = State::new(&env.settings);
                            }
                            section(ui, teks::ABOUT);
                            ui.label(teks::version(env!("CARGO_PKG_VERSION")));
                            ui.label(teks::LICENSE_LINE);
                            ui.label(teks::FONTS_LINE);
                            ui.horizontal(|ui| {
                                ui.label(teks::SOURCE);
                                ui.hyperlink(env!("CARGO_PKG_REPOSITORY"));
                            });
                        });
                    });
            });
        if env.settings == before {
            return false;
        }
        theme::apply_choice(ui.ctx(), env.settings.theme);
        if let Err(e) = env.settings.save(&env.paths.settings_file) {
            env.notices
                .error(teks::settings_save_failed(&e.to_string()));
        }
        true
    }

    fn quarantine(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        section(ui, teks::QUARANTINE_LOCATION);
        ui.weak(teks::QUARANTINE_LOCATION_HELP);
        match &env.settings.quarantine_dir {
            Some(dir) => {
                let width = ui.available_width();
                path_label::show(ui, dir, width);
            }
            None => {
                ui.label(teks::DEFAULT_LOCATION);
            }
        }
        ui.horizontal(|ui| {
            if ui.button(teks::CHANGE).clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    if safety::is_forbidden(&dir) {
                        env.notices.error(teks::cannot_add(
                            &dir,
                            &safety::RootError::SystemFolder.to_string(),
                        ));
                    } else {
                        env.settings.quarantine_dir = Some(dir);
                    }
                }
            }
            if env.settings.quarantine_dir.is_some()
                && ui.button(teks::USE_DEFAULT_LOCATION).clicked()
            {
                env.settings.quarantine_dir = None;
            }
        });
    }

    fn scan_defaults(&mut self, ui: &mut egui::Ui, s: &mut Settings) {
        section(ui, teks::SCAN_DEFAULTS);
        ui.horizontal(|ui| {
            let label = ui.label(teks::MIN_SIZE_KB);
            let mut kb = s.min_size / 1024;
            if ui
                .add(egui::DragValue::new(&mut kb).range(0..=10_000_000))
                .labelled_by(label.id)
                .changed()
            {
                s.min_size = kb.saturating_mul(1024);
            }
        });
        ui.weak(teks::MIN_SIZE_HELP);
        let label = ui.label(teks::SKIP_PATTERNS);
        if ui
            .add(egui::TextEdit::singleline(&mut self.patterns).desired_width(f32::INFINITY))
            .labelled_by(label.id)
            .changed()
        {
            s.skip_patterns = parse_patterns(&self.patterns);
        }
        ui.weak(teks::SKIP_HELP);
        ui.checkbox(&mut s.include_hidden, teks::INCLUDE_HIDDEN);
        ui.weak(teks::HIDDEN_HELP);
        ui.checkbox(&mut s.skip_cloud, teks::SKIP_CLOUD);
        ui.weak(teks::SKIP_CLOUD_HELP);
        ui.checkbox(&mut s.hdd_mode, teks::HDD_MODE);
        ui.weak(teks::HDD_HELP);
    }
}
