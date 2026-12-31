using System;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using VRC.SDK3.Avatars.Components;

namespace AvatarWorkshop.Reference
{
    // Exports the fixture with two panels before it: one of a tinted shader that draws the grabbed screen and compiles for
    // no API this project's recordings run on, as shaders written for Windows do; one of a texture imported with alpha as
    // transparency, green where opaque and magenta in the source file where clear.
    // usage: Unity -batchmode -projectPath <project> -executeMethod AvatarWorkshop.Reference.Glass.Run, with
    // AW_OUT naming the output directory, in a project that has the VRChat SDK.
    public static class Glass
    {
        const string Source = @"Shader ""Reference/Glass""
{
    Properties { _Color (""Tint"", Color) = (1, 1, 1, 1) _Normal (""Normal"", 2D) = ""bump"" {} }
    SubShader
    {
        Tags { ""Queue"" = ""Transparent"" }
        GrabPass { ""_Behind"" }
        Pass
        {
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma only_renderers d3d11 glcore
            #include ""UnityCG.cginc""
            sampler2D _Behind;
            fixed4 _Color;
            struct v2f { float4 pos : SV_POSITION; float4 at : TEXCOORD0; };
            v2f vert(appdata_base v) { v2f o; o.pos = UnityObjectToClipPos(v.vertex); o.at = ComputeGrabScreenPos(o.pos); return o; }
            fixed4 frag(v2f i) : SV_Target { return tex2Dproj(_Behind, i.at) * _Color; }
            ENDCG
        }
    }
    Fallback ""Diffuse""
}";

        public static void Run()
        {
            var output = Harness.Env("AW_OUT") ?? throw new Exception("AW_OUT is required");
            try
            {
                Directory.CreateDirectory(output);
                EditorSceneManager.OpenScene(Fixture.Build(Fixture.Kind.Fixture), OpenSceneMode.Single);
                var avatar = UnityEngine.Object.FindObjectsOfType<VRCAvatarDescriptor>(true).Single().gameObject;
                File.WriteAllText($"{Fixture.Dir}/Glass.shader", Source);
                AssetDatabase.ImportAsset($"{Fixture.Dir}/Glass.shader");
                Panel(avatar, new Material(AssetDatabase.LoadAssetAtPath<Shader>($"{Fixture.Dir}/Glass.shader")) { name = "Glass" }, 0.4f);
                var edged = $"{Fixture.Dir}/Edged.png";
                Fixture.GeneratedTexture(edged, 16, (x, y) => x < 8 ? Color.green : new Color(1, 0, 1, 0));
                var importer = (TextureImporter)AssetImporter.GetAtPath(edged);
                importer.alphaIsTransparency = true;
                importer.textureCompression = TextureImporterCompression.Uncompressed;
                importer.SaveAndReimport();
                Panel(avatar, new Material(Shader.Find("Unlit/Transparent")) { name = "Edged", mainTexture = AssetDatabase.LoadAssetAtPath<Texture2D>(edged) }, 0.8f);
                AvatarWorkshop.Exporter.Exporter.Export(avatar, Path.Combine(output, "avatar.glb"));
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                File.WriteAllText(Path.Combine(output, "error.txt"), e.ToString());
                EditorApplication.Exit(1);
            }
        }

        static void Panel(GameObject avatar, Material material, float height)
        {
            AssetDatabase.CreateAsset(material, $"{Fixture.Dir}/{material.name}.mat");
            var quad = GameObject.CreatePrimitive(PrimitiveType.Quad);
            UnityEngine.Object.DestroyImmediate(quad.GetComponent<Collider>());
            quad.name = material.name;
            quad.GetComponent<MeshRenderer>().sharedMaterial = material;
            quad.transform.SetParent(avatar.transform, false);
            quad.transform.localPosition = new Vector3(0, height, 0.5f);
            quad.transform.localScale = Vector3.one * 0.3f;
        }
    }
}
