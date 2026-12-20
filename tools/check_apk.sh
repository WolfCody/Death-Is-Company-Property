#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
apk="${1:?Provide the path to the ARM64 APK}"
tools="${ANDROID_HOME:?Set ANDROID_HOME}/build-tools/35.0.1"
"$tools/apksigner" verify "$apk"
"$tools/aapt" dump badging "$apk" | grep -E "^native-code: 'arm64-v8a'$"
manifest="$("$tools/aapt" dump xmltree "$apk" AndroidManifest.xml)"
# Android enum 6 means sensorLandscape.
grep -Ei 'android:screenOrientation.*0x0*6$' <<< "$manifest"
grep -Ei 'android:icon.*@0x[0-9a-f]+' <<< "$manifest"
resources="$("$tools/aapt" dump resources "$apk")"
grep -F 'mipmap/ic_launcher' <<< "$resources"
grep -F 'drawable/dzek_launcher_art' <<< "$resources"
