#!/usr/bin/env bash
# Proef op een (nagebootst) toestel: start de app, speel een show af en kijk of
# de Art-Net aankomt, ook op de achtergrond en met het scherm uit.
#
#   android/proef/proef.sh app.apk [map voor schermafbeeldingen]
set -euo pipefail
HIER="$(cd "$(dirname "$0")" && pwd)"
APK="$1"
UIT="${2:-.}"
APP=nl.sterklicht.telefoon
mkdir -p "$UIT"
trap 'adb logcat -d > "$UIT/logcat.txt"' EXIT
adb install -r "$APK"
[ "$(adb shell getprop ro.build.version.sdk | tr -d '\r')" -lt 33 ] || adb shell pm grant $APP android.permission.POST_NOTIFICATIONS
adb logcat -c
adb shell am start -W -n $APP/.MainActivity
adb forward tcp:9497 tcp:8497
node "$HIER/proef.js" "$UIT"
if adb logcat -d | grep -q "FATAL EXCEPTION.*\|Fatal signal"; then
  adb logcat -d | grep -A25 "FATAL EXCEPTION\|Fatal signal" | head -60
  exit 1
fi
# Als laatste: hierna is het toestel opnieuw opgestart.
node "$HIER/proef.js" "$UIT" school
