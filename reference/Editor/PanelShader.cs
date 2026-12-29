using System;
using System.Globalization;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using VRC.SDK3.Avatars.Components;

namespace AvatarWorkshop.Reference
{
    // Exports the fixture with a panel before it, turned away from whoever faces the figure, of Unity's shader for
    // transparent UI, and into drawn.tsv what Unity draws of that shader's half-clear orange over blue.
    // usage: Unity -batchmode -projectPath <project> -executeMethod AvatarWorkshop.Reference.PanelShader.Run, with
    // AW_OUT naming the output directory, in a project that has the VRChat SDK.
    public static class PanelShader
    {
        const string Name = "UI/Unlit/Transparent";
        static readonly Color Orange = new Color(1, 0.5f, 0, 0.5f), Blue = new Color(0, 0, 1, 1);

        public static void Run()
        {
            var output = Harness.Env("AW_OUT") ?? throw new Exception("AW_OUT is required");
            try
            {
                Directory.CreateDirectory(output);
                EditorSceneManager.OpenScene(Fixture.Build(Fixture.Kind.Fixture), OpenSceneMode.Single);
                // A solid white square in one corner tells which way round the panel is drawn.
                var map = Fixture.GeneratedTexture($"{Fixture.Dir}/Panel.png", 16, (x, y) => x < 6 && y >= 10 ? Color.white : Orange);
                var material = new Material(Shader.Find(Name)) { name = "Panel", mainTexture = map };
                AssetDatabase.CreateAsset(material, $"{Fixture.Dir}/Panel.mat");
                var avatar = UnityEngine.Object.FindObjectsOfType<VRCAvatarDescriptor>(true).Single().gameObject;
                var panel = Quad(material);
                panel.name = "Panel";
                panel.transform.SetParent(avatar.transform, false);
                panel.transform.localPosition = new Vector3(0, 1.1f, 0.5f);
                panel.transform.localScale = new Vector3(0.7f, 0.7f, 1);
                AvatarWorkshop.Exporter.Exporter.Export(avatar, Path.Combine(output, "avatar.glb"));
                EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
                File.WriteAllText(Path.Combine(output, "drawn.tsv"), Drawn());
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                File.WriteAllText(Path.Combine(output, "error.txt"), e.ToString());
                EditorApplication.Exit(1);
            }
        }

        static GameObject Quad(Material material)
        {
            var quad = GameObject.CreatePrimitive(PrimitiveType.Quad);
            UnityEngine.Object.DestroyImmediate(quad.GetComponent<Collider>());
            quad.GetComponent<MeshRenderer>().sharedMaterial = material;
            return quad;
        }

        static string Drawn()
        {
            var camera = new GameObject("Camera").AddComponent<Camera>();
            camera.orthographic = true;
            camera.orthographicSize = 0.25f;
            camera.transform.position = new Vector3(0, 0, -2);
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.targetTexture = new RenderTexture(8, 8, 24, RenderTextureFormat.ARGBFloat, RenderTextureReadWrite.Linear);
            // Of only 0s and 1s, and the texture linear, so the project's colour space changes neither.
            camera.backgroundColor = Blue;
            var orange = new Texture2D(1, 1, TextureFormat.RGBAFloat, false, true);
            orange.SetPixel(0, 0, Orange);
            orange.Apply();
            var material = new Material(Shader.Find(Name)) { mainTexture = orange };
            var panel = Quad(material);
            var rows = "case\tr\tg\tb\n";
            void Row(string name)
            {
                camera.Render();
                RenderTexture.active = camera.targetTexture;
                var read = new Texture2D(8, 8, TextureFormat.RGBAFloat, false, true);
                read.ReadPixels(new Rect(0, 0, 8, 8), 0, 0);
                var c = read.GetPixel(4, 4);
                RenderTexture.active = null;
                UnityEngine.Object.DestroyImmediate(read);
                rows += string.Join("\t", new[] { name }.Concat(new[] { c.r, c.g, c.b }.Select(v => v.ToString("0.####", CultureInfo.InvariantCulture)))) + "\n";
            }
            Row("facing the camera");
            panel.transform.rotation = Quaternion.Euler(0, 180, 0);
            Row("facing away");
            var later = Quad(new Material(material) { renderQueue = material.renderQueue + 1 });
            later.transform.position = new Vector3(0, 0, 1);
            Row("another farther, drawn later");
            UnityEngine.Object.DestroyImmediate(later);
            var solid = Quad(new Material(Shader.Find("Unlit/Texture")) { mainTexture = Texture2D.blackTexture });
            solid.transform.position = new Vector3(0, 0, -1);
            Row("an opaque black nearer");
            return rows;
        }
    }
}
