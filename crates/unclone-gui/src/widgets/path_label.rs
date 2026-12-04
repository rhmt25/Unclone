// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Path dalam huruf mono, dipotong di tengah sesuai lebar yang tersedia.

use crate::theme;
use egui::{RichText, Sense};
use std::path::Path;
use unclone_core::format::truncate_middle;

pub fn fit(ui: &egui::Ui, text: &str, width: f32) -> String {
    let glyph = ui.ctx().fonts_mut(|f| f.glyph_width(&theme::mono(), '0'));
    let max = (width / glyph.max(1.0)).floor().max(4.0) as usize;
    truncate_middle(text, max)
}

/// Label path selebar `width`; path lengkap muncul saat disorot.
pub fn show(ui: &mut egui::Ui, path: &Path, width: f32) -> egui::Response {
    let full = path.to_string_lossy();
    let short = fit(ui, &full, width);
    let r = ui.add(
        egui::Label::new(RichText::new(&short).monospace())
            .truncate()
            .sense(Sense::hover()),
    );
    if short.chars().count() < full.chars().count() {
        r.on_hover_text(full)
    } else {
        r
    }
}
