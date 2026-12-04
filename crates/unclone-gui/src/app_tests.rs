// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Uji antarmuka tanpa jendela: frame egui dijalankan dengan masukan buatan,
//! kontrol dicari lewat pohon aksesibilitas. Semua berkas ada di folder sementara.

use crate::app::{App, Page, Stage};
use crate::paths::Paths;
use crate::teks;
use crate::views::results::{self, Tab};
use crate::widgets::group_table::Row;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use unclone_core::quarantine::restore;
use unclone_core::settings::{Settings, ThemeChoice};

#[derive(Debug, Clone)]
struct Node {
    label: String,
    rect: Rect,
    disabled: bool,
}

struct Harness {
    dir: tempfile::TempDir,
    ctx: egui::Context,
    app: App,
    size: Vec2,
    scale: f32,
    time: f64,
    nodes: Vec<Node>,
    commands: Vec<egui::ViewportCommand>,
}

fn paths(dir: &Path) -> Paths {
    let home = dir.join("rumah");
    std::fs::create_dir_all(&home).unwrap();
    Paths::under(&dir.join("app"), home)
}

impl Harness {
    fn new() -> Harness {
        Harness::at(tempfile::tempdir().unwrap())
    }

    fn at(dir: tempfile::TempDir) -> Harness {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let app = App::new(&ctx, paths(dir.path()));
        let mut h = Harness {
            dir,
            ctx,
            app,
            size: Vec2::new(1200.0, 760.0),
            scale: 1.0,
            time: 0.0,
            nodes: Vec::new(),
            commands: Vec::new(),
        };
        h.settle();
        h
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    /// Dua grup: video (3 file) dan foto (2 file).
    fn sample_files(&self) {
        let write = |rel: &str, len: usize, seed: u8| {
            let p = self.data().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            let data: Vec<u8> = (0..len).map(|i| (i as u8).wrapping_add(seed)).collect();
            std::fs::write(p, data).unwrap();
        };
        write("skripsi/video.mp4", 90_000, 1);
        write("unduhan/video (1).mp4", 90_000, 1);
        write("unduhan/VID-20261102-WA0004.mp4", 90_000, 1);
        write("foto.jpg", 4000, 2);
        write("unduhan/foto - Copy.jpg", 4000, 2);
    }

    fn input(&mut self, events: Vec<Event>, modifiers: Modifiers) -> RawInput {
        self.time += 1.0 / 60.0;
        let mut i = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events: std::iter::once(Event::ModifiersChanged(modifiers))
                .chain(events)
                .collect(),
            focused: true,
            ..RawInput::default()
        };
        i.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.scale);
        i
    }

    fn run(&mut self, input: RawInput) {
        let app = &mut self.app;
        let out = self.ctx.run_ui(input, |ui| app.draw(ui));
        if let Some(update) = out.platform_output.accesskit_update {
            self.nodes = update
                .nodes
                .iter()
                .filter_map(|(_, n)| {
                    let b = n.bounds()?;
                    let label = n.label().or_else(|| n.value()).unwrap_or_default();
                    Some(Node {
                        label: label.to_string(),
                        rect: Rect::from_min_max(
                            Pos2::new(b.x0 as f32, b.y0 as f32),
                            Pos2::new(b.x1 as f32, b.y1 as f32),
                        ),
                        disabled: n.is_disabled(),
                    })
                })
                .collect();
        }
        self.commands = out
            .viewport_output
            .values()
            .flat_map(|v| v.commands.clone())
            .collect();
        // Tekstur tidak dipakai tanpa jendela.
        let mut textures = out.textures_delta;
        textures.clear();
    }

    fn frame(&mut self) {
        let i = self.input(Vec::new(), Modifiers::NONE);
        self.run(i);
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.frame();
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let i = self.input(vec![event(true)], modifiers);
        self.run(i);
        let i = self.input(vec![event(false)], modifiers);
        self.run(i);
        self.settle();
    }

    fn press(&mut self, key: Key) {
        self.key(key, Modifiers::NONE);
    }

    fn command(&mut self, key: Key) {
        self.key(key, Modifiers::COMMAND);
    }

    fn find(&self, label: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.label == label)
    }

    fn shows(&self, text: &str) -> bool {
        self.nodes.iter().any(|n| n.label.contains(text))
    }

    fn click_at(&mut self, pos: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let i = self.input(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        self.run(i);
        let i = self.input(vec![button(true)], Modifiers::NONE);
        self.run(i);
        let i = self.input(vec![button(false)], Modifiers::NONE);
        self.run(i);
        self.settle();
    }

    fn click(&mut self, label: &str) {
        let node = self
            .find(label)
            .unwrap_or_else(|| {
                let all: Vec<&str> = self.nodes.iter().map(|n| n.label.as_str()).collect();
                panic!("kontrol {label:?} tidak ada; yang ada: {all:?}")
            })
            .clone();
        self.click_at(node.rect.center());
    }

    fn wait(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        let t = Instant::now();
        while !done(&self.app) {
            assert!(t.elapsed() < Duration::from_secs(30), "menunggu {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.frame();
        }
        self.settle();
    }

    /// Lewati waktu debounce.
    fn pause(&mut self) {
        std::thread::sleep(Duration::from_millis(200));
        self.settle();
    }

    fn scan(&mut self) {
        self.sample_files();
        let d = self.data();
        self.app.add_folder(&d);
        self.settle();
        self.command(Key::Enter);
        self.wait("hasil", |a| matches!(a.stage, Stage::Results(_)));
    }

    fn results(&self) -> &results::State {
        match &self.app.stage {
            Stage::Results(r) => r,
            _ => panic!("bukan layar hasil"),
        }
    }

    fn row_of(&self, name: &str) -> (usize, Row) {
        let r = self.results();
        r.rows
            .iter()
            .enumerate()
            .find(|(_, row)| match row {
                Row::File(_, f) => r.result.file(*f).path.ends_with(name),
                Row::Group(_) => false,
            })
            .map(|(i, row)| (i, *row))
            .unwrap()
    }

    fn go_to_row(&mut self, name: &str) {
        let (index, row) = self.row_of(name);
        for _ in 0..=index {
            if self.results().current == Some(row) {
                break;
            }
            self.press(Key::ArrowDown);
        }
        assert_eq!(self.results().current, Some(row));
    }

    /// Kontrol tidak boleh keluar dari lebar jendela.
    fn assert_fits(&self, screen: &str) {
        for n in &self.nodes {
            assert!(
                n.rect.right() <= self.size.x + 1.0 && n.rect.left() >= -1.0,
                "{screen}: {:?} keluar jendela {:?}",
                n.label,
                n.rect
            );
        }
    }
}

#[test]
fn empty_state_cannot_start() {
    let mut h = Harness::new();
    assert!(h.shows(teks::NO_FOLDERS));
    assert!(h.find(teks::START_SCAN).unwrap().disabled);
    h.command(Key::Enter);
    assert!(matches!(h.app.stage, Stage::Select));
}

#[test]
fn folders_are_validated_merged_and_prioritised() {
    let mut h = Harness::new();
    h.sample_files();
    let d = h.data();
    h.app.add_folder(&d.join("unduhan"));
    h.app.add_folder(&d);
    h.app.add_folder(&d.join("foto.jpg"));
    let system = if cfg!(windows) { r"C:\Windows" } else { "/usr" };
    h.app.add_folder(Path::new(system));
    h.settle();
    assert_eq!(h.app.select.roots, vec![d.clone()]);
    assert!(h.shows("jadi digabung"));
    assert!(h.shows("Itu file, bukan folder"));
    assert!(h.shows("Folder sistem tidak bisa dipindai"));
    h.click(teks::PRIORITY);
    assert_eq!(h.app.select.priority, Some(d));
    h.click(teks::REMOVE);
    assert!(h.app.select.roots.is_empty());
    assert_eq!(h.app.select.priority, None);
}

#[test]
fn dropped_folder_is_added() {
    #[derive(Debug)]
    struct Dropped(PathBuf);
    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            Err("tidak dipakai".into())
        }
    }
    let mut h = Harness::new();
    h.sample_files();
    let mut i = h.input(Vec::new(), Modifiers::NONE);
    i.dropped_files = vec![std::sync::Arc::new(Dropped(h.data()))];
    h.run(i);
    assert_eq!(h.app.select.roots, vec![h.data()]);
}

