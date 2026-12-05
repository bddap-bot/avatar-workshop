using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using UniGLTF;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using ColorSpace = UnityEngine.ColorSpace;

namespace AvatarWorkshop.MToonReference
{
    public static class Render
    {
        [Serializable]
        class ViewSpec
        {
            public string name;
            public string frame;
            public float[] camera_direction;
            public float[] light_travels;
        }

        [Serializable]
        class Spec
        {
            public int width;
            public int height;
            public float[] background;
            public float[] ambient;
            public float[] light_color;
            public float light_intensity;
            public float fov_vertical;
            public ViewSpec[] views;
        }

        public static void Setup()
        {
            PlayerSettings.colorSpace = ColorSpace.Linear;
            var names = QualitySettings.names;
            for (var i = 0; i < names.Length; i++)
            {
                QualitySettings.SetQualityLevel(i, false);
                QualitySettings.antiAliasing = 0;
                QualitySettings.shadows = ShadowQuality.Disable;
                QualitySettings.pixelLightCount = 4;
            }
            QualitySettings.SetQualityLevel(names.Length - 1, false);
            AssetDatabase.SaveAssets();
            EditorApplication.Exit(PlayerSettings.colorSpace == ColorSpace.Linear ? 0 : 1);
        }

        public static void Run()
        {
            try
            {
                RunOrThrow();
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                Debug.LogException(e);
                var outDir = Environment.GetEnvironmentVariable("MTR_OUT");
                if (!string.IsNullOrEmpty(outDir))
                {
                    Directory.CreateDirectory(outDir);
                    File.WriteAllText(Path.Combine(outDir, "error.txt"), e.ToString());
                }
                EditorApplication.Exit(1);
            }
        }

        static string Env(string name) =>
            Environment.GetEnvironmentVariable(name) ?? throw new Exception($"{name} is not set");

        static Vector3 ToUnity(float[] v) => new Vector3(-v[0], v[1], v[2]);
        static Vector3 ToAvatar(Vector3 v) => new Vector3(-v.x, v.y, v.z);

