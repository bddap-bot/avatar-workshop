#!/usr/bin/env bash
# usage: render.sh SCRIPT.gd   (a path under tests/)
# Runs a rendering test with Vulkan (VK_ICD_FILENAMES picks the driver; lavapipe draws it on any host); without DISPLAY
# it starts a private Xvfb.
set -euo pipefail
[ $# = 1 ] || { echo "usage: render.sh SCRIPT.gd" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
xvfb=
if [ -z "${DISPLAY:-}" ]; then
  exec {fd}< <(exec Xvfb -displayfd 1 -screen 0 256x256x24 -nolisten tcp)
  xvfb=$!
  read -r number <&"$fd"
  exec {fd}<&-
  export DISPLAY=:$number
fi
trap '[ -z "$xvfb" ] || kill "$xvfb" 2>/dev/null || true' EXIT
"${GODOT:-godot4}" --path "$here/.." --rendering-driver vulkan --rendering-method mobile --xr-mode off --script "$here/$1"
