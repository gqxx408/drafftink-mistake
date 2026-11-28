#!/usr/bin/env bash
# Android 构建：Rust 三 ABI release → UniFFI Kotlin 绑定 → Gradle release APK
# 前置：Android NDK / ANDROID_NDK_HOME、rustup target aarch64-linux-android
#       armv7-linux-androideabi x86_64-linux-android、cargo-ndk
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
JNI="$ROOT/apps/android/app/src/main/jniLibs"
KT_DIR="$ROOT/apps/android/app/src/main/kotlin/com/example/mistaka/generated"

cd "$ROOT"

echo "==> [1/3] cargo ndk: 三 ABI release 构建"
cargo ndk \
  -t arm64-v8a -t armeabi-v7a -t x86_64 \
  -o "$JNI" \
  build --release -p mistaka-bridge-ffi

echo "==> [2/3] 生成 Kotlin 绑定（Android 版 cleaner + JNA）"
# Android 交叉编译产物被 strip，不含 UniFFI 元数据；宿主动态库含元数据，ABI 无关。
# 元数据格式与平台有关：Windows 是 dll，Linux 是 so，macOS 是 dylib。
mkdir -p "$KT_DIR"
cargo build --release -p mistaka-bridge-ffi
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) HOST_LIB="$ROOT/target/release/mistaka_ffi.dll" ;;
  Darwin*)               HOST_LIB="$ROOT/target/release/libmistaka_ffi.dylib" ;;
  *)                     HOST_LIB="$ROOT/target/release/libmistaka_ffi.so" ;;
esac
cargo run --release -p mistaka-bridge-ffi --bin uniffi-bindgen -- \
  generate --library "$HOST_LIB" \
  --language kotlin --config "$ROOT/scripts/uniffi-android.toml" \
  --out-dir "$KT_DIR" --no-format

echo "==> [3/3] Gradle release APK"
cd "$ROOT/apps/android"
./gradlew :app:assembleRelease

APK="$ROOT/apps/android/app/build/outputs/apk/release/app-release.apk"
if [[ -f "$ROOT/apps/android/keystore.properties" ]]; then
  echo "完成：$APK（已用本地 keystore 签名）"
else
  echo "完成：$APK（未配置 keystore，未签名）"
fi
