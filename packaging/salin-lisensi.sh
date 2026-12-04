#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Rahmat Hidayat
# Salin berkas yang wajib menyertai setiap paket. Pemakaian: salin-lisensi.sh <folder>
set -eu
akar=$(cd "$(dirname "$0")/.." && pwd)
tujuan=$1
mkdir -p "$tujuan"
versi=$(sed -n 's/^version = "\(.*\)"/\1/p' "$akar/Cargo.toml" | head -1)
cp "$akar/LICENSE" "$tujuan/LICENSE.txt"
cp "$akar/crates/unclone-gui/assets/fonts/OFL-Inter.txt" "$tujuan/"
cp "$akar/crates/unclone-gui/assets/fonts/OFL-JetBrainsMono.txt" "$tujuan/"
cat > "$tujuan/SUMBER.txt" <<EOF
Unclone $versi
Copyright (C) 2026 Rahmat Hidayat. GNU GPL versi 3 atau yang lebih baru.
Kode sumber versi ini: https://github.com/rhmt25/Unclone/tree/v$versi
EOF
