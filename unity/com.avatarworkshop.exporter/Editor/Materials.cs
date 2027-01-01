using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Experimental.Rendering;

namespace AvatarWorkshop.Exporter
{
    sealed partial class Export
    {
        readonly Dictionary<Material, int> materialIndex = new Dictionary<Material, int>();
        readonly List<object> materialRecords = new List<object>();
        int? missingMaterial;
        readonly Dictionary<Texture2D, int> textureIndex = new Dictionary<Texture2D, int>();
        readonly List<object> srgbImages = new List<object>();
        readonly Dictionary<int, Obj> imageMipmaps = new Dictionary<int, Obj>();
        readonly List<object> textureAnisoLevels = new List<object>();

        int Material(Material m)
        {
            if (m == null)
            {
                if (missingMaterial == null)
                {
                    Drop("empty material slot");
                    missingMaterial = AddMaterial(new Obj { { "name", "missing" } }, new Obj
                    {
                        { "shader", "unknown" }, { "shaderName", "" }, { "properties", new Obj() }, { "declared", new Obj() }, { "keywords", new object[0] },
                        { "renderQueue", 2000 }, { "cull", "back" }, { "depthWrite", true }, { "depthTest", "lessEqual" },
                    });
                }
                return missingMaterial.Value;
            }
            if (materialIndex.TryGetValue(m, out int i)) return i;
            var (record, fallback) = MaterialRecord(m);
            i = AddMaterial(fallback, record);
            materialIndex[m] = i;
            return i;
        }

        int AddMaterial(Obj fallback, Obj record)
        {
            gltf.Materials.Add(fallback);
            materialRecords.Add(record);
            return gltf.Materials.Count - 1;
        }

        static string Family(Shader drawn)
        {
            var shader = drawn.name;
            var s = shader.ToLowerInvariant();
            if (s.Contains("poiyomi")) return "poiyomi";
            if (s.Contains("liltoon")) return "liltoon";
            if (s.StartsWith("vrchat/mobile/")) return "vrchat-mobile";
            if (s.Contains("mtoon")) return "mtoon";
            if (shader == "Standard" || shader == "Standard (Specular setup)" || CopiesStandard(drawn)) return "standard";
            if (shader.StartsWith("Particles/") || shader.StartsWith("Legacy Shaders/Particles/") || shader.StartsWith("Mobile/Particles/")) return "particles";
            return "unknown";
        }

        static readonly Regex Comment = new Regex(@"//[^\n]*|/\*.*?\*/", RegexOptions.Singleline);
        static readonly Regex Program = new Regex(@"\b(?:CG|HLSL)(PROGRAM|INCLUDE)\b(.*?)\bEND(?:CG|HLSL)\b", RegexOptions.Singleline);
        static readonly Regex Pass = new Regex(@"\b(?:Pass\s*\{|UsePass\b)", RegexOptions.IgnoreCase);
        static readonly Regex StandardLine = new Regex(@"^\s*(?:#pragma\b.*|#include\s+""(UnityStandard(?:CoreForward|Core|Shadow|Meta)\.cginc)""|#define\s+UNITY_SETUP_BRDF_INPUT\s+MetallicSetup)?\s*$");
        static readonly Regex StandardSetup = new Regex(@"^\s*#define\b", RegexOptions.Multiline);
        static readonly Regex StandardPass = new Regex(@"^\s*#pragma\s+fragment\s+fragBase\s*$", RegexOptions.Multiline);
        static readonly Regex SubShader = new Regex(@"\bSubShader\b", RegexOptions.IgnoreCase);

