#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Rahmat Hidayat
# Susun .tar.gz dan AppImage. Dijalankan dari akar repo di Linux x86_64.
set -eu
versi=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
nama="Unclone-$versi-linux-x86_64"

mkdir -p "dist/$nama"
cp target/release/unclone packaging/linux/unclone.desktop "dist/$nama/"
cp crates/unclone-gui/assets/icon/unclone-256.png "dist/$nama/unclone.png"
sh packaging/salin-lisensi.sh "dist/$nama"
tar -C dist -czf "dist/$nama.tar.gz" "$nama"

dir=dist/Unclone.AppDir
mkdir -p "$dir/usr/bin" "$dir/usr/share/licenses/unclone"
cp target/release/unclone "$dir/usr/bin/"
cp packaging/linux/unclone.desktop "$dir/"
cp crates/unclone-gui/assets/icon/unclone-256.png "$dir/unclone.png"
sh packaging/salin-lisensi.sh "$dir/usr/share/licenses/unclone"
ln -sf usr/bin/unclone "$dir/AppRun"

alat=dist/appimagetool
curl -sSfL -o "$alat" \
  https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x "$alat"
ARCH=x86_64 "$alat" --appimage-extract-and-run "$dir" "dist/$nama.AppImage"
rm "$alat"
