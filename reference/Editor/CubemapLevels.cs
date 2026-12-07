using System;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using VRC.SDK3.Avatars.Components;

namespace AvatarWorkshop.Reference
{
    // Exports the fixture with one material naming a cube texture imported with Unity's specular convolution, and
    // writes into levels.tsv that texture's texels at every mip level as Unity holds them: Cubemap.GetPixels on a
    // readable, uncompressed import, a path the exporter cannot take for the textures it meets.
    // usage: Unity -batchmode -projectPath <project> -executeMethod AvatarWorkshop.Reference.CubemapLevels.Run, with
    // AW_OUT naming the output directory, in a project that has the VRChat SDK.
    public static class CubemapLevels
    {
        const int Width = 16;
        static readonly CultureInfo inv = CultureInfo.InvariantCulture;

        public static void Run()
        {
            var output = Harness.Env("AW_OUT") ?? throw new Exception("AW_OUT is required");
            try
            {
                Directory.CreateDirectory(output);
                EditorSceneManager.OpenScene(Fixture.Build(Fixture.Kind.Fixture), OpenSceneMode.Single);
                var cube = Source();
                if (cube.mipmapCount < 2) throw new Exception($"the import holds {cube.mipmapCount} mip level");
                var material = new Material(Shader.Find("Skybox/Cubemap"));
                material.SetTexture("_Tex", cube);
                AssetDatabase.CreateAsset(material, $"{Fixture.Dir}/Reflection.mat");
                var avatar = UnityEngine.Object.FindObjectsOfType<VRCAvatarDescriptor>(true).Single().gameObject;
                var renderer = avatar.GetComponentsInChildren<Renderer>(true).First();
                renderer.sharedMaterials = renderer.sharedMaterials.Append(material).ToArray();
                AvatarWorkshop.Exporter.Exporter.Export(avatar, Path.Combine(output, "avatar.glb"));
                var w = new StringBuilder("level\tface\tx\ty (Cubemap.GetPixels row)\tr\tg\tb\ta\n");
                for (int m = 0; m < cube.mipmapCount; m++)
                    for (int f = 0; f < 6; f++)
                    {
                        var texels = cube.GetPixels((CubemapFace)f, m);
                        int side = Math.Max(1, cube.width >> m);
                        for (int i = 0; i < texels.Length; i++)
                        {
                            var c = texels[i];
                            w.Append($"{m}\t{f}\t{i % side}\t{i / side}\t{F(c.r)}\t{F(c.g)}\t{F(c.b)}\t{F(c.a)}\n");
                        }
                    }
                File.WriteAllText(Path.Combine(output, "levels.tsv"), w.ToString());
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                File.WriteAllText(Path.Combine(output, "error.txt"), e.ToString());
                EditorApplication.Exit(1);
            }
        }

        static string F(float v) => v.ToString("R", inv);

        // A strip of six faces, each a different dim gradient, and one small spot far brighter than 1 on the first,
        // so each convolved level is a visibly different blur of it.
        static Cubemap Source()
        {
            var path = $"{Fixture.Dir}/Reflection.exr";
            var strip = new Texture2D(Width * 6, Width, TextureFormat.RGBAFloat, false, true);
            for (int y = 0; y < Width; y++)
                for (int x = 0; x < Width * 6; x++)
                {
                    int f = x / Width, u = x % Width;
                    var c = new Color(0.05f + 0.04f * f, 0.3f * u / Width, 0.3f * y / Width, 1);
                    if (f == 0 && u >= 6 && u < 9 && y >= 6 && y < 9) c = new Color(24, 18, 6, 1);
                    strip.SetPixel(x, y, c);
                }
            File.WriteAllBytes(path, strip.EncodeToEXR(Texture2D.EXRFlags.OutputAsFloat));
            UnityEngine.Object.DestroyImmediate(strip);
            AssetDatabase.ImportAsset(path);
            var importer = (TextureImporter)AssetImporter.GetAtPath(path);
            importer.textureShape = TextureImporterShape.TextureCube;
            importer.generateCubemap = TextureImporterGenerateCubemap.FullCubemap;
            importer.sRGBTexture = false;
            importer.mipmapEnabled = true;
            importer.isReadable = true;
            importer.textureCompression = TextureImporterCompression.Uncompressed;
            var settings = new TextureImporterSettings();
            importer.ReadTextureSettings(settings);
            settings.cubemapConvolution = TextureImporterCubemapConvolution.Specular;
            importer.SetTextureSettings(settings);
            importer.SaveAndReimport();
            return AssetDatabase.LoadAssetAtPath<Cubemap>(path);
        }
    }
}