        // Whether a shader under another name draws by the code of Unity's Standard shader and none of its own.
        static bool CopiesStandard(Shader shader)
        {
            var path = AssetDatabase.GetAssetPath(shader);
            if (!File.Exists(path)) return false;
            var source = Comment.Replace(File.ReadAllText(path), " ");
            var programs = Program.Matches(source).Cast<Match>().ToList();
            // A pass without a program draws by ShaderLab's own commands or another shader's.
            if (Pass.Matches(source).Count != programs.Count(m => m.Groups[1].Value == "PROGRAM")) return false;
            var code = string.Join("\n", programs.Select(m => m.Groups[2].Value)).Replace("\r", "");
            // Standard draws its surface once.
            if (StandardPass.Matches(code).Count != SubShader.Matches(source).Count || !StandardSetup.IsMatch(code)) return false;
            // An include of Unity's name beside the shader is compiled in place of Unity's.
            return code.Split('\n').Select(line => StandardLine.Match(line)).All(line => line.Success
                && !(line.Groups[1].Success && File.Exists(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(path), line.Groups[1].Value))));
        }

        (Obj record, Obj fallback) MaterialRecord(Material m)
        {
            var shader = m.shader;
            var shaderName = shader != null ? shader.name : "";
            if (shader == null || shaderName == "Hidden/InternalErrorShader")
                throw new InvalidOperationException($"Missing shader on material {m.name}. Install its shader package before exporting.");
            var family = Family(shader);
            Shaders.Add($"{shaderName} ({family})");
            if (family == "unknown") Drop("unknown shader " + shaderName);
            var saved = new SerializedObject(m).FindProperty("m_SavedProperties");
            var found = new Dictionary<string, List<(ShaderPropertyType[] types, Obj value)>>();
            void Add(string name, ShaderPropertyType[] types, Obj value)
            {
                if (!found.TryGetValue(name, out var list)) found[name] = list = new List<(ShaderPropertyType[], Obj)>();
                list.Add((types, value));
            }
            foreach (var (name, value) in Pairs(saved, "m_Floats"))
                Add(name, new[] { ShaderPropertyType.Float, ShaderPropertyType.Range }, new Obj { { "float", value.floatValue } });
            foreach (var (name, value) in Pairs(saved, "m_Ints"))
                Add(name, new[] { ShaderPropertyType.Int }, new Obj { { "int", value.intValue } });
            foreach (var (name, value) in Pairs(saved, "m_Colors"))
            {
                var c = value.colorValue;
                bool vector = shader != null && shader.FindPropertyIndex(name) is int pi && pi >= 0 && shader.GetPropertyType(pi) == ShaderPropertyType.Vector;
                Add(name, new[] { ShaderPropertyType.Color, ShaderPropertyType.Vector }, new Obj { { vector ? "vector" : "color", new[] { c.r, c.g, c.b, c.a } } });
            }
            foreach (var (name, value) in Pairs(saved, "m_TexEnvs"))
            {
                var tex = value.FindPropertyRelative("m_Texture").objectReferenceValue as Texture;
                var scale = value.FindPropertyRelative("m_Scale").vector2Value;
                var offset = value.FindPropertyRelative("m_Offset").vector2Value;
                var tp = new Obj();
                MaterialTexture(tp, tex);
                tp.Add("tiling", new[] { scale.x, scale.y });
                tp.Add("offset", new[] { offset.x, offset.y });
                Add(name, new[] { ShaderPropertyType.Texture }, new Obj { { "texture", tp } });
            }
            var props = new SortedDictionary<string, object>(StringComparer.Ordinal);
            foreach (var kv in found)
            {
                var kept = kv.Value[kv.Value.Count - 1];
                if (kv.Value.Count > 1)
                {
                    Drop("material property saved under several types, kept the one the shader declares");
                    if (shader.FindPropertyIndex(kv.Key) is int declared && declared >= 0)
                        foreach (var c in kv.Value) if (Array.IndexOf(c.types, shader.GetPropertyType(declared)) >= 0) kept = c;
                }
                props[kv.Key] = kept.value;
            }
            var properties = new Obj();
            foreach (var kv in props) properties.Add(kv.Key, kv.Value);

            var state = RenderState(m);
            var record = new Obj { { "shader", family }, { "shaderName", shaderName } };
            if (ShaderVersion(shader, m) is string version) record.Add("version", version);
            record.Add("properties", properties);
            var resolved = new SortedDictionary<string, object>(StringComparer.Ordinal);
            for (int i = 0; i < shader.GetPropertyCount(); i++)
            {
                var n = shader.GetPropertyName(i);
                if (resolved.ContainsKey(n)) continue;
                var type = shader.GetPropertyType(i);
                bool savedAsDeclared = found.TryGetValue(n, out var savedAs) && savedAs.Any(entry => Array.IndexOf(entry.types, type) >= 0);
                resolved.Add(n, savedAsDeclared ? props[n] : Resolved(m, shader, i));
            }
            var declaredValues = new Obj();
            foreach (var kv in resolved) declaredValues.Add(kv.Key, kv.Value);
            record.Add("declared", declaredValues);
            if (shaderName.StartsWith("Hidden/Locked/", StringComparison.Ordinal)) record.Add("live", Live(shader));
            record.Add("keywords", m.shaderKeywords.OrderBy(k => k, StringComparer.Ordinal).ToArray());
            record.Add("renderQueue", m.renderQueue);
            record.Add("cull", state.cull);
            if (state.blend != null) record.Add("blend", state.blend);
            record.Add("depthWrite", state.zwrite);
            record.Add("depthTest", state.ztest);

            var fallback = new Obj { { "name", m.name } };
            var pbr = new Obj();
            if (m.HasProperty("_Color"))
            {
                var c = m.GetColor("_Color");
                pbr.Add("baseColorFactor", new[] { Mathf.Clamp01(c.r), Mathf.Clamp01(c.g), Mathf.Clamp01(c.b), Mathf.Clamp01(c.a) });
            }
            if (m.HasProperty("_MainTex") && m.GetTexture("_MainTex") is Texture2D main) pbr.Add("baseColorTexture", new Obj { { "index", Texture(main) } });
            pbr.Add("metallicFactor", 0f);
            fallback.Add("pbrMetallicRoughness", pbr);
            if (state.cull == "off") fallback.Add("doubleSided", true);
            // What a shader that grabs the screen draws is the scene behind it, bent or tinted.
            bool clear = family == "unknown" && GrabsScreen(shader) && !Painted(m);
            if (clear)
            {
                pbr["baseColorFactor"] = new[] { 0f, 0f, 0f, 0f };
                fallback.Add("extras", new Obj { { "clear", true } });
            }
            if (state.blend != null || clear) fallback.Add("alphaMode", "BLEND");
            return (record, fallback);
        }

