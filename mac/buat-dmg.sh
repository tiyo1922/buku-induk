#!/bin/sh
# Membuat target/CLIRA-macos.dmg dari target/Buku Induk.app (jalankan mac/buat-app.sh dulu).
# Saat dibuka, DMG menampilkan jendela berisi ikon aplikasi, panah, dan folder Applications,
# sehingga pengguna tinggal menyeret aplikasinya untuk memasang.
# Hanya memakai alat bawaan macOS (hdiutil, Finder lewat osascript, tiffutil).
set -e
cd "$(dirname "$0")/.."
APP=${APP:-"target/Buku Induk.app"}
# Di DMG aplikasinya bernama CLIRA.app, jadi di folder Applications tampil sebagai "CLIRA".
# (Zip untuk fitur Pembaruan tetap berisi "Buku Induk.app"; pembaruan mengganti aplikasi
# di tempatnya, apa pun nama foldernya.)
NAMA_APP=CLIRA.app
VOLUME=CLIRA
HASIL=target/CLIRA-macos.dmg
BIN="$APP/Contents/MacOS/buku_induk"
[ -x "$BIN" ] || { echo "Tidak ada $APP. Jalankan dulu: sh mac/buat-app.sh release"; exit 1; }

KERJA=$(mktemp -d)
TITIK=""
trap 'hdiutil detach "$TITIK" -quiet -force >/dev/null 2>&1 || true; rm -rf "$KERJA"' EXIT
ISI="$KERJA/isi"
mkdir -p "$ISI/.background"
ditto "$APP" "$ISI/$NAMA_APP"
ln -s /Applications "$ISI/Applications"

# Latar jendela (660 × 400, plus versi Retina) digambar dari mac/dmg/latar.svg.
"$BIN" svg-png mac/dmg/latar.svg 660 400 "$KERJA/latar.png"
"$BIN" svg-png mac/dmg/latar.svg 1320 800 "$KERJA/latar@2x.png"
tiffutil -cathidpicheck "$KERJA/latar.png" "$KERJA/latar@2x.png" -out "$ISI/.background/latar.tiff" >/dev/null 2>&1

# Ikon volume (tampil di Finder & desktop saat DMG dibuka).
cp "$APP/Contents/Resources/clira.icns" "$ISI/.VolumeIcon.icns"

UKURAN=$(( $(du -sm "$ISI" | cut -f1) + 20 ))
hdiutil create -quiet -ov -volname "$VOLUME" -fs HFS+ -format UDRW -size "${UKURAN}m" -srcfolder "$ISI" "$KERJA/rw.dmg"

# Pasang sementara untuk mengatur tampilan jendela.
TITIK=$(hdiutil attach -readwrite -noverify -noautoopen "$KERJA/rw.dmg" | sed -n 's|.*\(/Volumes/.*\)$|\1|p' | tail -1)
[ -d "$TITIK" ] || { echo "DMG tidak bisa dipasang sementara"; exit 1; }
NAMA_DISK=$(basename "$TITIK")
if command -v SetFile >/dev/null 2>&1; then
  SetFile -c icnC "$TITIK/.VolumeIcon.icns"
  SetFile -a C "$TITIK"
  SetFile -a E "$TITIK/$NAMA_APP" # sembunyikan ".app" di bawah ikon
fi

if ! osascript <<EOF
tell application "Finder"
  tell disk "$NAMA_DISK"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 860, 548}
    set opsi to the icon view options of container window
    set arrangement of opsi to not arranged
    set icon size of opsi to 112
    set text size of opsi to 13
    set background picture of opsi to file ".background:latar.tiff"
    set position of item "$NAMA_APP" of container window to {170, 205}
    set position of item "Applications" of container window to {490, 205}
    update without registering applications
    delay 2
    close
  end tell
end tell
EOF
then
  echo "Peringatan: tampilan jendela DMG tidak bisa diatur (Finder tidak dapat dikendalikan). DMG tetap dibuat."
fi

chmod -Rf go-w "$TITIK" || true
sync
hdiutil detach "$TITIK" -quiet || hdiutil detach "$TITIK" -quiet -force
TITIK=""
rm -f "$HASIL"
hdiutil convert -quiet "$KERJA/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$HASIL"
echo "Selesai: $HASIL"
