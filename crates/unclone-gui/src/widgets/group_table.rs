// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Tabel grup duplikat dengan baris virtual.

use super::path_label;
use crate::teks;
use crate::theme::{self, size, space};
use egui::{Align, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use std::collections::HashSet;
use unclone_core::format;
use unclone_core::model::{FileId, GroupId, ScanResult};
use unclone_core::select::Selection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Group(GroupId),
    File(GroupId, FileId),
}

impl Row {
    pub fn group(self) -> GroupId {
        match self {
            Row::Group(g) | Row::File(g, _) => g,
        }
    }
}

pub fn rows(result: &ScanResult, groups: &[GroupId], collapsed: &HashSet<GroupId>) -> Vec<Row> {
    let mut out = Vec::new();
    for &g in groups {
        out.push(Row::Group(g));
        if !collapsed.contains(&g) {
            out.extend(result.group(g).files.iter().map(|&f| Row::File(g, f)));
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Select(Row),
    Toggle(FileId),
    Keep(GroupId, FileId),
    Collapse(GroupId),
}

fn plain(ui: &mut egui::Ui, text: RichText) {
    ui.add(egui::Label::new(text).truncate());
}

fn right(ui: &mut egui::Ui, text: String) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(space::XS);
        // Mono agar angka rata dalam kolom.
        ui.label(RichText::new(text).monospace());
    });
}

/// Segitiga lipat digambar sendiri agar tidak bergantung pada glyph.
fn disclosure(ui: &mut egui::Ui, open: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::Vec2::splat(size::CONTROL), Sense::click());
    let c = rect.center();
    let h = space::XS;
    let points = if open {
        vec![
            c + egui::vec2(-h, -h / 2.0),
            c + egui::vec2(h, -h / 2.0),
            c + egui::vec2(0.0, h),
        ]
    } else {
        vec![
            c + egui::vec2(-h / 2.0, -h),
            c + egui::vec2(h, 0.0),
            c + egui::vec2(-h / 2.0, h),
        ]
    };
    let visuals = ui.style().interact(&r);
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        visuals.fg_stroke.color,
        egui::Stroke::NONE,
    ));
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(size::RADIUS),
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
    }
    r.on_hover_text(teks::EXPAND_HINT)
}

pub struct Table<'a> {
    pub result: &'a ScanResult,
    pub selection: &'a Selection,
    pub rows: &'a [Row],
    pub collapsed: &'a HashSet<GroupId>,
    pub current: Option<Row>,
    pub scroll_to: Option<usize>,
}

impl Table<'_> {
    pub fn show(self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        let p = theme::palette(ui);
        let height = ui.available_height();
        let mut table = TableBuilder::new(ui)
            .id_salt("tabel-grup")
            .striped(false)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .auto_shrink(false)
            .max_scroll_height(height)
            .column(Column::exact(size::COL_CHECK))
            .column(Column::exact(size::COL_KEEP))
            .column(Column::remainder().at_least(120.0).clip(true))
            .column(Column::remainder().at_least(120.0).clip(true))
            .column(Column::exact(size::COL_SIZE))
            .column(Column::exact(size::COL_DATE));
        if let Some(i) = self.scroll_to {
            table = table.scroll_to_row(i, None);
        }
        table
            .header(size::ROW, |mut h| {
                for (i, title) in [
                    "",
                    teks::KEEP,
                    teks::COL_NAME,
                    teks::COL_FOLDER,
                    teks::COL_SIZE,
                    teks::COL_DATE,
                ]
                .into_iter()
                .enumerate()
                {
                    h.col(|ui| {
                        let text = RichText::new(title).small().color(p.secondary);
                        if i == 4 {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(space::XS);
                                ui.label(text);
                            });
                        } else {
                            ui.label(text);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(size::ROW, self.rows.len(), |mut tr| {
                    let Some(&row) = self.rows.get(tr.index()) else {
                        return;
                    };
                    tr.set_selected(self.current == Some(row));
                    match row {
                        Row::Group(g) => self.group_row(&mut tr, g, &mut actions),
                        Row::File(g, f) => self.file_row(&mut tr, g, f, &mut actions),
                    }
                    if tr.response().clicked() {
                        actions.push(Action::Select(row));
                    }
                });
            });
        actions
    }

    fn group_row(
        &self,
        tr: &mut egui_extras::TableRow<'_, '_>,
        g: GroupId,
        actions: &mut Vec<Action>,
    ) {
        let group = self.result.group(g);
        let open = !self.collapsed.contains(&g);
        let fill = |ui: &mut egui::Ui| {
            let p = theme::palette(ui);
            if self.current != Some(Row::Group(g)) {
                ui.painter().rect_filled(
                    ui.max_rect().expand2(egui::vec2(space::XS, 0.0)),
                    0.0,
                    p.sunken,
                );
            }
        };
        tr.col(|ui| {
            fill(ui);
            if disclosure(ui, open).clicked() {
                actions.push(Action::Collapse(g));
            }
        });
        tr.col(|ui| fill(ui));
        tr.col(|ui| {
            fill(ui);
            let title = teks::group_title(g.0 + 1, group.files.len());
            plain(
                ui,
                RichText::new(title).font(theme::semibold(size::FONT_UI)),
            );
        });
        tr.col(|ui| {
            fill(ui);
            plain(
                ui,
                RichText::new(teks::group_sizes(group.size, group.potential_saving())),
            );
        });
        tr.col(|ui| fill(ui));
        tr.col(|ui| fill(ui));
    }

    fn file_row(
        &self,
        tr: &mut egui_extras::TableRow<'_, '_>,
        g: GroupId,
        f: FileId,
        actions: &mut Vec<Action>,
    ) {
        let file = self.result.file(f);
        let kept = self.selection.keep_of(g) == Some(f);
        tr.col(|ui| {
            let mut on = self.selection.is_checked(f);
            let r = ui.add_enabled(!kept, egui::Checkbox::without_text(&mut on));
            r.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::CheckBox,
                    !kept,
                    on,
                    format!("{} {}", teks::COL_MOVE, file.path.display()),
                )
            });
            if r.changed() {
                actions.push(Action::Toggle(f));
            }
            r.on_hover_text(teks::CHECK_HINT)
                .on_disabled_hover_text(teks::KEEP_HINT);
        });
        tr.col(|ui| {
            let r = ui.add(egui::RadioButton::new(kept, ""));
            r.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::RadioButton,
                    true,
                    kept,
                    format!("{} {}", teks::KEEP, file.path.display()),
                )
            });
            if r.clicked() && !kept {
                actions.push(Action::Keep(g, f));
            }
            r.on_hover_text(if kept {
                teks::KEEP_HINT
            } else {
                teks::MAKE_KEEP_HINT
            });
            if kept {
                let accent = theme::palette(ui).accent;
                ui.label(RichText::new(teks::KEEP).small().color(accent));
            }
        });
        tr.col(|ui| {
            let name = file.path.file_name().unwrap_or_default().to_string_lossy();
            plain(ui, RichText::new(name));
        });
        tr.col(|ui| {
            let width = ui.available_width();
            if let Some(dir) = file.path.parent() {
                path_label::show(ui, dir, width);
            }
        });
        tr.col(|ui| right(ui, format::size(file.size)));
        tr.col(|ui| {
            plain(
                ui,
                RichText::new(format::system_time(file.modified)).small(),
            )
        });
    }
}