        static readonly Regex Unread = new Regex(@"//[^\n]*|/\*.*?\*/|""[^""]*""", RegexOptions.Singleline);
        static readonly Regex Uniform = new Regex(@"\b(?:float|half|fixed|int|uint|bool)[234]?\s+_\w+(?:\s*,\s*_\w+)*\s*;");
        static readonly Regex Include = new Regex(@"^\s*#include(?:_with_pragmas)?\s*""([^""\n]+)""", RegexOptions.Multiline);
        static readonly Regex TilingMacro = new Regex(@"\bTRANSFORM_TEX\s*\([^;]*?,\s*(_\w+)\s*\)");
        static readonly Regex PropertyBlock = new Regex(@"\bProperties\s*\{");

        // The properties a locked shader still reads from its material, and the `_ST` of each texture whose tiling and offset
        // it reads: a lock writes every other's value into the code, but leaves its declarations standing.
        List<string> Live(Shader shader)
        {
            var path = AssetDatabase.GetAssetPath(shader);
            if (!File.Exists(path)) throw new InvalidOperationException($"Locked shader {shader.name} has no source file to tell its constants by. Lock its materials again before exporting.");
            var code = Uniform.Replace(Code(path, new HashSet<string>()), " ");
            var read = new HashSet<string>(Regex.Matches(code, @"\b_\w+").Cast<Match>().Select(m => m.Value));
            read.UnionWith(TilingMacro.Matches(code).Cast<Match>().Select(m => m.Groups[1].Value + "_ST"));
            return Enumerable.Range(0, shader.GetPropertyCount())
                .SelectMany(i => shader.GetPropertyType(i) == ShaderPropertyType.Texture ? new[] { shader.GetPropertyName(i), shader.GetPropertyName(i) + "_ST" } : new[] { shader.GetPropertyName(i) })
                .Where(read.Contains).Distinct().OrderBy(n => n, StringComparer.Ordinal).ToList();
        }

