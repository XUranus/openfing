#!/bin/bash
# Setup script for OpenFing desktop app permissions
# Installs polkit policy and helper script for GUI-based privilege elevation

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
SRC_TAURI_DIR="$(dirname "$SCRIPT_DIR")/src-tauri"
POLICY_SRC="$SCRIPT_DIR/com.openfing.scanner.policy"
POLICY_DST="/usr/share/polkit-1/actions/com.openfing.scanner.policy"
HELPER_SRC="$SRC_TAURI_DIR/scripts/set-caps.sh"
HELPER_DST="/usr/lib/openfing/set-caps.sh"

echo "=== OpenFing Permission Setup ==="
echo ""

# Check if running as root
if [ "$EUID" -ne 0 ]; then
    echo "This script needs root privileges. Re-running with sudo..."
    exec sudo "$0" "$@"
fi

# Install helper script to standard system path
echo "Installing helper script..."
mkdir -p /usr/lib/openfing
cp "$HELPER_SRC" "$HELPER_DST"
chmod 755 "$HELPER_DST"
echo "  -> Installed to $HELPER_DST"

# Install polkit policy
echo "Installing polkit policy..."
cp "$POLICY_SRC" "$POLICY_DST"
chmod 644 "$POLICY_DST"
echo "  -> Installed to $POLICY_DST"

echo ""
echo "Setup complete! The OpenFing app can now request"
echo "network permissions via a GUI password prompt."
echo ""
echo "Run the app with: cargo tauri dev"
