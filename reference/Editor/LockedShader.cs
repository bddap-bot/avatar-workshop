using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using VRC.SDK3.Avatars.Components;

namespace AvatarWorkshop.Reference
{
    // Exports the fixture with one material of a shader written as Poiyomi's lock writes one, and into moves.tsv whether
    // Unity draws that material otherwise once each property, and each texture's tiling and offset, is changed.
    // usage: Unity -batchmode -projectPath <project> -executeMethod AvatarWorkshop.Reference.LockedShader.Run, with
    // AW_OUT naming the output directory, in a project that has the VRChat SDK.
    public static class LockedShader
    {
        const string Tint = @"
            float4 _KeptTint;
            float _RenamedLevel_Part;
            float _Mirrored, _Mirrored_Part;
            float3 tint() { return _KeptTint.rgb * _RenamedLevel_Part * _Mirrored_Part; }
";

        const string Source = @"Shader ""Hidden/Locked/Avatar Workshop/Fixture""
{
    Properties
    {
        _HeldMode (""Held--{on_value_actions:[
            {value:0,actions:[{type:SET_PROPERTY,data:_KeptTint=1}]}
        ]}]}"", Float) = 0
        _HeldTint (""Held"", Color) = (1, 1, 1, 1)
        _KeptTint (""Kept"", Color) = (1, 1, 1, 1)
        _HeldLevel (""Held"", Range(0, 1)) = 0.5
        [DoNotLock] _ExemptLevel (""Exempt"", Range(0, 1)) = 0.5
        _RenamedLevel_Part (""Renamed"", Float) = 0.5
        _Mirrored (""Mirrored"", Float) = 0.5
        _Mirrored_Part (""Mirrored"", Float) = 0.5
        _HeldShift (""Held"", Vector) = (0, 0, 0, 0)
        _HeldMap (""Held tiling"", 2D) = ""white"" {}
        _KeptMap (""Kept tiling"", 2D) = ""white"" {}
        _UnusedMap (""Unused"", 2D) = ""white"" {}
    }
    SubShader
    {
        Pass
        {
            Tags { ""LightMode"" = ""ForwardBase"" }
            Cull Off
            CGPROGRAM
            #pragma vertex vert_img
            #pragma fragment frag
            #include ""UnityCG.cginc""
            #include ""/LockedTint.cginc""
            float4 _HeldTint;
            uniform float _HeldLevel;
            float _ExemptLevel;
            float4 _HeldShift;
            sampler2D _HeldMap;
            float4 _HeldMap_ST;
            sampler2D _KeptMap;
            float4 _KeptMap_ST;
            float4 frag(v2f_img i) : SV_Target
            {
                // _HeldLevel and _HeldTint are constants here.
                float3 c = float4(0.5, 0.25, 1.0, 1.0).rgb * (0.75 /*_HeldLevel*/) + float4(0.0, 0.0, 0.0, 0.0).rgb;
                c += tex2D(_HeldMap, i.uv * float4(1.0, 1.0, 0.0, 0.0).xy + float4(1.0, 1.0, 0.0, 0.0).zw).rgb * 0.25;
                c += tex2D(_KeptMap, TRANSFORM_TEX(i.uv, _KeptMap)).rgb * 0.25;
                return float4(c * 0.5 + tint() + _ExemptLevel * 0.25, 1);
            }
            ENDCG
        }
    }
}
";

        public static void Run()
        {
            var output = Harness.Env("AW_OUT") ?? throw new Exception("AW_OUT is required");
            try
            {
                Directory.CreateDirectory(output);
                EditorSceneManager.OpenScene(Fixture.Build(Fixture.Kind.Fixture), OpenSceneMode.Single);
                File.WriteAllText($"{Fixture.Dir}/LockedTint.cginc", Tint);
                File.WriteAllText($"{Fixture.Dir}/Locked.shader", Source);
                AssetDatabase.Refresh();
                var shader = AssetDatabase.LoadAssetAtPath<Shader>($"{Fixture.Dir}/Locked.shader");
                if (ShaderUtil.ShaderHasError(shader)) throw new Exception("the fixture's locked shader does not compile");
                var material = new Material(shader) { name = "Locked" };
                material.SetColor("_HeldTint", new Color(0.5f, 0.25f, 1));
                material.SetFloat("_HeldLevel", 0.75f);
                foreach (var map in new[] { "_HeldMap", "_KeptMap" }) material.SetTexture(map, Map());
                AssetDatabase.CreateAsset(material, $"{Fixture.Dir}/Locked.mat");
                var avatar = UnityEngine.Object.FindObjectsOfType<VRCAvatarDescriptor>(true).Single().gameObject;
                var renderer = avatar.GetComponentsInChildren<Renderer>(true).First();
                renderer.sharedMaterials = renderer.sharedMaterials.Append(material).ToArray();
                AvatarWorkshop.Exporter.Exporter.Export(avatar, Path.Combine(output, "avatar.glb"));
                File.WriteAllText(Path.Combine(output, "moves.tsv"), Moves(material));
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                File.WriteAllText(Path.Combine(output, "error.txt"), e.ToString());
                EditorApplication.Exit(1);
            }
        }

        static string Moves(Material material)
        {
            var w = new StringBuilder("property\tdrawn otherwise\n");
            var rest = Drawn(material);
            void Row(string name, Action<Material> move)
            {
                var moved = new Material(material);
                move(moved);
                w.Append($"{name}\t{(Drawn(moved).SequenceEqual(rest) ? 0 : 1)}\n");
            }
            var shader = material.shader;
            for (int i = 0; i < shader.GetPropertyCount(); i++)
            {
                var n = shader.GetPropertyName(i);
                switch (shader.GetPropertyType(i))
                {
                    case ShaderPropertyType.Texture:
                        Row(n, m => m.SetTexture(n, Texture2D.blackTexture));
                        Row(n + "_ST", m => { m.SetTextureScale(n, new Vector2(3, 2)); m.SetTextureOffset(n, new Vector2(0.25f, 0.5f)); });
                        break;
                    case ShaderPropertyType.Color: Row(n, m => m.SetColor(n, new Color(0.1f, 0.6f, 0.3f))); break;
                    case ShaderPropertyType.Vector: Row(n, m => m.SetVector(n, new Vector4(0.1f, 0.6f, 0.3f, 0.2f))); break;
                    default: Row(n, m => m.SetFloat(n, 0.125f)); break;
                }
            }
            return w.ToString();
        }

        static IEnumerable<Color32> Drawn(Material material)
        {
            var target = RenderTexture.GetTemporary(32, 32, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.Linear);
            Graphics.Blit(Texture2D.whiteTexture, target, material, 0);
            RenderTexture.active = target;
            var read = new Texture2D(32, 32, TextureFormat.RGBA32, false, true);
            read.ReadPixels(new Rect(0, 0, 32, 32), 0, 0);
            RenderTexture.active = null;
            RenderTexture.ReleaseTemporary(target);
            var pixels = read.GetPixels32();
            UnityEngine.Object.DestroyImmediate(read);
            return pixels;
        }

        static Texture2D Map()
        {
            var path = $"{Fixture.Dir}/LockedMap.png";
            if (!File.Exists(path))
            {
                var map = new Texture2D(8, 8, TextureFormat.RGBA32, false);
                map.SetPixels32(Enumerable.Range(0, 64).Select(i => new Color32((byte)(i % 8 * 32), (byte)(i / 8 * 32), 64, 255)).ToArray());
                File.WriteAllBytes(path, map.EncodeToPNG());
                AssetDatabase.ImportAsset(path);
            }
            return AssetDatabase.LoadAssetAtPath<Texture2D>(path);
        }
    }
}