        static void RunOrThrow()
        {
            var vrmPath = Env("MTR_VRM");
            var outDir = Env("MTR_OUT");
            var spec = JsonUtility.FromJson<Spec>(File.ReadAllText(Env("MTR_VIEWS")));
            Directory.CreateDirectory(outDir);

            if (QualitySettings.activeColorSpace != ColorSpace.Linear)
                throw new Exception("the project is not in linear colour space");
            if (GraphicsSettings.currentRenderPipeline != null)
                throw new Exception("the project is not on the built-in render pipeline");

            EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            QualitySettings.shadows = ShadowQuality.Disable;
            QualitySettings.antiAliasing = 0;
            QualitySettings.pixelLightCount = 4;

            var ambient = new Color(spec.ambient[0], spec.ambient[1], spec.ambient[2]);
            RenderSettings.skybox = null;
            RenderSettings.fog = false;
            RenderSettings.ambientMode = AmbientMode.Flat;
            RenderSettings.ambientLight = ambient;
            RenderSettings.ambientIntensity = 1;
            var sh = new SphericalHarmonicsL2();
            sh.AddAmbientLight(ambient.linear);
            RenderSettings.ambientProbe = sh;
            RenderSettings.defaultReflectionMode = DefaultReflectionMode.Custom;
            RenderSettings.customReflectionTexture = null;
            RenderSettings.reflectionIntensity = 0;

            var (root, version) = Load(vrmPath);

            var animator = root.GetComponentInChildren<Animator>();
            if (animator == null || !animator.isHuman)
                throw new Exception("the loaded avatar has no humanoid Animator");
            var head = animator.GetBoneTransform(HumanBodyBones.Head);
            var leftArm = animator.GetBoneTransform(HumanBodyBones.LeftUpperArm);
            var rightArm = animator.GetBoneTransform(HumanBodyBones.RightUpperArm);
            var faceForward = Vector3.Cross(rightArm.position - leftArm.position, Vector3.up);
            if (faceForward.z <= 0)
                throw new Exception($"the avatar does not face +Z in Unity (shoulder line cross up = {faceForward})");

            var renderers = root.GetComponentsInChildren<Renderer>().Where(r => r.enabled && r.gameObject.activeInHierarchy).ToArray();
            var bounds = RestBounds(renderers);
            var height = bounds.size.y;

            var materials = renderers.SelectMany(r => r.sharedMaterials).Where(m => m != null).Distinct().ToArray();

            var lightGo = new GameObject("reference light");
            var light = lightGo.AddComponent<Light>();
            light.type = LightType.Directional;
            light.color = new Color(spec.light_color[0], spec.light_color[1], spec.light_color[2]);
            light.intensity = spec.light_intensity;
            light.shadows = LightShadows.None;
            light.renderMode = LightRenderMode.ForcePixel;
            light.bounceIntensity = 0;

            var camGo = new GameObject("reference camera");
            var cam = camGo.AddComponent<Camera>();
            cam.enabled = false;
            cam.renderingPath = RenderingPath.Forward;
            cam.allowHDR = false;
            cam.allowMSAA = false;
            cam.clearFlags = CameraClearFlags.SolidColor;
            cam.fieldOfView = spec.fov_vertical;
            cam.aspect = (float)spec.width / spec.height;
            cam.nearClipPlane = 0.01f;
            cam.farClipPlane = 100f;
            var background = new Color(spec.background[0], spec.background[1], spec.background[2], 1);

            var rt = new RenderTexture(new RenderTextureDescriptor(spec.width, spec.height, RenderTextureFormat.ARGB32, 24)
            {
                sRGB = true,
                msaaSamples = 1,
            });
            rt.antiAliasing = 1;
            rt.Create();
            cam.targetTexture = rt;
            var tanHalf = Mathf.Tan(spec.fov_vertical * 0.5f * Mathf.Deg2Rad);

            var json = new StringBuilder();
            json.Append("{\n");
            Field(json, "source", Path.GetFileName(vrmPath));
            Field(json, "vrm_version", version);
            Field(json, "loader", version == "1.0" ? "Vrm10.LoadPathAsync" : "VRM.VrmUtility.LoadAsync");
            Field(json, "univrm", Env("MTR_UNIVRM"));
            Field(json, "unity", Application.unityVersion);
            Field(json, "graphics_device", SystemInfo.graphicsDeviceVersion);
            Field(json, "color_space", QualitySettings.activeColorSpace.ToString());
            Field(json, "space", "avatar space: +Y up, right-handed, the avatar facing +Z; a point (x, y, z) is (-x, y, z) in Unity");
            Field(json, "mask", "white where the avatar's coverage is at least 0.5, coverage = 1 - (render on white - render on black) in linear light, both renders with the avatar's own materials");
            json.Append($"  \"avatar_height\": {F(height)},\n");
            var amin = ToAvatar(bounds.min); var amax = ToAvatar(bounds.max);
            json.Append($"  \"avatar_bounds\": {{\"min\": {V(Vector3.Min(amin, amax))}, \"max\": {V(Vector3.Max(amin, amax))}}},\n");
            json.Append($"  \"head_bone\": {V(ToAvatar(head.position))},\n");
            json.Append("  \"materials\": [\n");
            json.Append(string.Join(",\n", materials.Select(m => $"    {{\"material\": {S(m.name)}, \"shader\": {S(m.shader.name)}}}")));
            json.Append("\n  ],\n  \"views\": [\n");

            for (var vi = 0; vi < spec.views.Length; vi++)
            {
                var view = spec.views[vi];
                Vector3 target;
                float distance;
                if (view.frame == "body")
                {
                    target = bounds.center;
                    distance = 0.5f * height / 0.9f / tanHalf;
                }
                else if (view.frame == "head")
                {
                    target = head.position + Vector3.up * (0.08f * height);
                    distance = 0.5f * 0.3f * height / tanHalf;
                }
                else throw new Exception($"unknown frame '{view.frame}'");

                var dir = ToUnity(view.camera_direction).normalized;
                camGo.transform.position = target + dir * distance;
                camGo.transform.rotation = Quaternion.LookRotation(-dir, Vector3.up);
                var travels = ToUnity(view.light_travels).normalized;
                lightGo.transform.rotation = Quaternion.LookRotation(travels, Mathf.Abs(travels.y) > 0.99f ? Vector3.forward : Vector3.up);

                var shaded = Capture(cam, rt, background);
                var onBlack = Capture(cam, rt, new Color(0, 0, 0, 1));
                var onWhite = Capture(cam, rt, new Color(1, 1, 1, 1));
                WritePng(Path.Combine(outDir, view.name + ".png"), shaded, spec.width, spec.height, false);
                var mask = new Color32[shaded.Length];
                var covered = 0;
                for (var i = 0; i < mask.Length; i++)
                {
                    float gap = 0;
                    for (var c = 0; c < 3; c++)
                    {
                        var b = Mathf.GammaToLinearSpace(Channel(onBlack[i], c) / 255f);
                        var w = Mathf.GammaToLinearSpace(Channel(onWhite[i], c) / 255f);
                        gap = Mathf.Max(gap, w - b);
                    }
                    var v = (byte)(1 - gap >= 0.5f ? 255 : 0);
                    if (v == 255) covered++;
                    mask[i] = new Color32(v, v, v, 255);
                }
                WritePng(Path.Combine(outDir, view.name + ".mask.png"), mask, spec.width, spec.height, true);

                var up = camGo.transform.up;
                json.Append("    {");
                json.Append($"\"name\": {S(view.name)}, \"frame\": {S(view.frame)}, ");
                json.Append($"\"camera_position\": {V(ToAvatar(camGo.transform.position))}, ");
                json.Append($"\"camera_target\": {V(ToAvatar(target))}, ");
                json.Append($"\"camera_up\": {V(ToAvatar(up))}, ");
                json.Append($"\"camera_distance\": {F(distance)}, ");
                json.Append($"\"fov_vertical\": {F(spec.fov_vertical)}, \"width\": {spec.width}, \"height\": {spec.height}, ");
                json.Append($"\"light_travels\": {V(ToAvatar(lightGo.transform.forward))}, ");
                json.Append($"\"covered_pixels\": {covered}");
                json.Append(vi + 1 < spec.views.Length ? "},\n" : "}\n");
            }
            json.Append("  ],\n");
            var probe = RenderSettings.ambientProbe;
            json.Append($"  \"ambient_probe_l0\": [{F(probe[0, 0])}, {F(probe[1, 0])}, {F(probe[2, 0])}]\n}}\n");
            File.WriteAllText(Path.Combine(outDir, "views.json"), json.ToString());
            File.WriteAllText(Path.Combine(outDir, "done"), "");
        }

