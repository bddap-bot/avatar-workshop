#!/usr/bin/env bash
# usage: cache.sh record-key PROJECT [SCENE] [AVATAR]   key of reference/run.sh's recording of PROJECT at this tree
#        cache.sh replay-key RECORDING [SEED]           key of replay/render.sh's replay of RECORDING at this tree
#        cache.sh get KEY OUT                           exit 0 with OUT holding KEY's stored output, 1 if none is stored
#        cache.sh put KEY OUT                           stores OUT, a finished output, under KEY
#        cache.sh replay RECORDING OUT [SEED]           replay-key, then get, or else avatar-godot/install.sh, render.sh and put
# AW_CACHE names the store's directory. A key hashes every input of its output: the files at this tree that the run
# reads, dirty ones included, the editor and driver, the arguments and the environment the run reads, and AW_KEY_EXTRA
# for inputs set up outside this checkout. Outputs are hard links to read-only files when the store shares a filesystem
# with OUT. AW_CACHE_FORCE=1 makes get miss, so the run is redone and its output replaces the stored one.
set -euo pipefail
shopt -s inherit_errexit
here=$(cd "$(dirname "$0")" && pwd)
usage() { sed -n '2,6p' "$0" >&2; exit 2; }
store() { [ -n "${AW_CACHE:-}" ] || { echo "AW_CACHE names no store" >&2; exit 2; }; mkdir -p "$AW_CACHE"; echo "$AW_CACHE"; }

tree() {
  local index status
  index=$(mktemp)
  cp "$(git -C "$here" rev-parse --path-format=absolute --git-path index)" "$index"
  status=0
  GIT_INDEX_FILE=$index git -C "$here" add -A -- . && GIT_INDEX_FILE=$index git -C "$here" ls-files -s -- "$@" | sha256sum | cut -c1-64 || status=$?
  rm -f "$index"
  return $status
}

files() {
  (cd "$1" && find . \( -name Temp -o -name Logs \) -prune -o -printf '%P\t%y\t%s\t%T@\t%l\n' | LC_ALL=C sort | sha256sum | cut -c1-64)
}

content() {
  (cd "$1" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0r sha256sum | sha256sum | cut -c1-64)
}

program() {
  local p
  p=$(command -v "$1") || { echo "absent $1"; return; }
  sha256sum < "$p" | cut -c1-64
}

key() {
  printf '%s\n' "$@" "extra ${AW_KEY_EXTRA:-}" | sha256sum | cut -c1-64
}

record_key() {
  [ $# -ge 1 ] && [ $# -le 3 ] || usage
  [ -z "${AW_CLIPS:-}" ] || { echo "AW_CLIPS recordings are not cached" >&2; exit 2; }
  [ -d "$1" ] || { echo "no project at $1" >&2; exit 2; }
  local t p u c
  t=$(tree ':(top)reference' ':(top)unity' ':(exclude,top)reference/*.py' ':(exclude,top)reference/*.py.meta')
  p=$(files "$1")
  u=$(program "${UNITY:-Unity}")
  c=$(program cc)
  key record "tree $t" "project $p" "scene ${2:-}" "avatar ${3:-}" "until ${AW_UNTIL:-}" "terms ${AW_TERMS:-}" "unity $u" "cc $c"
}

replay_key() {
  [ $# -ge 1 ] && [ $# -le 2 ] || usage
  [ -d "$1" ] || { echo "no recording at $1" >&2; exit 2; }
  [ -f "${VK_ICD_FILENAMES:-}" ] || { echo "replays are cached only under one Vulkan driver file named by VK_ICD_FILENAMES" >&2; exit 2; }
  local t r d g c
  d="$VK_ICD_FILENAMES $(sha256sum < "$VK_ICD_FILENAMES" | cut -c1-64)"
  r=$(content "$1")
  g=$(program "${GODOT:-godot4}")
  c="$(program cargo) $(rustc -vV)"
  t=$(tree ':(top)' ':(exclude,top)reference' ':(exclude,top)unity' ':(exclude,top)docs' ':(exclude,top)tests' \
    ':(exclude,top)avatar-core/fixtures' ':(exclude,top)avatar-core/tests' ':(exclude,top)avatar-core/examples' \
    ':(exclude,top)*.md' ':(exclude,top)LICENSE-*' ':(exclude,top)cache.sh')
  key replay "tree $t" "recording $r" "seed ${2-}" "terms ${AW_TERMS:-}" "godot $g" "vulkan $d" "cargo $c"
}

lock() {
  exec {lock}>"$1/.lock"
  flock "$2" "$lock"
}

get() {
  [ $# = 2 ] || usage
  local dir entry
  dir=$(store)
  entry=$dir/$1
  [ -z "${AW_CACHE_FORCE:-}" ] || return 1
  lock "$dir" -s
  [ -d "$entry" ] || return 1
  rm -rf "$2"
  mkdir -p "$(dirname "$2")"
  cp -al "$entry" "$2" 2>/dev/null || { rm -rf "$2"; cp -a "$entry" "$2"; } || { rm -rf "$2"; return 1; }
  touch "$entry"
}

put() {
  [ $# = 2 ] || usage
  local dir tmp
  dir=$(store)
  tmp=$(mktemp -d "$dir/.put.XXXXXX")
  rmdir "$tmp"
  cp -al "$2" "$tmp" 2>/dev/null || { rm -rf "$tmp"; cp -a "$2" "$tmp"; }
  find "$tmp" -type f -exec chmod a-w {} +
  lock "$dir" -x
  rm -rf "${dir:?}/$1"
  mv -T "$tmp" "$dir/$1"
}

replay() {
  [ $# -ge 2 ] && [ $# -le 3 ] || usage
  local k
  k=$(replay_key "$1" ${3+"$3"})
  k=replay-$k
  if get "$k" "$2"; then
    echo "hit $(basename "$2") $k" >&2
    return
  fi
  echo "miss $(basename "$2") $k" >&2
  rm -rf "$2"
  "$here/avatar-godot/install.sh" >&2
  "$here/replay/render.sh" "$1" "$2" ${3+"$3"}
  put "$k" "$2"
}

case ${1:-} in
  record-key) shift; k=$(record_key "$@"); echo "record-$k" ;;
  replay-key) shift; k=$(replay_key "$@"); echo "replay-$k" ;;
  get) shift; get "$@" ;;
  put) shift; put "$@" ;;
  replay) shift; replay "$@" ;;
  *) usage ;;
esac
