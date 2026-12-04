// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Token desain: satu-satunya tempat warna, jarak, dan ukuran ditulis.

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Theme, Vec2, Visuals,
};
use std::sync::Arc;
use unclone_core::settings::ThemeChoice;

pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
}

pub mod size {
    pub const WINDOW: [f32; 2] = [1200.0, 760.0];
    pub const WINDOW_MIN: [f32; 2] = [960.0, 600.0];
    pub const TOP_BAR: f32 = 44.0;
    pub const ROW: f32 = 28.0;
    pub const CONTROL: f32 = 24.0;
    pub const COL_CHECK: f32 = 28.0;
    pub const COL_KEEP: f32 = 88.0;
    pub const COL_SIZE: f32 = 80.0;
    pub const COL_DATE: f32 = 132.0;
    pub const SIDE_PANEL: f32 = 320.0;
    pub const SIDE_PANEL_MIN: f32 = 260.0;
    pub const SIDE_PANEL_MAX: f32 = 520.0;
    pub const HISTORY_LIST: f32 = 300.0;
    pub const FORM_WIDTH: f32 = 720.0;
    pub const DIALOG_WIDTH: f32 = 480.0;
    pub const DIALOG_LIST: f32 = 320.0;
    pub const SEARCH: f32 = 220.0;
    pub const RADIUS: u8 = 4;
    pub const RADIUS_DIALOG: u8 = 6;
    pub const STROKE: f32 = 1.0;
    pub const FOCUS_STROKE: f32 = 2.0;
    pub const FONT_UI: f32 = 13.0;
    pub const FONT_TITLE: f32 = 18.0;
    pub const FONT_SECTION: f32 = 14.0;
    pub const FONT_SMALL: f32 = 12.0;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: Color32,
    pub sunken: Color32,
    pub border: Color32,
    /// Garis tepi kontrol; lebih tegas daripada garis pemisah.
    pub control: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub accent: Color32,
    pub accent_subtle: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,
}

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const LIGHT: Palette = Palette {
    bg: rgb(0xFFFFFF),
    sunken: rgb(0xF5F6F8),
    border: rgb(0xE2E4E9),
    control: rgb(0x868D99),
    text: rgb(0x1A1C20),
    secondary: rgb(0x5F6672),
    accent: rgb(0x2457C5),
    accent_subtle: rgb(0xEAF0FC),
    on_accent: rgb(0xFFFFFF),
    danger: rgb(0xC4372D),
    warning: rgb(0x8A5C00),
    success: rgb(0x1F7A45),
};

pub const DARK: Palette = Palette {
    bg: rgb(0x16181C),
    sunken: rgb(0x1D2025),
    border: rgb(0x2C3036),
    control: rgb(0x6B727D),
    text: rgb(0xE6E8EB),
    secondary: rgb(0x9AA1AC),
    accent: rgb(0x6E9BFF),
    accent_subtle: rgb(0x1F2A44),
    on_accent: rgb(0x16181C),
    danger: rgb(0xF07167),
    warning: rgb(0xE3B341),
    success: rgb(0x4CC38A),
};

pub fn palette(ui: &egui::Ui) -> Palette {
    if ui.visuals().dark_mode {
        DARK
    } else {
        LIGHT
    }
}

const SEMIBOLD: &str = "semibold";

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn title() -> FontId {
    semibold(size::FONT_TITLE)
}

pub fn section() -> FontId {
    semibold(size::FONT_SECTION)
}

pub fn ui_font() -> FontId {
    FontId::proportional(size::FONT_UI)
}

pub fn mono() -> FontId {
    FontId::monospace(size::FONT_SMALL)
}

/// Font sistem untuk aksara dan simbol yang tidak ada di Inter (mis. emoji, Jepang, Korea).
fn system_fallbacks() -> &'static [&'static str] {
    if cfg!(windows) {
        &[
            r"C:\Windows\Fonts\seguisym.ttf",
            r"C:\Windows\Fonts\seguiemj.ttf",
            r"C:\Windows\Fonts\YuGothM.ttc",
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\malgun.ttf",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/Apple Symbols.ttf",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        ]
    } else {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        ]
    }
}

fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let embedded: [(&str, &'static [u8]); 3] = [
        ("inter", include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        (
            "inter-semibold",
            include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
        ),
        (
            "jetbrains-mono",
            include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
        ),
    ];
    for (name, data) in embedded {
        f.font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let mut fallback: Vec<String> = f
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (i, path) in system_fallbacks().iter().enumerate() {
        if let Ok(bytes) = std::fs::read(path) {
            let name = format!("sistem-{i}");
            f.font_data
                .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            fallback.push(name);
        }
    }
    let family = |first: &[&str]| -> Vec<String> {
        first
            .iter()
            .map(|s| s.to_string())
            .chain(fallback.iter().cloned())
            .collect()
    };
    f.families
        .insert(FontFamily::Proportional, family(&["inter"]));
    f.families
        .insert(FontFamily::Monospace, family(&["jetbrains-mono", "inter"]));
    f.families.insert(
        FontFamily::Name(SEMIBOLD.into()),
        family(&["inter-semibold"]),
    );
    f
}

fn visuals(p: Palette, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let radius = CornerRadius::same(size::RADIUS);
    let line = Stroke::new(size::STROKE, p.border);
    v.override_text_color = None;
    v.weak_text_color = Some(p.secondary);
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.window_stroke = line;
    v.window_corner_radius = CornerRadius::same(size::RADIUS_DIALOG);
    v.menu_corner_radius = radius;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.faint_bg_color = p.sunken;
    v.extreme_bg_color = p.bg;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = p.accent_subtle;
    v.selection.stroke = Stroke::new(size::STROKE, p.text);

    let w = &mut v.widgets;
    for s in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        s.corner_radius = radius;
        s.fg_stroke = Stroke::new(size::STROKE, p.text);
        s.bg_stroke = line;
        s.expansion = 0.0;
    }
    w.inactive.bg_stroke = Stroke::new(size::STROKE, p.control);
    w.noninteractive.bg_fill = p.bg;
    w.noninteractive.weak_bg_fill = p.bg;
    w.inactive.bg_fill = p.sunken;
    w.inactive.weak_bg_fill = p.sunken;
    w.hovered.bg_fill = p.sunken;
    w.hovered.weak_bg_fill = p.sunken;
    w.hovered.bg_stroke = Stroke::new(size::STROKE, p.secondary);
    // `active` juga dipakai untuk kontrol yang sedang fokus keyboard.
    w.active.bg_fill = p.accent_subtle;
    w.active.weak_bg_fill = p.accent_subtle;
    w.active.bg_stroke = Stroke::new(size::FOCUS_STROKE, p.accent);
    w.open.bg_fill = p.sunken;
    w.open.weak_bg_fill = p.sunken;
    v
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    for (theme, p, dark) in [(Theme::Light, LIGHT, false), (Theme::Dark, DARK, true)] {
        ctx.style_mut_of(theme, |s| {
            s.visuals = visuals(p, dark);
            s.spacing.item_spacing = Vec2::new(space::S, space::S);
            s.spacing.button_padding = Vec2::new(space::M, space::XS);
            s.spacing.interact_size.y = size::CONTROL;
            s.spacing.window_margin = Margin::same(space::L as i8);
            s.interaction.selectable_labels = false;
            s.text_styles = [
                (TextStyle::Body, ui_font()),
                (TextStyle::Button, ui_font()),
                (TextStyle::Heading, title()),
                (TextStyle::Small, FontId::proportional(size::FONT_SMALL)),
                (TextStyle::Monospace, mono()),
            ]
            .into();
        });
    }
}

pub fn apply_choice(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(match choice {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    });
}

/// Bingkai halaman dengan jarak tepi 16 px.
pub fn page(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::central_panel(ui.style()).inner_margin(Margin::same(space::L as i8))
}

/// Tombol utama: satu-satunya tombol berisi warna aksen di sebuah layar.
pub fn primary(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    let p = palette(ui);
    let button = if enabled {
        egui::Button::new(egui::RichText::new(text).color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::new(size::STROKE, p.accent))
    } else {
        egui::Button::new(text)
    };
    let r = ui.add_enabled(enabled, button);
    if r.has_focus() {
        ui.painter().rect_stroke(
            r.rect.expand(size::FOCUS_STROKE),
            CornerRadius::same(size::RADIUS),
            Stroke::new(size::FOCUS_STROKE, p.accent),
            egui::StrokeKind::Outside,
        );
    }
    r
}

/// Tombol tindakan merusak: bergaris merah, bukan tombol isi penuh.
pub fn danger(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    let p = palette(ui);
    let button = if enabled {
        egui::Button::new(egui::RichText::new(text).color(p.danger))
            .stroke(Stroke::new(size::STROKE, p.danger))
    } else {
        egui::Button::new(text)
    };
    ui.add_enabled(enabled, button)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f64 {
        let f = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn control_borders_are_visible() {
        for p in [LIGHT, DARK] {
            for bg in [p.bg, p.sunken] {
                assert!(contrast(p.control, bg) >= 3.0);
            }
        }
    }

    #[test]
    fn text_contrast_is_at_least_4_5() {
        for (name, p) in [("terang", LIGHT), ("gelap", DARK)] {
            let backgrounds = [p.bg, p.sunken, p.accent_subtle];
            for fg in [
                p.text,
                p.secondary,
                p.accent,
                p.danger,
                p.warning,
                p.success,
            ] {
                for bg in backgrounds {
                    let c = contrast(fg, bg);
                    assert!(c >= 4.5, "{name}: {fg:?} di atas {bg:?} = {c:.2}");
                }
            }
            assert!(
                contrast(p.on_accent, p.accent) >= 4.5,
                "{name}: tombol utama"
            );
        }
    }
}
