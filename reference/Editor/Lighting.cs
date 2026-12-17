using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;
using Object = UnityEngine.Object;

namespace AvatarWorkshop.Reference
{
    // Reads back what Unity's forward base pass hands a shader drawn at a point: the main light's colour, the ambient
    // probe's coefficients, the reflection cubemap's size and each of its mip levels, decoded, as an equirectangular image
    // (top row up, centre column +Z, longitude turning toward +X); and what Poiyomi reads from a cube it names none of.
    public static class Lighting
    {
        public const string EnvironmentMap = "environment.exr";
        const int EnvironmentWidth = 256, EnvironmentHeight = 128;
        const int Layer = 31;
        static readonly string[] Coefficients = { "unity_SHAr", "unity_SHAg", "unity_SHAb", "unity_SHBr", "unity_SHBg", "unity_SHBb", "unity_SHC" };

        public static Dictionary<string, object> Capture(Vector3 at, string output)
        {
            if (QualitySettings.activeColorSpace != ColorSpace.Linear) throw new Exception("the project draws in gamma space; the lighting record holds linear light");
            var shader = Shader.Find("Hidden/AvatarWorkshop/Lighting") ?? throw new Exception("the lighting capture shader is missing");
            var pixels = Draw(shader, at, 0);
            var cube = pixels[8];
            int width = (int)cube.r, height = (int)cube.g, levels = (int)cube.b;
            if (levels < 1) throw new Exception($"the reflection cubemap reports {levels} mip levels");
            var files = new List<string> { EnvironmentMap };
            Save(pixels, Path.Combine(output, EnvironmentMap));
            for (var lod = 1; lod < levels; lod++)
            {
                var file = $"environment.{lod}.exr";
                Save(Draw(shader, at, lod), Path.Combine(output, file));
                files.Add(file);
            }
            float[] Rgba(int column) { var c = pixels[column]; return new[] { c.r, c.g, c.b, c.a }; }
            var coefficients = new Dictionary<string, object>();
            for (var i = 0; i < Coefficients.Length; i++) coefficients[Coefficients[i]] = Rgba(1 + i);
            var light = pixels[0];
            var unassigned = pixels[9];
            var decoded = pixels[12];
            return new Dictionary<string, object>
            {
                ["light_color"] = new[] { light.r, light.g, light.b },
                ["ambient_sh"] = coefficients,
                ["environment"] = EnvironmentMap,
                ["reflection"] = new Dictionary<string, object> { ["size"] = new[] { width, height }, ["levels"] = files },
                ["unassigned_cube"] = new Dictionary<string, object>
                {
                    ["size"] = new[] { (int)unassigned.r, (int)unassigned.g },
                    ["mip_levels"] = (int)unassigned.b,
                    ["hdr"] = Rgba(10),
                    ["sampled"] = Rgba(11),
                    ["decoded"] = new[] { decoded.r, decoded.g, decoded.b },
                },
            };
        }

        static Color[] Draw(Shader shader, Vector3 at, int lod)
        {
            var rows = EnvironmentHeight + 1;
            var material = new Material(shader);
            material.SetFloat("_Columns", EnvironmentWidth);
            material.SetFloat("_Rows", rows);
            material.SetFloat("_Lod", lod);
            var quad = GameObject.CreatePrimitive(PrimitiveType.Quad);
            Object.DestroyImmediate(quad.GetComponent<Collider>());
            quad.layer = Layer;
            quad.transform.SetPositionAndRotation(at, Quaternion.identity);
            quad.transform.localScale = new Vector3(2, 1, 1);
            quad.GetComponent<MeshRenderer>().sharedMaterial = material;
            var camera = new GameObject("AWLightingCamera").AddComponent<Camera>();
            camera.enabled = false;
            camera.orthographic = true;
            camera.orthographicSize = 0.5f;
            camera.nearClipPlane = 0.5f;
            camera.farClipPlane = 1.5f;
            camera.cullingMask = 1 << Layer;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = Color.clear;
            camera.allowMSAA = false;
            camera.allowHDR = true;
            camera.transform.SetPositionAndRotation(at - Vector3.forward, Quaternion.identity);
            var target = new RenderTexture(EnvironmentWidth, rows, 24, RenderTextureFormat.ARGBFloat, RenderTextureReadWrite.Linear);
            camera.targetTexture = target;
            camera.aspect = 2;
            try
            {
                camera.Render();
                var prev = RenderTexture.active;
                RenderTexture.active = target;
                var read = new Texture2D(EnvironmentWidth, rows, TextureFormat.RGBAFloat, false, true);
                try
                {
                    read.ReadPixels(new Rect(0, 0, EnvironmentWidth, rows), 0, 0);
                    read.Apply();
                    return read.GetPixels();
                }
                finally
                {
                    RenderTexture.active = prev;
                    Object.DestroyImmediate(read);
                }
            }
            finally
            {
                camera.targetTexture = null;
                Object.DestroyImmediate(camera.gameObject);
                Object.DestroyImmediate(quad);
                Object.DestroyImmediate(material);
                target.Release();
                Object.DestroyImmediate(target);
            }
        }

        static void Save(Color[] pixels, string path)
        {
            var environment = new Texture2D(EnvironmentWidth, EnvironmentHeight, TextureFormat.RGBAFloat, false, true);
            var image = new Color[EnvironmentWidth * EnvironmentHeight];
            Array.Copy(pixels, EnvironmentWidth, image, 0, image.Length);
            try
            {
                environment.SetPixels(image);
                environment.Apply();
                File.WriteAllBytes(path, environment.EncodeToEXR(Texture2D.EXRFlags.OutputAsFloat));
            }
            finally
            {
                Object.DestroyImmediate(environment);
            }
        }
    }
}
