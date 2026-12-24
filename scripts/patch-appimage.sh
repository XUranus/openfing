#!/usr/bin/env bash
#
# Patch a Tauri-built AppImage so it survives rolling-release distros.
#
# Extracted from the same fix used in ~/workspace/notifier/desktop:
#   Tauri's AppImage bundles Ubuntu's Wayland libraries; those conflict with
#   newer host Mesa/EGL on distros like Arch and cause:
#     "Could not create surfaceless EGL display: EGL_BAD_ALLOC. Aborting..."
#   EGL initializes during dynamic library loading (before main()), so the env
#   workaround must live in AppRun.
#
# Usage: scripts/patch-appimage.sh <AppImage> <x86_64|aarch64> [appimagetool]

set -euo pipefail

APPIMAGE="${1:?usage: patch-appimage.sh <AppImage> <x86_64|aarch64> [appimagetool]}"
ARCH="${2:?usage: patch-appimage.sh <AppImage> <x86_64|aarch64> [appimagetool]}"
TOOL="${3:-/tmp/squashfs-root/usr/bin/appimagetool}"

APPIMAGE="$(readlink -f "$APPIMAGE")"
[ -f "$APPIMAGE" ] || { echo "patch-appimage: no such file: $APPIMAGE" >&2; exit 1; }
[ -x "$TOOL" ] || { echo "patch-appimage: appimagetool not executable: $TOOL" >&2; exit 1; }

WORK="$(mktemp -d)"
chmod 755 "$WORK"
trap 'rm -rf "$WORK"' EXIT

# GitHub runners have no FUSE; use the AppImage runtime's own extract mode.
( cd "$WORK" && APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGE" --appimage-extract >/dev/null )

chmod -R a+rX "$WORK/squashfs-root"
chmod a+rx "$WORK/squashfs-root/AppRun"

cat > "$WORK/squashfs-root/AppRun" <<'APPRUN'
#!/usr/bin/env bash
set -e
this_dir="$(readlink -f "$(dirname "$0")")"
source "$this_dir"/apprun-hooks/"linuxdeploy-plugin-gtk.sh"
# Fix EGL_BAD_ALLOC: disable GPU compositing / GL before the binary starts.
export GDK_BACKEND=x11
export WEBKIT_DISABLE_DMABUF_RENDERER=1
export WEBKIT_DISABLE_COMPOSITING_MODE=1
export WEBKIT_DISABLE_GL=1
export LIBGL_ALWAYS_SOFTWARE=1
exec "$this_dir"/AppRun.wrapped "$@"
APPRUN
chmod +x "$WORK/squashfs-root/AppRun"

# Strip the bundled Wayland stack and GTK Wayland IM modules: they are built
# against an older Mesa than rolling-release distros ship and trigger EGL
# initialization failures. The host's matching libraries are used instead.
find "$WORK/squashfs-root" \( \
  -name 'libwayland-egl.so*' -o \
  -name 'libwayland-client.so*' -o \
  -name 'libwayland-cursor.so*' -o \
  -name 'libwayland-server.so*' -o \
  -name 'im-wayland*' \
\) -delete

# Repackage to a sibling path, then swap in only on success.
mkdir -p "$(dirname "$APPIMAGE")"
ARCH="$ARCH" "$TOOL" --no-appstream "$WORK/squashfs-root" "$WORK/out.AppImage" >/dev/null
mv -f "$WORK/out.AppImage" "$APPIMAGE"
chmod +x "$APPIMAGE"

# Verify the patched AppRun and Wayland removal survived repacking.
VERIFY="$(mktemp -d)"
trap 'rm -rf "$WORK" "$VERIFY"' EXIT
if ! ( cd "$VERIFY" && APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGE" --appimage-extract AppRun >/dev/null 2>&1 \
       && grep -q 'WEBKIT_DISABLE_GL' squashfs-root/AppRun \
       && grep -q 'LIBGL_ALWAYS_SOFTWARE' squashfs-root/AppRun ); then
  echo "patch-appimage: AppRun in $APPIMAGE does not carry the EGL exports" >&2
  exit 1
fi
echo "patch-appimage: patched $APPIMAGE ($ARCH)"
