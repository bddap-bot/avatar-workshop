#!/usr/bin/env bash
# usage: godot.sh VRM_FILE OUT_DIR REFERENCE_DIR
# Draws the VRM through AvatarScene at the reference's resolved views into OUT_DIR/mtoon, and its material slots by
# index into OUT_DIR/id. GODOT names the editor command (default: godot4); without DISPLAY it starts a private Xvfb.
# VK_ICD_FILENAMES picks the Vulkan driver (a software one renders the same images on any host).
set -euo pipefail
[ $# = 3 ] || { echo "usage: godot.sh VRM_FILE OUT_DIR REFERENCE_DIR" >&2; exit 2; }
vrm=$(realpath "$1") out=$(realpath -m "$2") views=$(realpath "$3/views.json")
here=$(cd "$(dirname "$0")" && pwd)
xvfb=
if [ -z "${DISPLAY:-}" ]; then
  exec {fd}< <(exec Xvfb -displayfd 1 -screen 0 1024x1024x24 -nolisten tcp)
  xvfb=$!
  read -r number <&"$fd"
  exec {fd}<&-
  export DISPLAY=:$number
fi
trap '[ -z "$xvfb" ] || kill "$xvfb" 2>/dev/null || true' EXIT
for mode in mtoon id; do
  "${GODOT:-godot4}" --path "$here/../.." --rendering-driver vulkan --rendering-method mobile --xr-mode off \
    --script "$here/godot.gd" -- "$vrm" "$out/$mode" "$views" "$mode"
done
