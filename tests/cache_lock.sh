#!/usr/bin/env bash
set -euo pipefail
src=$(cd "$(dirname "$0")/.." && pwd)/cache.sh
work=$(mktemp -d)
pids=()
trap 'for p in "${pids[@]}"; do kill -- -"$p" 2>/dev/null || true; done; chmod -R u+w "$work"; rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; cat "$work"/*.err >&2 2>/dev/null; exit 1; }
mkdir -p "$work/aw/avatar-godot" "$work/aw/replay" "$work/bin" "$work/store" "$work/rec" "$work/out"
cp "$src" "$work/aw/cache.sh"
printf '#!/bin/sh\n' > "$work/aw/avatar-godot/install.sh"
cat > "$work/aw/replay/render.sh" <<'R'
#!/usr/bin/env bash
mkdir -p "$2"
echo frame > "$2/frame"
touch "$AW_STARTED"
read -rt 600 <> "$AW_IDLE" || true
R
printf '#!/bin/sh\n' > "$work/bin/godot4"
printf '#!/bin/sh\n' > "$work/bin/cargo"
printf '#!/bin/sh\necho rustc\n' > "$work/bin/rustc"
chmod +x "$work/aw/cache.sh" "$work"/aw/*/*.sh "$work"/bin/*
git -C "$work/aw" init -q
git -C "$work/aw" add -A
echo vulkan > "$work/vk.json"
echo recording > "$work/rec/trace"
export PATH=$work/bin:$PATH AW_CACHE=$work/store VK_ICD_FILENAMES=$work/vk.json AW_STARTED=$work/started AW_IDLE=$work/idle
mkfifo "$AW_IDLE"
cache=$work/aw/cache.sh

timed() {
  local s=$SECONDS
  local st=0
  timeout 10 "$@" || st=$?
  [ $st != 124 ] || fail "'$*' waited 10 s"
  [ $st = 0 ] || fail "'$*' exited $st"
  echo "$((SECONDS - s))"
}

setsid "$cache" replay "$work/rec" "$work/out/long" 2> "$work/long.err" & pids+=($!)
for _ in $(seq 200); do [ -e "$AW_STARTED" ] && break; sleep 0.05; done
[ -e "$AW_STARTED" ] || fail "the long replay did not start"
mkdir -p "$work/other"
echo other > "$work/other/data"
! timeout 10 "$cache" get record-other "$work/out/miss" || fail "a get of an absent key hit"
put_s=$(timed "$cache" put record-other "$work/other")
timed "$cache" get record-other "$work/out/other" > /dev/null
[ "$(cat "$work/out/other/data")" = other ] || fail "the get returned other content"
echo "during a long replay, another key's get and put took ${put_s} s"

echo > "$AW_IDLE"
timeout 30 bash -c "while kill -0 ${pids[0]} 2>/dev/null; do sleep 0.05; done" || fail "the replay did not store its result"
wait "${pids[0]}" || fail "the replay failed"
grep -q '^miss ' "$work/long.err" || fail "the replay did not miss"
"$cache" replay "$work/rec" "$work/out/again" 2> "$work/again.err"
grep -q '^hit ' "$work/again.err" || fail "the stored replay did not hit"
echo "a replay that missed stored its result and the next one hit"

for i in $(seq 8); do
  mkdir -p "$work/same$i"
  for f in $(seq 50); do echo "$i" > "$work/same$i/$f"; done
done
same=()
for i in $(seq 8); do "$cache" put record-same "$work/same$i" & same+=($!); done
for p in "${same[@]}"; do wait "$p"; done
entry=$work/store/record-same
[ "$(find "$entry" -type f | wc -l)" = 50 ] || fail "the same-key entry holds $(find "$entry" -type f | wc -l) files"
[ "$(cat "$entry"/* | sort -u | wc -l)" = 1 ] || fail "the same-key entry mixes puts"
[ -z "$(find "$work/store" -mindepth 1 -maxdepth 1 -name '.*' ! -name .lock)" ] || fail "puts left scratch in the store"
echo "eight puts of one key left one whole entry"
echo "cache lock: ok"
