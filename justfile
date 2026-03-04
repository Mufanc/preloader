#!/usr/bin/env just --justfile

TARGET_SDK := "35"

# https://developer.android.com/ndk/guides/other_build_systems#overview
HOST_TAG := (if os() == "macos" { "darwin" } else { os() }) + "-x86_64"

CC := env("ANDROID_NDK") / "toolchains/llvm/prebuilt" / HOST_TAG / "bin" / ("aarch64-linux-android" + TARGET_SDK + "-clang")

test: build-release
    #!/usr/bin/env sh
    adb push target/aarch64-linux-android/release/preloader /data/local/tmp
    adb push target/aarch64-linux-android/release/libpreloader_test.so /data/local/tmp
    adb push scripts/test.sh /data/local/tmp/preloader_test.sh
    adb shell su 0 sh /data/local/tmp/preloader_test.sh | grep -F 'Injected!'

build-debug:
    cargo build \
        --target aarch64-linux-android \
        --config target.aarch64-linux-android.linker=\"{{CC}}\"

build-release:
    cargo build \
        --target aarch64-linux-android \
        --release \
        --config target.aarch64-linux-android.linker=\"{{CC}}\"

clean:
    cargo clean
