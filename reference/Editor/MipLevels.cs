using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEngine;

namespace AvatarWorkshop.Reference
{
    // Imports two 32-texel images under each mip setting the exporter records, and as a normal map under each filter, and
    // writes, per import, <image>-<setting>.bin: width, height, level count and texture format as little-endian 32-bit
    // integers, then every level's texels as Texture2D.GetPixels32 holds them (RGBA, the first row last), from a
    // readable, uncompressed RGBA32 import. avatar-core/tests/mipmaps.rs and tests/mip_render.gd read them.
    // usage: Unity -batchmode -projectPath <project> -executeMethod AvatarWorkshop.Reference.MipLevels.Run, with
    // AW_OUT naming the output directory.
    public static class MipLevels
    {
        const int Side = 32;
        const string Dir = "Assets/AvatarWorkshopMipLevels";

        struct Setting
        {
            public string name;
            public TextureImporterMipFilter filter;
            public bool srgb, border, normal;
            public int fadeStart, fadeEnd;
        }

        static readonly Setting[] Settings =
        {
            new Setting { name = "kaiser-srgb", filter = TextureImporterMipFilter.KaiserFilter, srgb = true },
            new Setting { name = "kaiser-linear", filter = TextureImporterMipFilter.KaiserFilter },
            new Setting { name = "box-srgb", filter = TextureImporterMipFilter.BoxFilter, srgb = true },
            new Setting { name = "kaiser-srgb-border", filter = TextureImporterMipFilter.KaiserFilter, srgb = true, border = true },
            new Setting { name = "box-linear-border", filter = TextureImporterMipFilter.BoxFilter, border = true },
            new Setting { name = "kaiser-srgb-fade-1-3", filter = TextureImporterMipFilter.KaiserFilter, srgb = true, fadeStart = 1, fadeEnd = 3 },
            new Setting { name = "box-srgb-fade-2-4", filter = TextureImporterMipFilter.BoxFilter, srgb = true, fadeStart = 2, fadeEnd = 4 },
            new Setting { name = "box-normal", filter = TextureImporterMipFilter.BoxFilter, normal = true },
            new Setting { name = "kaiser-normal", filter = TextureImporterMipFilter.KaiserFilter, normal = true },
        };

        public static void Run()
        {
            var output = Harness.Env("AW_OUT") ?? throw new Exception("AW_OUT is required");
            try
            {
                Directory.CreateDirectory(output);
                Directory.CreateDirectory(Dir);
                foreach (var (image, texels) in Images())
                    foreach (var s in Settings)
                    {
                        var path = $"{Dir}/{image}-{s.name}.png";
                        var source = new Texture2D(Side, Side, TextureFormat.RGBA32, false);
                        source.SetPixels32(texels);
                        File.WriteAllBytes(path, source.EncodeToPNG());
                        UnityEngine.Object.DestroyImmediate(source);
                        AssetDatabase.ImportAsset(path);
                        var importer = (TextureImporter)AssetImporter.GetAtPath(path);
                        importer.textureType = s.normal ? TextureImporterType.NormalMap : TextureImporterType.Default;
                        importer.npotScale = TextureImporterNPOTScale.None;
                        importer.alphaIsTransparency = false;
                        importer.isReadable = true;
                        importer.mipmapEnabled = true;
                        importer.mipmapFilter = s.filter;
                        importer.sRGBTexture = s.srgb;
                        importer.borderMipmap = s.border;
                        importer.fadeout = s.fadeEnd > 0;
                        importer.mipmapFadeDistanceStart = s.fadeStart;
                        importer.mipmapFadeDistanceEnd = s.fadeEnd;
                        importer.mipMapsPreserveCoverage = false;
                        var platform = importer.GetDefaultPlatformTextureSettings();
                        platform.format = TextureImporterFormat.RGBA32;
                        platform.textureCompression = TextureImporterCompression.Uncompressed;
                        importer.SetPlatformTextureSettings(platform);
                        importer.SaveAndReimport();
                        var t = AssetDatabase.LoadAssetAtPath<Texture2D>(path);
                        if (t.mipmapCount < 2) throw new Exception($"{path} imports with {t.mipmapCount} mip level");
                        using (var w = new BinaryWriter(File.Create(Path.Combine(output, $"{image}-{s.name}.bin"))))
                        {
                            w.Write(t.width); w.Write(t.height); w.Write(t.mipmapCount); w.Write((int)t.format);
                            for (int m = 0; m < t.mipmapCount; m++)
                                foreach (var c in t.GetPixels32(m)) { w.Write(c.r); w.Write(c.g); w.Write(c.b); w.Write(c.a); }
                        }
                    }
                AssetDatabase.DeleteAsset(Dir);
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                File.WriteAllText(Path.Combine(output, "error.txt"), e.ToString());
                EditorApplication.Exit(1);
            }
        }

        // Texels of every value in every channel, whose filtered levels overshoot 0 and 1 where the Kaiser filter's
        // negative lobes meet a sharp edge; and thin opaque strands on a clear ground, as a cut-out texture draws hair.
        static IEnumerable<(string, Color32[])> Images()
        {
            var noise = new Color32[Side * Side];
            uint h = 2166136261;
            byte Next() { h ^= h << 13; h ^= h >> 17; h ^= h << 5; return (byte)(h >> 24); }
            for (int i = 0; i < noise.Length; i++) noise[i] = new Color32(Next(), Next(), Next(), Next());
            yield return ("noise", noise);
            var strands = new Color32[Side * Side];
            for (int y = 0; y < Side; y++)
                for (int x = 0; x < Side; x++)
                {
                    bool on = (x + (int)(3 * Math.Sin(y / 4.0)) + 64) % 8 < 2;
                    strands[y * Side + x] = new Color32((byte)(180 + x), (byte)(120 + y), 60, (byte)(on ? 255 : 0));
                }
            yield return ("strands", strands);
        }
    }
}
