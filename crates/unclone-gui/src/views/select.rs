// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Layar awal: pilih folder dan opsi pindai.

use crate::app::{Env, Go, Notices};
use crate::teks;
use crate::theme::{self, size, space};
use crate::widgets::path_label;
use egui::{Key, Modifiers, RichText};
use std::path::{Path, PathBuf};
use unclone_core::safety;
use unclone_core::scan::ScanOptions;
use unclone_core::settings::Settings;

pub fn parse_patterns(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// Opsi untuk pemindaian berikutnya; awalnya mengikuti pengaturan.
#[derive(Debug, Clone)]
pub struct Form {
    pub min_kb: u64,
    pub include_hidden: bool,
    pub patterns: String,
    pub hdd: bool,
}

impl Form {
    fn new(s: &Settings) -> Form {
        Form {
            min_kb: s.min_size / 1024,
            include_hidden: s.include_hidden,
            patterns: s.skip_patterns.join(", "),
            hdd: s.hdd_mode,
        }
    }
}

pub struct State {
    pub roots: Vec<PathBuf>,
    pub priority: Option<PathBuf>,
    pub form: Form,
}

impl State {
    pub fn new(settings: &Settings) -> State {
        State {
            roots: Vec::new(),
            priority: None,
            form: Form::new(settings),
        }
    }

    pub fn apply_defaults(&mut self, settings: &Settings) {
        self.form = Form::new(settings);
    }

    pub fn add(&mut self, path: &Path, notices: &mut Notices) {
        let abs = match safety::validate_root(path) {
            Ok(p) => p,
            Err(e) => {
                notices.error(teks::cannot_add(path, &e.to_string()));
                return;
            }
        };
        if self
            .roots
            .iter()
            .any(|r| safety::comparable(r) == safety::comparable(&abs))
        {
            notices.info(teks::already_listed(&abs));
            return;
        }
        self.roots.push(abs);
        let (kept, merged) = safety::merge_roots(&self.roots);
        for (child, parent) in &merged {
            notices.info(teks::merged(child, parent));
        }
        self.roots = kept;
        self.drop_stale_priority();
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.roots.len() {
            self.roots.remove(index);
            self.drop_stale_priority();
        }
    }

    fn drop_stale_priority(&mut self) {
        if self
            .priority
            .as_ref()
            .is_some_and(|p| !self.roots.contains(p))
        {
            self.priority = None;
        }
    }

    /// Opsi pindai, bila ada minimal satu folder.
    pub fn options(&self, settings: &Settings) -> Option<ScanOptions> {
        if self.roots.is_empty() {
            return None;
        }
        let mut o = settings.scan_options(self.roots.clone());
        o.min_size = self.form.min_kb.saturating_mul(1024);
        o.include_hidden = self.form.include_hidden;
        o.skip_patterns = parse_patterns(&self.form.patterns);
        o.hdd_mode = self.form.hdd;
        Some(o)
    }

    fn pick(&mut self, notices: &mut Notices) {
        if let Some(folders) = rfd::FileDialog::new().pick_folders() {
            for f in folders {
                self.add(&f, notices);
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, env: &mut Env) -> Go {
        let dropped: Vec<PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        for path in dropped {
            self.add(&path, &mut env.notices);
        }
        let open = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O));
        let mut start = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        let mut pick = open;

        egui::CentralPanel::default()
            .frame(theme::page(ui))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.add_space(space::L);
                        ui.vertical(|ui| {
                            ui.set_max_width(size::FORM_WIDTH.min(ui.available_width()));
                            ui.heading(teks::FOLDERS_TITLE);
                            self.folder_list(ui);
                            ui.horizontal(|ui| {
                                pick |= ui.button(teks::ADD_FOLDER).clicked();
                                ui.weak(teks::DROP_HINT);
                            });
                            ui.add_space(space::M);
                            self.options_section(ui);
                            ui.add_space(space::L);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                start |=
                                    theme::primary(ui, !self.roots.is_empty(), teks::START_SCAN)
                                        .clicked();
                            });
                        });
                    });
            });

        if pick {
            self.pick(&mut env.notices);
        }
        if start && !self.roots.is_empty() {
            Go::StartScan
        } else {
            Go::Stay
        }
    }

    fn folder_list(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui);
        let mut remove = None;
        egui::Frame::group(ui.style())
            .stroke(egui::Stroke::new(size::STROKE, p.border))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if self.roots.is_empty() {
                    ui.weak(teks::NO_FOLDERS);
                }
                for (i, root) in self.roots.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.set_height(size::ROW);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(teks::REMOVE)
                                .on_hover_text(teks::REMOVE_HINT)
                                .clicked()
                            {
                                remove = Some(i);
                            }
                            let on = self.priority.as_ref() == Some(root);
                            if ui
                                .add(egui::Button::selectable(on, teks::PRIORITY))
                                .on_hover_text(teks::PRIORITY_HINT)
                                .clicked()
                            {
                                self.priority = (!on).then(|| root.clone());
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let width = ui.available_width();
                                    path_label::show(ui, root, width);
                                },
                            );
                        });
                    });
                }
            });
        if let Some(i) = remove {
            self.remove(i);
        }
    }

    fn options_section(&mut self, ui: &mut egui::Ui) {
        let f = &mut self.form;
        let summary = teks::options_summary(
            f.min_kb.saturating_mul(1024),
            parse_patterns(&f.patterns).len(),
            f.include_hidden,
            f.hdd,
        );
        egui::CollapsingHeader::new(RichText::new(format!(
            "{}  ·  {summary}",
            teks::SCAN_OPTIONS
        )))
        .id_salt("opsi-pindai")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label(teks::MIN_SIZE_KB);
                ui.add(egui::DragValue::new(&mut f.min_kb).range(0..=10_000_000))
                    .labelled_by(label.id);
            });
            ui.checkbox(&mut f.include_hidden, teks::INCLUDE_HIDDEN);
            ui.checkbox(&mut f.hdd, teks::HDD_MODE);
            let label = ui.label(teks::SKIP_PATTERNS);
            ui.add(egui::TextEdit::singleline(&mut f.patterns).desired_width(f32::INFINITY))
                .labelled_by(label.id);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        assert_eq!(parse_patterns(" .git , ,target,"), vec![".git", "target"]);
    }
}
