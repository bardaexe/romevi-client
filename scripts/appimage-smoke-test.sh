#!/usr/bin/env bash
# Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
# SPDX-License-Identifier: GPL-3.0-or-later

# Starts an AppImage in a container of another Linux system, with no network, and checks
# that the window comes up and WebKit draws it.
#
#   archlinux     has its own, newer WebKitGTK: the helpers must not load it (#55, #62).
#   ubuntu:22.04  has GTK but no WebKitGTK at all, like the AppImage catalog's test
#                 system (appimage.github.io#12787).
#
# Usage: scripts/appimage-smoke-test.sh <file.AppImage> <archlinux|ubuntu:22.04>
# Needs Docker. Prints the launcher's output and fails when the launcher exits, WebKit's
# helpers fail to load a library or do not run, or the window is one flat colour.
set -euo pipefail

if [ "${1:-}" = "--inside" ]; then
  # Runs in the container.
  export APPIMAGE_EXTRACT_AND_RUN=1 HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/xdg TMPDIR=/tmp
  mkdir -p "$HOME" "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
  Xvfb :99 -screen 0 1600x1000x24 >/dev/null 2>&1 &
  export DISPLAY=:99
  sleep 2
  dbus-run-session -- /app/app.AppImage >/tmp/launcher.log 2>&1 &
  pid=$!
  sleep 30

  failed=0
  echo "--- launcher output"
  cat /tmp/launcher.log
  echo "---"
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "FAIL: the launcher exited"; failed=1
  fi
  if grep -E 'error while loading shared libraries|Received invalid message|version .GLIBC' /tmp/launcher.log; then
    echo "FAIL: a WebKit or launcher process could not load its libraries"; failed=1
  fi
  for helper in WebKitWebProcess WebKitNetworkProcess; do
    if pgrep -f "$helper" >/dev/null; then echo "ok: $helper runs"; else echo "FAIL: $helper is not running"; failed=1; fi
  done
  window="$(xwininfo -root -tree | awk '/"ROME VI"/ && / [0-9]+x[0-9]+\+/ { print $1; exit }')"
  if [ -z "$window" ]; then
    echo "FAIL: no ROME VI window"; failed=1
  else
    magick=convert; command -v magick >/dev/null && magick=magick
    xwd -silent -id "$window" >/tmp/window.xwd
    spread="$($magick xwd:/tmp/window.xwd -colorspace gray -format '%[fx:standard_deviation]' info:)"
    echo "window $window: brightness spread $spread"
    "$magick" xwd:/tmp/window.xwd /out/window.png 2>/dev/null || true
    if awk -v s="$spread" 'BEGIN { exit !(s < 0.02) }'; then
      echo "FAIL: the window is one flat colour (white or black window)"; failed=1
    fi
  fi
  exit "$failed"
fi

appimage="$(realpath "${1:?usage: appimage-smoke-test.sh <file.AppImage> <archlinux|ubuntu:22.04>}")"
system="${2:?usage: appimage-smoke-test.sh <file.AppImage> <archlinux|ubuntu:22.04>}"
script="$(realpath "$0")"
out="${SMOKE_OUT:-$(mktemp -d)}"
mkdir -p "$out"

case "$system" in
  archlinux)
    setup='pacman -Syu --noconfirm --needed webkit2gtk-4.1 gtk3 xorg-server-xvfb xorg-xwd xorg-xwininfo imagemagick dbus procps-ng ttf-dejavu && pacman -Scc --noconfirm' ;;
  ubuntu:22.04)
    setup='apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends libgtk-3-0 libgl1 libegl1 libgles2 libasound2 xvfb x11-apps x11-utils imagemagick dbus procps fonts-dejavu-core && rm -rf /var/lib/apt/lists/* && ! ls /usr/lib/x86_64-linux-gnu/libwebkit2gtk-4.1.so* 2>/dev/null' ;;
  *) echo "unknown system $system" >&2; exit 2 ;;
esac

tag="vil-smoke-$(echo "$system" | tr -c 'a-z0-9\n' '-')"
printf 'FROM %s\nRUN %s\n' "$system" "$setup" | docker build -q -t "$tag" - >/dev/null
docker run --rm --network none \
  -v "$appimage:/app/app.AppImage:ro" -v "$script:/app/smoke.sh:ro" -v "$out:/out" \
  "$tag" bash /app/smoke.sh --inside