        // A shader file's code and that of the project's files it includes, without comments, strings and property block.
        static string Code(string path, HashSet<string> seen)
        {
            if (!seen.Add(System.IO.Path.GetFullPath(path))) return "";
            var text = File.ReadAllText(path);
            var code = Unread.Replace(text, " ");
            if (PropertyBlock.Match(code) is Match block && block.Success)
            {
                int end = block.Index + block.Length;
                for (int depth = 1; depth > 0 && end < code.Length; end++) depth += code[end] == '{' ? 1 : code[end] == '}' ? -1 : 0;
                code = code.Remove(block.Index, end - block.Index);
            }
            foreach (Match m in Include.Matches(text))
            {
                var named = m.Groups[1].Value;
                // The locker copies an include beside the shader and names it with a leading slash.
                var beside = System.IO.Path.Combine(System.IO.Path.GetDirectoryName(path), named.TrimStart('/'));
                var file = File.Exists(beside) ? beside : named;
                if (File.Exists(file)) code += "\n" + Code(file, seen);
            }
            return code;
        }

        Obj Resolved(Material m, Shader shader, int i)
        {
            var n = shader.GetPropertyName(i);
            switch (shader.GetPropertyType(i))
            {
                case ShaderPropertyType.Int: return new Obj { { "int", m.GetInteger(n) } };
                case ShaderPropertyType.Color: var c = m.GetColor(n); return new Obj { { "color", new[] { c.r, c.g, c.b, c.a } } };
                case ShaderPropertyType.Vector: var v = m.GetVector(n); return new Obj { { "vector", new[] { v.x, v.y, v.z, v.w } } };
                case ShaderPropertyType.Texture:
                    var tp = new Obj();
                    var tex = m.GetTexture(n);
                    MaterialTexture(tp, tex);
                    var scale = m.GetTextureScale(n);
                    var offset = m.GetTextureOffset(n);
                    tp.Add("tiling", new[] { scale.x, scale.y });
                    tp.Add("offset", new[] { offset.x, offset.y });
                    return new Obj { { "texture", tp } };
                default: return new Obj { { "float", m.GetFloat(n) } };
            }
        }

        static IEnumerable<(string, SerializedProperty)> Pairs(SerializedProperty saved, string list)
        {
            var array = saved?.FindPropertyRelative(list);
            if (array == null) yield break;
            for (int i = 0; i < array.arraySize; i++)
            {
                var e = array.GetArrayElementAtIndex(i);
                yield return (e.FindPropertyRelative("first").stringValue, e.FindPropertyRelative("second"));
            }
        }

        static readonly Regex VersionNumber = new Regex(@"\d+\.\d+(\.\d+)?");

        static string ShaderVersion(Shader shader, Material m)
        {
            if (shader == null) return null;
            int i = shader.FindPropertyIndex("shader_master_label");
            if (i >= 0 && VersionNumber.Match(shader.GetPropertyDescription(i)) is Match match && match.Success) return match.Value;
            if (m.HasProperty("_lilToonVersion")) return ((int)m.GetFloat("_lilToonVersion")).ToString();
            return null;
        }

        sealed class State
        {
            public string cull = "back", ztest = "lessEqual";
            public bool zwrite = true;
            public Obj blend;
        }