#[test]
fn escape_cancels_scan_and_keeps_folders() {
    let mut h = Harness::new();
    let d = h.data();
    std::fs::create_dir_all(&d).unwrap();
    for i in 0..4000 {
        std::fs::write(d.join(format!("f{i}")), vec![1u8; 2048]).unwrap();
    }
    h.app.add_folder(&d);
    h.settle();
    let i = h.input(
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }],
        Modifiers::COMMAND,
    );
    h.run(i);
    assert!(matches!(h.app.stage, Stage::Scanning(_)));
    // Navigasi lain terkunci selama memindai.
    h.app.open_page(Page::Settings);
    assert_eq!(h.app.page, Page::Scan);
    let asked = Instant::now();
    h.press(Key::Escape);
    h.wait("kembali", |a| matches!(a.stage, Stage::Select));
    println!("batal ditanggapi dalam {:?}", asked.elapsed());
    assert_eq!(h.app.select.roots, vec![d]);
}

#[test]
fn keyboard_and_mouse_cannot_break_the_invariant() {
    let mut h = Harness::new();
    h.scan();
    assert!(h.shows("2 grup duplikat"));
    assert_eq!(h.results().selection.totals(&h.results().result).0, 3);

    // File yang disimpan: spasi dan klik tidak bisa mencentangnya.
    h.go_to_row("video.mp4");
    h.press(Key::Space);
    let r = h.results();
    let Some(Row::File(g, kept)) = r.current else {
        panic!("harus baris file")
    };
    assert_eq!(r.selection.keep_of(g), Some(kept));
    assert!(!r.selection.is_checked(kept));
    let label = format!("{} {}", teks::COL_MOVE, r.result.file(kept).path.display());
    assert!(h.find(&label).unwrap().disabled);
    h.click(&label);
    assert!(!h.results().selection.is_checked(kept));

    // K memindahkan status Simpan.
    h.go_to_row("video (1).mp4");
    h.press(Key::K);
    let r = h.results();
    let Some(Row::File(g, now)) = r.current else {
        panic!("harus baris file")
    };
    assert_eq!(r.selection.keep_of(g), Some(now));
    assert!(!r.selection.is_checked(now) && !r.selection.is_checked(kept));
    r.selection.validate(&r.result).unwrap();

    // Klik radio mengembalikan, klik checkbox mencentang.
    let path = r.result.file(kept).path.display().to_string();
    h.click(&format!("{} {path}", teks::KEEP));
    h.click(&format!(
        "{} {}",
        teks::COL_MOVE,
        h.results().result.file(now).path.display()
    ));
    let r = h.results();
    assert_eq!(r.selection.keep_of(g), Some(kept));
    assert!(r.selection.is_checked(now));
    r.selection.validate(&r.result).unwrap();

    // ← melipat, → membuka.
    let open = h.results().rows.len();
    h.press(Key::ArrowLeft);
    assert!(h.results().rows.len() < open);
    assert_eq!(h.results().current, Some(Row::Group(g)));
    h.press(Key::ArrowRight);
    assert_eq!(h.results().rows.len(), open);
    // Spasi pada baris grup membalik seluruh grup, kecuali yang disimpan.
    let before = h.results().selection.totals(&h.results().result).0;
    h.press(Key::Space);
    h.press(Key::Space);
    let r = h.results();
    assert!(r.selection.totals(&r.result).0 <= before + 1);
    r.selection.validate(&r.result).unwrap();
}

