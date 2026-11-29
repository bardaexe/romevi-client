#!/usr/bin/env bash
# Rebuilds an AppImage without the WebKitGTK libraries Tauri bundles into it.
#
# The AppImage's window process loads the bundled webkit2gtk, but WebKit starts its
# helper processes from their own folder and they load whatever webkit2gtk the system
# has. Two different WebKit versions do not talk to each other, so the window stays
# white or black (#55, #60, #62). The .deb already depends on the system's
# webkit2gtk-4.1, and so does this AppImage once the bundled copy is removed.
#
# Usage: scripts/appimage-system-webkit.sh <file.AppImage>
# Needs appimagetool (set APPIMAGETOOL to its path) and runs without FUSE.
set -euo pipefail

input="${1:?usage: appimage-system-webkit.sh <file.AppImage>}"
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"
tool="${APPIMAGETOOL:-appimagetool}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cp "$input" "$work/app.AppImage"
chmod +x "$work/app.AppImage"
(cd "$work" && APPIMAGE_EXTRACT_AND_RUN=1 ./app.AppImage --appimage-extract >/dev/null)
dir="$work/squashfs-root"

# Libraries that come with WebKitGTK and must match its helpers exactly.
# The helpers' own folder goes too: it is where the bundled helper processes start.
removed=0
while IFS= read -r -d '' path; do
  rm -rf "$path"
  echo "removed ${path#"$dir"/}"
  removed=$((removed + 1))
done < <(find "$dir/usr/lib" \( \
    -name 'libwebkit2gtk-4.1.so*' -o \
    -name 'libjavascriptcoregtk-4.1.so*' -o \
    -name 'libsoup-3.0.so*' -o \
    -name 'libicu*.so*' -o \
    -name 'libharfbuzz-icu.so*' -o \
    -name 'webkit2gtk-4.1' \) -print0)

if [ "$removed" -eq 0 ]; then
  echo "no WebKitGTK libraries in $input; nothing to change" >&2
  exit 1
fi

# Extracted folders are owner-only; an AppImage must be readable by every user.
chmod -R u+rwX,go+rX,go-w "$dir"

out="$work/out.AppImage"
ARCH="${ARCH:-x86_64}" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$dir" "$out" >/dev/null
mv -f "$out" "$input"
echo "rebuilt $input without $removed WebKitGTK path(s)"
