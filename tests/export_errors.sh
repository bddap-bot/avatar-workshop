#!/usr/bin/env bash
# Run with Unity on a display. Pass the extracted SDK Base and Avatars package directories.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
base=$(realpath "$1")
avatars=$(realpath "$2")
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

project() {
    dir=$scratch/$1
    mkdir -p "$dir/Assets" "$dir/Packages"
    cp -R "$root/unity/com.avatarworkshop.exporter" "$dir/Packages/"
    echo '{"dependencies":{"com.unity.test-framework":"1.1.33"}}' > "$dir/Packages/manifest.json"
}

expect_failure() {
    local status=0
    timeout 300 "${UNITY:-Unity}" -batchmode -quit -projectPath "$dir" -executeMethod "$1" \
        -awOut "$dir/avatar.glb" -logFile "$dir/editor.log" || status=$?
    if [[ $status == 0 || $status == 124 || ($1 == MissingShader.Run && $status != 1) || -e "$dir/avatar.glb" ]] ||
        ! grep -aF -- "$2" "$dir/editor.log"; then
        tail -80 "$dir/editor.log" >&2
        exit 1
    fi
    echo "$(basename "$dir") passed (Unity exit $status)"
}

missing_sdk() {
    project missing-sdk
    expect_failure AvatarWorkshop.Exporter.Batch.Run \
        "CS1029: #error: 'Avatar Workshop requires the VRChat Avatars SDK (com.vrchat.avatars 3.7.0 or newer). Install the Base and Avatars packages.'"
}

missing_shader() {
    project missing-shader
    local deps=$dir/Packages
    cp -R "$base" "$deps/com.vrchat.base"
    cp -R "$avatars" "$deps/com.vrchat.avatars"
    local editor=$dir/Packages/com.avatarworkshop.exporter/Editor
    cp "$root"/reference/Editor/{Fixture,WriteDefaults,*Probe}.cs "$editor/"
    cat > "$editor/MissingShader.cs" <<'CS'
using AvatarWorkshop.Reference;
using UnityEditor;
using UnityEngine;

// The fixture shares its partial class with probes that refer to the recording clock.
namespace AvatarWorkshop.Reference { static class Harness { public const int Rate = 60; } }

public static class MissingShader
{
    public static void Run()
    {
        Fixture.Build(Fixture.Kind.Fixture);
        var material = AssetDatabase.LoadAssetAtPath<Material>(Fixture.Dir + "/Skin.mat");
        var serialized = new SerializedObject(material);
        serialized.FindProperty("m_Shader").objectReferenceValue = null;
        serialized.ApplyModifiedPropertiesWithoutUndo();
        AvatarWorkshop.Exporter.Batch.Run();
    }
}
CS
    expect_failure MissingShader.Run \
        '[aw] FAILED System.InvalidOperationException: Missing shader on material Skin. Install its shader package before exporting.'
}

missing_sdk
missing_shader
