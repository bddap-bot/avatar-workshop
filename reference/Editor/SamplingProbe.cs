using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace AvatarWorkshop.Reference
{
    // The texture sampling probe (README). Each texture's mip levels fade from white toward grey, so a pixel's value
    // names the level it shows, or the blend of two.
    public static partial class Fixture
    {
        public static readonly (string name, FilterMode mode, float x)[] SamplingFilters =
            { ("Point", FilterMode.Point, -0.36f), ("Bilinear", FilterMode.Bilinear, 0), ("Trilinear", FilterMode.Trilinear, 0.36f) };
        public static readonly (int level, float facingY, float grazingY)[] SamplingAnisotropy = { (0, 1.72f, 1.40f), (1, 1.08f, 0.76f), (16, 0.44f, 0.12f) };
        public const int SamplingSide = 256;
        public const float SamplingSize = 0.24f, SamplingGrazingLength = 0.9f, SamplingGrazingDegrees = 80, SamplingZ = 0.6f;
        // Repeats along the grazing quad's length, so its texels shrink to many per pixel along one axis only. It turns
        // about the vertical, so the camera's height does not change how steeply it sees it.
        public const float SamplingGrazingRepeat = 12;

        public static string SamplingSurface(string filter, int anisotropy, bool grazing) => $"Sampling{filter}Aniso{anisotropy}{(grazing ? "Grazing" : "Facing")}";

        static void SamplingSurfaces(Transform root)
        {
            QualitySettings.anisotropicFiltering = AnisotropicFiltering.ForceEnable;
            var group = new GameObject("Sampling").transform;
            group.SetParent(root, false);
            var facing = SamplingQuad("SamplingFacing", SamplingSize, 1);
            var grazingQuad = SamplingQuad("SamplingGrazing", SamplingGrazingLength, SamplingGrazingRepeat);
            foreach (var (filter, mode, x) in SamplingFilters)
                foreach (var (level, facingY, grazingY) in SamplingAnisotropy)
                {
                    var texture = SamplingTexture($"{Dir}/Sampling{filter}Aniso{level}.png", mode, level);
                    foreach (var grazing in new[] { false, true })
                    {
                        var name = SamplingSurface(filter, level, grazing);
                        var m = new Material(Shader.Find("Particles/Standard Unlit")) { name = name, mainTexture = texture, color = UnityEngine.Color.white };
                        m.SetFloat("_Cull", 0);
                        AssetDatabase.CreateAsset(m, $"{Dir}/{name}.mat");
                        var go = new GameObject(name);
                        go.transform.SetParent(group, false);
                        go.transform.localPosition = new Vector3(x, grazing ? grazingY : facingY, SamplingZ);
                        go.transform.localRotation = grazing ? Quaternion.Euler(0, SamplingGrazingDegrees, 0) : Quaternion.identity;
                        go.AddComponent<MeshFilter>().sharedMesh = grazing ? grazingQuad : facing;
                        go.AddComponent<MeshRenderer>().sharedMaterial = m;
                    }
                }
        }

        // White vertex colours, as a particle shader multiplies them in.
        static Mesh SamplingQuad(string name, float width, float repeat)
        {
            float w = width / 2, h = SamplingSize / 2;
            var mesh = new Mesh
            {
                name = name,
                vertices = new[] { new Vector3(-w, -h, 0), new Vector3(-w, h, 0), new Vector3(w, h, 0), new Vector3(w, -h, 0) },
                uv = new[] { new Vector2(0, 0), new Vector2(0, 1), new Vector2(repeat, 1), new Vector2(repeat, 0) },
                colors = Enumerable.Repeat(UnityEngine.Color.white, 4).ToArray(),
                normals = Enumerable.Repeat(Vector3.back, 4).ToArray(),
                triangles = new[] { 0, 1, 2, 0, 2, 3 },
            };
            mesh.RecalculateBounds();
            AssetDatabase.CreateAsset(mesh, $"{Dir}/{name}.asset");
            return mesh;
        }

        static Texture2D SamplingTexture(string path, FilterMode mode, int anisotropy)
        {
            var source = new Texture2D(SamplingSide, SamplingSide, TextureFormat.RGBA32, false);
            source.SetPixels32(Enumerable.Repeat(new Color32(255, 255, 255, 255), SamplingSide * SamplingSide).ToArray());
            File.WriteAllBytes(path, source.EncodeToPNG());
            Object.DestroyImmediate(source);
            AssetDatabase.ImportAsset(path);
            var importer = (TextureImporter)AssetImporter.GetAtPath(path);
            importer.textureType = TextureImporterType.Default;
            importer.npotScale = TextureImporterNPOTScale.None;
            importer.isReadable = true;
            importer.mipmapEnabled = true;
            importer.mipmapFilter = TextureImporterMipFilter.BoxFilter;
            importer.sRGBTexture = true;
            importer.fadeout = true;
            importer.mipmapFadeDistanceStart = 0;
            importer.mipmapFadeDistanceEnd = SamplingLevels - 1;
            importer.filterMode = mode;
            importer.anisoLevel = anisotropy;
            importer.wrapMode = TextureWrapMode.Repeat;
            var platform = importer.GetDefaultPlatformTextureSettings();
            platform.format = TextureImporterFormat.RGBA32;
            platform.textureCompression = TextureImporterCompression.Uncompressed;
            importer.SetPlatformTextureSettings(platform);
            importer.SaveAndReimport();
            var t = AssetDatabase.LoadAssetAtPath<Texture2D>(path);
            if (t.mipmapCount != SamplingLevels) throw new System.Exception($"{path} imports with {t.mipmapCount} mip levels, not {SamplingLevels}");
            return t;
        }

        public static int SamplingLevels => (int)System.Math.Log(SamplingSide, 2) + 1;

        // Levels as RGBA, 0-255, each level's first texel.
        public static Dictionary<string, object> SamplingRecord(GameObject root)
        {
            var surfaces = new List<object>();
            var group = root.transform.Find("Sampling") ?? throw new System.Exception("the sampling probe has no Sampling group");
            foreach (var r in group.GetComponentsInChildren<MeshRenderer>(true).OrderBy(r => r.name, System.StringComparer.Ordinal))
            {
                var t = (Texture2D)r.sharedMaterial.mainTexture;
                var levels = Enumerable.Range(0, t.mipmapCount).Select(m => { var c = t.GetPixels32(m)[0]; return new[] { (int)c.r, c.g, c.b, c.a }; }).ToList();
                surfaces.Add(new Dictionary<string, object>
                {
                    ["material"] = r.sharedMaterial.name,
                    ["filter"] = t.filterMode.ToString(),
                    ["aniso_level"] = t.anisoLevel,
                    ["grazing"] = r.name.EndsWith("Grazing"),
                    ["levels"] = levels,
                });
            }
            if (surfaces.Count != 2 * SamplingFilters.Length * SamplingAnisotropy.Length)
                throw new System.Exception($"the sampling probe draws {surfaces.Count} surfaces");
            return new Dictionary<string, object>
            {
                ["anisotropic_filtering"] = QualitySettings.anisotropicFiltering.ToString(),
                ["surfaces"] = surfaces,
            };
        }
    }
}