        static readonly string[] BlendFactors = { "zero", "one", "dstColor", "srcColor", "oneMinusDstColor", "srcAlpha", "oneMinusSrcColor", "dstAlpha", "oneMinusDstAlpha", "srcAlphaSaturate", "oneMinusSrcAlpha" };
        static readonly string[] BlendOps = { "add", "subtract", "reverseSubtract", "min", "max" };
        static readonly string[] Compare = { "always", "never", "less", "equal", "lessEqual", "greater", "notEqual", "greaterEqual", "always" };

        // The state of the pass that draws the material, as Unity parsed it from the shader (subshader-level
        // state included), each value bound to a property read as the material holds it.
        State RenderState(Material m)
        {
            var state = new State();
            var pass = ParsedPass(m.shader);
            if (pass == null)
            {
                Drop("render state of shader " + m.shader.name + " not readable");
                return state;
            }
            int Value(string field, int unread)
            {
                var p = pass.FindPropertyRelative("m_State." + field);
                var val = p?.FindPropertyRelative("val");
                if (val == null) { Drop("render state field " + field + " not readable"); return unread; }
                var name = p.FindPropertyRelative("name")?.stringValue;
                if (string.IsNullOrEmpty(name) || name == "<noninit>") return (int)val.floatValue;
                int declared = m.shader.FindPropertyIndex(name);
                // Unity takes what the shader does not declare from the global of that name, whatever the material saved.
                if (declared < 0) return (int)Shader.GetGlobalFloat(name);
                return m.shader.GetPropertyType(declared) == ShaderPropertyType.Int ? m.GetInteger(name) : (int)m.GetFloat(name);
            }
            int Ranged(string field, int unread, int max)
            {
                int v = Value(field, unread);
                if (v >= 0 && v <= max) return v;
                Drop("render state " + field + " out of range");
                return unread;
            }
            if (Value("rtBlend0.colMask", 15) != 15) Drop("colour write mask");
            if (Value("offsetFactor", 0) != 0 || Value("offsetUnits", 0) != 0) Drop("depth offset");
            if (Value("alphaToMask", 0) != 0) Drop("alpha to coverage");
            if (Value("stencilOp.comp", 8) != 8 || Value("stencilOp.pass", 0) != 0 || Value("stencilOpFront.comp", 8) != 8 || Value("stencilOpFront.pass", 0) != 0
                || Value("stencilOpBack.comp", 8) != 8 || Value("stencilOpBack.pass", 0) != 0) Drop("stencil");
            state.cull = new[] { "off", "front", "back" }[Ranged("culling", 2, 2)];
            state.zwrite = Value("zWrite", 1) != 0;
            state.ztest = Compare[Ranged("zTest", 4, 8)];
            string Factor(string field, int unread) => BlendFactors[Ranged("rtBlend0." + field, unread, 10)];
            string Op(string field)
            {
                int v = Value("rtBlend0." + field, 0);
                if (v > 4) Drop("logical or advanced blend op");
                else if (v < 0) Drop("render state rtBlend0." + field + " out of range");
                return BlendOps[v >= 0 && v <= 4 ? v : 0];
            }
            var b = new Obj
            {
                { "srcColor", Factor("srcBlend", 1) }, { "dstColor", Factor("destBlend", 0) }, { "srcAlpha", Factor("srcBlendAlpha", 1) }, { "dstAlpha", Factor("destBlendAlpha", 0) },
                { "colorOp", Op("blendOp") }, { "alphaOp", Op("blendOpAlpha") },
            };
            bool opaque = b.All(kv => kv.Key.StartsWith("src") ? (string)kv.Value == "one" : kv.Key.StartsWith("dst") ? (string)kv.Value == "zero" : (string)kv.Value == "add");
            if (!opaque) state.blend = b;
            return state;
        }

