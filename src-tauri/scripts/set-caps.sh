#!/bin/bash
# Set network capabilities on the OpenFing binary
# Called via pkexec (polkit) for GUI password prompt

BINARY_PATH="$1"

if [ -z "$BINARY_PATH" ]; then
    echo "Usage: set-caps.sh <binary-path>"
    exit 1
fi

if [ ! -f "$BINARY_PATH" ]; then
    echo "Binary not found: $BINARY_PATH"
    exit 1
fi

# Set raw socket capabilities (use full path since pkexec has minimal PATH)
/usr/bin/setcap cap_net_raw,cap_net_admin+ep "$BINARY_PATH"

if [ $? -eq 0 ]; then
    echo "Capabilities set successfully on $BINARY_PATH"
    exit 0
else
    echo "Failed to set capabilities"
    exit 1
fi
