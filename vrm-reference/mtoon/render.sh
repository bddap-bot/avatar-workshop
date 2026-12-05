#!/usr/bin/env bash
# usage: render.sh VRM_FILE OUT_DIR
# UNITY names the editor command (default: Unity on PATH), MTR_WORK the scratch dir holding the Unity project,
# MTR_UNIVRM_DIR the UniVRM clone (default: MTR_WORK/univrm, cloned when missing).
# Without DISPLAY it starts a private Xvfb.
set -euo pipefail
univrm_tag=v0.131.4
univrm_sha=efd20f62f1bf0ac3fcc34de1e497324c5197d146
[ $# = 2 ] || { echo "usage: render.sh VRM_FILE OUT_DIR" >&2; exit 2; }
vrm=$(realpath "$1") out=$(realpath -m "$2")
[ -f "$vrm" ] || { echo "no such file: $1" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
work=$(realpath -m "${MTR_WORK:-${XDG_CACHE_HOME:-$HOME/.cache}/avatar-workshop/mtoon-reference}")
read -ra unity <<<"${UNITY:-Unity}"
univrm=$(realpath -m "${MTR_UNIVRM_DIR:-$work/univrm}") project=$work/project
mkdir -p "$work"
exec 9>"$work/.lock"
flock 9

if [ ! -d "$univrm/.git" ]; then
  git clone -q --depth 1 --branch "$univrm_tag" https://github.com/vrm-c/UniVRM "$univrm.partial"
  mv "$univrm.partial" "$univrm"
fi
[ "$(git -C "$univrm" rev-parse HEAD)" = "$univrm_sha" ] ||
  { echo "$univrm is not UniVRM $univrm_tag ($univrm_sha)" >&2; exit 2; }

xvfb=
if [ -z "${DISPLAY:-}" ]; then
  for n in $(shuf -i 300-899); do [ -e /tmp/.X11-unix/X$n ] || break; done
  Xvfb :$n -screen 0 1280x1024x24 -nolisten tcp >/dev/null 2>&1 & xvfb=$!
  for _ in $(seq 50); do [ -e /tmp/.X11-unix/X$n ] && break; sleep 0.2; done
  export DISPLAY=:$n
fi
trap '[ -z "$xvfb" ] || kill "$xvfb" 2>/dev/null || true' EXIT

editor() {
  DBUS_SESSION_BUS_ADDRESS=disabled: "${unity[@]}" -batchmode -projectPath "$project" "$@"
}

mkdir -p "$project/Packages" "$project/Assets"
jq -n --arg u "$univrm/Packages" --arg r "$here/unity" '{dependencies: {
  "com.vrmc.gltf": "file:\($u)/UniGLTF",
  "com.vrmc.univrm": "file:\($u)/VRM",
  "com.vrmc.vrm": "file:\($u)/VRM10",
  "com.avatar-workshop.mtoon-reference": "file:\($r)",
  "com.unity.ugui": "1.0.0",
  "com.unity.modules.animation": "1.0.0",
  "com.unity.modules.audio": "1.0.0",
  "com.unity.modules.imageconversion": "1.0.0",
  "com.unity.modules.imgui": "1.0.0",
  "com.unity.modules.jsonserialize": "1.0.0",
  "com.unity.modules.physics": "1.0.0",
  "com.unity.modules.ui": "1.0.0",
  "com.unity.modules.uielements": "1.0.0"
}}' > "$project/Packages/manifest.json.new"
cmp -s "$project/Packages/manifest.json.new" "$project/Packages/manifest.json" && rm "$project/Packages/manifest.json.new" ||
  { mv "$project/Packages/manifest.json.new" "$project/Packages/manifest.json"; rm -f "$project/.setup"; }
if [ ! -e "$project/.setup" ]; then
  editor -executeMethod AvatarWorkshop.MToonReference.Render.Setup -logFile "$work/setup.log" ||
    { echo "project setup failed; see $work/setup.log" >&2; exit 1; }
  touch "$project/.setup"
fi

rm -rf "$out"; mkdir -p "$out"
set +e
MTR_VRM=$vrm MTR_OUT=$out MTR_VIEWS=$here/views.json MTR_UNIVRM="$univrm_tag $univrm_sha" \
  editor -executeMethod AvatarWorkshop.MToonReference.Render.Run -logFile "$out/unity.log"
code=$?
set -e
[ "$code" = 0 ] && [ -e "$out/done" ] || { echo "render failed ($code); see $out/unity.log" >&2; exit 1; }
rm "$out/done"
