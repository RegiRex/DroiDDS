#!/usr/bin/env bash
# FableOne: Builds the DroiDDS APK without Gradle: the Rust library for the
# device, the JNI layer, the Java, the manifest and icon, then packs, aligns
# and signs. Run from GitHub Actions, or anywhere with the Android SDK.
#
#   ANDROID_HOME   the SDK, with platform 35, build-tools 35.0.0 and the NDK below
#   JAVA_HOME      a JDK 17
#   VERSION_NAME   what the app calls itself       VERSION_CODE  its install number
#   KEYSTORE       a PKCS12 keystore, key alias "droidds"
#   KEYSTORE_PASS  its password (read from the environment, never printed)
#
# The APK is left at out/android/droidds.apk.
set -euo pipefail

NDK_VERSION=27.3.13750724
BUILD_TOOLS=35.0.0
PLATFORM=android-35
MIN_API=30
TARGET_API=35
TARGET=aarch64-linux-android

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
OUT="$ROOT/out/android"
rm -rf "$OUT"
mkdir -p "$OUT/stage/lib/arm64-v8a" "$OUT/stage/assets" "$OUT/classes" "$OUT/dex"

NDK="$ANDROID_HOME/ndk/$NDK_VERSION"
LLVM="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
CC="$LLVM/${TARGET}${MIN_API}-clang"
CXX="$LLVM/${TARGET}${MIN_API}-clang++"
TOOLS="$ANDROID_HOME/build-tools/$BUILD_TOOLS"
JAR="$ANDROID_HOME/platforms/$PLATFORM/android.jar"
LIBS="$OUT/stage/lib/arm64-v8a"
for needed in "$CC" "$CXX" "$TOOLS/aapt2" "$TOOLS/d8" "$TOOLS/zipalign" "$TOOLS/apksigner" "$JAR" "$JAVA_HOME/bin/javac"; do
    test -e "$needed" || { echo "missing: $needed" >&2; exit 1; }
done

echo "== native library"
# Libraries are laid out for 16 KiB pages as well as 4 KiB ones.
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384" \
CC_aarch64_linux_android="$CC" AR_aarch64_linux_android="$LLVM/llvm-ar" \
    cargo build --locked --release --target "$TARGET" -p droidds-title-player
cp "target/$TARGET/release/libdroidds_title_player.so" "$LIBS/"
"$LLVM/llvm-strip" --strip-debug "$LIBS/libdroidds_title_player.so"

echo "== GPU driver loader"
# FableOne: vendor/libadrenotools lets the owner run games on a Vulkan driver
# they supply instead of the device's own. Its loader is linked into the JNI
# layer; its two hook libraries must sit in the app's native library folder,
# which is why the manifest has the system unpack the libraries on install.
ADRENO=vendor/libadrenotools
PAGES="-Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384"
mkdir -p "$OUT/obj/hook"
compile() { # output folder, extra flags, sources
    local to=$1 flags=$2; shift 2
    for source in "$@"; do
        # shellcheck disable=SC2086
        "$CXX" -O2 -fPIC -std=c++20 -Wall -Wextra $flags -c "$source" \
            -I "$ADRENO/include" -I "$ADRENO/lib/linkernsbypass" -I "$ADRENO/src/hook" \
            -o "$to/$(basename "$source" .cpp).o"
    done
}
BYPASS="$ADRENO/lib/linkernsbypass/android_linker_ns.cpp $ADRENO/lib/linkernsbypass/elf_soname_patcher.cpp"
# Symbol visibility follows the upstream build: the hook library shows the
# linker-namespace functions, the app's own library keeps them to itself.
# shellcheck disable=SC2086
compile "$OUT/obj/hook" "" $BYPASS
compile "$OUT/obj/hook" "-fvisibility=hidden" "$ADRENO/src/hook/hook_impl.cpp"
# shellcheck disable=SC2086
compile "$OUT/obj" "-fvisibility=hidden" "$ADRENO/src/driver.cpp" $BYPASS
# shellcheck disable=SC2086
"$CXX" -shared -static-libstdc++ $PAGES -Wl,-z,relro -Wl,-z,now -Wl,--no-undefined -Wl,-soname,libhook_impl.so \
    "$OUT/obj/hook/hook_impl.o" "$OUT/obj/hook/android_linker_ns.o" "$OUT/obj/hook/elf_soname_patcher.o" \
    -llog -landroid -ldl -o "$LIBS/libhook_impl.so"
