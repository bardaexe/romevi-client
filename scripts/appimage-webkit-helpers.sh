#!/usr/bin/env bash
# Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
# SPDX-License-Identifier: GPL-3.0-or-later

# Makes the WebKitGTK helper processes in an AppImage load the AppImage's own libraries.
#
# Tauri bundles webkit2gtk and its helpers (WebKitWebProcess, WebKitNetworkProcess and the
# injected bundle) in usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/, with RUNPATH=$ORIGIN: their
# own folder, which holds no libraries. The launcher takes the AppImage's folders out of
# LD_LIBRARY_PATH at start (src-tauri/src/platform/linux.rs), so the helpers it starts later
# loaded the system's webkit2gtk, a different version from the window's (white or black
# window, #55, #62), or failed when the system had none or another ICU (#60), and systems
# without WebKitGTK could not start the AppImage at all (appimage.github.io#12787).
#
# This gives the helpers an RPATH to usr/lib, checks that every library the AppImage bundles
# resolves to its own copy and nothing they need is missing, and rebuilds the AppImage.
# DT_RPATH rather than RUNPATH: an RPATH also applies to the libraries those libraries load,
# such as the system's libfreetype loading libbz2, so the helpers get the same copies the
# window process got from LD_LIBRARY_PATH.
#
# Usage: scripts/appimage-webkit-helpers.sh <file.AppImage>
# Needs patchelf and appimagetool (set APPIMAGETOOL to its path); runs without FUSE.
set -euo pipefail

input="${1:?usage: appimage-webkit-helpers.sh <file.AppImage>}"
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"
tool="${APPIMAGETOOL:-appimagetool}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cp "$input" "$work/app.AppImage"
chmod +x "$work/app.AppImage"
(cd "$work" && APPIMAGE_EXTRACT_AND_RUN=1 ./app.AppImage --appimage-extract >/dev/null)
dir="$work/squashfs-root"
lib="$dir/usr/lib"
helpers="$lib/x86_64-linux-gnu/webkit2gtk-4.1"

if [ ! -f "$lib/libwebkit2gtk-4.1.so.0" ] || [ ! -d "$helpers" ]; then
  echo "no bundled WebKitGTK and helpers in $input" >&2
  exit 1
fi

# The helper programs sit two folders below usr/lib, the injected bundle three.
patched=()
while IFS= read -r -d '' file; do
  rel="${file#"$lib"/}"
  up="$(dirname "$rel" | awk -F/ '{ s = ""; for (i = 1; i <= NF; i++) s = s "/.."; print s }')"
  patchelf --force-rpath --set-rpath "\$ORIGIN:\$ORIGIN$up" "$file"
  echo "RPATH of usr/lib/$rel: $(patchelf --print-rpath "$file")"
  patched+=("$file")
done < <(find "$helpers" -type f \( -name 'WebKit*Process' -o -name '*.so' \) -print0)

if [ "${#patched[@]}" -lt 3 ]; then
  echo "expected WebKitWebProcess, WebKitNetworkProcess and the injected bundle; patched ${#patched[@]}" >&2
  exit 1
fi

# Every library a helper needs must be found (the AppImage leaves only the base system,
# such as glibc and the graphics driver, to the host), and every library the AppImage
# bundles must come from the AppImage, not the build machine's copy of the same name.
failed=0
for file in "${patched[@]}"; do
  out="$(env -u LD_LIBRARY_PATH ldd "$file" 2>&1 || true)"
  if grep -q '=> not found' <<<"$out"; then
    echo "${file#"$dir"/} is missing libraries:" >&2
    grep '=> not found' <<<"$out" >&2
    failed=1
  fi
  while read -r name _ path _; do
    [ -n "${path:-}" ] && [ -e "$lib/$name" ] || continue
    case "$(realpath "$path")" in
      "$dir"/*) ;;
      *) echo "${file#"$dir"/} loads $name from $path instead of the AppImage" >&2; failed=1 ;;
    esac
  done < <(grep '=> /' <<<"$out")
done
[ "$failed" -eq 0 ] || exit 1
echo "WebKitGTK helpers resolve their libraries inside the AppImage"

# Extracted folders are owner-only; an AppImage must be readable by every user.
chmod -R u+rwX,go+rX,go-w "$dir"

out="$work/out.AppImage"
ARCH="${ARCH:-x86_64}" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$dir" "$out" >/dev/null
mv -f "$out" "$input"
echo "rebuilt $input with ${#patched[@]} WebKitGTK helper(s) loading from usr/lib"
