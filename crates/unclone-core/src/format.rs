// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

//! Format angka, ukuran, dan tanggal dalam gaya Indonesia.

use chrono::{DateTime, Datelike, Local, NaiveDateTime, Timelike};
use std::time::{Duration, SystemTime};

const BULAN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// `8412` menjadi `8.412`.
pub fn number(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Ukuran biner dengan koma desimal: `850 KB`, `4,2 GB`.
pub fn size(bytes: u64) -> String {
    const UNIT: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNIT.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    // 1023,99 KB dibulatkan menjadi 1 MB, bukan "1.024 KB".
    if v.round() >= 1024.0 && u < UNIT.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    let text = if v >= 100.0 {
        number(v.round() as u64)
    } else {
        let one = format!("{v:.1}");
        one.strip_suffix(".0").unwrap_or(&one).replace('.', ",")
    };
    format!("{text} {}", UNIT[u])
}

/// `4 Des 2026, 15.30`
pub fn date_time(t: NaiveDateTime) -> String {
    format!(
        "{} {} {}, {:02}.{:02}",
        t.day(),
        BULAN[t.month0() as usize],
        t.year(),
        t.hour(),
        t.minute()
    )
}

pub fn local_naive(t: SystemTime) -> NaiveDateTime {
    DateTime::<Local>::from(t).naive_local()
}

pub fn system_time(t: SystemTime) -> String {
    date_time(local_naive(t))
}

/// Perkiraan sisa waktu yang dibulatkan: `sekitar 1 menit lagi`.
pub fn remaining(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("sekitar {} detik lagi", s.max(1))
    } else if s < 3600 {
        format!("sekitar {} menit lagi", (s + 30) / 60)
    } else {
        format!("sekitar {} jam {} menit lagi", s / 3600, (s % 3600) / 60)
    }
}

/// Potong teks panjang di tengah dengan elipsis, aman untuk Unicode.
pub fn truncate_middle(s: &str, max_chars: usize) -> String {
    let n = s.chars().count();
    if n <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let keep = max_chars - 1;
    let head = keep / 2;
    let tail = keep - head;
    let h: String = s.chars().take(head).collect();
    let t: String = s.chars().skip(n - tail).collect();
    format!("{h}…{t}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn thousands() {
        assert_eq!(number(0), "0");
        assert_eq!(number(999), "999");
        assert_eq!(number(8412), "8.412");
        assert_eq!(number(1_234_567), "1.234.567");
    }

    #[test]
    fn sizes() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(1023), "1023 B");
        assert_eq!(size(1024), "1 KB");
        assert_eq!(size(850 * 1024), "850 KB");
        assert_eq!(size(4_509_715_661), "4,2 GB");
        assert_eq!(size(245 * 1024 * 1024), "245 MB");
        assert_eq!(size(1024 * 1024 - 1), "1 MB");
    }

    #[test]
    fn dates() {
        let t = NaiveDate::from_ymd_opt(2026, 12, 4)
            .unwrap()
            .and_hms_opt(15, 30, 12)
            .unwrap();
        assert_eq!(date_time(t), "4 Des 2026, 15.30");
    }

    #[test]
    fn middle() {
        assert_eq!(truncate_middle("pendek", 10), "pendek");
        assert_eq!(truncate_middle("abcdefghij", 5), "ab…ij");
        assert_eq!(truncate_middle("ファイル名前テスト", 5).chars().count(), 5);
    }

    #[test]
    fn eta() {
        assert_eq!(remaining(Duration::from_secs(0)), "sekitar 1 detik lagi");
        assert_eq!(remaining(Duration::from_secs(70)), "sekitar 1 menit lagi");
    }
}
