#!/usr/bin/env bash
# usage: godot.sh VRM_FILE OUT_DIR REFERENCE_DIR
# Draws the VRM through AvatarScene at the reference's resolved views into OUT_DIR/mtoon, and its material slots by
# index into OUT_DIR/id, each through run-godot.sh.
set -euo pipefail
[ $# = 3 ] || { echo "usage: godot.sh VRM_FILE OUT_DIR REFERENCE_DIR" >&2; exit 2; }
vrm=$(realpath "$1") out=$(realpath -m "$2") views=$(realpath "$3/views.json")
here=$(cd "$(dirname "$0")" && pwd)
for mode in mtoon id; do
  "$here/../../run-godot.sh" "$here/godot.gd" "$vrm" "$out/$mode" "$views" "$mode"
done
