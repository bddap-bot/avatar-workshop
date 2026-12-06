#!/usr/bin/env bash
# usage: render.sh RECORDING OUT_DIR
# Draws RECORDING's export as its recording played it into OUT_DIR/render, and each glTF material by index into
# OUT_DIR/id/render (README.md, "Reference harness"). GODOT names the editor command (default: godot4); without DISPLAY it starts a
# private Xvfb. VK_ICD_FILENAMES picks the Vulkan driver.
set -euo pipefail
[ $# = 2 ] || { echo "usage: render.sh RECORDING OUT_DIR" >&2; exit 2; }
recording=$(realpath "$1") out=$(realpath -m "$2")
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
"${GODOT:-godot4}" --headless --path "$here/.." --import >/dev/null 2>&1 || [ -s "$here/../.godot/extension_list.cfg" ] || { echo "the project did not import" >&2; exit 1; }
for mode in color id; do
  dir=$out
  [ $mode = color ] || dir=$out/id
  "${GODOT:-godot4}" --path "$here/.." --rendering-driver vulkan --rendering-method mobile --xr-mode off \
    --script "$here/render.gd" -- "$recording" "$dir" "$mode"
done
