#!/usr/bin/env bash
# usage: run-godot.sh SCRIPT.gd [ARG...]
# Runs SCRIPT.gd (a path under this directory) in this project with Vulkan and its ARGs after `--`, and exits non-zero
# unless the script ran to its own successful quit. GODOT names the editor command (default: godot4); VK_ICD_FILENAMES
# picks the Vulkan driver (lavapipe draws the same images on any host); without DISPLAY it starts a private Xvfb.
# A script error does not end a Godot run, so the first `SCRIPT ERROR` line stops it here.
set -euo pipefail
[ $# -ge 1 ] || { echo "usage: run-godot.sh SCRIPT.gd [ARG...]" >&2; exit 2; }
root=$(cd "$(dirname "$0")" && pwd)
script=$(realpath --relative-to="$root" "$1")
shift
xvfb=
godot=
work=$(mktemp -d)
stop() {
  local pid
  for pid in $godot $xvfb; do kill "$pid" 2>/dev/null || true; done
  rm -rf "$work"
}
trap stop EXIT
if [ -z "${DISPLAY:-}" ]; then
  exec {fd}< <(exec Xvfb -displayfd 1 -screen 0 1024x1024x24 -nolisten tcp)
  xvfb=$!
  read -r number <&"$fd"
  exec {fd}<&-
  export DISPLAY=:$number
fi
mkfifo "$work/err"
"${GODOT:-godot4}" --path "$root" --rendering-driver vulkan --rendering-method mobile --xr-mode off \
  --script "res://$script" -- "$@" 2>"$work/err" &
godot=$!
failed=
while IFS= read -r line; do
  printf '%s\n' "$line" >&2
  if [ -z "$failed" ] && [[ $line == *"SCRIPT ERROR:"* ]]; then
    failed=1
    kill "$godot" 2>/dev/null || true
  fi
done <"$work/err"
status=0
wait "$godot" || status=$?
godot=
if [ -n "$failed" ]; then
  echo "run-godot.sh: $script stopped on a script error" >&2
  exit 1
fi
[ "$status" = 0 ] || { echo "run-godot.sh: $script gave no result: Godot exited $status" >&2; exit "$status"; }
