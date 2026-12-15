#!/usr/bin/env bash
# Construit l'APK Android de qfluidsynth-mobile (arm64-v8a).
#
# Prérequis :
#   - Qt 6 pour Android (kit android_arm64_v8a, avec son CMake/qt-cmake) :
#       QT_ANDROID=/chemin/vers/Qt/6.x.y/android_arm64_v8a
#   - Qt 6 hôte (pour qmake/cxx-qt) :
#       QT_HOST_PATH=/chemin/vers/Qt/6.x.y/gcc_64
#   - SDK + NDK Android (minSdk 28) :
#       ANDROID_SDK_ROOT=/chemin/Android/Sdk
#       ANDROID_NDK_ROOT=$ANDROID_SDK_ROOT/ndk/<version>
#   - JDK 17 et Gradle (fourni par Qt pour la génération de l'APK)
#   - libfluidsynth + ses dépendances (GLib) préfixes NDK arm64-v8a :
#       FLUIDSYNTH_ANDROID_PREFIX=/chemin/vers/prefix-android
#     (contient include/ et lib/libfluidsynth.a ou .so, + .pc de GLib)
#   - cible Rust : rustup target add aarch64-linux-android
#
# Usage : ./android/build.sh [build-dir]
set -euo pipefail

: "${QT_ANDROID:?Définir QT_ANDROID (Qt android_arm64_v8a)}"
: "${ANDROID_NDK_ROOT:?Définir ANDROID_NDK_ROOT (NDK Android)}"
: "${FLUIDSYNTH_ANDROID_PREFIX:?Définir FLUIDSYNTH_ANDROID_PREFIX (préfixe FluidSynth/GLib NDK)}"

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
BUILD_DIR="${1:-$ROOT/build-android}"
ABI="${ANDROID_ABI:-arm64-v8a}"

case "$ABI" in
  arm64-v8a) RUST_TARGET="aarch64-linux-android"; TOOL_PREFIX="aarch64-linux-android" ;;
  armeabi-v7a) RUST_TARGET="armv7-linux-androideabi"; TOOL_PREFIX="armv7a-linux-androideabi" ;;
  x86_64) RUST_TARGET="x86_64-linux-android"; TOOL_PREFIX="x86_64-linux-android" ;;
  *) echo "ABI non gérée : $ABI (arm64-v8a, armeabi-v7a ou x86_64)" >&2; exit 1 ;;
esac

TOOLCHAIN="$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin"
CLANG="$TOOLCHAIN/${TOOL_PREFIX}28-clang"
CLANGXX="$TOOLCHAIN/${TOOL_PREFIX}28-clang++"
AR="$TOOLCHAIN/llvm-ar"
if [ ! -x "$CLANG" ]; then
  echo "Compilateur NDK introuvable : $CLANG" >&2
  exit 1
fi
export PATH="$TOOLCHAIN:$PATH"

export QMAKE="$QT_ANDROID/bin/qmake"
if [ ! -x "$QMAKE" ]; then
  echo "qmake Qt Android introuvable : $QMAKE" >&2
  exit 1
fi

# Variables lues par cc / oboe-sys / cpal côté Cargo.
UPPER="$(echo "$RUST_TARGET" | tr '-' '_' | tr '[:lower:]' '[:upper:]')"
export "CARGO_TARGET_${UPPER}_LINKER=$CLANG"
SYSROOT="$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/sysroot"
export "CC_${RUST_TARGET//-/_}=$CLANG"
export "CXX_${RUST_TARGET//-/_}=$CLANGXX"
export "AR_${RUST_TARGET//-/_}=$AR"
export "RANLIB_${RUST_TARGET//-/_}=$TOOLCHAIN/llvm-ranlib"
export "CFLAGS_${RUST_TARGET//-/_}=--sysroot=$SYSROOT"
export "CXXFLAGS_${RUST_TARGET//-/_}=--sysroot=$SYSROOT"
export "BINDGEN_EXTRA_CLANG_ARGS=--sysroot=$SYSROOT"
# Qt Android n'exporte pas qt_resourceFeatureZstd : ressources non compressées.
export CXX_QT_AUTORCC_OPTIONS=--no-compress

QT_CMAKE="$QT_ANDROID/bin/qt-cmake"
if [ ! -x "$QT_CMAKE" ]; then
  QT_CMAKE="qt-cmake"
fi

ARGS=(
  -S "$HERE" -B "$BUILD_DIR"
  -DANDROID_ABI="$ABI"
  -DQT_ANDROID_ABIS="$ABI"
  -DANDROID_PLATFORM=android-28
  -DCMAKE_BUILD_TYPE=Release
  -DRUST_TARGET="$RUST_TARGET"
  -DRUST_PROFILE=release
)
if [ -n "${QT_HOST_PATH:-}" ]; then
  ARGS+=(-DQT_HOST_PATH="$QT_HOST_PATH")
fi

"$QT_CMAKE" "${ARGS[@]}"
cmake --build "$BUILD_DIR" --parallel

echo "APK attendu dans : $BUILD_DIR/android-build/build/outputs/apk/release/"
