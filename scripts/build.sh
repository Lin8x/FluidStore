#!/usr/bin/env bash
# Build the installers for this computer's system into dist/, with their release names.
#   scripts/build.sh           for this computer
#   scripts/build.sh android   FluidStore.apk, for every kind of processor. Signed when CI has the key
source "$(dirname "$0")/lib.sh"
need_web
mkdir -p dist
if [ "${1:-}" = android ]; then
  [ -d apps/desktop/src-tauri/gen/android ] || tauri android init --ci
  scripts/android-icons.sh
  scripts/android-site.sh
  scripts/android-signing.sh
  # shellcheck disable=SC2086
  tauri android build --apk ${TAURI_ARGS:-}
  cp "$(ls -t apps/desktop/src-tauri/gen/android/app/build/outputs/apk/universal/*/*.apk | head -1)" dist/FluidStore.apk
  ls -la dist; exit
fi
# shellcheck disable=SC2086
tauri build ${TAURI_ARGS:-}
arch="$(uname -m)"; [ "$arch" = arm64 ] && arch=aarch64
rel="${CARGO_TARGET_DIR:-target}/release"; b="$rel/bundle"; tray=apps/desktop/src-tauri/icons
case "$(uname -s)" in
  Linux)
    deb=$([ "$arch" = x86_64 ] && echo amd64 || echo arm64)
    cp "$b"/deb/*.deb "dist/FluidStore-linux-$deb.deb"; cp "$b"/rpm/*.rpm "dist/FluidStore-linux-$arch.rpm"; cp "$b"/appimage/*.AppImage "dist/FluidStore-linux-$arch.AppImage"
    for s in "$b"/appimage/*.AppImage.sig; do [ -f "$s" ] && cp "$s" "dist/FluidStore-linux-$arch.AppImage.sig"; done
    for s in "$b"/deb/*.deb.sig; do [ -f "$s" ] && cp "$s" "dist/FluidStore-linux-$deb.deb.sig"; done
    for s in "$b"/rpm/*.rpm.sig; do [ -f "$s" ] && cp "$s" "dist/FluidStore-linux-$arch.rpm.sig"; done
    t="$(mktemp -d)/FluidStore"; mkdir -p "$t"
    cp "$rel/fluidstore" packaging/linux/io.github.lin8x.fluidstore.desktop packaging/linux/io.github.lin8x.fluidstore.metainfo.xml LICENSE "$t/"; cp -R "$tray/linux" "$t/icons"
    sed -i "s/@VERSION@/$VERSION/; s/@DATE@/$(date +%F)/" "$t/io.github.lin8x.fluidstore.metainfo.xml"
    tar -C "$(dirname "$t")" -czf "dist/FluidStore-linux-$arch.tar.gz" FluidStore ;;
  MINGW*|MSYS*|CYGWIN*)
    cp "$b"/nsis/*-setup.exe dist/FluidStore-windows-x64-setup.exe; cp "$b"/msi/*.msi dist/FluidStore-windows-x64.msi
    for s in "$b"/nsis/*-setup.exe.sig; do [ -f "$s" ] && cp "$s" dist/FluidStore-windows-x64-setup.exe.sig; done
    for s in "$b"/msi/*.msi.sig; do [ -f "$s" ] && cp "$s" dist/FluidStore-windows-x64.msi.sig; done
    t="$(mktemp -d)"; cp "$rel/fluidstore.exe" "$t/FluidStore.exe"; cp LICENSE "$t/"; echo "This file makes FluidStore portable: it updates itself in place." > "$t/portable.txt"
    (cd "$t" && 7z a -tzip "$ROOT/dist/FluidStore-windows-x64-portable.zip" . >/dev/null) ;;
esac
ls -la dist