        static (GameObject, string) Load(string path)
        {
            bool isVrm1;
            using (var data = new AutoGltfFileParser(path).Parse())
            {
                isVrm1 = data.GLTF.extensionsUsed.Contains("VRMC_vrm");
                if (!isVrm1 && !data.GLTF.extensionsUsed.Contains("VRM"))
                    throw new Exception("the file declares neither VRMC_vrm nor VRM");
            }
            if (isVrm1)
            {
                var task = UniVRM10.Vrm10.LoadPathAsync(path, canLoadVrm0X: false,
                    controlRigGenerationOption: UniVRM10.ControlRigGenerationOption.None,
                    showMeshes: true, awaitCaller: new ImmediateCaller());
                var instance = task.Result ?? throw new Exception("Vrm10.LoadPathAsync returned nothing");
                return (instance.gameObject, "1.0");
            }
            else
            {
                var task = VRM.VrmUtility.LoadAsync(path, awaitCaller: new ImmediateCaller());
                var instance = task.Result ?? throw new Exception("VrmUtility.LoadAsync returned nothing");
                instance.ShowMeshes();
                return (instance.gameObject, "0.x");
            }
        }

        static Bounds RestBounds(Renderer[] renderers)
        {
            var min = Vector3.positiveInfinity;
            var max = Vector3.negativeInfinity;
            var baked = new Mesh();
            foreach (var r in renderers)
            {
                Vector3[] vertices;
                Matrix4x4 toWorld;
                if (r is SkinnedMeshRenderer smr && smr.sharedMesh != null)
                {
                    smr.BakeMesh(baked, true);
                    vertices = baked.vertices;
                    toWorld = Matrix4x4.TRS(smr.transform.position, smr.transform.rotation, Vector3.one);
                }
                else if (r is MeshRenderer && r.TryGetComponent<MeshFilter>(out var mf) && mf.sharedMesh != null)
                {
                    vertices = mf.sharedMesh.vertices;
                    toWorld = r.transform.localToWorldMatrix;
                }
                else continue;
                foreach (var v in vertices)
                {
                    var w = toWorld.MultiplyPoint3x4(v);
                    min = Vector3.Min(min, w);
                    max = Vector3.Max(max, w);
                }
            }
            UnityEngine.Object.DestroyImmediate(baked);
            if (min.x > max.x) throw new Exception("the avatar has no mesh vertices");
            var b = new Bounds();
            b.SetMinMax(min, max);
            return b;
        }

        static Color32[] Capture(Camera cam, RenderTexture rt, Color background)
        {
            cam.backgroundColor = background;
            cam.Render();
            var previous = RenderTexture.active;
            RenderTexture.active = rt;
            var tex = new Texture2D(rt.width, rt.height, TextureFormat.RGBA32, false, false);
            tex.ReadPixels(new Rect(0, 0, rt.width, rt.height), 0, 0, false);
            tex.Apply(false);
            RenderTexture.active = previous;
            var pixels = tex.GetPixels32();
            UnityEngine.Object.DestroyImmediate(tex);
            return pixels;
        }

        static byte Channel(Color32 c, int i) => i == 0 ? c.r : i == 1 ? c.g : c.b;

        static void WritePng(string path, Color32[] pixels, int width, int height, bool linear)
        {
            var tex = new Texture2D(width, height, TextureFormat.RGB24, false, linear);
            tex.SetPixels32(pixels);
            tex.Apply(false);
            File.WriteAllBytes(path, tex.EncodeToPNG());
            UnityEngine.Object.DestroyImmediate(tex);
        }

        static string F(float f) => f.ToString("R", CultureInfo.InvariantCulture);
        static string V(Vector3 v) => $"[{F(v.x)}, {F(v.y)}, {F(v.z)}]";
        static string S(string s) => "\"" + s.Replace("\\", "\\\\").Replace("\"", "\\\"") + "\"";
        static void Field(StringBuilder sb, string key, string value) => sb.Append($"  {S(key)}: {S(value)},\n");
    }
}
