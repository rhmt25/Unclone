#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Rahmat Hidayat
# Susun Unclone.app (universal) dan .dmg. Dijalankan dari akar repo di macOS.
set -eu
versi=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=dist/dmg/Unclone.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" dist/ikon.iconset

lipo -create -output "$app/Contents/MacOS/unclone" \
  target/aarch64-apple-darwin/release/unclone \
  target/x86_64-apple-darwin/release/unclone

for s in 16 32 128 256; do
  sips -z $s $s crates/unclone-gui/assets/icon/unclone-512.png --out dist/ikon.iconset/icon_${s}x${s}.png >/dev/null
  d=$((s * 2))
  sips -z $d $d crates/unclone-gui/assets/icon/unclone-512.png --out dist/ikon.iconset/icon_${s}x${s}@2x.png >/dev/null
done
iconutil -c icns dist/ikon.iconset -o "$app/Contents/Resources/unclone.icns"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Unclone</string>
  <key>CFBundleIdentifier</key><string>io.github.rhmt25.unclone</string>
  <key>CFBundleExecutable</key><string>unclone</string>
  <key>CFBundleIconFile</key><string>unclone</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$versi</string>
  <key>CFBundleVersion</key><string>$versi</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Copyright (C) 2026 Rahmat Hidayat. GPL-3.0-or-later</string>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
sh packaging/salin-lisensi.sh "$app/Contents/Resources"
sh packaging/salin-lisensi.sh dist/dmg
# Tanda tangan ad-hoc agar bisa dijalankan di Apple Silicon (bukan notarisasi).
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
lipo -info "$app/Contents/MacOS/unclone"
ln -s /Applications dist/dmg/Applications
hdiutil create -volname Unclone -srcfolder dist/dmg -ov -format UDZO "dist/Unclone-$versi-macos-universal.dmg"
hdiutil verify "dist/Unclone-$versi-macos-universal.dmg"