        static SerializedProperty ParsedPass(Shader shader)
        {
            if (shader == null) return null;
            var data = ShaderUtil.GetShaderData(shader);
            int sub = data != null ? data.ActiveSubshaderIndex : -1;
            var subshader = sub >= 0 ? data.ActiveSubshader : null;
            if (subshader == null || subshader.PassCount == 0) return null;
            var form = new SerializedObject(shader).FindProperty("m_ParsedForm");
            // The subshaders past a shader's own are its fallback's.
            if (sub >= data.SerializedSubshaderCount) return form?.FindPropertyRelative("m_FallbackName")?.stringValue is string fallback ? ParsedPass(Shader.Find(fallback)) : null;
            var parsed = form?.FindPropertyRelative($"m_SubShaders.Array.data[{sub}].m_Passes");
            if (parsed == null || !parsed.isArray) return null;
            string Mode(int i) => subshader.GetPass(i).FindTagValue(new ShaderTagId("LightMode")).name;
            // A grab pass draws nothing; its state is unset, so taking it reads depth test always and no blend.
            bool Grab(int i) => i < parsed.arraySize && Grabs(parsed.GetArrayElementAtIndex(i));
            var passes = Enumerable.Range(0, subshader.PassCount).Where(i => !Grab(i));
            bool Is(int i, params string[] modes) => modes.Any(m => string.Equals(Mode(i), m, System.StringComparison.OrdinalIgnoreCase));
            int chosen = passes.Where(i => Is(i, "ForwardBase", "UniversalForward")).DefaultIfEmpty(
                passes.Where(i => string.IsNullOrEmpty(Mode(i)) || Is(i, "Always", "SRPDefaultUnlit")).DefaultIfEmpty(
                    passes.DefaultIfEmpty(-1).First()).First()).First();
            if (chosen < 0 || chosen >= parsed.arraySize) return null;
            var pass = Used(parsed.GetArrayElementAtIndex(chosen), 0);
            return pass?.FindPropertyRelative("m_State.culling") != null ? pass : null;
        }

        // The editor's graphics API may leave a shader to its fallback where the player's does not: then every subshader of its
        // own counts, and otherwise the one Unity draws.
        static bool GrabsScreen(Shader shader)
        {
            var subshaders = new SerializedObject(shader).FindProperty("m_ParsedForm.m_SubShaders");
            if (subshaders == null) return false;
            int active = ShaderUtil.GetShaderData(shader).ActiveSubshaderIndex;
            var drawn = active >= 0 && active < subshaders.arraySize ? new[] { active } : Enumerable.Range(0, subshaders.arraySize);
            return drawn.Select(i => subshaders.GetArrayElementAtIndex(i).FindPropertyRelative("m_Passes"))
                .Any(passes => Enumerable.Range(0, passes.arraySize).Any(i => Grabs(passes.GetArrayElementAtIndex(i))));
        }

        static bool Grabs(SerializedProperty pass) => pass.FindPropertyRelative("m_Type")?.intValue == GrabPass;

        // Whether the material holds a texture other than a normal map.
        static bool Painted(Material m) => m.GetTexturePropertyNames().Select(m.GetTexture).Any(t => t != null
            && !(AssetImporter.GetAtPath(AssetDatabase.GetAssetPath(t)) is TextureImporter { textureType: TextureImporterType.NormalMap }));

        const int UsePass = 1, GrabPass = 2;

        // A UsePass holds no state of its own: Unity draws it with the named pass of the named shader.
        static SerializedProperty Used(SerializedProperty pass, int depth)
        {
            if (pass?.FindPropertyRelative("m_Type")?.intValue != UsePass) return pass;
            if (depth > 8) return null;
            var use = pass.FindPropertyRelative("m_UseName")?.stringValue;
            int slash = use?.LastIndexOf('/') ?? -1;
            if (slash <= 0 || Shader.Find(use.Substring(0, slash)) is not Shader shader) return null;
            var name = use.Substring(slash + 1);
            var data = ShaderUtil.GetShaderData(shader);
            var subshaders = new SerializedObject(shader).FindProperty("m_ParsedForm.m_SubShaders");
            if (subshaders == null || !subshaders.isArray) return null;
            int active = data != null ? data.ActiveSubshaderIndex : -1;
            var order = Enumerable.Range(0, subshaders.arraySize).OrderBy(i => i == active ? 0 : 1);
            foreach (int sub in order)
            {
                var passes = subshaders.GetArrayElementAtIndex(sub).FindPropertyRelative("m_Passes");
                for (int i = 0; passes != null && i < passes.arraySize; i++)
                {
                    var p = passes.GetArrayElementAtIndex(i);
                    if (string.Equals(p.FindPropertyRelative("m_State.m_Name")?.stringValue, name, System.StringComparison.OrdinalIgnoreCase))
                        return Used(p, depth + 1);
                }
            }
            return null;
        }