#[test]
fn search_filters_and_bulk_menu() {
    let mut h = Harness::new();
    h.scan();
    h.command(Key::F);
    let i = h.input(vec![Event::Text("foto".into())], Modifiers::NONE);
    h.run(i);
    h.pause();
    assert_eq!(h.results().rows.len(), 3, "satu grup: kepala + 2 file");
    // Saat kotak cari fokus, spasi dan K milik kotak cari.
    let before = h.results().selection.clone();
    h.press(Key::K);
    assert_eq!(h.results().selection, before);
    let i = h.input(vec![Event::Text("zzz".into())], Modifiers::NONE);
    h.run(i);
    h.pause();
    assert!(h.shows(teks::NO_MATCH));
    h.click(teks::SELECT_MENU);
    h.click(teks::UNCHECK_ALL);
    assert_eq!(h.results().selection.totals(&h.results().result), (0, 0));
    assert!(h.find(teks::QUARANTINE).unwrap().disabled);
    h.command_shift_q();
    assert!(h.results().confirm.is_none(), "tidak ada yang dipilih");
}

impl Harness {
    fn command_shift_q(&mut self) {
        self.key(Key::Q, Modifiers::COMMAND | Modifiers::SHIFT);
    }
}

#[test]
fn report_follows_checklist_and_is_written_only_on_request() {
    let mut h = Harness::new();
    h.scan();
    let files_before = count_files(h.dir.path());
    h.go_to_row("video (1).mp4");
    h.press(Key::Space);
    h.pause();
    if let Stage::Results(r) = &mut h.app.stage {
        r.tab = Tab::Report;
    }
    h.settle();
    let r = h.results();
    assert!(r.report.contains("- [ ] "), "pratinjau ikut berubah");
    assert!(r.report.contains("**Dipilih untuk karantina:** 2 file"));
    assert_eq!(
        count_files(h.dir.path()),
        files_before,
        "belum ada yang ditulis"
    );
    let out = h.dir.path().join("laporan.md");
    let text = r.full_report();
    if let Stage::Results(r) = &h.app.stage {
        r.write_report(&out, &mut h.app.env.notices);
    }
    let written = std::fs::read(&out).unwrap();
    assert_eq!(written, text.as_bytes());
    assert!(!written.starts_with(&[0xEF, 0xBB, 0xBF]), "tanpa BOM");
    h.settle();
    h.click(teks::COPY_REPORT);
    assert!(h.shows(teks::REPORT_COPIED));
}

