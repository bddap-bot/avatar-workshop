using System;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace AvatarWorkshop.Reference
{
    public static class ShaderTime
    {
        // _Time.y as a camera rendering in this frame hands it to its shaders: the camera draws nothing of the scene, only
        // one triangle covering its single pixel, which writes the time and a mark that it drew.
        public static float Read()
        {
            var shader = Shader.Find("Hidden/AvatarWorkshop/ShaderTime") ?? throw new Exception("the shader time capture shader is missing");
            var material = new Material(shader);
            var draw = new CommandBuffer { name = "AWShaderTime" };
            draw.DrawProcedural(Matrix4x4.identity, material, 0, MeshTopology.Triangles, 3);
            var camera = new GameObject("AWShaderTimeCamera").AddComponent<Camera>();
            camera.enabled = false;
            camera.cullingMask = 0;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = Color.clear;
            camera.allowMSAA = false;
            camera.allowHDR = true;
            camera.AddCommandBuffer(CameraEvent.AfterEverything, draw);
            var target = new RenderTexture(1, 1, 0, RenderTextureFormat.ARGBFloat, RenderTextureReadWrite.Linear);
            camera.targetTexture = target;
            var read = new Texture2D(1, 1, TextureFormat.RGBAFloat, false, true);
            var prev = RenderTexture.active;
            try
            {
                camera.Render();
                RenderTexture.active = target;
                read.ReadPixels(new Rect(0, 0, 1, 1), 0, 0);
                read.Apply();
                var c = read.GetPixel(0, 0);
                if (c.g != 1) throw new Exception($"the shader time capture drew nothing: {c}");
                return c.r;
            }
            finally
            {
                RenderTexture.active = prev;
                camera.targetTexture = null;
                Object.DestroyImmediate(camera.gameObject);
                draw.Release();
                Object.DestroyImmediate(material);
                target.Release();
                Object.DestroyImmediate(target);
                Object.DestroyImmediate(read);
            }
        }
    }
}