        int Texture(Texture2D t)
        {
            if (textureIndex.TryGetValue(t, out int i)) return i;
            var path = AssetDatabase.GetAssetPath(t);
            var ext = System.IO.Path.GetExtension(path).ToLowerInvariant();
            var importer = AssetImporter.GetAtPath(path) as TextureImporter;
            bool linear = Linear(importer, t);
            if (linear && !(importer != null && importer.textureType == TextureImporterType.NormalMap))
                Drop("linear (non-sRGB) texture");
            int image;
            if ((ext == ".png" || ext == ".jpg" || ext == ".jpeg") && File.Exists(path) && AssetDatabase.IsMainAsset(t) && !(importer != null && importer.convertToNormalmap) && ImportKeepsSize(importer, t) && !ImportBleedsColour(importer))
                image = gltf.Image(File.ReadAllBytes(path), ext == ".png" ? "image/png" : "image/jpeg", t.name);
            else
                image = gltf.Image(Encode(t), "image/png", t.name);
            gltf.Samplers.Add(new Obj
            {
                { "magFilter", t.filterMode == FilterMode.Point ? 9728 : 9729 },
                { "minFilter", t.mipmapCount < 2 ? (t.filterMode == FilterMode.Point ? 9728 : 9729) : t.filterMode switch { FilterMode.Point => 9984, FilterMode.Bilinear => 9985, _ => 9987 } },
                { "wrapS", Wrap(t.wrapModeU) }, { "wrapT", Wrap(t.wrapModeV) },
            });
            gltf.Textures.Add(new Obj { { "source", image }, { "sampler", gltf.Samplers.Count - 1 }, { "name", t.name } });
            textureAnisoLevels.Add(Math.Clamp(t.anisoLevel, 0, 16));
            i = gltf.Textures.Count - 1;
            textureIndex[t] = i;
            if (!linear) srgbImages.Add(image);
            imageMipmaps[image] = Mipmaps(importer, t);
            return i;
        }

        static string AnisotropicTextures() => QualitySettings.anisotropicFiltering switch
        {
            AnisotropicFiltering.Enable => "enable",
            AnisotropicFiltering.ForceEnable => "forceEnable",
            _ => "disable",
        };

        // One entry per glTF image; an image no texture names (a cube texture's face) holds no levels of its own.
        List<object> ImageMipmaps() => Enumerable.Range(0, gltf.Images.Count)
            .Select(i => (object)(imageMipmaps.TryGetValue(i, out var m) ? m : new Obj { { "filter", "none" } })).ToList();

        Obj Mipmaps(TextureImporter importer, Texture2D t)
        {
            if (importer == null || !importer.mipmapEnabled || t.mipmapCount < 2)
                return new Obj { { "filter", t.mipmapCount > 1 ? "box" : "none" } };
            var o = new Obj { { "filter", importer.mipmapFilter == TextureImporterMipFilter.KaiserFilter ? "kaiser" : "box" } };
            if (importer.borderMipmap) o.Add("border", true);
            if (importer.fadeout && importer.mipmapFadeDistanceEnd > importer.mipmapFadeDistanceStart)
                o.Add("fade", new[] { importer.mipmapFadeDistanceStart, importer.mipmapFadeDistanceEnd });
            else if (importer.fadeout) Drop("mipmap fade-out ending where it starts");
            if (importer.mipMapsPreserveCoverage)
            {
                o.Add("preserveCoverage", importer.alphaTestReferenceValue);
                Drop("mipmap coverage preservation");
            }
            return o;
        }

