#!/usr/bin/env bash
# Builds the small app that every web app on Android starts from, and puts it inside FluidStore.
source "$(dirname "$0")/lib.sh"
sdk="${ANDROID_HOME:?The Android SDK is needed}"; from=apps/desktop/plugins/phone/site; to=apps/desktop/plugins/phone/android/src/main/assets
tools="$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)"
jar="$(ls -d "$sdk"/platforms/android-[0-9]*/android.jar | sort -V | tail -1)"
t="$(mktemp -d)"; trap 'rm -rf "$t"' EXIT; mkdir -p "$to" "$t/classes"
"$tools/aapt2" compile --dir "$from/res" -o "$t/res.zip"
"$tools/aapt2" link -o "$t/site.apk" -I "$jar" --manifest "$from/AndroidManifest.xml" --min-sdk-version 26 --target-sdk-version 35 "$t/res.zip"
javac -nowarn -source 8 -target 8 -bootclasspath "$jar" -d "$t/classes" "$from"/java/*.java
"$tools/d8" --release --min-api 26 --lib "$jar" --output "$t" "$t"/classes/io/github/lin8x/fluidstore/site/*.class
(cd "$t" && zip -q site.apk classes.dex)
cp "$t/site.apk" "$to/site.apk"
say "The app for web apps is $(stat -c %s "$to/site.apk") bytes"
