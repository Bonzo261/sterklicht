#!/usr/bin/env bash
# Bouwt de Android-app: eerst de kern (Rust) voor elk soort toestel, dan de APK.
#
#   android/bouwen.sh                 alle telefoons (arm64 en 32-bits arm)
#   SOORTEN=x86_64 android/bouwen.sh  alleen een nagebootst toestel
#   android/bouwen.sh 0.9.0+305 305   met versie en volgnummer
#
# Nodig: Rust, JDK 17 of nieuwer, Gradle 8.13 of nieuwer, ANDROID_HOME (SDK 36)
# en ANDROID_NDK_HOME.
set -euo pipefail
cd "$(dirname "$0")"
VERSIE="${1:-0.1.0}"
NUMMER="${2:-1}"
SOORTEN="${SOORTEN:-arm64-v8a armeabi-v7a}"
API=26
BIN="$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)"
UIT="${CARGO_TARGET_DIR:-../target}"

rm -rf app/src/main/jniLibs
for SOORT in $SOORTEN; do
  case "$SOORT" in
    arm64-v8a) DOEL=aarch64-linux-android; CLANG=$DOEL ;;
    armeabi-v7a) DOEL=armv7-linux-androideabi; CLANG=armv7a-linux-androideabi ;;
    x86_64) DOEL=x86_64-linux-android; CLANG=$DOEL ;;
    *) echo "onbekend soort toestel: $SOORT" >&2; exit 1 ;;
  esac
  rustup target add "$DOEL"
  NAAM="${DOEL//-/_}"
  export "CC_$NAAM=$BIN/$CLANG$API-clang" "AR_$NAAM=$BIN/llvm-ar"
  export "CARGO_TARGET_${NAAM^^}_LINKER=$BIN/$CLANG$API-clang"
  # Nieuwe telefoons werken met geheugenblokken van 16 kB.
  export "CARGO_TARGET_${NAAM^^}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"
  cargo build --release -p sterklicht-android --target "$DOEL"
  mkdir -p "app/src/main/jniLibs/$SOORT"
  cp "$UIT/$DOEL/release/libsterklicht_android.so" "app/src/main/jniLibs/$SOORT/"
done

"${GRADLE:-gradle}" --console=plain :app:assembleRelease -Pversie="$VERSIE" -Pnummer="$NUMMER"
ls -l app/build/outputs/apk/release/*.apk