        // Unity samples a normal map as stored whatever its sRGB setting says.
        static bool Linear(TextureImporter importer, Texture2D t) => importer != null
            ? !importer.sRGBTexture || importer.textureType == TextureImporterType.NormalMap
            : !GraphicsFormatUtility.IsSRGBFormat(t.graphicsFormat);

        // An import that resizes (max size, platform override, power-of-two scaling) is what Unity draws.
        static bool ImportKeepsSize(TextureImporter importer, Texture2D t)
        {
            if (importer == null) return false;
            importer.GetSourceTextureWidthAndHeight(out int w, out int h);
            return w == t.width && h == t.height;
        }

        // An import that takes alpha as transparency spreads the opaque pixels' colour under the transparent ones, which
        // filtering then mixes in at an edge; the source file may hold any colour there.
        static bool ImportBleedsColour(TextureImporter importer) => importer.alphaIsTransparency
            && importer.textureType != TextureImporterType.NormalMap && importer.DoesSourceTextureHaveAlpha();

        // An imported normal map holds x in alpha (or red) and y in green; Unity's UnpackNormal rebuilds z.
        static Color32[] Unpacked(Color32[] packed)
        {
            var o = new Color32[packed.Length];
            for (int i = 0; i < packed.Length; i++)
            {
                float x = packed[i].r / 255f * (packed[i].a / 255f) * 2 - 1;
                float y = packed[i].g / 255f * 2 - 1;
                float z = Mathf.Sqrt(Mathf.Clamp01(1 - x * x - y * y));
                o[i] = new Color32((byte)Mathf.RoundToInt((x + 1) * 127.5f), (byte)Mathf.RoundToInt((y + 1) * 127.5f), (byte)Mathf.RoundToInt((z + 1) * 127.5f), 255);
            }
            return o;
        }

        static int Wrap(TextureWrapMode w) => w switch { TextureWrapMode.Clamp => 33071, TextureWrapMode.Mirror => 33648, _ => 10497 };

        // A texture whose source file is not what Unity draws is stored as PNG: a readable 8-bit RGBA one as its own bytes, which
        // a texture of packed data (a plug's bake) needs exact, any other drawn into an 8-bit render target.
        byte[] Encode(Texture2D t)
        {
            var importer = AssetImporter.GetAtPath(AssetDatabase.GetAssetPath(t)) as TextureImporter;
            bool normal = importer != null && importer.textureType == TextureImporterType.NormalMap;
            if (t.isReadable && t.format == TextureFormat.RGBA32 && !normal) return t.EncodeToPNG();
            bool linear = Linear(importer, t);
            if (GraphicsFormatUtility.IsHDRFormat(t.graphicsFormat)) Drop("HDR texture stored as 8-bit PNG");
            var rt = RenderTexture.GetTemporary(t.width, t.height, 0, RenderTextureFormat.ARGB32, linear ? RenderTextureReadWrite.Linear : RenderTextureReadWrite.sRGB);
            var previous = RenderTexture.active;
            try
            {
                Graphics.Blit(t, rt);
                RenderTexture.active = rt;
                var copy = new Texture2D(t.width, t.height, TextureFormat.RGBA32, false, linear);
                copy.ReadPixels(new Rect(0, 0, t.width, t.height), 0, 0);
                if (normal) copy.SetPixels32(Unpacked(copy.GetPixels32()));
                copy.Apply();
                var png = copy.EncodeToPNG();
                UnityEngine.Object.DestroyImmediate(copy);
                return png;
            }
            finally
            {
                RenderTexture.active = previous;
                RenderTexture.ReleaseTemporary(rt);
            }
        }
    }
}
