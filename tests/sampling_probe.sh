#!/usr/bin/env bash
# usage: sampling_probe.sh   (README.md, "Tests")
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
recording=$here/../avatar-core/fixtures/reference/sampling
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
"$here/../replay/render.sh" "$recording" "$out"
python3 "$here/../reference/sampling.py" "$recording" "$out" --expect "$here/sampling_shares.tsv"
