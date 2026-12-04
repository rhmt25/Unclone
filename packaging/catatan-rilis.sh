#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Rahmat Hidayat
# Cetak bagian CHANGELOG untuk satu versi. Pemakaian: catatan-rilis.sh 1.0.0
set -eu
akar=$(cd "$(dirname "$0")/.." && pwd)
hasil=$(awk -v v="$1" '
  /^## \[/ { aktif = index($0, "## [" v "]") == 1; next }
  aktif { print }
' "$akar/CHANGELOG.md")
if [ -z "$hasil" ]; then
  echo "CHANGELOG tidak punya bagian [$1]" >&2
  exit 1
fi
printf '%s\n' "$hasil"
