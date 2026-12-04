// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Rahmat Hidayat

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/unclone.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/unclone.ico")
            .set("ProductName", "Unclone")
            .set("FileDescription", "Unclone - pencari file duplikat")
            .set(
                "LegalCopyright",
                "Copyright (C) 2026 Rahmat Hidayat. GPL-3.0-or-later",
            )
            .set("CompanyName", "Rahmat Hidayat");
        if let Err(e) = res.compile() {
            println!("cargo:warning=ikon tidak tertanam: {e}");
        }
    }
}
