#!/bin/sh
# Membuat "Buku Induk.app" untuk Mac. Pakai: sh mac/buat-app.sh [debug|release]
set -e
cd "$(dirname "$0")/.."
MODE=${1:-release}
# BIN boleh diisi dari luar (mis. biner universal dari GitHub Actions).
if [ -z "$BIN" ]; then
  if [ "$MODE" = release ]; then cargo build --release; else cargo build; fi
  BIN="target/$MODE/buku_induk"
fi
APP="target/Buku Induk.app"
rm -rf "$APP" && mkdir -p "$APP/Contents/MacOS"
# Nomor versi diambil dari Cargo.toml supaya selalu sama dengan versi aplikasi.
VERSI=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
sed -e "s|<key>CFBundleShortVersionString</key><string>[^<]*</string>|<key>CFBundleShortVersionString</key><string>$VERSI</string>|" \
    -e "s|<key>CFBundleVersion</key><string>[^<]*</string>|<key>CFBundleVersion</key><string>$VERSI</string>|" \
    mac/Info.plist > "$APP/Contents/Info.plist"
cp "$BIN" "$APP/Contents/MacOS/buku_induk"
# Ikon CLIRA (.icns) digambar dari assets/logo/clira-ikon.svg oleh aplikasi itu sendiri.
mkdir -p "$APP/Contents/Resources"
SET=$(mktemp -d)/clira.iconset
mkdir -p "$SET"
for u in 16 32 128 256 512; do
  "$BIN" ikon $u "$SET/icon_${u}x${u}.png"
  "$BIN" ikon $((u * 2)) "$SET/icon_${u}x${u}@2x.png"
done
iconutil -c icns "$SET" -o "$APP/Contents/Resources/clira.icns"
rm -rf "$(dirname "$SET")"
codesign --force -s - "$APP" >/dev/null 2>&1 || true
echo "Selesai: $APP"
