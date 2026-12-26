#!/usr/bin/env bash
# Puts FluidStore's icons into the Android project that `tauri android init` generates with
# placeholders. That project isn't committed, so this runs before every Android build.
source "$(dirname "$0")/lib.sh"
main=apps/desktop/src-tauri/gen/android/app/src/main
[ -d "$main/res" ] || die "There is no Android project yet. scripts/build.sh android makes one."
rm -f "$main"/res/drawable*/ic_launcher_*.xml
cp -R apps/desktop/src-tauri/icons/android/. "$main/res/"
grep -q tv_banner "$main/AndroidManifest.xml" || sed -i 's#<application$#<application\n        android:banner="@drawable/tv_banner"\n        android:roundIcon="@mipmap/ic_launcher_round"#' "$main/AndroidManifest.xml"
grep -q tv_banner "$main/AndroidManifest.xml" || die "AndroidManifest.xml changed shape. Update scripts/android-icons.sh"