fn count_files(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            if p.is_dir() {
                if p.ends_with("log") {
                    0
                } else {
                    count_files(&p)
                }
            } else {
                1
            }
        })
        .sum()
}

#[test]
fn quarantine_then_restore_through_the_interface() {
    let mut h = Harness::new();
    h.scan();
    let moved: Vec<PathBuf> = {
        let r = h.results();
        r.selection
            .checked_files()
            .iter()
            .map(|&f| r.result.file(f).path.clone())
            .collect()
    };
    // Dialog: Esc menutup tanpa memindah.
    h.command_shift_q();
    assert!(h.shows("Pindahkan 3 file ke karantina?"));
    h.press(Key::Escape);
    assert!(h.results().confirm.is_none());
    h.click(teks::QUARANTINE);
    h.click("Pindahkan 3 file");
    h.wait("selesai", |a| matches!(a.stage, Stage::Done(_)));
    assert!(h.shows("3 file (180 KB) dipindahkan ke karantina."));
    assert!(moved.iter().all(|p| !p.exists()));
    let Stage::Done(d) = &h.app.stage else {
        unreachable!()
    };
    assert!(d.results.is_none(), "tidak ada grup tersisa");

    h.click(teks::SEE_HISTORY);
    assert_eq!(h.app.page, Page::History);
    assert_eq!(h.app.history.sessions.len(), 1);
    assert!(h.shows("3 file · 180 KB · aktif"));

    // Pulihkan satu, lalu semua; satu path sudah terisi file lain.
    let first = h.app.history.sessions[0].manifest.as_ref().unwrap().entries[0]
        .original
        .clone();
    h.click(&teks::pick_entry(&first));
    h.click(teks::RESTORE_SELECTED);
    h.wait("pulih", |a| !a.history.busy());
    assert!(Path::new(&first).exists());
    assert!(h.shows("sebagian dipulihkan"));
    let blocked = moved.iter().find(|p| !p.exists()).unwrap().clone();
    std::fs::write(&blocked, "baru").unwrap();
    h.click(teks::RESTORE_ALL);
    h.wait("pulih semua", |a| !a.history.busy());
    assert!(moved.iter().all(|p| p.exists()));
    assert_eq!(std::fs::read_to_string(&blocked).unwrap(), "baru");
    assert!(h.shows("(dipulihkan)"));
    assert!(h.app.history.sessions.is_empty());
    assert!(h.shows(teks::HISTORY_EMPTY));
}

fn fake_trash(p: &Path) -> Result<(), String> {
    let bin = p.parent().unwrap().parent().unwrap().join("tempat-sampah");
    std::fs::rename(p, bin).map_err(|e| e.to_string())
}

