// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Layar hasil: ringkasan, tabel checklist, panel detail dan laporan.

use super::confirm::{self, Answer};
use crate::app::{Env, Go, Notices};
use crate::teks;
use crate::theme::{self, size, space};
use crate::widgets::group_table::{self, Action, Row, Table};
use crate::widgets::path_label;
use chrono::{Local, NaiveDateTime};
use egui::{Key, Modifiers, RichText};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use unclone_core::format;
use unclone_core::listing::{Category, Filter, SortBy};
use unclone_core::model::{self, GroupId, ScanResult};
use unclone_core::quarantine::{self, Destination};
use unclone_core::report;
use unclone_core::select::Selection;

const DEBOUNCE: Duration = Duration::from_millis(150);
/// Di atas jumlah ini grup dilipat sejak awal.
const COLLAPSE_ABOVE: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Detail,
    Report,
}

pub struct State {
    pub result: Arc<ScanResult>,
    pub selection: Selection,
    pub priority: Option<PathBuf>,
    pub collapsed: HashSet<GroupId>,
    pub filter: Filter,
    pub query: String,
    pub min_mb: u64,
    pub rows: Vec<Row>,
    pub current: Option<Row>,
    pub tab: Tab,
    pub confirm: Option<Vec<Destination>>,
    pub show_skipped: bool,
    pub report: String,
    created: NaiveDateTime,
    report_due: Option<Instant>,
    search_due: Option<Instant>,
    scroll_to: Option<usize>,
    markdown: CommonMarkCache,
}

impl State {
    pub fn new(result: Arc<ScanResult>, selection: Selection, priority: Option<PathBuf>) -> State {
        let collapsed = if result.groups.len() > COLLAPSE_ABOVE {
            result.groups.iter().map(|g| g.id).collect()
        } else {
            HashSet::new()
        };
        let mut s = State {
            result,
            selection,
            priority,
            collapsed,
            filter: Filter::default(),
            query: String::new(),
            min_mb: 0,
            rows: Vec::new(),
            current: None,
            tab: Tab::Detail,
            confirm: None,
            show_skipped: false,
            report: String::new(),
            created: Local::now().naive_local(),
            report_due: None,
            search_due: None,
            scroll_to: None,
            markdown: CommonMarkCache::default(),
        };
        s.rebuild();
        s.refresh_report();
        s
    }

    pub fn rebuild(&mut self) {
        let groups = self.filter.apply(&self.result);
        self.rows = group_table::rows(&self.result, &groups, &self.collapsed);
        if self.current.is_some_and(|c| !self.rows.contains(&c)) {
            self.current = None;
        }
    }

    fn refresh_report(&mut self) {
        self.report = report::generate(
            &self.result,
            &self.selection,
            self.created,
            Some(report::PREVIEW_GROUPS),
        );
        self.report_due = None;
    }

    pub fn full_report(&self) -> String {
        report::generate(&self.result, &self.selection, self.created, None)
    }

