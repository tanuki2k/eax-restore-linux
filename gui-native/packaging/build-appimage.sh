#!/usr/bin/env bash
# Builds the AppImage from a release build of gui-native.
#   packaging/build-appimage.sh <path to the gui-native binary> <folder for the AppImage>
# TOOLS names a folder holding `linuxdeploy` and `linuxdeploy-plugin-appimage` (the CI workflow
# downloads both and checks their hashes). Only the small libraries the binary links that most
# systems lack are bundled; fontconfig, freetype and the graphics drivers come from the host.
set -euo pipefail

bin=${1:?path to the gui-native binary}
out=${2:?folder to put the AppImage in}
: "${TOOLS:?folder holding linuxdeploy and linuxdeploy-plugin-appimage}"

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
appdir=$work/AppDir
docs=$appdir/usr/share/doc/eax-restore-native

install -Dm755 "$bin" "$appdir/usr/bin/eax-restore-native"
for f in LICENSE LICENSE-MIT; do
  install -Dm644 "$here/../../$f" "$docs/$f"
done
for f in NOTICE IBM-Plex-OFL.txt; do
  install -Dm644 "$here/$f" "$docs/$f"
done

mkdir -p "$out"
cd "$out"
# NO_STRIP: the strip inside linuxdeploy fails on libraries built with RELR sections (newer distros), and only a few small ones are bundled.
PATH="$TOOLS:$PATH" ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1 LDAI_OUTPUT=EAX-Restore-native-x86_64.AppImage \
  "$TOOLS/linuxdeploy" --appdir "$appdir" \
  --executable "$appdir/usr/bin/eax-restore-native" \
  --desktop-file "$here/eax-restore-native.desktop" \
  --icon-file "$here/eax-restore-native.png" \
  --output appimage
