#!/usr/bin/env bash
# Build the one shared launcher from local game-free engine artifacts. The caller
# supplies the Android SDK 35, NDK r29 and Gradle 8.11.1; no SDK licences are
# accepted, no app is signed or published here.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:?Set ANDROID_HOME to SDK 35}"
: "${JAVA_HOME:?Set JAVA_HOME to JDK 21}"
: "${GRADLE:=gradle}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/29.0.14206865}"
export NDK_HOME="$ANDROID_NDK_HOME"
api=24
case "$(uname -s)" in
    Linux) host=linux-x86_64 ;;
    Darwin) host=darwin-x86_64 ;;
    *) echo "Use the Android NDK toolchain from a supported shell" >&2; exit 1 ;;
esac
bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$host/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android${api}-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export CXX_aarch64_linux_android="$bin/aarch64-linux-android${api}-clang++"
export AR_aarch64_linux_android="$bin/llvm-ar"
[[ -x "$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER" ]] || { echo "Missing NDK r29" >&2; exit 1; }
[[ -d "$ANDROID_HOME/platforms/android-35" && -d "$ANDROID_HOME/build-tools/35.0.0" ]] || { echo "Missing SDK/Build Tools 35" >&2; exit 1; }
npm run build
if [[ ! -f src-tauri/gen/android/gradlew ]]; then
    npm run tauri -- android init --ci --skip-targets-install
fi
project="$(cd src-tauri/gen/android && pwd)"
export WRY_ANDROID_PACKAGE=io.github.nassct.ierecomp
export WRY_ANDROID_LIBRARY=ie2_launcher_lib
export WRY_ANDROID_KOTLIN_FILES_OUT_DIR="$project/app/src/main/java/io/github/nassct/ierecomp"
export TAURI_ANDROID_PACKAGE_UNESCAPED="$WRY_ANDROID_PACKAGE"
export TAURI_ANDROID_PROJECT_PATH="$project"
# Exported paths generate the real Tauri Kotlin activity, native JNI and plugin
# Gradle projects, not a separately implemented WebView application.
(cd src-tauri && cargo rustc --lib --locked --target aarch64-linux-android \
    --features tauri/custom-protocol --release --jobs "${CARGO_BUILD_JOBS:-2}" --crate-type cdylib)
# All other arguments are accepted by stage-android.py (local host checkout,
# 3DS host, kit hash, version, application preview option).
python3 scripts/stage-android.py --launcher-lib src-tauri/target/aarch64-linux-android/release/libie2_launcher_lib.so "$@"
(cd "$project" && "$GRADLE" --no-daemon --max-workers=2 :app:assembleRelease)

verify=("$project/app/build/outputs/apk/release/app-release-unsigned.apk")
if [[ -s "$project/embedded-kit.sha256" ]]; then
    verify+=(--embedded-kit-sha256 "$(cat "$project/embedded-kit.sha256")")
fi
python3 scripts/check-android-apk.py "${verify[@]}"
