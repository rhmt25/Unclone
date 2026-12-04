// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Pembangkit laporan Markdown dari data hasil di memori.

use crate::format;
use crate::model::{short_hex, ScanResult};
use crate::select::Selection;
use chrono::NaiveDateTime;
use std::fmt::Write;
use std::path::Path;

/// Batas grup pada pratinjau di layar.
pub const PREVIEW_GROUPS: usize = 200;

/// Nama berkas bawaan: `laporan-unclone-2026-12-04-1530.md`.
pub fn default_file_name(created: NaiveDateTime) -> String {
    format!("laporan-unclone-{}.md", created.format("%Y-%m-%d-%H%M"))
}

/// Apit teks dengan backtick yang cukup panjang agar isinya aman.
fn code(text: &str) -> String {
    let text = text.replace(['\r', '\n'], " ");
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    if longest == 0 {
        format!("`{text}`")
    } else {
        let fence = "`".repeat(longest + 1);
        format!("{fence} {text} {fence}")
    }
}

fn path_code(p: &Path) -> String {
    code(&p.to_string_lossy())
}

/// Bangkitkan laporan. `limit` membatasi jumlah grup (untuk pratinjau).
pub fn generate(
    result: &ScanResult,
    selection: &Selection,
    created: NaiveDateTime,
    limit: Option<usize>,
) -> String {
    let (count, bytes) = selection.totals(result);
    let mut out = String::new();
    let folders: Vec<String> = result.roots.iter().map(|r| path_code(r)).collect();
    // `write!` ke String tidak pernah gagal.
    let _ = writeln!(out, "# Laporan Duplikat Unclone\n");
    let _ = writeln!(out, "- **Dibuat:** {}", format::date_time(created));
    let _ = writeln!(out, "- **Folder:** {}", folders.join(", "));
    let _ = writeln!(
        out,
        "- **File dipindai:** {} · **Grup duplikat:** {} · **Dilewati:** {}",
        format::number(result.scanned_count),
        format::number(result.groups.len() as u64),
        format::number(result.skipped.len() as u64)
    );
    let _ = writeln!(
        out,
        "- **Dipilih untuk karantina:** {} file · {}",
        format::number(count),
        format::size(bytes)
    );

    if result.groups.is_empty() {
        let _ = writeln!(out, "\nTidak ada duplikat.");
    }
    let shown = limit
        .unwrap_or(result.groups.len())
        .min(result.groups.len());
    if shown < result.groups.len() {
        let _ = writeln!(
            out,
            "\n> Pratinjau menampilkan {} dari {} grup. Laporan yang disimpan berisi semuanya.",
            format::number(shown as u64),
            format::number(result.groups.len() as u64)
        );
    }
    for g in result.groups.iter().take(shown) {
        let _ = writeln!(
            out,
            "\n## Grup {} · {} file · {} per file",
            g.id.0 + 1,
            format::number(g.files.len() as u64),
            format::size(g.size)
        );
        let _ = writeln!(out, "Hash BLAKE3: `{}`\n", short_hex(&g.hash));
        if let Some(k) = selection.keep_of(g.id) {
            let _ = writeln!(out, "- **Simpan:** {}", path_code(&result.file(k).path));
        }
        for &f in &g.files {
            if selection.keep_of(g.id) == Some(f) {
                continue;
            }
            let mark = if selection.is_checked(f) { 'x' } else { ' ' };
            let _ = writeln!(out, "- [{mark}] {}", path_code(&result.file(f).path));
        }
    }

    if !result.skipped.is_empty() {
        let _ = writeln!(out, "\n## File dilewati\n\n| Path | Alasan |\n|---|---|");
        let rows = limit.map_or(result.skipped.len(), |l| l.min(result.skipped.len()));
        for s in result.skipped.iter().take(rows) {
            let _ = writeln!(
                out,
                "| {} | {} |",
                path_code(&s.path).replace('|', "\\|"),
                s.reason
                    .to_string()
                    .replace(['\r', '\n'], " ")
                    .replace('|', "\\|")
            );
        }
        if rows < result.skipped.len() {
            let _ = writeln!(
                out,
                "\n> Pratinjau menampilkan {} dari {} file dilewati.",
                format::number(rows as u64),
                format::number(result.skipped.len() as u64)
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backticks_are_fenced() {
        assert_eq!(code("a"), "`a`");
        assert_eq!(code("a`b"), "`` a`b ``");
        assert_eq!(code("a``b"), "``` a``b ```");
        assert_eq!(code("a\nb"), "`a b`");
    }
}