#[test]
fn trash_asks_first_with_real_numbers() {
    let mut h = Harness::new();
    h.app.history.trasher = fake_trash;
    h.scan();
    h.command_shift_q();
    h.click("Pindahkan 3 file");
    h.wait("selesai", |a| matches!(a.stage, Stage::Done(_)));
    h.app.open_page(Page::History);
    h.settle();
    h.click(teks::TRASH);
    assert!(h.shows("3 file (180 KB) akan masuk Tempat Sampah"));
    h.press(Key::Escape);
    assert!(!h.app.history.confirm_trash);
    assert_eq!(h.app.history.sessions.len(), 1);
    h.click(teks::TRASH);
    h.click("Buang 3 file");
    h.wait("buang", |a| !a.history.busy());
    assert!(h.app.history.sessions.is_empty());
    assert!(h.shows("3 file dipindahkan ke Tempat Sampah."));
}

#[test]
fn closing_during_quarantine_asks_first() {
    let mut h = Harness::new();
    h.scan();
    // Ganti pekerjaan dengan yang tidak selesai sendiri agar keadaannya stabil.
    let stage = std::mem::replace(&mut h.app.stage, Stage::Select);
    let Stage::Results(r) = stage else {
        unreachable!()
    };
    let worker = crate::worker::spawn(h.ctx.clone(), |_, stop| {
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(2));
        }
        crate::worker::WorkerEvent::QuarantineDone(Box::default())
    });
    h.app.stage = Stage::Quarantining(Box::new(crate::views::quarantining::State::new(worker, r)));
    h.settle();
    let mut i = h.input(Vec::new(), Modifiers::NONE);
    i.viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.run(i);
    assert!(h.commands.contains(&egui::ViewportCommand::CancelClose));
    assert!(h.app.ask_close);
    h.settle();
    h.click(teks::KEEP_RUNNING);
    assert!(!h.app.ask_close);
    assert!(matches!(h.app.stage, Stage::Quarantining(_)));
    h.app.ask_close = true;
    h.settle();
    h.click(teks::STOP_AND_CLOSE);
    h.wait("berhenti", |a| matches!(a.stage, Stage::Done(_)));
}

#[test]
fn settings_apply_immediately_and_survive_restart() {
    let mut h = Harness::new();
    h.app.open_page(Page::Settings);
    h.settle();
    h.click(teks::theme_choice(ThemeChoice::Dark));
    h.click(teks::HDD_MODE);
    assert!(h.ctx.global_style().visuals.dark_mode);
    assert!(h.app.select.form.hdd);
    let dir = std::mem::replace(&mut h.dir, tempfile::tempdir().unwrap());
    let mut again = Harness::at(dir);
    assert_eq!(again.app.env.settings.theme, ThemeChoice::Dark);
    assert!(again.app.env.settings.hdd_mode);
    again.app.open_page(Page::Settings);
    again.settle();
    again.click(teks::RESET);
    assert_eq!(again.app.env.settings, Settings::default());
    assert_eq!(
        Settings::load(&again.app.env.paths.settings_file).0,
        Settings::default()
    );
}

#[test]
fn interrupted_session_is_reported_at_startup() {
    let mut h = Harness::new();
    h.scan();
    h.command_shift_q();
    h.click("Pindahkan 3 file");
    h.wait("selesai", |a| matches!(a.stage, Stage::Done(_)));
    let data = h.app.env.paths.data_dir.clone();
    let session = restore::list(&data).unwrap().remove(0);
    let mut m = session.manifest.unwrap();
    m.entries[0].status = unclone_core::quarantine::manifest::Status::Pending;
    m.save(&session.dir).unwrap();
    let dir = std::mem::replace(&mut h.dir, tempfile::tempdir().unwrap());
    let again = Harness::at(dir);
    assert!(again.shows("Pemindahan yang terputus dirapikan: 1 sudah di karantina"));
}

#[test]
fn failed_scan_has_a_way_back() {
    let mut h = Harness::new();
    h.app.stage = Stage::Failed {
        title: teks::SCAN_FAILED,
        message: "contoh galat".into(),
    };
    h.settle();
    assert!(h.shows("contoh galat"));
    h.click(teks::BACK);
    assert!(matches!(h.app.stage, Stage::Select));
}