    fn changed(&mut self) {
        self.report_due = Some(Instant::now() + DEBOUNCE);
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Select(row) => self.current = Some(row),
            Action::Toggle(f) => {
                // File yang disimpan ditolak oleh inti.
                if self.selection.toggle(&self.result, f).is_ok() {
                    self.changed();
                }
            }
            Action::Keep(g, f) => {
                if self.selection.set_keep(&self.result, g, f).is_ok() {
                    self.changed();
                }
            }
            Action::Collapse(g) => {
                if !self.collapsed.remove(&g) {
                    self.collapsed.insert(g);
                    if self.current.is_some_and(|c| c.group() == g) {
                        self.current = Some(Row::Group(g));
                    }
                }
                self.rebuild();
            }
        }
    }

    fn move_cursor(&mut self, step: isize) {
        if self.rows.is_empty() {
            return;
        }
        let last = self.rows.len() - 1;
        let next = match self
            .current
            .and_then(|c| self.rows.iter().position(|&r| r == c))
        {
            Some(i) => i.saturating_add_signed(step).min(last),
            None => 0,
        };
        self.current = Some(self.rows[next]);
        self.scroll_to = Some(next);
    }

    /// Spasi pada baris grup: centang seluruh anggota selain yang disimpan, atau lepas semua.
    fn toggle_group(&mut self, g: GroupId) {
        let others: Vec<_> = self
            .result
            .group(g)
            .files
            .iter()
            .copied()
            .filter(|&f| self.selection.keep_of(g) != Some(f))
            .collect();
        let check = others.iter().any(|&f| !self.selection.is_checked(f));
        for f in others {
            if self.selection.is_checked(f) != check {
                self.apply(Action::Toggle(f));
            }
        }
    }

    fn keyboard(&mut self, ui: &mut egui::Ui) {
        // Saat ada kontrol yang fokus, tombol panah dan spasi miliknya.
        if ui.memory(|m| m.focused()).is_some() {
            return;
        }
        let key = |ui: &mut egui::Ui, k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if key(ui, Key::ArrowDown) {
            self.move_cursor(1);
        }
        if key(ui, Key::ArrowUp) {
            self.move_cursor(-1);
        }
        let Some(current) = self.current else {
            return;
        };
        let g = current.group();
        let collapsed = self.collapsed.contains(&g);
        if key(ui, Key::ArrowLeft) && !collapsed {
            self.apply(Action::Collapse(g));
        }
        if key(ui, Key::ArrowRight) && collapsed {
            self.apply(Action::Collapse(g));
        }
        if key(ui, Key::Space) {
            match current {
                Row::File(_, f) => self.apply(Action::Toggle(f)),
                Row::Group(g) => self.toggle_group(g),
            }
        }
        if key(ui, Key::K) {
            if let Row::File(g, f) = current {
                self.apply(Action::Keep(g, f));
            }
        }
    }

    fn open_confirm(&mut self, env: &Env) {
        if self.selection.totals(&self.result).0 > 0 {
            self.confirm = Some(quarantine::destinations(
                &self.result,
                &self.selection,
                &env.quarantine_config(),
            ));
        }
    }

    pub fn write_report(&self, path: &Path, notices: &mut Notices) {
        match std::fs::write(path, self.full_report()) {
            Ok(()) => notices.info(teks::report_saved(path)),
            Err(e) => notices.error(teks::report_failed(path, &e.to_string())),
        }
    }

    fn save_report(&self, notices: &mut Notices) {
        let chosen = rfd::FileDialog::new()
            .set_file_name(report::default_file_name(Local::now().naive_local()))
            .add_filter(teks::MARKDOWN, &["md"])
            .save_file();
        if let Some(path) = chosen {
            self.write_report(&path, notices);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, env: &mut Env) -> Go {
        let now = Instant::now();
        if self.search_due.is_some_and(|t| now >= t) {
            self.search_due = None;
            self.filter.query = self.query.clone();
            self.rebuild();
        }
        if self.report_due.is_some_and(|t| now >= t) {
            self.refresh_report();
        }
        if self.result.groups.is_empty() {
            return self.empty(ui, env);
        }

        let mut go = Go::Stay;
        let (mut save, mut confirm, mut focus_search) = (false, false, false);
        if self.confirm.is_none() && !self.show_skipped {
            let command = |ui: &mut egui::Ui, m, k| ui.input_mut(|i| i.consume_key(m, k));
            confirm = command(ui, Modifiers::COMMAND | Modifiers::SHIFT, Key::Q);
            save = command(ui, Modifiers::COMMAND, Key::S);
            focus_search = command(ui, Modifiers::COMMAND, Key::F);
            self.keyboard(ui);
        }

        self.summary_bar(ui, &mut go);
        self.toolbar(ui, focus_search);
        egui::Panel::bottom("bilah-aksi")
            .exact_size(size::TOP_BAR)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (count, bytes) = self.selection.totals(&self.result);
                    ui.label(
                        RichText::new(teks::chosen(count, bytes))
                            .font(theme::semibold(size::FONT_UI)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        confirm |= theme::primary(ui, count > 0, teks::QUARANTINE).clicked();
                        save |= ui.button(teks::SAVE_REPORT).clicked();
                    });
                });
            });
        egui::Panel::right("panel-kanan")
            .resizable(true)
            .default_size(size::SIDE_PANEL)
            .size_range(size::SIDE_PANEL_MIN..=size::SIDE_PANEL_MAX)
            .show(ui, |ui| self.side_panel(ui, env));
        egui::CentralPanel::default().show(ui, |ui| {
            if self.rows.is_empty() {
                ui.weak(teks::NO_MATCH);
                return;
            }
            let actions = Table {
                result: &self.result,
                selection: &self.selection,
                rows: &self.rows,
                collapsed: &self.collapsed,
                current: self.current,
                scroll_to: self.scroll_to.take(),
            }
            .show(ui);
            for a in actions {
                self.apply(a);
            }
        });

        if save {
            self.save_report(&mut env.notices);
        }
        if confirm {
            self.open_confirm(env);
        }
        if let Some(plan) = &self.confirm {
            match confirm::show(ui.ctx(), plan) {
                Answer::None => {}
                Answer::Back => self.confirm = None,
                Answer::Move => go = Go::Quarantine,
            }
        }
        if self.show_skipped {
            self.skipped_dialog(ui.ctx());
        }
        let wait = [self.search_due, self.report_due]
            .into_iter()
            .flatten()
            .min();
        if let Some(t) = wait {
            ui.ctx()
                .request_repaint_after(t.saturating_duration_since(Instant::now()));
        }
        go
    }

    fn empty(&mut self, ui: &mut egui::Ui, env: &mut Env) -> Go {
        let mut go = Go::Stay;
        egui::CentralPanel::default()
            .frame(theme::page(ui))
            .show(ui, |ui| {
                ui.add_space(space::XL);
                ui.heading(teks::no_duplicates(self.result.scanned_count));
                if !self.result.skipped.is_empty()
                    && ui
                        .link(teks::skipped_link(self.result.skipped.len()))
                        .clicked()
                {
                    self.show_skipped = true;
                }
                ui.add_space(space::M);
                ui.horizontal(|ui| {
                    if theme::primary(ui, true, teks::SCAN_OTHER).clicked() {
                        go = Go::ToSelect;
                    }
                    if ui.button(teks::SAVE_REPORT).clicked() {
                        self.save_report(&mut env.notices);
                    }
                });
            });
        if self.show_skipped {
            self.skipped_dialog(ui.ctx());
        }
        go
    }

    fn summary_bar(&mut self, ui: &mut egui::Ui, go: &mut Go) {
        egui::Panel::top("ringkasan")
            .resizable(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(size::ROW);
                    ui.label(teks::summary(
                        self.result.scanned_count,
                        self.result.groups.len(),
                        self.result.potential_saving(),
                    ));
                    if !self.result.skipped.is_empty() {
                        ui.label("·");
                        if ui
                            .link(teks::skipped_link(self.result.skipped.len()))
                            .clicked()
                        {
                            self.show_skipped = true;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(teks::NEW_SCAN).clicked() {
                            *go = Go::ToSelect;
                        }
                    });
                });
            });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, focus_search: bool) {
        let before = self.filter.clone();
        egui::Panel::top("alat").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(size::ROW);
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text(teks::SEARCH_HINT)
                        .desired_width(size::SEARCH),
                );
                if focus_search {
                    search.request_focus();
                }
                if search.changed() {
                    self.search_due = Some(Instant::now() + DEBOUNCE);
                }
                let kind = self.filter.category.map_or(teks::ALL_KINDS, teks::category);
                let label = ui.label(teks::KIND);
                egui::ComboBox::from_id_salt("jenis")
                    .selected_text(kind)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter.category, None, teks::ALL_KINDS);
                        for c in Category::ALL {
                            ui.selectable_value(
                                &mut self.filter.category,
                                Some(c),
                                teks::category(c),
                            );
                        }
                    })
                    .response
                    .labelled_by(label.id);
                let label = ui.label(teks::SORT);
                egui::ComboBox::from_id_salt("urut")
                    .selected_text(teks::sort_by(self.filter.sort))
                    .show_ui(ui, |ui| {
                        for s in [SortBy::Saving, SortBy::Size, SortBy::Count] {
                            ui.selectable_value(&mut self.filter.sort, s, teks::sort_by(s));
                        }
                    })
                    .response
                    .labelled_by(label.id);
                let label = ui.label(teks::MIN_GROUP_MB);
                ui.add(egui::DragValue::new(&mut self.min_mb).range(0..=1_000_000))
                    .labelled_by(label.id);
                self.filter.min_size = self.min_mb.saturating_mul(1024 * 1024);
                ui.menu_button(teks::SELECT_MENU, |ui| {
                    let mut done = true;
                    if ui.button(teks::CHECK_ALL).clicked() {
                        self.selection.check_all(&self.result);
                    } else if ui.button(teks::UNCHECK_ALL).clicked() {
                        self.selection.clear();
                    } else if ui.button(teks::KEEP_NEWEST).clicked() {
                        self.selection.keep_newest(&self.result);
                    } else if ui.button(teks::KEEP_OLDEST).clicked() {
                        self.selection.keep_oldest(&self.result);
                    } else {
                        done = false;
                    }
                    if done {
                        self.changed();
                        ui.close();
                    }
                });
            });
        });
        if self.filter != before {
            self.rebuild();
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Detail, teks::TAB_DETAIL);
            ui.selectable_value(&mut self.tab, Tab::Report, teks::TAB_REPORT);
        });
        ui.separator();
        match self.tab {
            Tab::Detail => self.detail(ui, env),
            Tab::Report => {
                if ui.button(teks::COPY_REPORT).clicked() {
                    ui.ctx().copy_text(self.full_report());
                    env.notices.info(teks::REPORT_COPIED.to_string());
                }
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        CommonMarkViewer::new().show(ui, &mut self.markdown, &self.report);
                    });
            }
        }
    }

    fn detail(&mut self, ui: &mut egui::Ui, env: &mut Env) {
        let Some(row) = self.current else {
            ui.weak(teks::NO_ROW);
            return;
        };
        let group = self.result.group(row.group());
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let file = match row {
                    Row::File(_, f) => Some(self.result.file(f)),
                    Row::Group(_) => None,
                };
                match file {
                    Some(f) => {
                        let name = f.path.file_name().unwrap_or_default().to_string_lossy();
                        ui.add(egui::Label::new(RichText::new(name).font(theme::section())).wrap());
                        ui.add(
                            egui::Label::new(
                                RichText::new(f.path.display().to_string()).monospace(),
                            )
                            .wrap()
                            .selectable(true),
                        );
                        ui.label(format!(
                            "{} · {}",
                            format::size(f.size),
                            format::system_time(f.modified)
                        ));
                    }
                    None => {
                        ui.label(
                            RichText::new(teks::group_title(group.id.0 + 1, group.files.len()))
                                .font(theme::section()),
                        );
                        ui.label(teks::group_sizes(group.size, group.potential_saving()));
                    }
                }
                ui.horizontal(|ui| {
                    ui.weak(teks::HASH);
                    ui.label(RichText::new(model::short_hex(&group.hash)).monospace());
                    if ui.small_button(teks::COPY_HASH).clicked() {
                        ui.ctx().copy_text(model::hex(&group.hash));
                    }
                });
                if let Some(f) = file {
                    ui.add_space(space::S);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(teks::OPEN_FILE).clicked() {
                            if let Err(e) = opener::open(&f.path) {
                                env.notices
                                    .error(teks::open_failed(&f.path, &e.to_string()));
                            }
                        }
                        if ui.button(teks::SHOW_IN_FOLDER).clicked() {
                            if let Err(e) = opener::reveal(&f.path) {
                                env.notices
                                    .error(teks::open_failed(&f.path, &e.to_string()));
                            }
                        }
                    });
                }
            });
    }

    fn skipped_dialog(&mut self, ctx: &egui::Context) {
        let r = egui::Modal::new(egui::Id::unique("dilewati")).show(ctx, |ui| {
            ui.set_width(size::FORM_WIDTH);
            ui.label(RichText::new(teks::SKIPPED_TITLE).font(theme::section()));
            egui::ScrollArea::vertical()
                .max_height(size::DIALOG_LIST)
                .auto_shrink([false, true])
                .show_rows(ui, size::ROW, self.result.skipped.len(), |ui, range| {
                    for s in &self.result.skipped[range] {
                        ui.horizontal(|ui| {
                            ui.set_height(size::ROW);
                            path_label::show(ui, &s.path, size::FORM_WIDTH * 0.6);
                            ui.add(egui::Label::new(s.reason.to_string()).truncate());
                        });
                    }
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.button(teks::CLOSE).clicked()
            })
            .inner
        });
        if r.inner || r.should_close() {
            self.show_skipped = false;
        }
    }
}
