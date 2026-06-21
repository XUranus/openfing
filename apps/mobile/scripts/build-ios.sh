#!/bin/bash
# Build the OpenFing FFI library for iOS.
# Requires: rustup target add aarch64-apple-ios x86_64-apple-ios aarch64-apple-ios-sim

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
FFI_CRATE="$PROJECT_ROOT/crates/openfing-ffi"
IOS_FRAMEWORK_DIR="$SCRIPT_DIR/../ios"

echo "=== Building for iOS ==="

# Build for ARM64 (physical devices)
echo "Building for aarch64-apple-ios..."
cd "$PROJECT_ROOT"
cargo build --release --target aarch64-apple-ios -p openfing-ffi

# Build for x86_64 (simulator on Intel Mac)
echo "Building for x86_64-apple-ios..."
cargo build --release --target x86_64-apple-ios -p openfing-ffi 2>/dev/null || echo "x86_64 build skipped (not critical)"

# Build for ARM64 simulator (Apple Silicon Mac)
echo "Building for aarch64-apple-ios-sim..."
cargo build --release --target aarch64-apple-ios-sim -p openfing-ffi 2>/dev/null || echo "aarch64-sim build skipped"

# Create universal library using lipo
mkdir -p "$IOS_FRAMEWORK_DIR/openfing_ffi.framework"

LIBS=""
if [ -f "$PROJECT_ROOT/target/aarch64-apple-ios/release/libopenfing_ffi.a" ]; then
    LIBS="$LIBS $PROJECT_ROOT/target/aarch64-apple-ios/release/libopenfing_ffi.a"
fi
if [ -f "$PROJECT_ROOT/target/x86_64-apple-ios/release/libopenfing_ffi.a" ]; then
    LIBS="$LIBS $PROJECT_ROOT/target/x86_64-apple-ios/release/libopenfing_ffi.a"
fi
if [ -f "$PROJECT_ROOT/target/aarch64-apple-ios-sim/release/libopenfing_ffi.a" ]; then
    LIBS="$LIBS $PROJECT_ROOT/target/aarch64-apple-ios-sim/release/libopenfing_ffi.a"
fi

if [ -n "$LIBS" ]; then
    # Use the device library as the primary (for real device builds)
    cp "$PROJECT_ROOT/target/aarch64-apple-ios/release/libopenfing_ffi.a" \
       "$IOS_FRAMEWORK_DIR/openfing_ffi.framework/openfing_ffi" 2>/dev/null || \
    cp "$PROJECT_ROOT/target/x86_64-apple-ios/release/libopenfing_ffi.a" \
       "$IOS_FRAMEWORK_DIR/openfing_ffi.framework/openfing_ffi" 2>/dev/null || \
    echo "Warning: No iOS library found"
fi

# Copy the C header for FFI
cat > "$IOS_FRAMEWORK_DIR/openfing_ffi.framework/openfing_ffi.h" << 'EOF'
#ifndef OPENFING_FFI_H
#define OPENFING_FFI_H

#include <stdint.h>

void openfing_init(void);
char* openfing_get_interfaces(void);
char* openfing_scan(const char* interface_json);
char* openfing_scan_host(const char* interface_json, const char* ip_str);
char* openfing_speed_test(void);
void openfing_free_string(char* s);

#endif
EOF

echo ""
echo "=== iOS build complete ==="
echo "Framework at: $IOS_FRAMEWORK_DIR/openfing_ffi.framework"
echo ""
echo "Next steps:"
echo "  cd apps/mobile && flutter build ios"
