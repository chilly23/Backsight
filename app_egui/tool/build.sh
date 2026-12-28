#!/bin/sh
# Builds the signed APK. Needs Rust with the aarch64-linux-android target,
# JDK 17 (JAVA_HOME) and the Android SDK with its NDK (ANDROID_HOME).
set -e
cd "$(dirname "$0")/.."
host=windows-x86_64 cmd=.cmd exe=.exe
case "$(uname)" in Linux) host=linux-x86_64 cmd= exe= ;; Darwin) host=darwin-x86_64 cmd= exe= ;; esac
ndk="$ANDROID_HOME/ndk/28.2.13676358/toolchains/llvm/prebuilt/$host/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang$cmd"
export CC_aarch64_linux_android="$ndk/aarch64-linux-android26-clang$cmd"
export AR_aarch64_linux_android="$ndk/llvm-ar$exe"
(cd rust && cargo build --release --target aarch64-linux-android --target-dir target-android)
mkdir -p android/app/src/main/jniLibs/arm64-v8a
cp rust/target-android/aarch64-linux-android/release/libbacksight.so android/app/src/main/jniLibs/arm64-v8a/
cd android && ./gradlew assembleRelease
