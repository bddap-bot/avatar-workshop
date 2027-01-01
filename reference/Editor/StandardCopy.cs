using System;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using VRC.SDK3.Avatars.Components;

namespace AvatarWorkshop.Reference
{
    // Exports the fixture with four two-sided materials: one of a copy of Unity's Standard shader under another name that
    // adds a culling setting, one of that copy with a vertex function of its own, one of it with a pass of no program, one
    // of it drawing its back faces in a pass before.
    // usage: Unity -batchmode -projectPath <project> -executeMethod AvatarWorkshop.Reference.StandardCopy.Run, with
    // AW_OUT naming the output directory, in a project that has the VRChat SDK.
    public static class StandardCopy
    {
        const string Shared = @"
    Properties
    {
        _Color (""Color"", Color) = (1, 1, 1, 1)
        _MainTex (""Albedo"", 2D) = ""white"" {}
        _Cutoff (""Alpha Cutoff"", Range(0, 1)) = 0.5
        _Glossiness (""Smoothness"", Range(0, 1)) = 0.5
        _GlossMapScale (""Smoothness Scale"", Range(0, 1)) = 1
        [Enum(Metallic Alpha, 0, Albedo Alpha, 1)] _SmoothnessTextureChannel (""Smoothness texture channel"", Float) = 0
        [Gamma] _Metallic (""Metallic"", Range(0, 1)) = 0
        _MetallicGlossMap (""Metallic"", 2D) = ""white"" {}
        [ToggleOff] _SpecularHighlights (""Specular Highlights"", Float) = 1
        [ToggleOff] _GlossyReflections (""Glossy Reflections"", Float) = 1
        _BumpScale (""Scale"", Float) = 1
        [Normal] _BumpMap (""Normal Map"", 2D) = ""bump"" {}
        _Parallax (""Height Scale"", Range(0.005, 0.08)) = 0.02
        _ParallaxMap (""Height Map"", 2D) = ""black"" {}
        _OcclusionStrength (""Strength"", Range(0, 1)) = 1
        _OcclusionMap (""Occlusion"", 2D) = ""white"" {}
        _EmissionColor (""Color"", Color) = (0, 0, 0)
        _EmissionMap (""Emission"", 2D) = ""white"" {}
        _DetailMask (""Detail Mask"", 2D) = ""white"" {}
        _DetailAlbedoMap (""Detail Albedo x2"", 2D) = ""grey"" {}
        _DetailNormalMapScale (""Scale"", Float) = 1
        [Normal] _DetailNormalMap (""Normal Map"", 2D) = ""bump"" {}
        [Enum(UV0, 0, UV1, 1)] _UVSec (""UV Set for secondary textures"", Float) = 0
        _Mode (""__mode"", Float) = 0
        _SrcBlend (""__src"", Float) = 1
        _DstBlend (""__dst"", Float) = 0
        _ZWrite (""__zw"", Float) = 1
        [Enum(UnityEngine.Rendering.CullMode)] _Cull (""Cull"", Float) = 2
    }
";

        static string Source(string name, string vertex = "vertBase", string code = "", string pass = "") => $@"Shader ""{name}""
{{{Shared}
    CGINCLUDE
        #define UNITY_SETUP_BRDF_INPUT MetallicSetup
    ENDCG
    SubShader
    {{
        Tags {{ ""RenderType"" = ""Opaque"" }}
        Cull [_Cull]
        {pass}
        Pass
        {{
            Name ""FORWARD""
            Tags {{ ""LightMode"" = ""ForwardBase"" }}
            Blend [_SrcBlend] [_DstBlend]
            ZWrite [_ZWrite]
            CGPROGRAM
            #pragma target 3.0
            #pragma shader_feature_local _NORMALMAP
            #pragma shader_feature_local _ _ALPHATEST_ON _ALPHABLEND_ON _ALPHAPREMULTIPLY_ON
            #pragma shader_feature_fragment _EMISSION
            #pragma multi_compile_fwdbase
            #pragma vertex {vertex}
            #pragma fragment fragBase
            #include ""UnityStandardCoreForward.cginc"" // Unity's own
            {code}
            ENDCG
        }}
    }}
    Fallback ""VertexLit""
}}";

        public static void Run()
        {
            var output = Harness.Env("AW_OUT") ?? throw new Exception("AW_OUT is required");
            try
            {
                Directory.CreateDirectory(output);
                EditorSceneManager.OpenScene(Fixture.Build(Fixture.Kind.Fixture), OpenSceneMode.Single);
                var avatar = UnityEngine.Object.FindObjectsOfType<VRCAvatarDescriptor>(true).Single().gameObject;
                var renderer = avatar.GetComponentsInChildren<Renderer>(true).First();
                renderer.sharedMaterials = renderer.sharedMaterials.Concat(new[]
                {
                    TwoSided("Copy", Source("Reference/Copied Surface")),
                    TwoSided("Swollen", Source("Reference/Swollen Copy", "vert", "VertexOutputForwardBase vert(VertexInput v) { v.vertex.xyz *= 1.1; return vertBase(v); }")),
                    TwoSided("Hulled", Source("Reference/Hulled Copy", pass: "Pass { Cull Front Color [_Color] }")),
                    TwoSided("Twice", Source("Reference/Twice Drawn Copy", pass: @"Pass
        {
            Tags { ""LightMode"" = ""ForwardBase"" }
            Cull Front
            CGPROGRAM
            #pragma vertex vertBase
            #pragma fragment fragBase
            #include ""UnityStandardCoreForward.cginc""
            ENDCG
        }")),
                }).ToArray();
                AvatarWorkshop.Exporter.Exporter.Export(avatar, Path.Combine(output, "avatar.glb"));
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                File.WriteAllText(Path.Combine(output, "error.txt"), e.ToString());
                EditorApplication.Exit(1);
            }
        }

        static Material TwoSided(string name, string source)
        {
            var path = $"{Fixture.Dir}/{name}.shader";
            File.WriteAllText(path, source);
            AssetDatabase.ImportAsset(path);
            var shader = AssetDatabase.LoadAssetAtPath<Shader>(path);
            if (ShaderUtil.ShaderHasError(shader)) throw new Exception($"the fixture's {name} does not compile");
            var material = new Material(shader) { name = name };
            material.SetFloat("_Cull", 0);
            AssetDatabase.CreateAsset(material, $"{Fixture.Dir}/{name}.mat");
            return material;
        }
    }
}
