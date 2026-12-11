#!/usr/bin/env bash
# usage: render.sh SCRIPT.gd   (a path under tests/)
# Runs a rendering test through run-godot.sh.
set -euo pipefail
[ $# = 1 ] || { echo "usage: render.sh SCRIPT.gd" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
exec "$here/../run-godot.sh" "$here/$1"