#[test]
fn no_duplicates_has_its_own_state() {
    let mut h = Harness::new();
    std::fs::create_dir_all(h.data()).unwrap();
    std::fs::write(h.data().join("satu"), vec![0u8; 5000]).unwrap();
    let d = h.data();
    h.app.add_folder(&d);
    h.settle();
    h.click(teks::START_SCAN);
    h.wait("hasil", |a| matches!(a.stage, Stage::Results(_)));
    assert!(h.shows("Tidak ada duplikat di 1 file yang dipindai."));
    h.click(teks::SCAN_OTHER);
    assert!(matches!(h.app.stage, Stage::Select));
}

#[test]
fn every_screen_fits_at_minimum_size_both_themes_and_scales() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for scale in [1.0, 1.5, 2.0] {
            let mut h = Harness::new();
            h.size = Vec2::new(960.0, 600.0);
            h.scale = scale;
            crate::theme::apply_choice(&h.ctx, theme);
            h.settle();
            h.assert_fits("kosong");
            h.scan();
            h.assert_fits("hasil");
            h.go_to_row("video (1).mp4");
            h.assert_fits("detail");
            if let Stage::Results(r) = &mut h.app.stage {
                r.tab = Tab::Report;
            }
            h.settle();
            h.command_shift_q();
            h.assert_fits("konfirmasi");
            h.click("Pindahkan 3 file");
            h.wait("selesai", |a| matches!(a.stage, Stage::Done(_)));
            h.assert_fits("selesai");
            h.app.open_page(Page::History);
            h.settle();
            h.assert_fits("riwayat");
            h.app.open_page(Page::Settings);
            h.settle();
            h.assert_fits("pengaturan");
        }
    }
}

/// `cargo test --release -p unclone-gui -- --ignored --nocapture frame_time`
#[test]
#[ignore = "uji performa manual"]
fn frame_time_with_thousands_of_rows() {
    use unclone_core::model::*;
    let mut files = Vec::new();
    let mut groups = Vec::new();
    for g in 0..1204 {
        let ids: Vec<FileId> = (0..5)
            .map(|i| {
                let id = FileId(files.len());
                files.push(FileEntry {
                    id,
                    group: GroupId(g),
                    path: PathBuf::from(format!(
                        "/data/folder-yang-panjang/{g}/salinan dokumen {i}.pdf"
                    )),
                    size: 1_000_000,
                    modified: std::time::SystemTime::UNIX_EPOCH,
                });
                id
            })
            .collect();
        groups.push(DuplicateGroup {
            id: GroupId(g),
            size: 1_000_000,
            hash: [1; 32],
            files: ids,
        });
    }
    let result = std::sync::Arc::new(ScanResult {
        roots: vec!["/data".into()],
        files,
        groups,
        skipped: Vec::new(),
        scanned_count: 100_000,
        started: std::time::SystemTime::UNIX_EPOCH,
        duration: Duration::ZERO,
    });
    let mut h = Harness::new();
    let selection = unclone_core::select::Selection::new(&result, None);
    let mut state = results::State::new(result, selection, None);
    state.collapsed.clear();
    state.rebuild();
    println!("baris: {}", state.rows.len());
    h.app.stage = Stage::Results(Box::new(state));
    // Tanpa pohon aksesibilitas, seperti pemakaian biasa.
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    h.ctx = ctx;
    for tab in [Tab::Detail, Tab::Report] {
        if let Stage::Results(r) = &mut h.app.stage {
            r.tab = tab;
        }
        h.settle();
        let mut worst = Duration::ZERO;
        let mut total = Duration::ZERO;
        let n = 300;
        for _ in 0..n {
            // Gulir tabel dan hitung juga tesselasi, seperti frame sungguhan.
            let i = h.input(
                vec![
                    Event::PointerMoved(Pos2::new(400.0, 400.0)),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: Vec2::new(0.0, -3.0),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: Modifiers::NONE,
                    },
                ],
                Modifiers::NONE,
            );
            let t = Instant::now();
            let app = &mut h.app;
            let out = h.ctx.run_ui(i, |ui| app.draw(ui));
            let _ = h.ctx.tessellate(out.shapes, out.pixels_per_point);
            let mut textures = out.textures_delta;
            textures.clear();
            let d = t.elapsed();
            worst = worst.max(d);
            total += d;
        }
        println!("{tab:?}: rata-rata {:?}, terburuk {worst:?}", total / n);
        assert!(total / n < Duration::from_millis(33), "di bawah 30 fps");
    }
}
