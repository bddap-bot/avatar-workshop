#!/usr/bin/env bash
# usage: render.sh RECORDING OUT_DIR [SEED]
# Draws RECORDING's export as its recording played it into OUT_DIR/render, and each glTF material by index into
# OUT_DIR/id/render (README.md, "Reference harness"), the particle systems' random values drawn from SEED if given. GODOT names the editor command (default: godot4); each pass runs through
# run-godot.sh.
set -euo pipefail
[ $# = 2 ] || [ $# = 3 ] || { echo "usage: render.sh RECORDING OUT_DIR [SEED]" >&2; exit 2; }
recording=$(realpath "$1") out=$(realpath -m "$2")
here=$(cd "$(dirname "$0")" && pwd)
"${GODOT:-godot4}" --headless --path "$here/.." --import >/dev/null 2>&1 || [ -s "$here/../.godot/extension_list.cfg" ] || { echo "the project did not import" >&2; exit 1; }
for mode in color id; do
  dir=$out
  [ $mode = color ] || dir=$out/id
  "$here/../run-godot.sh" "$here/render.gd" "$recording" "$dir" "$mode" ${3+"$3"}
done
