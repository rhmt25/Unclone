// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Dialog konfirmasi sebelum file dipindahkan.

use crate::teks;
use crate::theme::{self, size, space};
use crate::widgets::path_label;
use egui::RichText;
use unclone_core::quarantine::{volume, Destination};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    None,
    Back,
    Move,
}

pub fn show(ctx: &egui::Context, plan: &[Destination]) -> Answer {
    let count: u64 = plan.iter().map(|d| d.count).sum();
    let bytes: u64 = plan.iter().map(|d| d.bytes).sum();
    let cross: u64 = plan.iter().map(|d| d.cross_volume).sum();
    let r = egui::Modal::new(egui::Id::unique("konfirmasi")).show(ctx, |ui| {
        ui.set_width(size::DIALOG_WIDTH);
        ui.label(RichText::new(teks::confirm_title(count)).font(theme::section()));
        ui.label(teks::confirm_body(bytes));
        ui.add_space(space::S);
        ui.weak(teks::DESTINATION);
        egui::ScrollArea::vertical()
            .max_height(size::DIALOG_LIST)
            .show(ui, |ui| {
                for d in plan {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(teks::destination_count(d.count));
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let drive = volume::volume_root(&d.base);
                                    ui.label(
                                        RichText::new(drive.display().to_string()).monospace(),
                                    );
                                    let width = ui.available_width();
                                    path_label::show(ui, &d.base, width);
                                },
                            );
                        });
                    });
                }
            });
        if cross > 0 {
            ui.add_space(space::S);
            ui.colored_label(theme::palette(ui).warning, teks::cross_volume(cross));
        }
        ui.add_space(space::M);
        let mut answer = Answer::None;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::primary(ui, count > 0, &teks::confirm_move(count)).clicked() {
                answer = Answer::Move;
            }
            if ui.button(teks::BACK).clicked() {
                answer = Answer::Back;
            }
        });
        answer
    });
    if r.inner == Answer::None && r.should_close() {
        Answer::Back
    } else {
        r.inner
    }
}
