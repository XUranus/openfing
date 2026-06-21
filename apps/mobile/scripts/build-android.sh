#!/bin/bash
# Build the OpenFing FFI library for Android targets.
# Requires: rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
# Requires: Android NDK installed (set ANDROID_NDK_HOME or ANDROID_HOME/ndk/VERSION)

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
FFI_CRATE="$PROJECT_ROOT/crates/openfing-ffi"
ANDROID_JNI_DIR="$SCRIPT_DIR/../android/app/src/main/jniLibs"

# Detect NDK
if [ -z "$ANDROID_NDK_HOME" ]; then
    if [ -n "$ANDROID_HOME" ]; then
        # Find the latest NDK version
        ANDROID_NDK_HOME=$(ls -d "$ANDROID_HOME/ndk/"*/ 2>/dev/null | sort -V | tail -1)
    fi
fi

if [ -z "$ANDROID_NDK_HOME" ] || [ ! -d "$ANDROID_NDK_HOME" ]; then
    echo "Error: Android NDK not found."
    echo "Set ANDROID_NDK_HOME or install NDK via Android SDK Manager."
    echo "  sdkmanager --install 'ndk;27.0.12077973'"
    exit 1
fi

echo "Using NDK: $ANDROID_NDK_HOME"

# Target configurations: (rust_target, android_abi, toolchain_prefix)
TARGETS=(
    "aarch64-linux-android:arm64-v8a:aarch64-linux-android"
    "armv7-linux-androideabi:armeabi-v7a:armv7-linux-androideabi"
    "x86_64-linux-android:x86_64:x86_64-linux-android"
)

for target_config in "${TARGETS[@]}"; do
    IFS=':' read -r RUST_TARGET ANDROID_ABI TOOLCHAIN_PREFIX <<< "$target_config"

    echo ""
    echo "=== Building for $RUST_TARGET ($ANDROID_ABI) ==="

    # Set up the linker via NDK
    TOOLCHAIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64"
    CC="$TOOLCHAIN/bin/${TOOLCHAIN_PREFIX}21-clang"
    AR="$TOOLCHAIN/bin/llvm-ar"
    LINKER="$TOOLCHAIN/bin/${TOOLCHAIN_PREFIX}21-clang"

    # Create cargo config for this target
    CARGO_CONFIG="$PROJECT_ROOT/.cargo/config.toml"
    mkdir -p "$PROJECT_ROOT/.cargo"

    # Append target-specific linker config if not already present
    if ! grep -q "\[target\.$RUST_TARGET\]" "$CARGO_CONFIG" 2>/dev/null; then
        cat >> "$CARGO_CONFIG" << EOF

[target.$RUST_TARGET]
ar = "$AR"
linker = "$LINKER"
EOF
    fi

    # Build the FFI crate for this target
    cd "$PROJECT_ROOT"
    cargo build --release --target "$RUST_TARGET" -p openfing-ffi 2>&1

    # Copy the built library to jniLibs
    SRC_LIB="$PROJECT_ROOT/target/$RUST_TARGET/release/libopenfing_ffi.so"
    DST_DIR="$ANDROID_JNI_DIR/$ANDROID_ABI"
    mkdir -p "$DST_DIR"

    if [ -f "$SRC_LIB" ]; then
        cp "$SRC_LIB" "$DST_DIR/libopenfing_ffi.so"
        echo "Copied to $DST_DIR/libopenfing_ffi.so"
    else
        echo "Warning: $SRC_LIB not found (build may have failed for this target)"
    fi
done

echo ""
echo "=== Android build complete ==="
echo "JNI libraries are in: $ANDROID_JNI_DIR"
echo ""
echo "Next steps:"
echo "  cd apps/mobile && flutter build apk"