# "-z global" puts the hook in front of the system's Vulkan loader.
# shellcheck disable=SC2086
"$CC" -O2 -fPIC -shared -Wall -Wextra $PAGES -Wl,-z,global -Wl,-z,relro -Wl,-z,now -Wl,--no-undefined \
    -Wl,-soname,libmain_hook.so "$ADRENO/src/hook/main_hook.c" -I "$ADRENO/src/hook" \
    -L "$LIBS" -lhook_impl -o "$LIBS/libmain_hook.so"
"$LLVM/llvm-strip" --strip-unneeded "$LIBS/libhook_impl.so" "$LIBS/libmain_hook.so"

echo "== JNI layer"
"$CC" -O2 -fPIC -fvisibility=hidden -std=c11 -Wall -Wextra -Werror -c android/app/jni/droidds_jni.c \
    -I android/app/jni -I "$ADRENO/include" -o "$OUT/obj/droidds_jni.o"
# shellcheck disable=SC2086
"$CXX" -shared -static-libstdc++ $PAGES -Wl,-z,relro -Wl,-z,now \
    -Wl,--no-undefined -Wl,-soname,libdroidds_jni.so \
    "$OUT/obj/droidds_jni.o" "$OUT/obj/driver.o" "$OUT/obj/android_linker_ns.o" "$OUT/obj/elf_soname_patcher.o" \
    -L "$LIBS" -ldroidds_title_player -llog -landroid -ldl -o "$LIBS/libdroidds_jni.so"
rm -rf "$OUT/obj"

echo "== Java"
"$JAVA_HOME/bin/javac" --release 8 -Xlint:all -Werror -encoding UTF-8 -classpath "$JAR" \
    -d "$OUT/classes" android/app/java/io/github/regirex/droidds/*.java
find "$OUT/classes" -name '*.class' -print0 | xargs -0 "$TOOLS/d8" --min-api "$MIN_API" --lib "$JAR" --output "$OUT/dex"
cp "$OUT/dex/classes.dex" "$OUT/stage/"

echo "== licence notices"
python3 android/notices.py > "$OUT/stage/assets/THIRD_PARTY_NOTICES.txt"
cp "$OUT/stage/assets/THIRD_PARTY_NOTICES.txt" "$OUT/THIRD_PARTY_NOTICES.txt"

echo "== package"
"$TOOLS/aapt2" compile --dir android/app/res -o "$OUT/res.zip"
"$TOOLS/aapt2" link -I "$JAR" --manifest android/app/AndroidManifest.xml \
    --min-sdk-version "$MIN_API" --target-sdk-version "$TARGET_API" \
    --version-code "$VERSION_CODE" --version-name "$VERSION_NAME" --replace-version \
    -0 arsc -o "$OUT/raw.apk" "$OUT/res.zip"
# Libraries are stored without compression; the system copies them into the
# app's native library folder on install, where the driver hooks must be.
(cd "$OUT/stage" && zip -q -0 -r "$OUT/raw.apk" lib && zip -q -9 -r "$OUT/raw.apk" classes.dex assets)
"$TOOLS/zipalign" -P 16 -f 4 "$OUT/raw.apk" "$OUT/aligned.apk"

echo "== sign"
"$TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-type PKCS12 --ks-key-alias droidds \
    --ks-pass env:KEYSTORE_PASS --key-pass env:KEYSTORE_PASS \
    --out "$OUT/droidds.apk" "$OUT/aligned.apk"
"$TOOLS/apksigner" verify --verbose --print-certs "$OUT/droidds.apk" > "$OUT/signature.txt"
"$TOOLS/zipalign" -c -P 16 4 "$OUT/droidds.apk"
"$TOOLS/aapt2" dump badging "$OUT/droidds.apk" | grep -E "^package:|^(min)?[sS]dkVersion|^targetSdkVersion|^native-code|^uses-permission|^application-label:|launchable-activity" | tee "$OUT/badging.txt"
rm -f "$OUT/raw.apk" "$OUT/aligned.apk" "$OUT/res.zip"
ls -l "$OUT/droidds.apk"
