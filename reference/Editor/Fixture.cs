using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using UnityEditor;
using UnityEditor.Animations;
using UnityEditor.SceneManagement;
using UnityEngine;
using VRC.Dynamics;
using VRC.SDK3.Avatars.Components;
using VRC.SDK3.Avatars.ScriptableObjects;
using VRC.SDK3.Dynamics.Constraint.Components;
using VRC.SDK3.Dynamics.Contact.Components;
using VRC.SDK3.Dynamics.PhysBone.Components;
using VRC.SDKBase;
using ExprParam = VRC.SDK3.Avatars.ScriptableObjects.VRCExpressionParameters.Parameter;
using Control = VRC.SDK3.Avatars.ScriptableObjects.VRCExpressionsMenu.Control;

namespace AvatarWorkshop.Reference
{
    public static partial class Fixture
    {
        public const string Dir = "Assets/AWFixture";

        static readonly string[] Visemes = { "vrc.v_sil", "vrc.v_pp", "vrc.v_ff", "vrc.v_th", "vrc.v_dd", "vrc.v_kk", "vrc.v_ch", "vrc.v_ss", "vrc.v_nn", "vrc.v_rr", "vrc.v_aa", "vrc.v_e", "vrc.v_ih", "vrc.v_oh", "vrc.v_ou" };
        static readonly string[] Faces = { "Smile", "Fist", "Open", "Point", "Victory", "Rock", "Gun", "Thumbs", "Wave", "Pout", "TailAngle", "LeanUp", "LeanRight", "LeanDown", "LeanLeft" };

        class Bone
        {
            public string Name; public string Parent; public Vector3 Local; public float Width;
        }

        static readonly List<Bone> Skeleton = new List<Bone>();

        static void B(string name, string parent, float x, float y, float z, float width)
        {
            Skeleton.Add(new Bone { Name = name, Parent = parent, Local = new Vector3(x, y, z), Width = width });
        }

        static void DefineSkeleton()
        {
            Skeleton.Clear();
            B("Armature", null, 0, 0, 0, 0);
            B("Hips", "Armature", 0, 0.95f, 0, 0.16f);
            B("Spine", "Hips", 0, 0.1f, 0, 0.14f);
            B("Chest", "Spine", 0, 0.15f, 0, 0.16f);
            B("Neck", "Chest", 0, 0.2f, 0, 0.06f);
            B("Head", "Neck", 0, 0.1f, 0, 0.18f);
            B("HeadTop", "Head", 0, 0.22f, 0, 0);
            foreach (var s in new[] { ("Left", -1f), ("Right", 1f) })
            {
                var (side, sx) = s;
                B(side + "Shoulder", "Chest", sx * 0.05f, 0.15f, 0, 0.06f);
                B(side + "UpperArm", side + "Shoulder", sx * 0.1f, 0, 0, 0.06f);
                B(side + "LowerArm", side + "UpperArm", sx * 0.26f, 0, 0, 0.05f);
                B(side + "Hand", side + "LowerArm", sx * 0.24f, 0, 0, 0.05f);
                B(side + "HandTip", side + "Hand", sx * 0.1f, 0, 0, 0);
                B(side + "UpperLeg", "Hips", sx * 0.1f, -0.05f, 0, 0.08f);
                B(side + "LowerLeg", side + "UpperLeg", 0, -0.42f, 0, 0.07f);
                B(side + "Foot", side + "LowerLeg", 0, -0.42f, 0, 0.06f);
                B(side + "Toes", side + "Foot", 0, -0.04f, 0.12f, 0);
            }
            foreach (var s in new[] { ("EarL", -1f), ("EarR", 1f) })
            {
                var (n, sx) = s;
                B(n + ".0", "Head", sx * 0.07f, 0.18f, 0, 0.03f);
                B(n + ".1", n + ".0", sx * 0.02f, 0.06f, 0, 0.025f);
                B(n + ".2", n + ".1", sx * 0.01f, 0.06f, 0, 0.02f);
                B(n + ".3", n + ".2", 0, 0.05f, 0, 0);
            }
            B("Hair", "Head", 0, 0.1f, -0.1f, 0.03f);
            foreach (var (n, x) in new[] { ("A", -0.06f), ("B", 0f), ("C", 0.06f) })
            {
                B("Hair" + n + ".0", "Hair", x, -0.02f, -0.02f, 0.025f);
                B("Hair" + n + ".1", "Hair" + n + ".0", 0, -0.08f, -0.01f, 0.02f);
                B("Hair" + n + ".2", "Hair" + n + ".1", 0, -0.08f, 0, 0);
            }
            B("Tail.0", "Hips", 0, -0.02f, -0.1f, 0.04f);
            B("Tail.1", "Tail.0", 0, -0.05f, -0.12f, 0.035f);
            B("Tail.2", "Tail.1", 0, -0.08f, -0.1f, 0.03f);
            B("Tail.3", "Tail.2", 0, -0.1f, -0.06f, 0.025f);
            B("Tail.4", "Tail.3", 0, -0.1f, 0, 0);
            B("Skirt", "Hips", 0, -0.02f, 0, 0.02f);
            for (int i = 0; i < 6; i++)
            {
                float a = i * Mathf.PI / 3f;
                var d = new Vector3(Mathf.Sin(a), 0, Mathf.Cos(a));
                B($"Skirt{i}.0", "Skirt", d.x * 0.15f, 0, d.z * 0.13f, 0.03f);
                B($"Skirt{i}.1", $"Skirt{i}.0", d.x * 0.04f, -0.12f, d.z * 0.04f, 0.025f);
                B($"Skirt{i}.2", $"Skirt{i}.1", d.x * 0.03f, -0.12f, d.z * 0.03f, 0);
            }
            B("Antenna", "Head", 0, 0.22f, 0.05f, 0.02f);
            B("Antenna.0", "Antenna", -0.03f, 0.04f, 0, 0.015f);
            B("Antenna.1", "Antenna", 0.03f, 0.04f, 0, 0.015f);
            B("Antenna.0.0", "Antenna.0", 0, 0.05f, 0, 0);
            B("Antenna.1.0", "Antenna.1", 0, 0.05f, 0, 0);
            B("ProxReceiver", "Hips", -0.5f, 0.0f, 0.12f, 0);
        }

        static readonly Dictionary<string, string> Human = new Dictionary<string, string>
        {
            {"Hips","Hips"},{"Spine","Spine"},{"Chest","Chest"},{"Neck","Neck"},{"Head","Head"},
            {"LeftShoulder","LeftShoulder"},{"LeftUpperArm","LeftUpperArm"},{"LeftLowerArm","LeftLowerArm"},{"LeftHand","LeftHand"},
            {"RightShoulder","RightShoulder"},{"RightUpperArm","RightUpperArm"},{"RightLowerArm","RightLowerArm"},{"RightHand","RightHand"},
            {"LeftUpperLeg","LeftUpperLeg"},{"LeftLowerLeg","LeftLowerLeg"},{"LeftFoot","LeftFoot"},{"LeftToes","LeftToes"},
            {"RightUpperLeg","RightUpperLeg"},{"RightLowerLeg","RightLowerLeg"},{"RightFoot","RightFoot"},{"RightToes","RightToes"},
        };

        // Probe: the fixture's body with no menu or controller, and one short chain per PhysBone field value instead of
        // its PhysBones, so each field's effect has a reference trace of its own. Human: the composition probe.
        // Blend: the blend duration probe. WriteDefaults: the body under the controllers AW_WD describes. Layering: the
        // write-defaults layering probe. SampleTime: the clip sample-time probe. Rotation: the rotation probe.
        // Dense: the dense clip probe. Crossfade: the crossfade probe. Generic: the generic probe. GridHold: the frame grid,
        // write-defaults fill and additive hold probe. GridRule: the frame-grid rule probe. GenericRig: the generic-rig
        // playable probe. GenericHold: the generic-rig hold probe. GenericWeight: the generic-rig playable-weight probe.
        // These three alone have no humanoid avatar. LoopDrift: the Loop Pose drift probe. Feet: the Feet height basis probe.
        // Dynamics: the constraint and contact probe. Hands: the hand collider probe. Sampling: the texture sampling probe.
        // Switch: the switch probe.
        public enum Kind { Fixture, Probe, Human, Blend, WriteDefaults, Layering, SampleTime, Rotation, Dense, Crossfade, Generic, GridHold, GridRule, GenericRig, GenericHold, GenericWeight, LoopDrift, Feet, Dynamics, Hands, Sampling, Switch }

        // Generates the avatar into Dir and returns its scene's path.
        public static string Build(Kind kind)
        {
            var scenePath = $"{Dir}/{kind}.unity";
            // A new project draws in gamma space; VRChat's projects and the replay draw in linear light.
            PlayerSettings.colorSpace = ColorSpace.Linear;
            if (AssetDatabase.IsValidFolder(Dir)) AssetDatabase.DeleteAsset(Dir);
            AssetDatabase.CreateFolder("Assets", "AWFixture");
            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            DefineSkeleton();

            var root = new GameObject("AW" + kind);
            var t = new Dictionary<string, Transform>();
            foreach (var b in Skeleton)
            {
                var go = new GameObject(b.Name);
                go.transform.SetParent(b.Parent == null ? root.transform : t[b.Parent], false);
                go.transform.localPosition = b.Local;
                t[b.Name] = go.transform;
            }

            var mats = new Dictionary<string, Material>();
            foreach (var (n, c) in new[] { ("Skin", new Color(0.9f, 0.75f, 0.65f)), ("Cloth", new Color(0.2f, 0.35f, 0.8f)), ("ClothAlt", new Color(0.8f, 0.3f, 0.2f)), ("Hat", new Color(0.2f, 0.7f, 0.3f)), ("Orb", new Color(0.9f, 0.85f, 0.2f)) })
            {
                var m = new Material(Shader.Find("Standard")) { name = n, color = c };
                AssetDatabase.CreateAsset(m, $"{Dir}/{n}.mat");
                mats[n] = m;
            }
            // A white source twice its importer's max size: Unity draws it at the max size, and the hat looks the same.
            mats["Hat"].mainTexture = GeneratedTexture($"{Dir}/Hat.png", 2 * OversizedMaxSize, 2 * OversizedMaxSize, (x, y) => UnityEngine.Color.white, importer => importer.maxTextureSize = OversizedMaxSize);
            EditorUtility.SetDirty(mats["Hat"]);

            var body = BodyMesh(t, root.transform);
            AssetDatabase.CreateAsset(body, $"{Dir}/Body.asset");
            var bodyGo = new GameObject("Body");
            bodyGo.transform.SetParent(root.transform, false);
            var smr = bodyGo.AddComponent<SkinnedMeshRenderer>();
            smr.sharedMesh = body;
            smr.bones = Skeleton.Select(b => t[b.Name]).ToArray();
            smr.rootBone = t["Hips"];
            smr.sharedMaterials = new[] { mats["Skin"], mats["Cloth"] };
            smr.localBounds = new Bounds(new Vector3(0, -0.1f, 0), new Vector3(2, 2.2f, 1));

            var hatMesh = BoxMesh("Hat", new Vector3(0, 0.25f, 0), new Vector3(0.22f, 0.08f, 0.22f), t, "Head", root.transform);
            AssetDatabase.CreateAsset(hatMesh, $"{Dir}/Hat.asset");
            var hatGo = new GameObject("Hat");
            hatGo.transform.SetParent(root.transform, false);
            var hat = hatGo.AddComponent<SkinnedMeshRenderer>();
            hat.sharedMesh = hatMesh;
            hat.bones = Skeleton.Select(b => t[b.Name]).ToArray();
            hat.rootBone = t["Head"];
            hat.sharedMaterials = new[] { mats["Hat"] };
            hatGo.SetActive(false);

            var animator = root.AddComponent<Animator>();
            animator.avatar = kind == Kind.GenericRig || kind == Kind.GenericHold || kind == Kind.GenericWeight ? GenericAvatar(root) : HumanAvatar(root, t);
            if (animator.avatar.isHuman)
            {
                var rest = new HumanPose();
                new HumanPoseHandler(animator.avatar, root.transform).GetHumanPose(ref rest);
                RestMuscles = rest.muscles;
            }
            animator.applyRootMotion = false;

            var d = root.AddComponent<VRCAvatarDescriptor>();
            d.ViewPosition = new Vector3(0, 1.62f, 0.08f);
            if (kind == Kind.Human) HumanLayers(d);
            if (kind == Kind.Blend) BlendLayers(d);
            if (kind == Kind.Probe) { Probes(t); Jumps(root.transform); }
            if (kind == Kind.WriteDefaults) WriteDefaults(d);
            if (kind == Kind.Layering) LayeringLayers(d);
            if (kind == Kind.SampleTime) SampleTimeLayers(d);
            if (kind == Kind.Rotation) RotationLayers(d);
            if (kind == Kind.Dense) DenseLayers(d);
            if (kind == Kind.Crossfade) CrossfadeLayers(d);
            if (kind == Kind.Generic) GenericLayers(d);
            if (kind == Kind.GridHold) GridHoldLayers(d);
            if (kind == Kind.GridRule) RuleLayers(d);
            if (kind == Kind.GenericRig) RigLayers(d);
            if (kind == Kind.GenericHold || kind == Kind.GenericWeight) HoldLayers(d, fxPlays: kind == Kind.GenericHold);
            if (kind == Kind.LoopDrift) LoopDriftLayers(d);
            if (kind == Kind.Feet) FeetLayers(d);
            if (kind == Kind.Dynamics) DynamicsLayers(d, t, root.transform);
            if (kind == Kind.Hands) HandsLayers(d, t, root.transform);
            if (kind == Kind.Sampling) SamplingSurfaces(root.transform);
            if (kind == Kind.Switch) SwitchLayers(d, root.transform);
            if (kind != Kind.Fixture)
            {
                AssetDatabase.SaveAssets();
                EditorSceneManager.SaveScene(scene, scenePath);
                AssetDatabase.Refresh();
                return scenePath;
            }
            Orbs(root.transform, t, mats["Orb"]);
            MobileShaders(root.transform);
            PhysBones(t);
            if (Harness.Env("AW_GRIPS") != null)
            {
                for (int i = 0; i < 7; i++)
                {
                    var anchor = new GameObject("Grip" + i).transform;
                    anchor.SetParent(t["Armature"], false);
                    anchor.localPosition = new Vector3(1 + i * 0.4f, 1, 0);
                    var tip = new GameObject("End" + i).transform;
                    tip.SetParent(anchor, false);
                    tip.localPosition = Vector3.down * 0.2f;
                    var pb = anchor.gameObject.AddComponent<VRCPhysBone>();
                    pb.version = VRCPhysBoneBase.Version.Version_1_1;
                    pb.radius = 0.03f;
                    pb.pull = 0.3f;
                    pb.spring = pb.gravity = pb.stiffness = 0;
                    pb.allowGrabbing = VRCPhysBoneBase.AdvancedBool.True;
                    pb.allowPosing = i == 3 ? VRCPhysBoneBase.AdvancedBool.False : VRCPhysBoneBase.AdvancedBool.Other;
                    pb.poseFilter = new VRCPhysBoneBase.PermissionFilter { allowSelf = i != 4, allowOthers = i == 4 };
                    pb.grabMovement = i == 1 ? 0.1f : i == 5 ? 0 : i == 6 ? 0.5f : 1;
                    pb.snapToHand = i == 2;
                    pb.maxStretch = i == 3 ? 0.5f : 0;
                    pb.parameter = anchor.name;
                }
            }
            Contacts(t);
            Colliders(d, t);

            var parameters = Parameters();
            var menu = Menu(parameters);
            var clips = new Clips(Dir + "/Clips");
            AssetDatabase.CreateFolder(Dir, "Clips");
            var fx = FxController(clips);

            d.lipSync = VRC_AvatarDescriptor.LipSyncStyle.VisemeBlendShape;
            d.VisemeSkinnedMesh = smr;
            d.VisemeBlendShapes = Visemes;
            d.customExpressions = true;
            d.expressionParameters = parameters;
            d.expressionsMenu = menu;
            d.customizeAnimationLayers = true;
            d.baseAnimationLayers = new[]
            {
                Custom(VRCAvatarDescriptor.AnimLayerType.Base, BaseController(clips)),
                Custom(VRCAvatarDescriptor.AnimLayerType.Additive, AdditiveController(clips)),
                Custom(VRCAvatarDescriptor.AnimLayerType.Gesture, GestureController(clips), Mask("Hands", new[] { AvatarMaskBodyPart.LeftFingers, AvatarMaskBodyPart.RightFingers, AvatarMaskBodyPart.LeftArm })),
                Custom(VRCAvatarDescriptor.AnimLayerType.Action, ActionController(clips)),
                Custom(VRCAvatarDescriptor.AnimLayerType.FX, fx),
            };
            d.specialAnimationLayers = new[]
            {
                Custom(VRCAvatarDescriptor.AnimLayerType.Sitting, SittingController(clips)),
                Custom(VRCAvatarDescriptor.AnimLayerType.TPose, PoseController(clips, "TPose", 0)),
                Custom(VRCAvatarDescriptor.AnimLayerType.IKPose, PoseController(clips, "IKPose", 0.2f)),
            };

            AssetDatabase.SaveAssets();
            EditorSceneManager.SaveScene(scene, scenePath);
            AssetDatabase.SaveAssets();
            AssetDatabase.Refresh();
            return scenePath;
        }

        static VRCAvatarDescriptor.CustomAnimLayer Custom(VRCAvatarDescriptor.AnimLayerType type, AnimatorController controller, AvatarMask mask = null) =>
            new VRCAvatarDescriptor.CustomAnimLayer { type = type, animatorController = controller, mask = mask, isDefault = false, isEnabled = true };

        class MeshBuilder
        {
            public readonly List<Vector3> V = new List<Vector3>();
            public readonly List<Vector3> N = new List<Vector3>();
            public readonly List<BoneWeight> W = new List<BoneWeight>();
            public readonly List<int>[] Sub = { new List<int>(), new List<int>() };
            public readonly Dictionary<string, (int start, int count)> Boxes = new Dictionary<string, (int, int)>();

            public void Box(string key, Vector3 a, Vector3 b, float width, int bone, int sub)
            {
                int start = V.Count;
                var axis = b - a;
                var up = Mathf.Abs(Vector3.Dot(axis.normalized, Vector3.up)) > 0.9f ? Vector3.forward : Vector3.up;
                var u = Vector3.Cross(axis, up).normalized * width * 0.5f;
                var w = Vector3.Cross(axis, u).normalized * width * 0.5f;
                Vector3[] c =
                {
                    a - u - w, a + u - w, a + u + w, a - u + w,
                    b - u - w, b + u - w, b + u + w, b - u + w,
                };
                int[][] faces = { new[] { 0, 1, 2, 3 }, new[] { 7, 6, 5, 4 }, new[] { 0, 4, 5, 1 }, new[] { 1, 5, 6, 2 }, new[] { 2, 6, 7, 3 }, new[] { 3, 7, 4, 0 } };
                foreach (var f in faces)
                {
                    var n = Vector3.Cross(c[f[1]] - c[f[0]], c[f[2]] - c[f[0]]).normalized;
                    int i0 = V.Count;
                    foreach (var k in f)
                    {
                        V.Add(c[k]);
                        N.Add(n);
                        W.Add(new BoneWeight { boneIndex0 = bone, weight0 = 1 });
                    }
                    Sub[sub].AddRange(new[] { i0, i0 + 2, i0 + 1, i0, i0 + 3, i0 + 2 });
                }
                Boxes[key] = (start, V.Count - start);
            }
        }

        static int Index(string name) => Skeleton.FindIndex(b => b.Name == name);

        static Mesh BodyMesh(Dictionary<string, Transform> t, Transform root)
        {
            var m = new MeshBuilder();
            foreach (var b in Skeleton)
            {
                if (b.Width <= 0) continue;
                var kids = Skeleton.Where(c => c.Parent == b.Name).ToList();
                var a = root.InverseTransformPoint(t[b.Name].position);
                if (b.Name == "Head")
                {
                    m.Box("Head", a, a + new Vector3(0, 0.22f, 0), b.Width, Index("Head"), 0);
                    continue;
                }
                if (b.Name == "Hips") { m.Box("Hips", a + new Vector3(0, -0.05f, 0), a + new Vector3(0, 0.1f, 0), b.Width, Index("Hips"), 1); continue; }
                if (b.Name == "Hair" || b.Name == "Skirt" || b.Name == "Antenna") continue;
                foreach (var k in kids.Take(b.Name == "Chest" ? 0 : 1))
                {
                    var e = root.InverseTransformPoint(t[k.Name].position);
                    int sub = b.Name.Contains("Leg") || b.Name.StartsWith("Skirt") || b.Name.StartsWith("Tail") ? 1 : 0;
                    m.Box(b.Name, a, e, b.Width, Index(b.Name), sub);
                }
                if (b.Name == "Chest") m.Box("Chest", a, a + new Vector3(0, 0.2f, 0), b.Width * 1.6f, Index("Chest"), 1);
            }
            var mesh = new Mesh { name = "Body" };
            mesh.SetVertices(m.V);
            mesh.SetNormals(m.N);
            mesh.boneWeights = m.W.ToArray();
            mesh.subMeshCount = 2;
            mesh.SetTriangles(m.Sub[0], 0);
            mesh.SetTriangles(m.Sub[1], 1);
            mesh.bindposes = Skeleton.Select(b => t[b.Name].worldToLocalMatrix * root.localToWorldMatrix).ToArray();
            var (hs, hc) = m.Boxes["Head"];
            var names = Visemes.Concat(Faces).ToArray();
            for (int s = 0; s < names.Length; s++)
            {
                var dv = new Vector3[m.V.Count];
                float phase = s * 0.7f;
                for (int i = hs; i < hs + hc; i++)
                {
                    var p = m.V[i];
                    if (p.z > 0) dv[i] = new Vector3(0.02f * Mathf.Sin(phase) * Mathf.Sign(p.x), 0.015f * Mathf.Cos(phase), 0.03f + 0.002f * s);
                }
                mesh.AddBlendShapeFrame(names[s], 100, dv, null, null);
            }
            mesh.RecalculateBounds();
            return mesh;
        }

        static Mesh BoxMesh(string name, Vector3 offset, Vector3 size, Dictionary<string, Transform> t, string bone, Transform root)
        {
            var m = new MeshBuilder();
            var a = root.InverseTransformPoint(t[bone].position) + offset;
            m.Box(name, a - new Vector3(0, size.y / 2, 0), a + new Vector3(0, size.y / 2, 0), size.x, Index(bone), 0);
            var mesh = new Mesh { name = name };
            mesh.SetVertices(m.V);
            mesh.SetNormals(m.N);
            mesh.boneWeights = m.W.ToArray();
            mesh.SetTriangles(m.Sub[0], 0);
            mesh.bindposes = Skeleton.Select(b => t[b.Name].worldToLocalMatrix * root.localToWorldMatrix).ToArray();
            mesh.RecalculateBounds();
            return mesh;
        }

        static Avatar HumanAvatar(GameObject root, Dictionary<string, Transform> t)
        {
            var desc = new HumanDescription
            {
                human = Human.Select(kv => new HumanBone { boneName = kv.Value, humanName = HumanTrait.BoneName.First(h => h.Replace(" ", "") == kv.Key), limit = new HumanLimit { useDefaultValues = true } }).ToArray(),
                skeleton = new[] { new SkeletonBone { name = root.name, position = Vector3.zero, rotation = Quaternion.identity, scale = Vector3.one } }
                    .Concat(Skeleton.Select(b => new SkeletonBone { name = b.Name, position = t[b.Name].localPosition, rotation = t[b.Name].localRotation, scale = Vector3.one })).ToArray(),
                upperArmTwist = 0.5f, lowerArmTwist = 0.5f, upperLegTwist = 0.5f, lowerLegTwist = 0.5f,
                armStretch = 0.05f, legStretch = 0.05f, feetSpacing = 0, hasTranslationDoF = false,
            };
            var avatar = AvatarBuilder.BuildHumanAvatar(root, desc);
            if (!avatar.isValid || !avatar.isHuman) throw new Exception("fixture humanoid avatar is invalid");
            avatar.name = "AWFixtureAvatar";
            AssetDatabase.CreateAsset(avatar, $"{Dir}/Avatar.asset");
            return avatar;
        }

        public const int OversizedMaxSize = 32;

        // A sphere drawn by VRChat's mobile Toon Standard, its ramp, matcap and rim on, and a quad by its mobile
        // Particles/Multiply, each in the frame's empty space below a hand.
        static void MobileShaders(Transform root)
        {
            var toon = new Material(Shader.Find("VRChat/Mobile/Toon Standard") ?? throw new Exception("no VRChat/Mobile/Toon Standard")) { name = "MobileToon" };
            toon.SetColor("_Color", new UnityEngine.Color(0.85f, 0.55f, 0.6f));
            toon.SetTexture("_MainTex", GeneratedTexture($"{Dir}/MobileToonMain.png", 64, (x, y) => (x / 8 + y / 8) % 2 == 0 ? new UnityEngine.Color(1, 1, 1) : new UnityEngine.Color(0.6f, 0.8f, 0.7f)));
            toon.SetTexture("_Ramp", GeneratedTexture($"{Dir}/MobileRamp.png", 8, 1, (x, y) => x < 3 ? new UnityEngine.Color(0.3f, 0.28f, 0.36f) : x < 5 ? new UnityEngine.Color(0.66f, 0.62f, 0.7f) : new UnityEngine.Color(1, 1, 1), importer =>
            {
                importer.sRGBTexture = false;
                importer.mipmapEnabled = false;
                importer.filterMode = FilterMode.Point;
                importer.wrapMode = TextureWrapMode.Clamp;
                importer.textureCompression = TextureImporterCompression.Uncompressed;
            }));
            toon.SetFloat("_ShadowBoost", 0.1f);
            toon.SetFloat("_ShadowAlbedo", 0.7f);
            toon.SetFloat("_MinBrightness", 0.02f);
            toon.SetTexture("_Matcap", GeneratedTexture($"{Dir}/MobileMatcap.png", 64, (x, y) =>
            {
                var d = Mathf.Clamp01(new Vector2(x - 20, y - 44).magnitude / 48f);
                return UnityEngine.Color.Lerp(new UnityEngine.Color(0.5f, 0.45f, 0.3f), UnityEngine.Color.black, d);
            }));
            toon.SetFloat("_MatcapStrength", 0.6f);
            toon.EnableKeyword("USE_MATCAP");
            toon.SetColor("_RimColor", new UnityEngine.Color(0.4f, 0.6f, 1f));
            toon.SetFloat("_RimIntensity", 0.6f);
            toon.SetFloat("_RimRange", 0.35f);
            toon.SetFloat("_RimSharpness", 0.1f);
            toon.EnableKeyword("USE_RIMLIGHT");
            AssetDatabase.CreateAsset(toon, $"{Dir}/MobileToon.mat");

            var multiply = new Material(Shader.Find("VRChat/Mobile/Particles/Multiply") ?? throw new Exception("no VRChat/Mobile/Particles/Multiply")) { name = "MobileMultiply" };
            multiply.SetTexture("_MainTex", GeneratedTexture($"{Dir}/MobileMultiply.png", 64, (x, y) => new UnityEngine.Color(0.3f + x / 100f, 0.9f - y / 100f, 0.5f, y < 32 ? 1 : 0.4f)));
            AssetDatabase.CreateAsset(multiply, $"{Dir}/MobileMultiply.mat");

            foreach (var (name, mesh, mat, pos, scale) in new[]
            {
                ("MobileToon", "Sphere.fbx", toon, new Vector3(0.45f, 0.45f, 0), new Vector3(0.3f, 0.3f, 0.3f)),
                ("MobileMultiply", "Quad.fbx", multiply, new Vector3(-0.45f, 0.45f, 0), new Vector3(0.3f, 0.35f, 1)),
            })
            {
                var go = new GameObject(name);
                go.transform.SetParent(root, false);
                go.transform.localPosition = pos;
                go.transform.localScale = scale;
                go.AddComponent<MeshFilter>().sharedMesh = Resources.GetBuiltinResource<Mesh>(mesh);
                go.AddComponent<MeshRenderer>().sharedMaterial = mat;
            }
        }

        internal static Texture2D GeneratedTexture(string path, int size, Func<int, int, UnityEngine.Color> pixel) => GeneratedTexture(path, size, size, pixel, null);

        static Texture2D GeneratedTexture(string path, int width, int height, Func<int, int, UnityEngine.Color> pixel, Action<TextureImporter> import)
        {
            var source = new Texture2D(width, height, TextureFormat.RGBA32, false);
            for (var y = 0; y < height; y++)
                for (var x = 0; x < width; x++)
                    source.SetPixel(x, y, pixel(x, y));
            System.IO.File.WriteAllBytes(path, source.EncodeToPNG());
            UnityEngine.Object.DestroyImmediate(source);
            AssetDatabase.ImportAsset(path);
            if (import != null)
            {
                var importer = (TextureImporter)AssetImporter.GetAtPath(path);
                import(importer);
                importer.SaveAndReimport();
            }
            return AssetDatabase.LoadAssetAtPath<Texture2D>(path);
        }

        static void Orbs(Transform root, Dictionary<string, Transform> t, Material mat)
        {
            var cube = Resources.GetBuiltinResource<Mesh>("Cube.fbx");
            var group = new GameObject("Orbs").transform;
            group.SetParent(root, false);
            Transform Orb(string name, Vector3 pos, float size = 0.06f)
            {
                var go = new GameObject(name);
                go.transform.SetParent(group, false);
                go.transform.localPosition = pos;
                go.transform.localScale = Vector3.one * size;
                go.AddComponent<MeshFilter>().sharedMesh = cube;
                go.AddComponent<MeshRenderer>().sharedMaterial = mat;
                return go.transform;
            }

            var parent = Orb("Parent", new Vector3(-0.85f, 1.35f, 0));
            var pc = parent.gameObject.AddComponent<VRCParentConstraint>();
            pc.Sources.Add(new VRCConstraintSource { SourceTransform = t["LeftHand"], Weight = 1, ParentPositionOffset = new Vector3(0, 0, 0.08f), ParentRotationOffset = Vector3.zero });
            pc.IsActive = true; pc.Locked = true;

            var position = Orb("Position", new Vector3(0, 1.3f, 0.3f));
            var pos = position.gameObject.AddComponent<VRCPositionConstraint>();
            pos.Sources.Add(new VRCConstraintSource { SourceTransform = t["LeftHand"], Weight = 0.5f });
            pos.Sources.Add(new VRCConstraintSource { SourceTransform = t["RightHand"], Weight = 0.5f });
            pos.IsActive = true; pos.Locked = true;
            Flags(pos, ("AffectsPositionY", false), ("PositionOffset", new Vector3(0, 0, 0.3f)));

            var rotation = Orb("Rotation", new Vector3(0.3f, 1.8f, 0.2f), 0.1f);
            var rot = rotation.gameObject.AddComponent<VRCRotationConstraint>();
            rot.Sources.Add(new VRCConstraintSource { SourceTransform = t["Head"], Weight = 1 });
            rot.GlobalWeight = 0.75f; rot.IsActive = true; rot.Locked = true;
            Flags(rot, ("AffectsRotationX", false));

            var scale = Orb("Scale", new Vector3(-0.3f, 1.8f, 0.2f));
            var sc = scale.gameObject.AddComponent<VRCScaleConstraint>();
            var scaleSource = new GameObject("ScaleSource").transform;
            scaleSource.SetParent(t["RightHand"], false);
            scaleSource.localScale = Vector3.one * 0.06f;
            sc.Sources.Add(new VRCConstraintSource { SourceTransform = scaleSource, Weight = 1 });
            sc.IsActive = true; sc.Locked = true; sc.SolveInLocalSpace = true;

            var aim = Orb("Aim", new Vector3(0.4f, 1.2f, 0.4f), 0.08f);
            var ac = aim.gameObject.AddComponent<VRCAimConstraint>();
            ac.Sources.Add(new VRCConstraintSource { SourceTransform = t["Head"], Weight = 1 });
            ac.IsActive = true; ac.Locked = true;
            Flags(ac, ("WorldUp", VRCConstraintBase.WorldUpType.ObjectUp), ("WorldUpTransform", t["Chest"]));

            var look = Orb("LookAt", new Vector3(-0.4f, 1.2f, 0.4f), 0.08f);
            var lc = look.gameObject.AddComponent<VRCLookAtConstraint>();
            lc.Sources.Add(new VRCConstraintSource { SourceTransform = t["RightHand"], Weight = 1 });
            lc.IsActive = true; lc.Locked = true;
            Flags(lc, ("UseUpTransform", true), ("WorldUpTransform", t["Head"]), ("Roll", 15f));

            var frozen = Orb("Frozen", new Vector3(0, 0.5f, 0.4f));
            var fc = frozen.gameObject.AddComponent<VRCParentConstraint>();
            fc.Sources.Add(new VRCConstraintSource { SourceTransform = t["Hips"], Weight = 1, ParentPositionOffset = new Vector3(0, -0.45f, 0.4f) });
            fc.IsActive = true; fc.Locked = true; fc.FreezeToWorld = true;

            Orb("Puppet", new Vector3(0, 2.0f, 0), 0.07f);
            Orb("Free", new Vector3(0, 2.15f, 0), 0.05f);
            Orb("Sync", new Vector3(0.3f, 2.3f, 0), 0.05f);
            Orb("Bob", new Vector3(0, 2.3f, 0), 0.05f);
            Orb("Spin", new Vector3(-0.3f, 2.3f, 0), 0.05f);
            Orb("Masked", new Vector3(0.5f, 2.3f, 0), 0.05f);
            Orb("Unmasked", new Vector3(-0.5f, 2.3f, 0), 0.05f);
            Orb("Scrub", new Vector3(-0.3f, 2.45f, 0), 0.05f);
            Orb("Pulse", new Vector3(0.3f, 2.45f, 0), 0.05f);
        }

        static void Flags(Component c, params (string name, object value)[] values)
        {
            var type = c.GetType();
            foreach (var (name, value) in values)
            {
                var f = type.GetField(name);
                if (f != null) { f.SetValue(c, value); continue; }
                var p = type.GetProperty(name);
                if (p == null || !p.CanWrite) throw new Exception($"{type.Name} has no settable {name}");
                p.SetValue(c, value);
            }
        }

        static AnimationCurve Ramp(float a, float b) => new AnimationCurve(new Keyframe(0, a, 0, b - a), new Keyframe(1, b, b - a, 0));

        static void PhysBones(Dictionary<string, Transform> t)
        {
            VRCPhysBoneCollider Collider(string bone, VRCPhysBoneColliderBase.ShapeType shape, float radius, float height, Vector3 pos, Quaternion rot, bool inside = false, bool asSpheres = false)
            {
                var c = t[bone].gameObject.AddComponent<VRCPhysBoneCollider>();
                c.shapeType = shape; c.radius = radius; c.height = height; c.position = pos; c.rotation = rot; c.insideBounds = inside; c.bonesAsSpheres = asSpheres;
                return c;
            }
            var hipSphere = Collider("Hips", VRCPhysBoneColliderBase.ShapeType.Sphere, 0.12f, 0, new Vector3(0, -0.05f, -0.02f), Quaternion.identity);
            var legL = Collider("LeftUpperLeg", VRCPhysBoneColliderBase.ShapeType.Capsule, 0.07f, 0.45f, new Vector3(0, -0.2f, 0), Quaternion.identity);
            var legR = Collider("RightUpperLeg", VRCPhysBoneColliderBase.ShapeType.Capsule, 0.07f, 0.45f, new Vector3(0, -0.2f, 0), Quaternion.identity);
            var floor = Collider("Hips", VRCPhysBoneColliderBase.ShapeType.Plane, 0, 0, new Vector3(0, -0.55f, 0), Quaternion.identity);
            var skirtBounds = Collider("Hips", VRCPhysBoneColliderBase.ShapeType.Sphere, 0.42f, 0, new Vector3(0, -0.2f, 0), Quaternion.identity, inside: true);
            var headSphere = Collider("Head", VRCPhysBoneColliderBase.ShapeType.Capsule, 0.1f, 0.3f, new Vector3(0, 0.1f, 0), Quaternion.Euler(0, 0, 90), asSpheres: true);

            var tail = t["Tail.0"].gameObject.AddComponent<VRCPhysBone>();
            tail.version = VRCPhysBoneBase.Version.Version_1_0;
            tail.integrationType = VRCPhysBoneBase.IntegrationType.Simplified;
            tail.pull = 0.2f; tail.pullCurve = Ramp(1, 0.5f);
            tail.spring = 0.4f; tail.stiffness = 0.2f;
            tail.gravity = 0.4f; tail.gravityCurve = Ramp(0.5f, 1);
            tail.gravityFalloff = 0.5f;
            tail.immobileType = VRCPhysBoneBase.ImmobileType.AllMotion; tail.immobile = 0.3f; tail.immobileCurve = Ramp(1, 0);
            tail.limitType = VRCPhysBoneBase.LimitType.Angle; tail.maxAngleX = 60; tail.maxAngleXCurve = Ramp(0.5f, 1);
            tail.limitRotation = new Vector3(10, 0, 0);
            tail.radius = 0.03f; tail.radiusCurve = Ramp(1, 0.5f);
            tail.allowCollision = VRCPhysBoneBase.AdvancedBool.True;
            tail.colliders = new List<VRCPhysBoneColliderBase> { hipSphere, legL, legR, floor };
            tail.allowGrabbing = VRCPhysBoneBase.AdvancedBool.True;
            tail.allowPosing = VRCPhysBoneBase.AdvancedBool.True;
            tail.grabMovement = 0.8f;
            tail.parameter = "Tail";

            foreach (var (side, v11) in new[] { ("EarL", true), ("EarR", false) })
            {
                var ear = t[side + ".0"].gameObject.AddComponent<VRCPhysBone>();
                ear.version = v11 ? VRCPhysBoneBase.Version.Version_1_1 : VRCPhysBoneBase.Version.Version_1_0;
                ear.integrationType = v11 ? VRCPhysBoneBase.IntegrationType.Advanced : VRCPhysBoneBase.IntegrationType.Simplified;
                ear.pull = 0.3f; ear.spring = 0.6f; ear.stiffness = 0.3f; ear.springCurve = Ramp(0.5f, 1); ear.stiffnessCurve = Ramp(1, 0.3f);
                ear.gravity = 0.15f; ear.gravityFalloff = 1f;
                ear.immobileType = v11 ? VRCPhysBoneBase.ImmobileType.World : VRCPhysBoneBase.ImmobileType.AllMotion;
                ear.immobile = 0.2f;
                ear.limitType = v11 ? VRCPhysBoneBase.LimitType.Hinge : VRCPhysBoneBase.LimitType.Polar;
                ear.maxAngleX = 45; ear.maxAngleZ = 25; ear.maxAngleZCurve = Ramp(1, 0.6f);
                ear.limitRotation = new Vector3(0, v11 ? 90 : 0, v11 ? 0 : 15);
                ear.limitRotationYCurve = Ramp(1, 0.8f);
                ear.maxStretch = v11 ? 0.3f : 0.1f; ear.maxStretchCurve = Ramp(1, 0.5f);
                ear.maxSquish = v11 ? 0.4f : 0f; ear.maxSquishCurve = Ramp(0.5f, 1);
                ear.stretchMotion = v11 ? 0.5f : 0f; ear.stretchMotionCurve = Ramp(1, 0.5f);
                ear.radius = 0.02f;
                ear.colliders = new List<VRCPhysBoneColliderBase> { headSphere };
                ear.parameter = side;
            }

            var hair = t["Hair"].gameObject.AddComponent<VRCPhysBone>();
            hair.version = VRCPhysBoneBase.Version.Version_1_1;
            hair.integrationType = VRCPhysBoneBase.IntegrationType.Advanced;
            hair.multiChildType = VRCPhysBoneBase.MultiChildType.First;
            hair.endpointPosition = new Vector3(0, -0.05f, 0);
            hair.pull = 0.15f; hair.spring = 0.5f; hair.stiffness = 0.1f; hair.gravity = 0.5f; hair.gravityFalloff = 0.2f;
            hair.limitType = VRCPhysBoneBase.LimitType.Angle; hair.maxAngleX = 80;
            hair.ignoreTransforms = new List<Transform> { t["HairC.0"] };
            hair.colliders = new List<VRCPhysBoneColliderBase> { headSphere };
            hair.radius = 0.02f;

            var skirt = t["Skirt"].gameObject.AddComponent<VRCPhysBone>();
            skirt.version = VRCPhysBoneBase.Version.Version_1_1;
            skirt.multiChildType = VRCPhysBoneBase.MultiChildType.Average;
            skirt.pull = 0.25f; skirt.spring = 0.3f; skirt.gravity = 0.3f; skirt.gravityFalloff = 0.8f;
            skirt.limitType = VRCPhysBoneBase.LimitType.None;
            skirt.radius = 0.025f;
            skirt.colliders = new List<VRCPhysBoneColliderBase> { legL, legR, skirtBounds };

            var antenna = t["Antenna"].gameObject.AddComponent<VRCPhysBone>();
            antenna.multiChildType = VRCPhysBoneBase.MultiChildType.Ignore;
            antenna.pull = 0.1f; antenna.spring = 0.9f; antenna.gravity = 0; antenna.immobile = 0.5f; antenna.radius = 0.02f;
            antenna.allowGrabbing = VRCPhysBoneBase.AdvancedBool.False;
            antenna.allowCollision = VRCPhysBoneBase.AdvancedBool.False;
        }

        // Each probe is a chain of three 0.1 m bones on the head, 0.3 m above it in a row 0.05 m apart, pointing
        // forward unless set otherwise. The base is version 1.1, simplified, pull 0.2, spring 0.2, no gravity,
        // immobile, limit or collision; each probe changes the fields its name says. A collider probe's collider
        // sits on the head, placed from the probe's root, and its chain has gravity 0.4.
        static void Probes(Dictionary<string, Transform> t)
        {
            var probes = new (string name, Vector3 dir, Action<VRCPhysBone> set)[]
            {
                ("Base", Vector3.forward, p => { }),
                ("Pull05", Vector3.forward, p => p.pull = 0.05f),
                ("Pull50", Vector3.forward, p => p.pull = 0.5f),
                ("Pull90", Vector3.forward, p => p.pull = 0.9f),
                ("Spring0", Vector3.forward, p => p.spring = 0),
                ("Spring60", Vector3.forward, p => p.spring = 0.6f),
                ("Spring95", Vector3.forward, p => p.spring = 0.95f),
                ("Version10", Vector3.forward, p => p.version = VRCPhysBoneBase.Version.Version_1_0),
                ("Momentum20Stiff0", Vector3.forward, p => { Advanced(p); p.spring = 0.2f; p.stiffness = 0; }),
                ("Momentum20Stiff50", Vector3.forward, p => { Advanced(p); p.spring = 0.2f; p.stiffness = 0.5f; }),
                ("Momentum80Stiff20", Vector3.forward, p => { Advanced(p); p.spring = 0.8f; p.stiffness = 0.2f; }),
                ("Momentum80Stiff80", Vector3.forward, p => { Advanced(p); p.spring = 0.8f; p.stiffness = 0.8f; }),
                ("Advanced10", Vector3.forward, p => { Advanced(p); p.version = VRCPhysBoneBase.Version.Version_1_0; p.spring = 0.5f; p.stiffness = 0.3f; }),
                ("Gravity30", Vector3.forward, p => p.gravity = 0.3f),
                ("Gravity100", Vector3.forward, p => p.gravity = 1),
                ("Gravity50Down", Vector3.down, p => p.gravity = 0.5f),
                ("Gravity50Falloff50", Vector3.forward, p => { p.gravity = 0.5f; p.gravityFalloff = 0.5f; }),
                ("Gravity50Falloff100", Vector3.forward, p => { p.gravity = 0.5f; p.gravityFalloff = 1; }),
                ("Gravity50Version10", Vector3.forward, p => { p.gravity = 0.5f; p.version = VRCPhysBoneBase.Version.Version_1_0; }),
                ("Gravity50Advanced", Vector3.forward, p => { Advanced(p); p.gravity = 0.5f; p.spring = 0.5f; p.stiffness = 0.3f; }),
                ("Immobile50", Vector3.forward, p => p.immobile = 0.5f),
                ("Immobile100", Vector3.forward, p => p.immobile = 1),
                ("Immobile50World", Vector3.forward, p => { p.immobile = 0.5f; p.immobileType = VRCPhysBoneBase.ImmobileType.World; }),
                ("Angle30", Vector3.forward, p => { p.gravity = 0.6f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; }),
                ("Angle30Rotated", Vector3.forward, p => { p.gravity = 0.6f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; p.limitRotation = new Vector3(20, 30, 0); }),
                ("Hinge40", Vector3.forward, p => { p.gravity = 0.6f; p.limitType = VRCPhysBoneBase.LimitType.Hinge; p.maxAngleX = 40; }),
                ("Hinge40Rotated", Vector3.forward, p => { p.gravity = 0.6f; p.limitType = VRCPhysBoneBase.LimitType.Hinge; p.maxAngleX = 40; p.limitRotation = new Vector3(0, 90, 30); }),
                ("Polar50x10", Vector3.forward, p => { p.gravity = 0.6f; p.limitType = VRCPhysBoneBase.LimitType.Polar; p.maxAngleX = 50; p.maxAngleZ = 10; }),
                ("Stretch50", Vector3.forward, p => { p.gravity = 1; p.maxStretch = 0.5f; }),
                ("Stretch50Motion100", Vector3.forward, p => { p.gravity = 1; p.maxStretch = 0.5f; p.stretchMotion = 1; }),
                ("Squish50Motion100", Vector3.forward, p => { p.gravity = 1; p.maxSquish = 0.5f; p.stretchMotion = 1; }),
                ("PullCurve", Vector3.forward, p => { p.pull = 0.6f; p.pullCurve = Ramp(1, 0.1f); }),
                ("Endpoint", Vector3.forward, p => p.endpointPosition = new Vector3(0, 0.08f, 0)),
                ("Sphere", Vector3.forward, p => Collide(p, VRCPhysBoneColliderBase.ShapeType.Sphere, 0.06f, 0, new Vector3(0, -0.07f, 0.22f), Quaternion.identity)),
                ("SphereInside", Vector3.forward, p => Collide(p, VRCPhysBoneColliderBase.ShapeType.Sphere, 0.31f, 0, new Vector3(0, 0, 0.05f), Quaternion.identity, inside: true)),
                ("Capsule", Vector3.forward, p => Collide(p, VRCPhysBoneColliderBase.ShapeType.Capsule, 0.04f, 0.3f, new Vector3(0, -0.06f, 0.18f), Quaternion.Euler(0, 0, 90))),
                ("CapsuleRadius", Vector3.forward, p => { p.radius = 0.03f; Collide(p, VRCPhysBoneColliderBase.ShapeType.Capsule, 0.04f, 0.3f, new Vector3(0, -0.09f, 0.18f), Quaternion.Euler(0, 0, 90)); }),
                ("CapsuleBonesAsSpheres", Vector3.forward, p => { p.radius = 0.03f; Collide(p, VRCPhysBoneColliderBase.ShapeType.Capsule, 0.04f, 0.3f, new Vector3(0, -0.09f, 0.18f), Quaternion.Euler(0, 0, 90), spheres: true); }),
                ("Plane", Vector3.forward, p => Collide(p, VRCPhysBoneColliderBase.ShapeType.Plane, 0, 0, new Vector3(0, -0.02f, 0), Quaternion.Euler(-10, 0, 0))),
            };
            // Bent probes take the fixture tail's shape and base fields and change what each name says, to isolate what the
            // tail combines.
            var bent = new (string name, Action<VRCPhysBone> set)[]
            {
                ("BentGravity", p => { }),
                ("BentGravity11", p => p.version = VRCPhysBoneBase.Version.Version_1_1),
                ("BentGravityCurve", p => p.gravityCurve = Ramp(0.5f, 1)),
                ("BentPullCurve", p => p.pullCurve = Ramp(1, 0.5f)),
                ("BentFalloff", p => p.gravityFalloff = 0.5f),
                ("BentFalloff11", p => { p.version = VRCPhysBoneBase.Version.Version_1_1; p.gravityFalloff = 0.5f; }),
                ("BentAngle", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; }),
                ("BentAngleRotated", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; p.limitRotation = new Vector3(10, 0, 0); }),
                ("BentAngle11", p => { p.version = VRCPhysBoneBase.Version.Version_1_1; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; }),
                ("BentRootInside", p => { p.radius = 0.03f; Collide(p, VRCPhysBoneColliderBase.ShapeType.Sphere, 0.12f, 0, new Vector3(0, -0.03f, 0.08f), Quaternion.identity); p.gravity = 0.4f; }),
                ("BentTail", p => {
                    p.pullCurve = Ramp(1, 0.5f); p.stiffness = 0.2f; p.gravityCurve = Ramp(0.5f, 1); p.gravityFalloff = 0.5f;
                    p.immobile = 0.3f; p.immobileCurve = Ramp(1, 0);
                    p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 60; p.maxAngleXCurve = Ramp(0.5f, 1); p.limitRotation = new Vector3(10, 0, 0);
                }),
                ("BentRootInside11", p => { p.version = VRCPhysBoneBase.Version.Version_1_1; p.radius = 0.03f; Collide(p, VRCPhysBoneColliderBase.ShapeType.Sphere, 0.12f, 0, new Vector3(0, -0.03f, 0.08f), Quaternion.identity); p.gravity = 0.4f; }),
            };
            // A row of its own, so the probes above keep their places and their recordings.
            var partial = new (string name, Vector3 dir, Action<VRCPhysBone> set)[]
            {
                ("Stretch50Motion25", Vector3.forward, p => { p.gravity = 1; p.maxStretch = 0.5f; p.stretchMotion = 0.25f; }),
                ("Stretch50Motion50", Vector3.forward, p => { p.gravity = 1; p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion75", Vector3.forward, p => { p.gravity = 1; p.maxStretch = 0.5f; p.stretchMotion = 0.75f; }),
                ("Stretch50Motion50Spring60", Vector3.forward, p => { p.gravity = 1; p.spring = 0.6f; p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion50Level", Vector3.forward, p => { p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion50LevelRight", Vector3.right, p => { p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion100Level", Vector3.forward, p => { p.maxStretch = 0.5f; p.stretchMotion = 1; }),
                ("Stretch50Motion50Sphere", Vector3.forward, p => { p.maxStretch = 0.5f; p.stretchMotion = 0.5f; Collide(p, VRCPhysBoneColliderBase.ShapeType.Sphere, 0.06f, 0, new Vector3(0, -0.07f, 0.22f), Quaternion.identity); }),
                ("Squish50Motion50", Vector3.forward, p => { p.gravity = 1; p.maxSquish = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Advanced", Vector3.forward, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.3f; p.gravity = 1; p.maxStretch = 0.5f; }),
                ("Stretch50Motion50Advanced", Vector3.forward, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.3f; p.gravity = 1; p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion100Advanced", Vector3.forward, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.3f; p.gravity = 1; p.maxStretch = 0.5f; p.stretchMotion = 1; }),
                ("Stretch50Motion50Stiff70Advanced", Vector3.forward, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.7f; p.gravity = 1; p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion50LevelAdvanced", Vector3.forward, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.3f; p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion50LevelRightAdvanced", Vector3.right, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.3f; p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch50Motion100LevelAdvanced", Vector3.forward, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.3f; p.maxStretch = 0.5f; p.stretchMotion = 1; }),
                ("Stretch50Motion50LevelStiff70Advanced", Vector3.forward, p => { Advanced(p); p.spring = 0.5f; p.stiffness = 0.7f; p.maxStretch = 0.5f; p.stretchMotion = 0.5f; }),
                ("Stretch30Squish40Motion50Advanced", Vector3.forward, p => { Advanced(p); p.spring = 0.6f; p.stiffness = 0.3f; p.gravity = 0.15f; p.maxStretch = 0.3f; p.maxSquish = 0.4f; p.stretchMotion = 0.5f; }),
            };
            // Chains whose radius curve rises or falls along them, and their twins without a curve, swung by the head's motion
            // against a sphere or a capsule long enough that they never reach its ends, at each version and integration: a row
            // of their own. A version 1.0 chain hangs lower under the same gravity, so its collider sits on its path.
            var swung =
                (from v10 in new[] { false, true }
                 from advanced in new[] { false, true }
                 from curve in new[] { "Rising", "Falling", "Constant" }
                 from capsule in new[] { false, true }
                 select (name: $"Swung{(v10 ? "10" : "11")}{(advanced ? "Advanced" : "Simplified")}{curve}{(capsule ? "Capsule" : "Sphere")}",
                         dir: Vector3.forward, set: (Action<VRCPhysBone>)(p =>
                         {
                             if (v10) p.version = VRCPhysBoneBase.Version.Version_1_0;
                             if (advanced) { Advanced(p); p.spring = 0.5f; p.stiffness = 0.3f; }
                             p.radius = 0.03f;
                             if (curve != "Constant") p.radiusCurve = curve == "Rising" ? Ramp(0.5f, 1) : Ramp(1, 0.5f);
                             if (capsule) Collide(p, VRCPhysBoneColliderBase.ShapeType.Capsule, 0.04f, 0.6f, v10 ? new Vector3(0, -0.2f, 0.13f) : new Vector3(0, -0.09f, 0.18f), Quaternion.Euler(0, 0, 90));
                             else Collide(p, VRCPhysBoneColliderBase.ShapeType.Sphere, 0.06f, 0, v10 ? new Vector3(0, -0.2f, 0.15f) : new Vector3(0, -0.1f, 0.22f), Quaternion.identity);
                         })))
                .ToArray();
            // A row of its own, so the probes above keep their places and their recordings.
            Action<VRCPhysBone> deep = p => { p.radius = 0.03f; Collide(p, VRCPhysBoneColliderBase.ShapeType.Sphere, 0.12f, 0, new Vector3(0, -0.03f, 0.08f), Quaternion.identity); };
            var tailFields = new (string name, Action<VRCPhysBone> set)[]
            {
                ("PullCurve", p => p.pullCurve = Ramp(1, 0.5f)),
                ("GravityCurve", p => p.gravityCurve = Ramp(0.5f, 1)),
                ("Falloff", p => p.gravityFalloff = 0.5f),
                ("Immobile", p => { p.immobile = 0.3f; p.immobileCurve = Ramp(1, 0); }),
                ("Angle", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 60; p.maxAngleXCurve = Ramp(0.5f, 1); p.limitRotation = new Vector3(10, 0, 0); }),
                ("RadiusFalling", p => p.radiusCurve = Ramp(1, 0.5f)),
            };
            (string name, Action<VRCPhysBone> set)[] deepRow = tailFields.Select(f => (name: "Deep" + f.name, set: (Action<VRCPhysBone>)(p => { deep(p); f.set(p); })))
                .Concat(new (string name, Action<VRCPhysBone> set)[] { ("DeepTail", (Action<VRCPhysBone>)(p => { deep(p); foreach (var f in tailFields) f.set(p); })) })
                .Concat(tailFields.Select(f => (name: "DeepTailBut" + f.name, set: (Action<VRCPhysBone>)(p => { deep(p); foreach (var g in tailFields) if (g.name != f.name) g.set(p); }))))
                .Concat(new (string name, Action<VRCPhysBone> set)[]
                {
                    ("DeepGravity20", (Action<VRCPhysBone>)(p => { deep(p); p.gravity = 0.2f; })),
                    ("DeepRadiusRising", p => { deep(p); p.radiusCurve = Ramp(0.5f, 1); }),
                    ("DeepTail11", p => { deep(p); foreach (var f in tailFields) f.set(p); p.version = VRCPhysBoneBase.Version.Version_1_1; }),
                })
                .ToArray();
            var tail = new[] { new Vector3(0, -0.05f, -0.12f), new Vector3(0, -0.08f, -0.1f), new Vector3(0, -0.1f, -0.06f), new Vector3(0, -0.1f, 0) };
            var all = probes.Select(p => (p.name, p.dir, p.set, bones: (Vector3[])null))
                .Concat(bent.Select(b => (b.name, dir: Vector3.up, b.set, bones: tail)))
                .Select((p, i) => (p.name, p.dir, p.set, p.bones, at: new Vector3((i - probes.Length / 2) * 0.05f, 0.3f, 0)))
                .Concat(partial.Select((p, j) => (p.name, p.dir, p.set, bones: (Vector3[])null, at: new Vector3((j - partial.Length / 2) * 0.05f, 0.3f, -0.15f))))
                .Concat(swung.Select((p, j) => (p.name, p.dir, p.set, bones: (Vector3[])null, at: new Vector3((j - swung.Length / 2) * 0.05f, 0.3f, -0.3f))))
                .Concat(deepRow.Select((p, j) => (p.name, dir: Vector3.up, p.set, bones: tail, at: new Vector3((j - deepRow.Length / 2) * 0.05f, 0.3f, -0.45f))))
                .ToArray();
            for (int i = 0; i < all.Length; i++)
            {
                var (name, dir, set, bones, at) = all[i];
                var parent = t["Head"];
                for (int k = 0; k <= (bones?.Length ?? 3); k++)
                {
                    var go = new GameObject(k == 0 ? name : $"{name}.{k}");
                    go.transform.SetParent(parent, false);
                    go.transform.localPosition = k == 0 ? at : bones?[k - 1] ?? Vector3.up * 0.1f;
                    if (k == 0) go.transform.localRotation = Quaternion.FromToRotation(Vector3.up, dir);
                    parent = go.transform;
                }
                var root = t["Head"].Find(name);
                var pb = root.gameObject.AddComponent<VRCPhysBone>();
                pb.version = VRCPhysBoneBase.Version.Version_1_1;
                pb.integrationType = VRCPhysBoneBase.IntegrationType.Simplified;
                pb.pull = 0.2f; pb.spring = 0.2f; pb.stiffness = 0.2f; pb.gravity = 0; pb.gravityFalloff = 0; pb.immobile = 0;
                pb.limitType = VRCPhysBoneBase.LimitType.None; pb.radius = 0;
                pb.allowCollision = VRCPhysBoneBase.AdvancedBool.True;
                pb.allowGrabbing = VRCPhysBoneBase.AdvancedBool.False;
                pb.allowPosing = VRCPhysBoneBase.AdvancedBool.False;
                if (bones != null) { pb.version = VRCPhysBoneBase.Version.Version_1_0; pb.spring = 0.4f; pb.gravity = 0.4f; }
                set(pb);
            }
        }

        static float[] Even(int bones) => Enumerable.Repeat(0.3f / bones, bones).ToArray();
        static readonly float[] LongThenShort = { 0.11f, 0.025f, 0.025f, 0.025f, 0.025f };
        static void Hair30(VRCPhysBone p) { p.gravity = 0.9f; p.gravityFalloff = 0.8f; p.maxStretch = 0.5f; p.stretchMotion = 0.15f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 40; }
        static void Hair70(VRCPhysBone p) { p.pull = 0.05f; p.spring = 0.7f; p.stiffness = 0.1f; p.immobile = 0.1f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 40; }
        static void OneBone(VRCPhysBone p, float spring) { p.pull = 0.04f; p.spring = spring; p.endpointPosition = new Vector3(0, 0.04f, 0); }

        // Each chain's name says what it varies from advanced integration at pull 0.1 and spring 0.3. `end`: the fields of a
        // chain of one bone and an endpoint hanging from the chain's last bone.
        public static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] JumpChains =
        {
            ("Advanced", Vector3.down, Even(3), 1, p => { }, null),
            ("AdvancedLevel", Vector3.forward, Even(3), 1, p => { }, null),
            ("Simplified", Vector3.down, Even(3), 1, p => { p.integrationType = VRCPhysBoneBase.IntegrationType.Simplified; p.spring = 0.2f; }, null),
            ("Spring70", Vector3.down, Even(3), 1, p => p.spring = 0.7f, null),
            ("Spring90", Vector3.down, Even(3), 1, p => p.spring = 0.9f, null),
            ("Spring95", Vector3.down, Even(3), 1, p => p.spring = 0.95f, null),
            ("Spring100", Vector3.down, Even(3), 1, p => p.spring = 1, null),
            ("Spring70Stiff15", Vector3.down, Even(3), 1, p => { p.spring = 0.7f; p.stiffness = 0.15f; }, null),
            ("Gravity100", Vector3.forward, Even(3), 1, p => p.gravity = 1, null),
            ("Gravity100Falloff100", Vector3.forward, Even(3), 1, p => { p.gravity = 1; p.gravityFalloff = 1; }, null),
            ("Immobile30", Vector3.down, Even(3), 1, p => p.immobile = 0.3f, null),
            ("Angle45", Vector3.forward, Even(3), 1, p => { p.gravity = 0.6f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 45; }, null),
            ("Polar60x20", Vector3.down, Even(3), 1, p => { p.limitType = VRCPhysBoneBase.LimitType.Polar; p.maxAngleX = 60; p.maxAngleZ = 20; }, null),
            ("Stretch50Motion10", Vector3.down, Even(3), 1, p => { p.maxStretch = 0.5f; p.stretchMotion = 0.1f; }, null),
            ("FiveBones", Vector3.down, Even(5), 1, p => { }, null),
            ("OneBone", Vector3.down, Even(1), 1, p => { }, null),
            ("OneBoneSpring85", Vector3.down, new[] { 0.04f }, 1, p => OneBone(p, 0.85f), null),
            ("OneBoneSpring90", Vector3.down, new[] { 0.04f }, 1, p => OneBone(p, 0.9f), null),
            ("OneBoneSpring95", Vector3.down, new[] { 0.04f }, 1, p => OneBone(p, 0.95f), null),
            ("OneBoneSpring98", Vector3.down, new[] { 0.04f }, 1, p => OneBone(p, 0.98f), null),
            ("OneBoneSpring100", Vector3.down, new[] { 0.04f }, 1, p => OneBone(p, 1), null),
            ("OneBoneSpring100Polar", Vector3.down, new[] { 0.04f }, 1, p => { OneBone(p, 1); p.limitType = VRCPhysBoneBase.LimitType.Polar; p.maxAngleX = 55; p.maxAngleZ = 15; }, null),
            ("ShortBones", Vector3.down, LongThenShort, 1, p => { }, null),
            ("ShortBonesHair30", Vector3.down, LongThenShort, 1, Hair30, null),
            ("Branches", Vector3.down, LongThenShort, 3, p => { }, null),
            ("BranchesHair30", Vector3.down, LongThenShort, 3, p => { Hair30(p); p.radius = 0.015f; }, null),
            ("HairSpring30", Vector3.down, Even(5), 1, Hair30, null),
            ("HairSpring70", Vector3.down, Even(5), 1, Hair70, null),
            ("HairSpring70Curves", Vector3.down, Even(5), 1, p => { Hair70(p); p.springCurve = Ramp(0.8f, 1); p.stiffnessCurve = Ramp(1, 0.5f); p.limitRotation = new Vector3(-20, 0, 0); }, null),
            ("HairSpring70Gravity", Vector3.down, Even(5), 1, p => { p.pull = 0.05f; p.spring = 0.7f; p.stiffness = 0.25f; p.immobile = 0.4f; p.gravity = 0.5f; p.gravityFalloff = 0.6f; }, null),
            ("SimplifiedWorld", Vector3.down, Even(3), 1, p => { p.integrationType = VRCPhysBoneBase.IntegrationType.Simplified; p.spring = 0.25f; p.gravity = 0.8f; p.immobileType = VRCPhysBoneBase.ImmobileType.World; p.immobile = 0.4f; }, null),
            ("Tail", Vector3.back, Even(6), 1,
                p => { p.pull = 0.25f; p.stiffness = 0.3f; p.gravity = 0.25f; p.gravityFalloff = 0.7f; p.immobile = 0.15f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 35; },
                p => { p.integrationType = VRCPhysBoneBase.IntegrationType.Simplified; p.spring = 0.25f; p.gravity = 0.8f; p.immobileType = VRCPhysBoneBase.ImmobileType.World; p.immobile = 0.4f;
                       p.limitType = VRCPhysBoneBase.LimitType.Polar; p.maxAngleX = 150; p.maxAngleZ = 25; p.limitRotation = new Vector3(0, -60, 0); p.endpointPosition = new Vector3(0, 0.12f, 0); }),
        };

        // Without gravity or stiffness unless `fields` sets them, so by default only the jump moves them. They hang 10° off
        // vertical, since a jump exactly along a bone leaves the way it turns to rounding. A root with several children stays,
        // so each branch is two bones.
        static (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] JumpCases(string[] kinds, Action<VRCPhysBone> fields) =>
            (from length in new[] { 0.02f, 0.04f, 0.06f, 0.1f, 0.2f }
             from kind in kinds
             from limit in new[] { false, true }
             select ($"{kind}{Mathf.RoundToInt(length * 100)}{(limit ? "Angle" : "")}", Quaternion.Euler(10, 0, 0) * Vector3.down,
                     kind == "Branches" ? new[] { length, length } : new[] { length }, kind == "Branches" ? 3 : 1,
                     (Action<VRCPhysBone>)(p =>
                     {
                         fields(p);
                         if (kind == "Endpoint") p.endpointPosition = new Vector3(0, length, 0);
                         if (limit) { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; }
                     }),
                     (Action<VRCPhysBone>)null)).ToArray();

        // Each at JumpBone's pull 0.1.
        static readonly (string name, Action<VRCPhysBone> set)[] JumpFields =
        {
            ("Stiff10Spring30", p => { p.stiffness = 0.1f; p.spring = 0.3f; }),
            ("Stiff10Spring70", p => { p.stiffness = 0.1f; p.spring = 0.7f; }),
            ("Stiff30Spring30", p => { p.stiffness = 0.3f; p.spring = 0.3f; }),
            ("Stiff30Spring70", p => { p.stiffness = 0.3f; p.spring = 0.7f; }),
            ("Immobile10Spring30", p => { p.immobile = 0.1f; p.spring = 0.3f; }),
            ("Immobile10Spring70", p => { p.immobile = 0.1f; p.spring = 0.7f; }),
            ("Immobile40Spring30", p => { p.immobile = 0.4f; p.spring = 0.3f; }),
            ("Immobile40Spring70", p => { p.immobile = 0.4f; p.spring = 0.7f; }),
            ("Stretch50Motion15Spring30", p => { p.maxStretch = 0.5f; p.stretchMotion = 0.15f; p.spring = 0.3f; }),
            ("Gravity90Falloff80Spring30", p => { p.gravity = 0.9f; p.gravityFalloff = 0.8f; p.spring = 0.3f; }),
        };

        // Stiffness and immobile together, each at JumpBone's pull 0.1.
        static readonly (string name, Action<VRCPhysBone> set)[] JumpStiffImmobile =
            (from stiffness in new[] { 0.1f, 0.3f }
             from immobile in new[] { 0.1f, 0.4f }
             from spring in new[] { 0.3f, 0.7f }
             select ($"Stiff{Mathf.RoundToInt(stiffness * 100)}Immobile{Mathf.RoundToInt(immobile * 100)}Spring{Mathf.RoundToInt(spring * 100)}",
                     (Action<VRCPhysBone>)(p => { p.stiffness = stiffness; p.immobile = immobile; p.spring = spring; })))
            .ToArray();

        // Short bones whose parent is a simulated bone, which swings farther in a step than they are long, not a root only
        // the jump moves.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] JumpBehind =
            (from length in new[] { 0.02f, 0.04f, 0.06f }
             from field in new (string name, Action<VRCPhysBone> set)[]
             {
                 ("", p => { }),
                 ("Stretch50Motion15", p => { p.maxStretch = 0.5f; p.stretchMotion = 0.15f; }),
                 ("Gravity90Falloff80", p => { p.gravity = 0.9f; p.gravityFalloff = 0.8f; }),
                 ("Angle30", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; }),
             }
             select ($"Bone10Then{Mathf.RoundToInt(length * 100)}{field.name}", Quaternion.Euler(10, 0, 0) * Vector3.down, new[] { 0.1f, length }, 1, field.set,
                     (Action<VRCPhysBone>)null))
            .Concat(
                from field in new (string name, Action<VRCPhysBone> set)[]
                {
                    ("", p => { }),
                    ("SpringCurve", p => p.springCurve = Ramp(0.8f, 1)),
                    ("StiffCurve", p => p.stiffnessCurve = Ramp(1, 0.5f)),
                    ("Angle40", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 40; }),
                    ("Angle40Rotated20", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 40; p.limitRotation = new Vector3(-20, 0, 0); }),
                }
                select ($"FiveBones6Spring70Stiff10{field.name}", Quaternion.Euler(10, 0, 0) * Vector3.down, Even(5), 1,
                        (Action<VRCPhysBone>)(p => { p.spring = 0.7f; p.stiffness = 0.1f; field.set(p); }), (Action<VRCPhysBone>)null))
            .ToArray();

        // Chains resting under a tilted parent, where gravity pulls across their rest direction, so whether stiffness, with or
        // without falloff, holds them along it shows apart from any motion; immobile, which only scales a parent's motion,
        // is the control.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] Resting =
            (from shape in new (string name, float[] bones)[] { ("OneBone6", new[] { 0.06f }), ("FiveBones6", Even(5)) }
             from pull in new[] { 0.05f, 0.1f }
             from falloff in new[] { 0.6f, 0f }
             from hold in new (string name, Action<VRCPhysBone> set)[]
             {
                 ("", p => { }),
                 ("Stiff25", p => p.stiffness = 0.25f),
                 ("Immobile40", p => p.immobile = 0.4f),
                 ("Stiff25Immobile40", p => { p.stiffness = 0.25f; p.immobile = 0.4f; }),
             }
             select ($"{shape.name}Pull{Mathf.RoundToInt(pull * 100)}Gravity50Falloff{Mathf.RoundToInt(falloff * 100)}{hold.name}", Vector3.down, shape.bones, 1,
                     (Action<VRCPhysBone>)(p => { p.pull = pull; p.spring = 0.7f; p.gravity = 0.5f; p.gravityFalloff = falloff; hold.set(p); }),
                     (Action<VRCPhysBone>)null))
            .ToArray();

        // Chains on a parent that never moves, so in the steps before the first recorded frame only a collider they start
        // against moves them: a capsule or sphere of 6 cm radius whose surface a 5 mm bone's root sits 1 or 4 mm inside,
        // its chain leading out at 0, 45 or 75 degrees from the surface's normal, so the first bone's own end is clear; a
        // first bone that passes the collider with only its middle inside; a capsule that treats bones as spheres; and an
        // inside-bounds sphere that holds a bone's end but not all of its radius. With them, chains rooted on a child of
        // another chain's root, under gravity or against a capsule, beside the same branches with no second chain. Last, roots
        // 3.5 cm inside, and version 1.0 chains at 4 mm and 3.5 cm, to part the version from the depth.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] Starting =
            (from shape in new[] { VRCPhysBoneColliderBase.ShapeType.Capsule, VRCPhysBoneColliderBase.ShapeType.Sphere }
             from angle in new[] { 0, 45, 75 }
             from depth in new[] { 1, 4 }
             select ($"{shape}Root{angle}Depth{depth}", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                     (Action<VRCPhysBone>)(p => { p.radius = 0.005f; Against(p, shape, -Normal(angle) * (0.06f - depth / 1000f)); }), (Action<VRCPhysBone>)null))
            .Concat(
                from shape in new[] { VRCPhysBoneColliderBase.ShapeType.Capsule, VRCPhysBoneColliderBase.ShapeType.Sphere }
                select ($"{shape}Middle", Vector3.forward, new[] { 0.05f, 0.02f, 0.02f }, 1,
                        (Action<VRCPhysBone>)(p => { p.radius = 0.005f; Against(p, shape, new Vector3(0, 0.025f, -0.062f)); }), (Action<VRCPhysBone>)null))
            .Concat(new (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[]
            {
                ("CapsuleBonesAsSpheresRoot75Depth4", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                 p => { p.radius = 0.005f; Against(p, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.056f, spheres: true); }, null),
                ("InsideRadius", Vector3.forward, new[] { 0.03f, 0.03f, 0.03f }, 1, p => { p.radius = 0.02f; Inside(p, Vector3.zero); }, null),
                ("InsideRadiusEndpoint", Vector3.forward, new[] { 0.03f, 0.03f }, 1,
                 p => { p.radius = 0.02f; p.endpointPosition = new Vector3(0, 0.03f, 0); Inside(p, Vector3.zero); }, null),
                ("InsideRadiusPolarImmobile40", Vector3.forward, new[] { 0.03f, 0.03f, 0.03f }, 1,
                 p => { p.radius = 0.02f; p.immobile = 0.4f; p.limitType = VRCPhysBoneBase.LimitType.Polar; p.maxAngleX = 20; p.maxAngleZ = 20; Inside(p, Vector3.zero); }, null),
                ("InsideOutRadius", Vector3.forward, new[] { 0.03f, 0.03f, 0.03f }, 1, p => { p.radius = 0.01f; Inside(p, Vector3.down * 0.015f); }, null),
                ("InsideOut", Vector3.forward, new[] { 0.03f, 0.03f, 0.03f }, 1, p => Inside(p, Vector3.down * 0.015f), null),
                ("Gravity50Branches", Vector3.forward, new[] { 0.04f, 0.04f }, 3, p => p.gravity = 0.5f, null),
                ("Gravity50Nested", Vector3.forward, new[] { 0.04f, 0.04f }, 3, p => { p.gravity = 0.5f; Nested(p, q => q.gravity = 0.5f); }, null),
                ("Gravity50NestedOverlap", Vector3.forward, new[] { 0.04f, 0.04f }, 3,
                 p => { p.gravity = 0.5f; p.ignoreOtherPhysBones = false; Nested(p, q => q.gravity = 0.5f); }, null),
                ("NestedCapsuleRoot75Depth1", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f, 0.02f }, 3,
                 p => Nested(p, q => { q.radius = 0.005f; Against(q, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.059f); }), null),
            })
            .Concat(
                from shape in new[] { VRCPhysBoneColliderBase.ShapeType.Capsule, VRCPhysBoneColliderBase.ShapeType.Sphere }
                from angle in new[] { 45, 75 }
                from deep in new[] { (depth: 35, v10: false), (depth: 4, v10: true), (depth: 35, v10: true) }
                select ($"{shape}Root{angle}Depth{deep.depth}{(deep.v10 ? "Version10" : "")}", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                        (Action<VRCPhysBone>)(p =>
                        {
                            p.radius = 0.005f;
                            if (deep.v10) p.version = VRCPhysBoneBase.Version.Version_1_0;
                            Against(p, shape, -Normal(angle) * (0.06f - deep.depth / 1000f));
                        }), (Action<VRCPhysBone>)null))
            .ToArray();

        // The Start row's capsule and sphere contacts at its root, with the fields of chains that start against a head
        // capsule one at a time and together: a spring of 0.73, a pull of 0.05, stiffness 0.13, immobile 0.07 and a 45 degree
        // angle limit; the combination deeper, at 45 degrees, under gravity, and on a chain rooted on a child of another's root.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] StartingFields =
            (from field in new (string name, Action<VRCPhysBone> set)[]
             {
                 ("Spring73", p => p.spring = 0.727f),
                 ("Pull5", p => p.pull = 0.053f),
                 ("Stiff13", p => p.stiffness = 0.133f),
                 ("Immobile7", p => p.immobile = 0.069f),
                 ("Angle45", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 45; }),
                 ("Spring73Pull5", p => { p.spring = 0.727f; p.pull = 0.053f; }),
                 ("Fields", HeadFields),
             }
             from shape in new[] { VRCPhysBoneColliderBase.ShapeType.Capsule, VRCPhysBoneColliderBase.ShapeType.Sphere }
             select ($"{field.name}{shape}Root75Depth4", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                     (Action<VRCPhysBone>)(p => { p.radius = 0.005f; field.set(p); Against(p, shape, -Normal(75) * 0.056f); }), (Action<VRCPhysBone>)null))
            .Concat(new (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[]
            {
                ("FieldsCapsuleRoot75Depth1", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                 p => { p.radius = 0.005f; HeadFields(p); Against(p, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.059f); }, null),
                ("FieldsCapsuleRoot75Depth10", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                 p => { p.radius = 0.005f; HeadFields(p); Against(p, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.05f); }, null),
                ("FieldsCapsuleRoot45Depth4", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                 p => { p.radius = 0.005f; HeadFields(p); Against(p, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(45) * 0.056f); }, null),
                ("FieldsShortCapsuleRoot75Depth4", Vector3.forward, new[] { 0.017f, 0.017f, 0.017f }, 1,
                 p => { p.radius = 0.005f; HeadFields(p); Against(p, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.056f); }, null),
                ("FieldsGravity57CapsuleRoot75Depth4", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                 p => { p.radius = 0.005f; HeadFields(p); p.gravity = 0.57f; Against(p, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.056f); }, null),
                ("FieldsNestedCapsuleRoot75Depth4", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f, 0.02f }, 3,
                 p => { HeadFields(p); Nested(p, q => { q.radius = 0.005f; HeadFields(q); Against(q, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.056f); }); }, null),
            })
            .ToArray();

        // Chains of three 2 cm bones under the head fields, without a collider, whose parent the harness turns in one step: free,
        // under a 30 degree angle or hinge limit, under each integration, at stiffness 0, 0.133 and 0.3.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] Turned =
            (from limit in new (string name, Action<VRCPhysBone> set)[]
             {
                 ("Free", p => p.limitType = VRCPhysBoneBase.LimitType.None),
                 ("Angle30", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 30; }),
                 ("Hinge30", p => { p.limitType = VRCPhysBoneBase.LimitType.Hinge; p.maxAngleX = 30; }),
             }
             from integration in new[] { VRCPhysBoneBase.IntegrationType.Advanced, VRCPhysBoneBase.IntegrationType.Simplified }
             from stiffness in new[] { 0f, 0.133f, 0.3f }
             select ($"{limit.name}{integration}Stiff{Mathf.RoundToInt(stiffness * 100)}", Vector3.down, new[] { 0.02f, 0.02f, 0.02f }, 1,
                     (Action<VRCPhysBone>)(p =>
                     {
                         p.radius = 0.005f; HeadFields(p); limit.set(p); p.stiffness = stiffness; p.integrationType = integration;
                     }), (Action<VRCPhysBone>)null))
            .ToArray();

        // Chains whose first bone a 6 cm collider takes past its limit: an angle, hinge or polar limit under each integration,
        // with the collider straight across the chain, so the push stays in the hinge's plane and along the polar limit's X,
        // or turned 45 degrees about it, so it leaves that plane and reaches the polar limit's Z. The collider is on the
        // chains' row, or on the row `colliders` names, placed for where it ends up once the harness has moved both rows,
        // which moves the chains `shift` from it.
        static (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] LimitPushed(string colliders, Vector3 shift, float gravity) =>
            (from limit in new (string name, Action<VRCPhysBone> set)[]
             {
                 ("Angle45", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 45; }),
                 ("Hinge45", p => { p.limitType = VRCPhysBoneBase.LimitType.Hinge; p.maxAngleX = 45; }),
                 ("Polar45x30", p => { p.limitType = VRCPhysBoneBase.LimitType.Polar; p.maxAngleX = 45; p.maxAngleZ = 30; }),
             }
             from integration in new[] { VRCPhysBoneBase.IntegrationType.Advanced, VRCPhysBoneBase.IntegrationType.Simplified }
             from shape in new[] { VRCPhysBoneColliderBase.ShapeType.Capsule, VRCPhysBoneColliderBase.ShapeType.Sphere }
             from around in new[] { 0, 45 }
             from depth in new[] { 10, 15 }
             select ($"{limit.name}{integration}{shape}Around{around}Depth{depth}", Vector3.forward, new[] { 0.02f, 0.02f, 0.02f }, 1,
                     (Action<VRCPhysBone>)(p =>
                     {
                         p.radius = 0.005f; HeadFields(p); limit.set(p); p.integrationType = integration; p.gravity = gravity;
                         var at = -Normal(75) * (0.06f - depth / 1000f);
                         if (colliders == null) Against(p, shape, at, around: around);
                         else Against(p, shape, at, around: around, holder: (p.transform.parent.parent.Find(colliders) ?? throw new Exception($"{colliders} comes after its chains")), shift: shift);
                     }), (Action<VRCPhysBone>)null))
            .ToArray();

        // Where the colliders brought onto resting chains start: out of their reach, above them.
        static readonly Vector3 PushAway = new Vector3(0, 0.5f, 0);

        // Rows of those chains, each ending up where the LimitPush row's sit on their colliders: there from load (LimitPush);
        // with the colliders brought onto them on frame 300, onto chains that rest when they arrive (LatePush), or that
        // gravity holds sagging toward where they arrive, so the push works against that pull (LatePushGravity, its row
        // turned over); or brought onto resting colliders by a jump of their parent on frame 300, along their bones, so they
        // arrive unturned (SlidePush), or down from above, so their bones trail into the collider against its push
        // (SwingPush). A row whose colliders move apart from it holds them on a row of their own.
        static readonly (string name, int frame, Vector3 from, Vector3 tilt, Vector3 by, (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] chains)[] PushRows =
            new[]
            {
                (name: "LimitPush", gravity: 0f, tilt: Vector3.zero, chainsBy: Vector3.zero, collidersBy: Vector3.zero),
                (name: "LatePush", gravity: 0f, tilt: Vector3.zero, chainsBy: Vector3.zero, collidersBy: -PushAway),
                (name: "LatePushGravity", gravity: 0.57f, tilt: new Vector3(0, 0, 180), chainsBy: Vector3.zero, collidersBy: -PushAway),
                (name: "SlidePush", gravity: 0f, tilt: Vector3.zero, chainsBy: new Vector3(0, 0, -0.05f), collidersBy: Vector3.zero),
                (name: "SwingPush", gravity: 0f, tilt: Vector3.zero, chainsBy: new Vector3(0, -0.2f, 0), collidersBy: Vector3.zero),
            }
            .SelectMany((r, i) =>
            {
                var at = new Vector3(-2.5f, 1.6f, -2.45f - 0.4f * i);
                int frame(Vector3 by) => by == Vector3.zero ? int.MaxValue : 300;
                if (r.chainsBy == r.collidersBy)
                    return new[] { (r.name, frame(r.chainsBy), at - r.chainsBy, r.tilt, r.chainsBy, LimitPushed(null, Vector3.zero, r.gravity)) };
                var colliders = $"{r.name}Colliders";
                return new[]
                {
                    (colliders, frame(r.collidersBy), at - r.collidersBy, Vector3.zero, r.collidersBy,
                     new (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[0]),
                    (r.name, frame(r.chainsBy), at - r.chainsBy, r.tilt, r.chainsBy, LimitPushed(colliders, r.chainsBy - r.collidersBy, r.gravity)),
                };
            })
            .ToArray();

        static void HeadFields(VRCPhysBone p)
        {
            p.spring = 0.727f; p.pull = 0.053f; p.stiffness = 0.133f; p.immobile = 0.069f;
            p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 45;
        }

        // Chains whose radius curve rises from half the radius to all of it or falls from all to half, on a parent that never
        // moves. Each inside-bounds sphere's wall is placed where the bones' radius meets it only if the curve is read at
        // some depths: by bone count or by distance from the root, at a bone's own depth or its parent's.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] RadiusCurves =
            (from c in new[]
             {
                 (name: "RisingEndpoint", bones: new[] { 0.034f }, endpoint: true, rising: true, wall: 0.106f),
                 (name: "RisingThree", bones: Over68(3), endpoint: false, rising: true, wall: 0.106f),
                 (name: "RisingFive", bones: Over68(5), endpoint: false, rising: true, wall: 0.108f),
                 (name: "FallingEndpoint", bones: new[] { 0.034f }, endpoint: true, rising: false, wall: 0.095f),
                 (name: "FallingThree", bones: Over68(3), endpoint: false, rising: false, wall: 0.105f),
                 (name: "FallingFive", bones: Over68(5), endpoint: false, rising: false, wall: 0.1145f),
                 (name: "FallingFiveInterior", bones: Over68(5), endpoint: false, rising: false, wall: 0.111f),
                 (name: "FallingUneven", bones: new[] { 0.034f, 0.017f, 0.017f }, endpoint: false, rising: false, wall: 0.09f),
             }
             select ($"Inside{c.name}", Vector3.forward, c.bones, 1, (Action<VRCPhysBone>)(p =>
             {
                 RadiusCurve(p, c.rising, c.endpoint, 0.036f);
                 Inside(p, new Vector3(0, c.rising ? 0 : 0.088f, -0.03f), c.wall);
             }), (Action<VRCPhysBone>)null))
            .Concat(
                from rising in new[] { true, false }
                from shape in new[] { (name: "Endpoint", bones: new[] { 0.034f }, endpoint: true), (name: "Three", bones: Over68(3), endpoint: false),
                                      (name: "Five", bones: Over68(5), endpoint: false) }
                select ($"Capsule{(rising ? "Rising" : "Falling")}{shape.name}", Vector3.forward, shape.bones, 1, (Action<VRCPhysBone>)(p =>
                {
                    RadiusCurve(p, rising, shape.endpoint, 0.012f);
                    Against(p, VRCPhysBoneColliderBase.ShapeType.Capsule, -Normal(75) * 0.064f);
                }), (Action<VRCPhysBone>)null))
            .ToArray();

        // The same chains at version 1.0.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] RadiusCurves10 =
            RadiusCurves.Select(c => (c.name, c.dir, c.bones, c.branches,
                                      (Action<VRCPhysBone>)(p => { c.set(p); p.version = VRCPhysBoneBase.Version.Version_1_0; }), c.end)).ToArray();

        // Each sphere's wall crosses the farthest end bone at its full radius, so a push moves the chain past the 1% bound;
        // the two whose sphere sits on an inactive object show whether such a collider pushes.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] SiblingChains =
            (from type in new[] { VRCPhysBoneBase.MultiChildType.Ignore, VRCPhysBoneBase.MultiChildType.First, VRCPhysBoneBase.MultiChildType.Average }
             from branches in new[] { 2, 3 }
             from rising in new[] { false, true }
             select (name: $"{type}{branches}{(rising ? "Rising" : "")}", bones: new[] { 0.05f }, branches, type, rising, set: (Action<VRCPhysBone>)(p => { })))
            .Concat(new[]
            {
                (name: "Ignore2Deep", bones: new[] { 0.03f, 0.03f }, branches: 2, type: VRCPhysBoneBase.MultiChildType.Ignore, rising: false, set: (Action<VRCPhysBone>)(p => { })),
                (name: "Ignore2DeepRising", bones: new[] { 0.03f, 0.03f }, branches: 2, type: VRCPhysBoneBase.MultiChildType.Ignore, rising: true, set: (Action<VRCPhysBone>)(p => { })),
                (name: "Ignore1", bones: new[] { 0.05f }, branches: 1, type: VRCPhysBoneBase.MultiChildType.Ignore, rising: false, set: (Action<VRCPhysBone>)(p => { })),
                (name: "Ignore2RisingPolarImmobile40", bones: new[] { 0.05f }, branches: 2, type: VRCPhysBoneBase.MultiChildType.Ignore, rising: true,
                 set: (Action<VRCPhysBone>)(p => { p.immobile = 0.4f; p.limitType = VRCPhysBoneBase.LimitType.Polar; p.maxAngleX = 20; p.maxAngleZ = 20; })),
                (name: "Ignore2Inactive", bones: new[] { 0.05f }, branches: 2, type: VRCPhysBoneBase.MultiChildType.Ignore, rising: false, set: (Action<VRCPhysBone>)ColliderOnInactiveChild),
                (name: "Ignore1Inactive", bones: new[] { 0.05f }, branches: 1, type: VRCPhysBoneBase.MultiChildType.Ignore, rising: false, set: (Action<VRCPhysBone>)ColliderOnInactiveChild),
            })
            .Select(c => ($"Inside{c.name}", Vector3.forward, c.bones, c.branches, (Action<VRCPhysBone>)(p =>
            {
                p.multiChildType = c.type;
                p.radius = SiblingRadius;
                if (c.rising) p.radiusCurve = Ramp(0.5f, 1);
                p.endpointPosition = new Vector3(0, SiblingEndpoint, 0);
                Inside(p, SiblingCentre, SiblingSphereRadius(c.bones, c.branches));
                c.set(p);
            }), (Action<VRCPhysBone>)null))
            .ToArray();

        // `Inside` puts every chain's sphere on the shared row object, so this one moves to an inactive object of its own.
        static void ColliderOnInactiveChild(VRCPhysBone p)
        {
            var c = (VRCPhysBoneCollider)p.colliders[0];
            if (c.shapeType != VRCPhysBoneColliderBase.ShapeType.Sphere) throw new ArgumentException("only a sphere's fields are copied");
            var off = new GameObject($"{p.name}Collider");
            off.transform.SetParent(c.transform, false);
            var moved = off.AddComponent<VRCPhysBoneCollider>();
            moved.shapeType = c.shapeType; moved.radius = c.radius; moved.insideBounds = c.insideBounds; moved.position = c.position;
            UnityEngine.Object.DestroyImmediate(c);
            off.SetActive(false);
            p.colliders = new List<VRCPhysBoneColliderBase> { moved };
        }

        const float SiblingRadius = 0.03f, SiblingEndpoint = 0.04f, SiblingCrossing = 0.0026f;
        static readonly Vector3 SiblingCentre = new Vector3(0, 0.06f, 0);

        static float SiblingSphereRadius(float[] bones, int branches) =>
            Enumerable.Range(0, branches)
                .Select(b => (BranchTilt(b, branches) * Vector3.up * bones[0] + Vector3.up * (bones.Skip(1).Sum() + SiblingEndpoint) - SiblingCentre).magnitude)
                .Max() + SiblingRadius - SiblingCrossing;

        static float[] Over68(int bones) => Enumerable.Repeat(0.068f / bones, bones).ToArray();

        static void RadiusCurve(VRCPhysBone p, bool rising, bool endpoint, float radius)
        {
            p.radius = radius;
            p.radiusCurve = rising ? Ramp(0.5f, 1) : Ramp(1, 0.5f);
            if (endpoint) p.endpointPosition = new Vector3(0, 0.034f, 0);
        }

        static Vector3 Normal(float degrees) => new Vector3(0, Mathf.Cos(degrees * Mathf.Deg2Rad), Mathf.Sin(degrees * Mathf.Deg2Rad));

        // A 6 cm collider at `at` from the chain's root along its own axes, on the row (a nested chain's too), a capsule 30 cm
        // long across the chain, both turned `around` degrees about the chain; or on the unturned row `holder`, placed `shift`
        // from there in that row's axes, for where it meets the chain once the harness has moved both rows.
        static void Against(VRCPhysBone p, VRCPhysBoneColliderBase.ShapeType shape, Vector3 at, bool spheres = false, float around = 0, Transform holder = null, Vector3 shift = default)
        {
            var row = p.transform.parent;
            if (row.GetComponent<VRCPhysBone>() != null) row = row.parent;
            var on = holder ?? row;
            var c = on.gameObject.AddComponent<VRCPhysBoneCollider>();
            c.shapeType = shape; c.radius = 0.06f; c.height = shape == VRCPhysBoneColliderBase.ShapeType.Capsule ? 0.3f : 0; c.bonesAsSpheres = spheres;
            var turn = Quaternion.Euler(0, around, 0);
            var placed = on.InverseTransformPoint(p.transform.TransformPoint(turn * at));
            c.position = on == row ? placed : placed + shift;
            c.rotation = Quaternion.Inverse(on.rotation) * p.transform.rotation * turn * Quaternion.Euler(0, 0, 90);
            p.colliders = new List<VRCPhysBoneColliderBase> { c };
        }

        // An inside-bounds sphere, of 10 cm radius unless given, centred at `at` from the chain's root along its own axes.
        static void Inside(VRCPhysBone p, Vector3 at, float radius = 0.1f)
        {
            var c = p.transform.parent.gameObject.AddComponent<VRCPhysBoneCollider>();
            c.shapeType = VRCPhysBoneColliderBase.ShapeType.Sphere; c.radius = radius; c.insideBounds = true;
            c.position = p.transform.localPosition + p.transform.localRotation * at;
            p.colliders = new List<VRCPhysBoneColliderBase> { c };
        }

        // A second chain, JumpBone's fields with `set`, rooted on the first bone of the middle branch.
        static void Nested(VRCPhysBone p, Action<VRCPhysBone> set) => JumpBone(p.transform.GetChild(1).gameObject, set);

        // A long bone and eight short ones after it under full gravity with full falloff, an angle limit and stretch, each
        // field left out in turn, leading back and a little down, down, or to the side; with a sphere beside the root that
        // holds it inside, a radius falling to nothing along the chain, a short endpoint, or three branches on the root.
        static readonly (string, Vector3)[] FalloffWays =
            { ("Back", new Vector3(0, -0.3f, -1).normalized), ("Down", Quaternion.Euler(10, 0, 0) * Vector3.down), ("Side", new Vector3(1, -0.3f, 0).normalized) };
        static readonly float[] FalloffBones = { 0.16f, 0.02f, 0.02f, 0.02f, 0.02f, 0.02f, 0.02f, 0.02f, 0.02f };
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] FalloffChains =
            (from way in FalloffWays
             from field in new (string name, int branches, Action<VRCPhysBone> set)[]
             {
                 ("Hair", 1, Hair100),
                 ("HairNoStretch", 1, p => { Hair100(p); p.maxStretch = 0; p.stretchMotion = 0; }),
                 ("HairNoLimit", 1, p => { Hair100(p); p.limitType = VRCPhysBoneBase.LimitType.None; }),
                 ("HairNoFalloff", 1, p => { Hair100(p); p.gravityFalloff = 0; }),
                 ("Falloff", 1, p => { p.gravity = 1; p.gravityFalloff = 1; }),
                 ("Stretch", 1, p => { p.maxStretch = 0.5f; p.stretchMotion = 0.1f; }),
                 ("Plain", 1, p => { }),
                 ("HairSphere", 1, p => { Hair100(p); FallingRadius(p); Against(p, VRCPhysBoneColliderBase.ShapeType.Sphere, new Vector3(0, 0, 0.05f)); }),
                 ("HairRadius", 1, p => { Hair100(p); FallingRadius(p); }),
                 ("HairEndpoint", 1, p => { Hair100(p); p.endpointPosition = new Vector3(0, 0.001f, 0); }),
                 ("HairBranches", 3, Hair100),
             }
             select ($"{field.name}{way.Item1}", way.Item2, FalloffBones, field.branches, field.set,
                     (Action<VRCPhysBone>)null)).ToArray();

        // FalloffChains' long and short bones bent at each short bone, in the plane they lead out in, out of it, or curling
        // back, under full gravity with full falloff, an angle limit and stretch, with falloff, the limit or stretch left out,
        // or under the angle limit alone.
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] BentChains =
            (from way in FalloffWays
             from bend in new[] { ("In", Quaternion.Euler(12, 0, 0)), ("Out", Quaternion.Euler(12, 0, 12)), ("Curl", Quaternion.Euler(-12, 0, 0)) }
             from field in new (string name, Action<VRCPhysBone> set)[]
             {
                 ("Hair", Hair100),
                 ("HairNoFalloff", p => { Hair100(p); p.gravityFalloff = 0; }),
                 ("HairNoLimit", p => { Hair100(p); p.limitType = VRCPhysBoneBase.LimitType.None; }),
                 ("FalloffAngle", p => { Hair100(p); p.maxStretch = 0; p.stretchMotion = 0; }),
                 ("Angle", p => { p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 45; }),
             }
             select ($"{field.name}{bend.Item1}{way.Item1}", way.Item2, FalloffBones, 1,
                     (Action<VRCPhysBone>)(p => { field.set(p); Bend(p.transform, bend.Item2); }), (Action<VRCPhysBone>)null)).ToArray();

        // A 10 cm bone, or two 5 cm bones with the second bent 30 degrees from the first, leading forward and level, 45
        // degrees down or up, or to the side, under gravity and falloff; on rows tilted at load and levelled on frame 300, so
        // each bone's rest orientation turns from its orientation at reset by the row's tilt.
        static readonly (string, Vector3)[] SettleWays =
            { ("Level", Vector3.forward), ("Down45", new Vector3(0, -1, 1).normalized), ("Up45", new Vector3(0, 1, 1).normalized), ("Side", Vector3.right) };
        static readonly (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] SettleChains =
            (from way in SettleWays
             from shape in new (string name, float[] bones, bool bent)[] { ("One", new[] { 0.1f }, false), ("Bent", new[] { 0.05f, 0.05f }, true) }
             from field in new (string name, float gravity, float falloff)[] { ("G100F100", 1, 1), ("G50F100", 0.5f, 1), ("G100F50", 1, 0.5f) }
             select ($"{shape.name}{field.name}{way.Item1}", way.Item2, shape.bones, 1,
                     (Action<VRCPhysBone>)(p =>
                     {
                         p.gravity = field.gravity; p.gravityFalloff = field.falloff;
                         if (shape.bent) p.transform.GetChild(0).localRotation = Quaternion.Euler(30, 0, 0);
                     }), (Action<VRCPhysBone>)null)).ToArray();

        static readonly (string name, Vector3 tilt)[] SettleTilts =
        {
            ("X10", new Vector3(10, 0, 0)), ("Xm10", new Vector3(-10, 0, 0)), ("X30", new Vector3(30, 0, 0)), ("Xm30", new Vector3(-30, 0, 0)),
            ("Y10", new Vector3(0, 10, 0)), ("Y30", new Vector3(0, 30, 0)), ("Y60", new Vector3(0, 60, 0)), ("Y90", new Vector3(0, 90, 0)),
            ("Z10", new Vector3(0, 0, 10)), ("Z30", new Vector3(0, 0, 30)),
        };

        // Turns each bone after the first by `bend` from the one before.
        static void Bend(Transform root, Quaternion bend)
        {
            for (var t = root.GetChild(0); t.childCount > 0; ) { t = t.GetChild(0); t.localRotation = bend; }
        }

        static void Hair100(VRCPhysBone p)
        {
            p.gravity = 1; p.gravityFalloff = 1; p.maxStretch = 0.5f; p.stretchMotion = 0.1f;
            p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 45;
        }

        static void FallingRadius(VRCPhysBone p) { p.radius = 0.02f; p.radiusCurve = Ramp(1, 0); }

        static readonly (string name, Vector3 dir)[] JumpWays = { ("Along", Vector3.down), ("Against", Vector3.up), ("Across", Vector3.forward) };

        // On the avatar's root, which loading leaves where the file holds it, so a row's parent moves only when the harness
        // jumps it: on the step after the first recorded frame, as a body's first animated pose moves what hangs from it, or
        // once its chains have settled.
        public static readonly (string name, int frame, Vector3 from, Vector3 tilt, Vector3 by, (string name, Vector3 dir, float[] bones, int branches, Action<VRCPhysBone> set, Action<VRCPhysBone> end)[] chains)[] JumpRows =
            new[]
            {
                ("Jump", 1, new Vector3(0, 1.6f, -0.45f), new Vector3(8, 0, 4), new Vector3(0, -0.08f, -0.02f), JumpChains),
                ("JumpLate", 300, new Vector3(0, 1.6f, -0.8f), new Vector3(8, 0, 4), new Vector3(0, -0.08f, -0.02f), JumpChains),
                ("Falloff", 1, new Vector3(5, 1.6f, -0.45f), new Vector3(8, 0, 4), new Vector3(0, -0.08f, -0.02f), FalloffChains),
                ("FalloffLate", 300, new Vector3(5, 1.6f, -1.05f), new Vector3(8, 0, 4), new Vector3(0, -0.08f, -0.02f), FalloffChains),
                ("Bent", 1, new Vector3(5, 1.6f, -1.65f), new Vector3(8, 0, 4), new Vector3(0, -0.08f, -0.02f), BentChains),
                ("BentLate", 300, new Vector3(5, 1.6f, -2.25f), new Vector3(8, 0, 4), new Vector3(0, -0.08f, -0.02f), BentChains),
            }.Concat(
                (from way in JumpWays
                 from size in new[] { 0.03f, 0.08f, 0.2f }
                 select (name: $"Jump{way.name}{Mathf.RoundToInt(size * 100)}", move: way.dir * size,
                         chains: JumpCases(new[] { "OneBone", "Endpoint", "Branches" }, p => { })))
                .Concat(
                    from way in JumpWays
                    from size in new[] { 0.08f, 0.2f }
                    from pull in new[] { 0f, 0.3f }
                    from spring in new[] { 0f, 0.9f }
                    select (name: $"Jump{way.name}{Mathf.RoundToInt(size * 100)}Pull{Mathf.RoundToInt(pull * 100)}Spring{Mathf.RoundToInt(spring * 100)}",
                            move: way.dir * size, chains: JumpCases(new[] { "OneBone", "Endpoint" }, p => { p.pull = pull; p.spring = spring; })))
                .Concat(
                    from way in JumpWays
                    from size in new[] { 0.08f, 0.2f }
                    from field in JumpFields
                    select (name: $"Jump{way.name}{Mathf.RoundToInt(size * 100)}{field.name}", move: way.dir * size,
                            chains: JumpCases(new[] { "OneBone", "Endpoint" }, field.set)))
                .Concat(
                    from way in JumpWays
                    from size in new[] { 0.08f, 0.2f }
                    select (name: $"Jump{way.name}{Mathf.RoundToInt(size * 100)}Behind", move: way.dir * size, chains: JumpBehind))
                .Concat(
                    from way in JumpWays
                    from size in new[] { 0.08f, 0.2f }
                    from field in JumpStiffImmobile
                    select (name: $"Jump{way.name}{Mathf.RoundToInt(size * 100)}{field.name}", move: way.dir * size,
                            chains: JumpCases(new[] { "OneBone", "Endpoint" }, field.set)))
                .Select((r, i) => (r.name, 300, new Vector3(0, 1.6f, -1.2f - 0.4f * i), Vector3.zero, r.move, r.chains)))
            // Tilted about the axis their chains' roots lie along, so leveling them on frame 300 turns each root in place.
            .Concat(new[] { 15, 30, 45 }.Select((deg, i) =>
                ($"Turn{deg}", 300, new Vector3(2.5f, 1.6f, -1.25f - 0.4f * i), new Vector3(deg, 0, 0), Vector3.zero, Turned)))
            .Concat(SettleTilts.Select((t, i) => ($"Settle{t.name}", 300, new Vector3(7.5f, 1.6f, -0.45f - 0.4f * i), t.tilt, Vector3.zero, SettleChains)))
            // Never reached, so the harness never levels them.
            .Concat(new[]
            {
                ("Rest8x4", int.MaxValue, new Vector3(2.5f, 1.6f, -0.45f), new Vector3(8, 0, 4), Vector3.zero, Resting),
                ("Rest20x10", int.MaxValue, new Vector3(2.5f, 1.6f, -0.85f), new Vector3(20, 0, 10), Vector3.zero, Resting),
                ("Start", int.MaxValue, new Vector3(-2.5f, 1.6f, -0.45f), Vector3.zero, Vector3.zero, Starting),
                ("RadiusCurve", int.MaxValue, new Vector3(-2.5f, 1.6f, -0.85f), Vector3.zero, Vector3.zero, RadiusCurves),
                ("RadiusCurve10", int.MaxValue, new Vector3(-2.5f, 1.6f, -1.25f), Vector3.zero, Vector3.zero, RadiusCurves10),
                ("Siblings", int.MaxValue, new Vector3(-2.5f, 1.6f, -1.65f), Vector3.zero, Vector3.zero, SiblingChains),
                ("StartFields", int.MaxValue, new Vector3(-2.5f, 1.6f, -2.05f), Vector3.zero, Vector3.zero, StartingFields),
            })
            .Concat(PushRows).ToArray();

        static Quaternion BranchTilt(int b, int branches) => branches > 1 ? Quaternion.Euler(0, 0, 25 * (b - (branches - 1) / 2f)) : Quaternion.identity;

        static void JumpBone(GameObject go, Action<VRCPhysBone> set)
        {
            var pb = go.AddComponent<VRCPhysBone>();
            pb.version = VRCPhysBoneBase.Version.Version_1_1;
            pb.integrationType = VRCPhysBoneBase.IntegrationType.Advanced;
            pb.pull = 0.1f; pb.spring = 0.3f; pb.stiffness = 0; pb.gravity = 0; pb.gravityFalloff = 0; pb.immobile = 0;
            pb.limitType = VRCPhysBoneBase.LimitType.None; pb.radius = 0;
            pb.allowCollision = VRCPhysBoneBase.AdvancedBool.True;
            pb.allowGrabbing = VRCPhysBoneBase.AdvancedBool.False;
            pb.allowPosing = VRCPhysBoneBase.AdvancedBool.False;
            set(pb);
        }

        static void Jumps(Transform root)
        {
            foreach (var (row, _, from, tilt, _, chains) in JumpRows)
            {
                var jump = new GameObject(row).transform;
                jump.SetParent(root, false);
                jump.localPosition = from;
                jump.localRotation = Quaternion.Euler(tilt);
                for (int i = 0; i < chains.Length; i++)
                {
                    var (chain, dir, bones, branches, set, end) = chains[i];
                    var name = row + chain;
                    var start = new GameObject(name);
                    start.transform.SetParent(jump, false);
                    start.transform.localPosition = new Vector3((i - chains.Length / 2) * 0.05f, 0, 0);
                    start.transform.localRotation = Quaternion.FromToRotation(Vector3.up, dir);
                    Transform last = null;
                    for (int b = 0; b < branches; b++)
                    {
                        var parent = start.transform;
                        for (int k = 0; k < bones.Length; k++)
                        {
                            var go = new GameObject(branches == 1 ? $"{name}.{k + 1}" : $"{name}.{b}.{k + 1}");
                            go.transform.SetParent(parent, false);
                            go.transform.localPosition = (k == 0 ? BranchTilt(b, branches) : Quaternion.identity) * Vector3.up * bones[k];
                            parent = go.transform;
                        }
                        last = parent;
                    }
                    JumpBone(start, set);
                    if (end == null) continue;
                    var hanging = new GameObject($"{name}End");
                    hanging.transform.SetParent(last, false);
                    JumpBone(hanging, end);
                }
            }
        }

        static void Advanced(VRCPhysBone p) => p.integrationType = VRCPhysBoneBase.IntegrationType.Advanced;

        static void Collide(VRCPhysBone p, VRCPhysBoneColliderBase.ShapeType shape, float radius, float height, Vector3 pos, Quaternion rot, bool inside = false, bool spheres = false)
        {
            var c = p.transform.parent.gameObject.AddComponent<VRCPhysBoneCollider>();
            c.shapeType = shape; c.radius = radius; c.height = height; c.insideBounds = inside; c.bonesAsSpheres = spheres;
            c.position = p.transform.localPosition + pos;
            c.rotation = rot;
            p.gravity = 0.4f;
            p.colliders = new List<VRCPhysBoneColliderBase> { c };
        }

        // One collider per stored state and placement rule: custom and automatic with a bone, disabled with one, a foot, a finger
        // (its sender on the bone's parent), and the defaults, automatic without a bone, which place no sender.
        static void Colliders(VRCAvatarDescriptor d, Dictionary<string, Transform> t)
        {
            VRCAvatarDescriptor.ColliderConfig C(VRCAvatarDescriptor.ColliderConfig.State state, string bone, float radius, float height, Vector3 position, Quaternion rotation) =>
                new VRCAvatarDescriptor.ColliderConfig { state = state, transform = t[bone], radius = radius, height = height, position = position, rotation = rotation };
            var custom = VRCAvatarDescriptor.ColliderConfig.State.Custom;
            d.collider_head = C(custom, "Head", 0.09f, 0.22f, new Vector3(0, 0.1f, 0), Quaternion.identity);
            d.collider_torso = C(VRCAvatarDescriptor.ColliderConfig.State.Automatic, "Chest", 0.14f, 0.4f, new Vector3(0, 0.05f, 0), Quaternion.Euler(0, 0, 90));
            d.collider_handL = C(custom, "LeftHand", 0.05f, 0.15f, new Vector3(-0.05f, 0, 0), Quaternion.Euler(0, 0, 90));
            d.collider_handR = C(VRCAvatarDescriptor.ColliderConfig.State.Disabled, "RightHand", 0.05f, 0.15f, Vector3.zero, Quaternion.identity);
            d.collider_footL = C(custom, "LeftToes", 0.04f, 0, new Vector3(0, 0, 0.02f), Quaternion.identity);
            d.collider_fingerIndexL = C(custom, "LeftHandTip", 0.015f, 0.1f, Vector3.zero, Quaternion.Euler(0, 0, 90));
        }

        static void Contacts(Dictionary<string, Transform> t)
        {
            var sender = t["LeftHand"].gameObject.AddComponent<VRCContactSender>();
            sender.shapeType = ContactBase.ShapeType.Sphere; sender.radius = 0.06f; sender.position = new Vector3(-0.06f, 0, 0);
            sender.collisionTags = new List<string> { "AWHand" };
            var receiver = t["ProxReceiver"].gameObject.AddComponent<VRCContactReceiver>();
            receiver.shapeType = ContactBase.ShapeType.Sphere; receiver.radius = 0.2f;
            receiver.collisionTags = new List<string> { "AWHand" };
            receiver.allowSelf = true; receiver.allowOthers = false;
            receiver.receiverType = ContactReceiver.ReceiverType.Proximity;
            receiver.parameter = "Proximity";
            var touch = t["ProxReceiver"].gameObject.AddComponent<VRCContactReceiver>();
            touch.shapeType = ContactBase.ShapeType.Capsule; touch.radius = 0.08f; touch.height = 0.3f;
            touch.collisionTags = new List<string> { "AWHand" };
            touch.allowSelf = true;
            touch.receiverType = ContactReceiver.ReceiverType.OnEnter;
            touch.parameter = "Touched";

            // Touches nothing and moves nothing: it only carries the component fields the animator's curves bind.
            var probe = new GameObject("Probe");
            probe.transform.SetParent(t["Hips"].root, false);
            var constraint = probe.AddComponent<VRCPositionConstraint>();
            constraint.Sources.Add(new VRCConstraintSource { SourceTransform = t["Hips"], Weight = 1 });
            constraint.IsActive = true;
            var nobodySends = probe.AddComponent<VRCContactSender>();
            nobodySends.shapeType = ContactBase.ShapeType.Sphere; nobodySends.radius = 0.05f;
            nobodySends.collisionTags = new List<string> { "AWNobody" };
            var nobodyHears = probe.AddComponent<VRCContactReceiver>();
            nobodyHears.shapeType = ContactBase.ShapeType.Sphere; nobodyHears.radius = 0.1f;
            nobodyHears.collisionTags = new List<string> { "AWNobodyElse" };
            nobodyHears.receiverType = ContactReceiver.ReceiverType.Proximity;
            nobodyHears.parameter = "NobodyHeard";
        }

        static ExprParam P(string name, VRCExpressionParameters.ValueType type, float def, bool saved = true, bool synced = true) =>
            new ExprParam { name = name, valueType = type, defaultValue = def, saved = saved, networkSynced = synced };

        static VRCExpressionParameters Parameters()
        {
            var p = ScriptableObject.CreateInstance<VRCExpressionParameters>();
            const VRCExpressionParameters.ValueType B = VRCExpressionParameters.ValueType.Bool, I = VRCExpressionParameters.ValueType.Int, F = VRCExpressionParameters.ValueType.Float;
            p.parameters = new[]
            {
                P("Hat", B, 0), P("Outfit", I, 0), P("Smile", F, 0), P("Hue", F, 0.25f, saved: false),
                P("PuppetX", F, 0, saved: false), P("PuppetY", F, 0, saved: false),
                P("Up", F, 0, saved: false), P("Right", F, 0, saved: false), P("Down", F, 0, saved: false), P("Left", F, 0, saved: false),
                P("Wave", B, 0, saved: false), P("InPuppets", B, 0, saved: false, synced: false),
                P("Counter", I, 0, saved: false, synced: false), P("Rand", F, 0, saved: false), P("Copied", F, 0, saved: false),
                P("Setter", B, 0, saved: false), P("Local", B, 0, saved: false, synced: false), P("Chance", B, 0, saved: false),
                P("Swap", B, 0, saved: false), P("Flip", B, 0, saved: false), P("Pose", B, 0, saved: false), P("Dial", F, 0, saved: false),
            };
            AssetDatabase.CreateAsset(p, $"{Dir}/Parameters.asset");
            return p;
        }

        static Control C(string name, Control.ControlType type, string param, float value = 1, params string[] sub) => new Control
        {
            name = name, type = type, value = value,
            parameter = new Control.Parameter { name = param ?? "" },
            subParameters = sub.Select(s => new Control.Parameter { name = s }).ToArray(),
            labels = new Control.Label[type == Control.ControlType.FourAxisPuppet || type == Control.ControlType.TwoAxisPuppet ? 4 : 0],
        };

        static VRCExpressionsMenu Menu(VRCExpressionParameters parameters)
        {
            var puppets = ScriptableObject.CreateInstance<VRCExpressionsMenu>();
            puppets.Parameters = parameters;
            puppets.controls = new List<Control>
            {
                C("Lean", Control.ControlType.TwoAxisPuppet, null, 1, "PuppetX", "PuppetY"),
                C("Blend", Control.ControlType.FourAxisPuppet, null, 1, "Up", "Right", "Down", "Left"),
                C("Swap", Control.ControlType.Toggle, "Swap"),
                C("Flip", Control.ControlType.Toggle, "Flip"),
                C("Pose", Control.ControlType.Toggle, "Pose"),
                C("Dial", Control.ControlType.RadialPuppet, null, 1, "Dial"),
            };
            AssetDatabase.CreateAsset(puppets, $"{Dir}/MenuPuppets.asset");
            var main = ScriptableObject.CreateInstance<VRCExpressionsMenu>();
            main.Parameters = parameters;
            main.controls = new List<Control>
            {
                C("Hat", Control.ControlType.Toggle, "Hat"),
                C("Outfit Red", Control.ControlType.Toggle, "Outfit", 1),
                C("Outfit Tint", Control.ControlType.Toggle, "Outfit", 2),
                C("Wave", Control.ControlType.Button, "Wave"),
                C("Smile", Control.ControlType.RadialPuppet, null, 1, "Smile"),
                C("Hue", Control.ControlType.RadialPuppet, null, 1, "Hue"),
            };
            var sub = C("Puppets", Control.ControlType.SubMenu, "InPuppets");
            sub.subMenu = puppets;
            main.controls.Add(sub);
            AssetDatabase.CreateAsset(main, $"{Dir}/Menu.asset");
            return main;
        }

        class Clips
        {
            readonly string path;
            public Clips(string path) { this.path = path; }
            public AnimationClip Make(string name, Action<AnimationClip> fill, float length = 0, bool loop = false, Action<AnimationClipSettings> settings = null)
            {
                var c = new AnimationClip { name = name };
                fill(c);
                var s = AnimationUtility.GetAnimationClipSettings(c);
                s.loopTime = loop;
                settings?.Invoke(s);
                AnimationUtility.SetAnimationClipSettings(c, s);
                AssetDatabase.CreateAsset(c, $"{path}/{name}.anim");
                return c;
            }
        }

        static void Quality(AnimationClip c, int rate, bool high)
        {
            c.frameRate = rate;
            var serialized = new SerializedObject(c);
            serialized.FindProperty("m_UseHighQualityCurve").boolValue = high;
            serialized.ApplyModifiedPropertiesWithoutUndo();
        }

        static void Curve(AnimationClip c, string path, Type type, string prop, params (float t, float v)[] keys)
        {
            var curve = new AnimationCurve(keys.Select(k => new Keyframe(k.t, k.v)).ToArray());
            for (int i = 0; i < curve.length; i++) AnimationUtility.SetKeyLeftTangentMode(curve, i, AnimationUtility.TangentMode.Auto);
            AnimationUtility.SetEditorCurve(c, EditorCurveBinding.FloatCurve(path, type, prop), curve);
        }

        static void Const(AnimationClip c, string path, Type type, string prop, float v) => Curve(c, path, type, prop, (0, v), (1 / 60f, v));

        static void Shape(AnimationClip c, string shape, float v) => Const(c, "Body", typeof(SkinnedMeshRenderer), "blendShape." + shape, v);

        static void Pos(AnimationClip c, string path, Vector3 p)
        {
            Const(c, path, typeof(Transform), "m_LocalPosition.x", p.x);
            Const(c, path, typeof(Transform), "m_LocalPosition.y", p.y);
            Const(c, path, typeof(Transform), "m_LocalPosition.z", p.z);
        }

        static void Scale(AnimationClip c, string path, Vector3 s)
        {
            Const(c, path, typeof(Transform), "m_LocalScale.x", s.x);
            Const(c, path, typeof(Transform), "m_LocalScale.y", s.y);
            Const(c, path, typeof(Transform), "m_LocalScale.z", s.z);
        }

        static void Color(AnimationClip c, string prop, Color col)
        {
            Const(c, "Body", typeof(SkinnedMeshRenderer), $"material.{prop}.r", col.r);
            Const(c, "Body", typeof(SkinnedMeshRenderer), $"material.{prop}.g", col.g);
            Const(c, "Body", typeof(SkinnedMeshRenderer), $"material.{prop}.b", col.b);
            Const(c, "Body", typeof(SkinnedMeshRenderer), $"material.{prop}.a", col.a);
        }

        sealed class Ctl
        {
            public readonly AnimatorController C;

            public Ctl(string name, params (string, AnimatorControllerParameterType)[] parameters)
            {
                C = AnimatorController.CreateAnimatorControllerAtPath($"{Dir}/{name}.controller");
                C.RemoveLayer(0);
                foreach (var (n, ty) in parameters) C.AddParameter(n, ty);
            }

            public AnimatorControllerLayer Layer(string name, AnimatorLayerBlendingMode mode = AnimatorLayerBlendingMode.Override, AvatarMask mask = null, float weight = 1)
            {
                var sm = new AnimatorStateMachine { name = name, hideFlags = HideFlags.HideInHierarchy };
                AssetDatabase.AddObjectToAsset(sm, C);
                var l = new AnimatorControllerLayer { name = name, stateMachine = sm, defaultWeight = weight, blendingMode = mode, avatarMask = mask };
                C.AddLayer(l);
                return l;
            }

            public BlendTree Tree(string name, BlendTreeType type, string px, string py = null)
            {
                var bt = new BlendTree { name = name, blendType = type, blendParameter = px, blendParameterY = py ?? px, useAutomaticThresholds = false, hideFlags = HideFlags.HideInHierarchy };
                AssetDatabase.AddObjectToAsset(bt, C);
                return bt;
            }
        }

        static AnimatorState CaseState(AnimatorStateMachine sm, AnimatorState off, string name, Motion m, int id, bool writeDefaults)
        {
            var s = sm.AddState($"{id} {name}");
            s.writeDefaultValues = writeDefaults; s.motion = m;
            Go(off, s, 0).AddCondition(AnimatorConditionMode.Equals, id, CaseParameter);
            Go(s, off, 0).AddCondition(AnimatorConditionMode.NotEqual, id, CaseParameter);
            return s;
        }

        static BlendTree Tree1D(Ctl c, Motion a, Motion b, string parameter = BlendX)
        {
            var t = c.Tree("1D", BlendTreeType.Simple1D, parameter);
            t.AddChild(a, 0); t.AddChild(b, 1);
            return t;
        }

        static BlendTree Tree2D(Ctl c, BlendTreeType type, Motion left, Motion right, Motion up, Motion down, Motion centre)
        {
            var t = c.Tree(type.ToString(), type, BlendU, BlendY);
            t.AddChild(left, new Vector2(-1, 0)); t.AddChild(right, new Vector2(1, 0));
            t.AddChild(up, new Vector2(0, 1)); t.AddChild(down, new Vector2(0, -1));
            if (type != BlendTreeType.SimpleDirectional2D) t.AddChild(centre, Vector2.zero);
            return t;
        }

        static BlendTree Direct(Ctl c, params (Motion m, string weight)[] children)
        {
            var t = c.Tree("Direct", BlendTreeType.Direct, BlendX);
            t.children = children.Select(ch => new ChildMotion { motion = ch.m, timeScale = 1, directBlendParameter = ch.weight }).ToArray();
            return t;
        }

        static AnimatorStateTransition Go(AnimatorState from, AnimatorState to, float duration, bool fixedDuration = true)
        {
            var tr = from.AddTransition(to);
            tr.hasExitTime = false; tr.duration = duration; tr.hasFixedDuration = fixedDuration;
            return tr;
        }

        static AnimatorController FxController(Clips k)
        {
            var fx = new Ctl("FX", new[]
            {
                ("Hat", AnimatorControllerParameterType.Bool), ("Outfit", AnimatorControllerParameterType.Int), ("Smile", AnimatorControllerParameterType.Float),
                ("Hue", AnimatorControllerParameterType.Float), ("PuppetX", AnimatorControllerParameterType.Float), ("PuppetY", AnimatorControllerParameterType.Float),
                ("Up", AnimatorControllerParameterType.Float), ("Right", AnimatorControllerParameterType.Float), ("Down", AnimatorControllerParameterType.Float), ("Left", AnimatorControllerParameterType.Float),
                ("Wave", AnimatorControllerParameterType.Bool), ("InPuppets", AnimatorControllerParameterType.Bool), ("Counter", AnimatorControllerParameterType.Int),
                ("Rand", AnimatorControllerParameterType.Float), ("Copied", AnimatorControllerParameterType.Float), ("Setter", AnimatorControllerParameterType.Bool),
                ("Local", AnimatorControllerParameterType.Bool), ("Chance", AnimatorControllerParameterType.Bool),
                ("GestureLeft", AnimatorControllerParameterType.Int), ("GestureRight", AnimatorControllerParameterType.Int), ("GestureLeftWeight", AnimatorControllerParameterType.Float),
                ("Proximity", AnimatorControllerParameterType.Float), ("Touched", AnimatorControllerParameterType.Bool),
                ("Tail_Angle", AnimatorControllerParameterType.Float), ("Tail_IsGrabbed", AnimatorControllerParameterType.Bool), ("Tail_Stretch", AnimatorControllerParameterType.Float),
                ("EarL_Squish", AnimatorControllerParameterType.Float), ("Tail_IsPosed", AnimatorControllerParameterType.Bool), ("EarL_Stretch", AnimatorControllerParameterType.Float), ("EarL_Angle", AnimatorControllerParameterType.Float), ("EarL_IsGrabbed", AnimatorControllerParameterType.Bool), ("IsLocal", AnimatorControllerParameterType.Bool), ("Viseme", AnimatorControllerParameterType.Int),
                ("Grounded", AnimatorControllerParameterType.Bool),
                ("Swap", AnimatorControllerParameterType.Bool), ("Flip", AnimatorControllerParameterType.Bool), ("Dial", AnimatorControllerParameterType.Float),
                ("Driven", AnimatorControllerParameterType.Float), ("Fire", AnimatorControllerParameterType.Trigger),
            });
            var ctrl = fx.C;

            var empty = k.Make("Empty", c => Const(c, "_aw_none", typeof(GameObject), "m_IsActive", 0));

            var hatL = fx.Layer("Hat");
            var hatOff = hatL.stateMachine.AddState("Off"); hatOff.motion = k.Make("HatOff", c => Const(c, "Hat", typeof(GameObject), "m_IsActive", 0)); hatOff.writeDefaultValues = false;
            var hatOn = hatL.stateMachine.AddState("On"); hatOn.motion = k.Make("HatOn", c => Const(c, "Hat", typeof(GameObject), "m_IsActive", 1)); hatOn.writeDefaultValues = false;
            hatL.stateMachine.defaultState = hatOff;
            Go(hatOff, hatOn, 0.25f).AddCondition(AnimatorConditionMode.If, 0, "Hat");
            Go(hatOn, hatOff, 0.25f).AddCondition(AnimatorConditionMode.IfNot, 0, "Hat");

            var outL = fx.Layer("Outfit");
            var o0 = outL.stateMachine.AddState("Plain"); o0.motion = empty; o0.writeDefaultValues = true;
            var o1 = outL.stateMachine.AddState("Red"); o1.writeDefaultValues = true;
            o1.motion = k.Make("OutfitRed", c => AnimationUtility.SetObjectReferenceCurve(c, EditorCurveBinding.PPtrCurve("Body", typeof(SkinnedMeshRenderer), "m_Materials.Array.data[1]"),
                new[] { new ObjectReferenceKeyframe { time = 0, value = AssetDatabase.LoadAssetAtPath<Material>($"{Dir}/ClothAlt.mat") } }));
            var o2 = outL.stateMachine.AddState("Tint"); o2.writeDefaultValues = true;
            o2.motion = k.Make("OutfitTint", c => { Color(c, "_Color", new Color(0.3f, 0.9f, 0.9f, 1)); Const(c, "Hat", typeof(SkinnedMeshRenderer), "m_Enabled", 0); });
            outL.stateMachine.defaultState = o0;
            foreach (var (s, v) in new[] { (o0, 0), (o1, 1), (o2, 2) })
            {
                var tr = outL.stateMachine.AddAnyStateTransition(s);
                tr.hasExitTime = false; tr.duration = 0.1f; tr.hasFixedDuration = false; tr.canTransitionToSelf = false;
                tr.AddCondition(AnimatorConditionMode.Equals, v, "Outfit");
            }

            var smileL = fx.Layer("Smile");
            var smileTree = fx.Tree("Smile", BlendTreeType.Simple1D, "Smile");
            smileTree.AddChild(k.Make("Smile0", c => Shape(c, "Smile", 0)), 0);
            smileTree.AddChild(k.Make("Smile100", c => Shape(c, "Smile", 100)), 1);
            var smileS = smileL.stateMachine.AddState("Smile"); smileS.motion = smileTree; smileS.writeDefaultValues = false;

            var hueL = fx.Layer("Hue");
            var hueTree = fx.Tree("Hue", BlendTreeType.Simple1D, "Hue");
            for (int i = 0; i <= 4; i++)
            {
                var col = UnityEngine.Color.HSVToRGB(i / 4f % 1f, 0.6f, 0.9f);
                hueTree.AddChild(k.Make($"Hue{i}", c => Color(c, "_Color", col)), i / 4f);
            }
            var hueS = hueL.stateMachine.AddState("Hue"); hueS.motion = hueTree; hueS.writeDefaultValues = false;

            var leanL = fx.Layer("Lean");
            var lean = fx.Tree("Lean", BlendTreeType.SimpleDirectional2D, "PuppetX", "PuppetY");
            lean.AddChild(k.Make("LeanCenter", c => Pos(c, "Orbs/Puppet", new Vector3(0, 2.0f, 0))), Vector2.zero);
            lean.AddChild(k.Make("LeanUp", c => { Pos(c, "Orbs/Puppet", new Vector3(0, 2.15f, 0)); Shape(c, "LeanUp", 100); }), new Vector2(0, 1));
            lean.AddChild(k.Make("LeanRight", c => { Pos(c, "Orbs/Puppet", new Vector3(0.15f, 2.0f, 0)); Shape(c, "LeanRight", 100); }), new Vector2(1, 0));
            lean.AddChild(k.Make("LeanDown", c => { Pos(c, "Orbs/Puppet", new Vector3(0, 1.85f, 0)); Shape(c, "LeanDown", 100); }), new Vector2(0, -1));
            lean.AddChild(k.Make("LeanLeft", c => { Pos(c, "Orbs/Puppet", new Vector3(-0.15f, 2.0f, 0)); Shape(c, "LeanLeft", 100); }), new Vector2(-1, 0));
            var leanS = leanL.stateMachine.AddState("Lean"); leanS.motion = lean; leanS.writeDefaultValues = true;

            var freeL = fx.Layer("Freeform");
            var freeDir = fx.Tree("FreeDirectional", BlendTreeType.FreeformDirectional2D, "PuppetX", "PuppetY");
            freeDir.AddChild(k.Make("FreeCenter", c => Pos(c, "Orbs/Free", new Vector3(0, 2.15f, 0))), Vector2.zero);
            freeDir.AddChild(k.Make("FreeA", c => Pos(c, "Orbs/Free", new Vector3(0.1f, 2.25f, 0))), new Vector2(0.7f, 0.7f));
            freeDir.AddChild(k.Make("FreeB", c => Pos(c, "Orbs/Free", new Vector3(-0.1f, 2.25f, 0))), new Vector2(-0.7f, 0.7f));
            freeDir.AddChild(k.Make("FreeC", c => Pos(c, "Orbs/Free", new Vector3(0, 2.05f, 0.1f))), new Vector2(0, -1));
            var freeS = freeL.stateMachine.AddState("Directional"); freeS.motion = freeDir; freeS.writeDefaultValues = false;

            var cartL = fx.Layer("Cartesian");
            var cart = fx.Tree("Cartesian", BlendTreeType.FreeformCartesian2D, "Up", "Right");
            cart.AddChild(k.Make("Cart00", c => Const(c, "Orbs/Free", typeof(Transform), "m_LocalScale.x", 0.05f)), new Vector2(0, 0));
            cart.AddChild(k.Make("Cart10", c => Const(c, "Orbs/Free", typeof(Transform), "m_LocalScale.x", 0.1f)), new Vector2(1, 0));
            cart.AddChild(k.Make("Cart01", c => Const(c, "Orbs/Free", typeof(Transform), "m_LocalScale.x", 0.02f)), new Vector2(0, 1));
            cart.AddChild(k.Make("Cart11", c => Const(c, "Orbs/Free", typeof(Transform), "m_LocalScale.x", 0.15f)), new Vector2(1, 1));
            var cartS = cartL.stateMachine.AddState("Cartesian"); cartS.motion = cart; cartS.writeDefaultValues = false;

            var directL = fx.Layer("Direct");
            var direct = fx.Tree("Direct", BlendTreeType.Direct, "Up");
            var dirKids = new List<ChildMotion>();
            foreach (var (pname, shape) in new[] { ("Up", "Fist"), ("Right", "Open"), ("Down", "Point"), ("Left", "Victory") })
                dirKids.Add(new ChildMotion { motion = k.Make("Direct" + pname, c => Shape(c, shape, 100)), directBlendParameter = pname, timeScale = 1 });
            direct.children = dirKids.ToArray();
            var directS = directL.stateMachine.AddState("Direct"); directS.motion = direct; directS.writeDefaultValues = true;

            var waveL = fx.Layer("Wave");
            var idle = waveL.stateMachine.AddState("Idle"); idle.motion = empty; idle.writeDefaultValues = false;
            var waving = waveL.stateMachine.AddState("Waving"); waving.writeDefaultValues = false;
            waving.motion = k.Make("Waving", c => Curve(c, "Body", typeof(SkinnedMeshRenderer), "blendShape.Wave", (0, 0), (0.25f, 100), (0.5f, 0)), loop: true);
            waving.speed = 1.5f; waving.cycleOffset = 0.1f;
            var drv = waving.AddStateMachineBehaviour<VRCAvatarParameterDriver>();
            drv.parameters = new List<VRC_AvatarParameterDriver.Parameter>
            {
                new VRC_AvatarParameterDriver.Parameter { type = VRC_AvatarParameterDriver.ChangeType.Set, name = "Setter", value = 1 },
                new VRC_AvatarParameterDriver.Parameter { type = VRC_AvatarParameterDriver.ChangeType.Add, name = "Counter", value = 1 },
                new VRC_AvatarParameterDriver.Parameter { type = VRC_AvatarParameterDriver.ChangeType.Random, name = "Rand", valueMin = 0.2f, valueMax = 0.9f },
                new VRC_AvatarParameterDriver.Parameter { type = VRC_AvatarParameterDriver.ChangeType.Random, name = "Chance", chance = 0.5f },
                new VRC_AvatarParameterDriver.Parameter { type = VRC_AvatarParameterDriver.ChangeType.Copy, name = "Copied", source = "Smile", convertRange = true, sourceMin = 0, sourceMax = 1, destMin = 1, destMax = 0 },
            };
            var localDrv = waving.AddStateMachineBehaviour<VRCAvatarParameterDriver>();
            localDrv.localOnly = true;
            localDrv.parameters = new List<VRC_AvatarParameterDriver.Parameter> { new VRC_AvatarParameterDriver.Parameter { type = VRC_AvatarParameterDriver.ChangeType.Set, name = "Local", value = 1 } };
            waveL.stateMachine.defaultState = idle;
            var toWave = Go(idle, waving, 0.2f, false); toWave.AddCondition(AnimatorConditionMode.If, 0, "Wave"); toWave.offset = 0.25f;
            var back = waving.AddTransition(idle); back.hasExitTime = true; back.exitTime = 0.9f; back.duration = 0.15f; back.hasFixedDuration = true;
            back.AddCondition(AnimatorConditionMode.IfNot, 0, "Wave");

            var gestL = fx.Layer("Gestures");
            var faces = gestL.stateMachine.AddStateMachine("Faces");
            var gStates = new AnimatorState[8];
            string[] gShapes = { null, "Fist", "Open", "Point", "Victory", "Rock", "Gun", "Thumbs" };
            for (int g = 0; g < 8; g++)
            {
                var s = faces.AddState(g == 0 ? "Neutral" : gShapes[g]);
                var shape = gShapes[g];
                s.motion = g == 0 ? empty : k.Make("Gesture" + shape, c => Shape(c, shape, 100));
                s.writeDefaultValues = g % 2 == 0;
                if (g == 1) { s.timeParameterActive = false; s.speedParameterActive = true; s.speedParameter = "GestureLeftWeight"; }
                gStates[g] = s;
            }
            faces.defaultState = gStates[0];
            gestL.stateMachine.defaultState = gStates[0];
            var interrupt = new[] { TransitionInterruptionSource.None, TransitionInterruptionSource.Source, TransitionInterruptionSource.Destination, TransitionInterruptionSource.SourceThenDestination, TransitionInterruptionSource.DestinationThenSource };
            for (int g = 0; g < 8; g++)
            {
                var tr = gestL.stateMachine.AddAnyStateTransition(gStates[g]);
                tr.hasExitTime = false; tr.hasFixedDuration = g % 2 == 0; tr.duration = g % 2 == 0 ? 0.1f : 0.3f;
                tr.interruptionSource = interrupt[g % interrupt.Length]; tr.orderedInterruption = g % 3 != 0; tr.canTransitionToSelf = false;
                tr.AddCondition(AnimatorConditionMode.Equals, g, "GestureLeft");
            }

            var contactL = fx.Layer("Contact");
            var prox = fx.Tree("Proximity", BlendTreeType.Simple1D, "Proximity");
            prox.AddChild(k.Make("Pout0", c => Shape(c, "Pout", 0)), 0);
            prox.AddChild(k.Make("Pout100", c => Shape(c, "Pout", 100)), 1);
            var proxS = contactL.stateMachine.AddState("Proximity"); proxS.motion = prox; proxS.writeDefaultValues = false;

            var tailL = fx.Layer("TailParam");
            var tailTree = fx.Tree("TailAngle", BlendTreeType.Simple1D, "Tail_Angle");
            tailTree.AddChild(k.Make("TailAngle0", c => Shape(c, "TailAngle", 0)), 0);
            tailTree.AddChild(k.Make("TailAngle100", c => Shape(c, "TailAngle", 100)), 1);
            var tailS = tailL.stateMachine.AddState("Angle"); tailS.motion = tailTree; tailS.writeDefaultValues = true;
            var grabbed = tailL.stateMachine.AddState("Grabbed"); grabbed.motion = k.Make("Grabbed", c => Const(c, "Orbs/Frozen", typeof(MeshRenderer), "m_Enabled", 0)); grabbed.writeDefaultValues = true;
            Go(tailS, grabbed, 0).AddCondition(AnimatorConditionMode.If, 0, "Tail_IsGrabbed");
            Go(grabbed, tailS, 0).AddCondition(AnimatorConditionMode.IfNot, 0, "Tail_IsGrabbed");

            var addL = fx.Layer("Additive", AnimatorLayerBlendingMode.Additive);
            var addS = addL.stateMachine.AddState("Add"); addS.writeDefaultValues = false;
            var addReference = k.Make("AdditiveReference", c => Curve(c, "Orbs/Puppet", typeof(Transform), "m_LocalPosition.z", (0, 0.02f), (1, 0.06f)));
            addS.motion = k.Make("Additive", c => Curve(c, "Orbs/Puppet", typeof(Transform), "m_LocalPosition.z", (0, 0), (1, 0.1f), (2, 0)), loop: true,
                settings: s => { s.hasAdditiveReferencePose = true; s.additiveReferencePoseClip = addReference; s.additiveReferencePoseTime = 0.5f; });

            var visL = fx.Layer("Viseme");
            var visIdle = visL.stateMachine.AddState("Quiet"); visIdle.motion = empty; visIdle.writeDefaultValues = false;
            var visTalk = visL.stateMachine.AddState("Talking"); visTalk.motion = k.Make("Talking", c => Const(c, "Orbs/Rotation", typeof(MeshRenderer), "m_Enabled", 0)); visTalk.writeDefaultValues = false;
            visL.stateMachine.defaultState = visIdle;
            Go(visIdle, visTalk, 0.05f).AddCondition(AnimatorConditionMode.Greater, 0, "Viseme");
            Go(visTalk, visIdle, 0.05f).AddCondition(AnimatorConditionMode.Equals, 0, "Viseme");

            var syncMachine = new AnimatorStateMachine { name = "HatSync", hideFlags = HideFlags.HideInHierarchy };
            AssetDatabase.AddObjectToAsset(syncMachine, ctrl);
            var syncL = new AnimatorControllerLayer { name = "HatSync", stateMachine = syncMachine, defaultWeight = 1, syncedLayerIndex = ctrl.layers.ToList().FindIndex(l => l.name == "Hat"), syncedLayerAffectsTiming = false };
            syncL.SetOverrideMotion(hatOff, k.Make("SyncOff", c => Scale(c, "Orbs/Sync", new Vector3(0.05f, 0.03f, 0.05f))));
            syncL.SetOverrideMotion(hatOn, k.Make("SyncOn", c => Scale(c, "Orbs/Sync", new Vector3(0.05f, 0.12f, 0.05f))));
            ctrl.AddLayer(syncL);

            var drivenL = fx.Layer("ParameterCurve");
            var drive = drivenL.stateMachine.AddState("Drive"); drive.writeDefaultValues = false;
            drive.motion = k.Make("Drive", c => Curve(c, "", typeof(Animator), "Driven", (0, 0), (1, 1), (2, 0)), loop: true);

            var bobL = fx.Layer("Bob");
            var bobTree = fx.Tree("Bob", BlendTreeType.Simple1D, "Driven");
            bobTree.AddChild(k.Make("Bob0", c => Pos(c, "Orbs/Bob", new Vector3(0, 2.3f, 0))), 0);
            bobTree.AddChild(k.Make("Bob1", c => Pos(c, "Orbs/Bob", new Vector3(0, 2.45f, 0))), 1);
            var bobS = bobL.stateMachine.AddState("Bob"); bobS.motion = bobTree; bobS.writeDefaultValues = false;

            var layerCtlL = fx.Layer("LayerControl");
            var full = layerCtlL.stateMachine.AddState("Full"); full.motion = empty; full.writeDefaultValues = false;
            var dim = layerCtlL.stateMachine.AddState("Dim"); dim.motion = empty; dim.writeDefaultValues = false;
            layerCtlL.stateMachine.defaultState = full;
            var bobIndex = ctrl.layers.ToList().FindIndex(l => l.name == "Bob");
            LayerControl(dim, VRCAnimatorLayerControl.BlendableLayer.FX, bobIndex, 0.3f, 0.5f);
            LayerControl(full, VRCAnimatorLayerControl.BlendableLayer.FX, bobIndex, 1, 0.25f);
            Go(full, dim, 0.1f).AddCondition(AnimatorConditionMode.If, 0, "Flip");
            Go(dim, full, 0.1f).AddCondition(AnimatorConditionMode.IfNot, 0, "Flip");

            var spinL = fx.Layer("Spin");
            var spin = spinL.stateMachine.AddState("Spin"); spin.writeDefaultValues = false;
            spin.cycleOffsetParameterActive = true; spin.cycleOffsetParameter = "Dial";
            spin.motion = k.Make("Spin", c =>
            {
                Curve(c, "Orbs/Spin", typeof(Transform), "localEulerAnglesRaw.y", (0, 0), (2, 360));
                Curve(c, "Orbs/Spin", typeof(Transform), "localEulerAnglesRaw.x", (0, 0), (1, 30), (2, 0));
                Curve(c, "Orbs/Spin", typeof(Transform), "localEulerAnglesRaw.z", (0, 0), (2, 0));
                Stepped(c, "Orbs/Spin", typeof(Transform), "m_LocalScale.x", (0, 0.05f), (0.5f, 0.09f), (1.2f, 0.06f), (2, 0.05f));
                Weighted(c, "Orbs/Spin", typeof(Transform), "m_LocalPosition.z", (0, 0), (1, 0.12f), (2, 0));
                Const(c, "Orbs/Spin", typeof(Transform), "m_LocalPosition.x", -0.3f);
                Const(c, "Orbs/Spin", typeof(Transform), "m_LocalPosition.y", 2.3f);
                Const(c, "Orbs/Spin", typeof(Transform), "m_LocalScale.y", 0.05f);
                Const(c, "Orbs/Spin", typeof(Transform), "m_LocalScale.z", 0.05f);
            }, loop: true);

            var scrubL = fx.Layer("Scrub");
            var scrub = scrubL.stateMachine.AddState("Scrub"); scrub.writeDefaultValues = false;
            scrub.timeParameterActive = true; scrub.timeParameter = "Dial";
            scrub.motion = k.Make("Scrub", c =>
            {
                Curve(c, "Orbs/Scrub", typeof(Transform), "m_LocalPosition.x", (0, -0.5f), (1, -0.1f));
                Const(c, "Orbs/Scrub", typeof(Transform), "m_LocalPosition.y", 2.45f);
                Const(c, "Orbs/Scrub", typeof(Transform), "m_LocalPosition.z", 0);
            });

            var pulseL = fx.Layer("Pulse");
            var pulse = pulseL.stateMachine.AddState("Pulse"); pulse.writeDefaultValues = false;
            pulse.speedParameterActive = true; pulse.speedParameter = "Dial";
            pulse.motion = k.Make("Pulse", c =>
            {
                Const(c, "Orbs/Pulse", typeof(Transform), "m_LocalPosition.x", 0.3f);
                Curve(c, "Orbs/Pulse", typeof(Transform), "m_LocalPosition.y", (0, 2.45f), (0.5f, 2.6f), (1, 2.45f));
                Const(c, "Orbs/Pulse", typeof(Transform), "m_LocalPosition.z", 0);
            }, loop: true);

            var held = fx.Layer("Held");
            var hold = held.stateMachine.AddState("Hold"); hold.writeDefaultValues = false;
            hold.motion = k.Make("Hold", c => { Pos(c, "Orbs/Masked", new Vector3(0.5f, 2.3f, 0)); Pos(c, "Orbs/Unmasked", new Vector3(-0.5f, 2.3f, 0)); });
            var masked = fx.Layer("Masked", mask: Mask("Masked", new AvatarMaskBodyPart[0], ("Orbs", true), ("Orbs/Unmasked", true), ("Orbs/Masked", false))).stateMachine;
            var rest = masked.AddState("Rest"); rest.writeDefaultValues = false;
            rest.motion = hold.motion;
            var raised = masked.AddState("Raised"); raised.writeDefaultValues = false;
            raised.motion = k.Make("Raised", c => { Pos(c, "Orbs/Masked", new Vector3(0.5f, 2.5f, 0)); Pos(c, "Orbs/Unmasked", new Vector3(-0.5f, 2.5f, 0)); });
            masked.defaultState = rest;
            Go(rest, raised, 0.2f).AddCondition(AnimatorConditionMode.Equals, 2, "GestureRight");
            Go(raised, rest, 0.2f).AddCondition(AnimatorConditionMode.NotEqual, 2, "GestureRight");

            var trigL = fx.Layer("Trigger");
            var wait = trigL.stateMachine.AddState("Wait"); wait.writeDefaultValues = false;
            wait.motion = k.Make("Bounce", c =>
            {
                Const(c, "Orbs/Sync", typeof(Transform), "m_LocalPosition.x", 0.3f);
                Curve(c, "Orbs/Sync", typeof(Transform), "m_LocalPosition.y", (0, 2.3f), (0.5f, 2.4f), (1, 2.3f));
                Const(c, "Orbs/Sync", typeof(Transform), "m_LocalPosition.z", 0);
            }, loop: true);
            var arm = trigL.stateMachine.AddState("Arm"); arm.motion = empty; arm.writeDefaultValues = false;
            var fired = trigL.stateMachine.AddState("Fired"); fired.writeDefaultValues = false;
            fired.motion = k.Make("Fired", c => Const(c, "Orbs/Sync", typeof(MeshRenderer), "m_Enabled", 0));
            trigL.stateMachine.defaultState = wait;
            var fire = arm.AddStateMachineBehaviour<VRCAvatarParameterDriver>();
            fire.parameters = new List<VRC_AvatarParameterDriver.Parameter> { new VRC_AvatarParameterDriver.Parameter { type = VRC_AvatarParameterDriver.ChangeType.Set, name = "Fire", value = 1 } };
            Go(wait, arm, 0).AddCondition(AnimatorConditionMode.If, 0, "Wave");
            Go(arm, fired, 0).AddCondition(AnimatorConditionMode.If, 0, "Fire");
            var rearm = fired.AddTransition(wait); rearm.hasExitTime = true; rearm.exitTime = 0.5f; rearm.duration = 0; rearm.offset = 0.3f;
            rearm.AddCondition(AnimatorConditionMode.IfNot, 0, "Wave");

            var swapL = fx.Layer("Swap");
            var kept = swapL.stateMachine.AddState("Kept"); kept.motion = empty; kept.writeDefaultValues = false;
            var swapped = swapL.stateMachine.AddState("Swapped"); swapped.writeDefaultValues = false;
            swapped.motion = k.Make("Swapped", c => AnimationUtility.SetObjectReferenceCurve(c, EditorCurveBinding.PPtrCurve("Body", typeof(SkinnedMeshRenderer), "m_Materials.Array.data[0]"),
                new[] { new ObjectReferenceKeyframe { time = 0, value = AssetDatabase.LoadAssetAtPath<Material>($"{Dir}/ClothAlt.mat") } }));
            swapL.stateMachine.defaultState = kept;
            Go(kept, swapped, 0).AddCondition(AnimatorConditionMode.If, 0, "Swap");
            Go(swapped, kept, 0).AddCondition(AnimatorConditionMode.IfNot, 0, "Swap");

            var fieldsL = fx.Layer("Fields");
            var fields = fieldsL.stateMachine.AddState("Animate"); fields.writeDefaultValues = true;
            fields.motion = k.Make("ComponentFields", c =>
            {
                Curve(c, "Probe", typeof(VRCPositionConstraint), "GlobalWeight", (0, 0.2f), (1, 0.8f), (2, 0.2f));
                Curve(c, "Probe", typeof(VRCPositionConstraint), "Sources.source0.Weight", (0, 1), (1, 0.5f), (2, 1));
                Curve(c, "Probe", typeof(VRCPositionConstraint), "PositionOffset.x", (0, 0.1f), (1, -0.1f), (2, 0.1f));
                Stepped(c, "Probe", typeof(VRCContactSender), "m_Enabled", (0, 1), (1, 0), (2, 1));
                Curve(c, "Probe", typeof(VRCContactReceiver), "minVelocity", (0, 0.05f), (1, 0.2f), (2, 0.05f));
                Stepped(c, "Probe", typeof(VRCContactReceiver), "allowSelf", (0, 1), (1, 0), (2, 1));
            }, loop: true);
            fieldsL.stateMachine.defaultState = fields;

            EditorUtility.SetDirty(ctrl);
            return ctrl;
        }

        static void LayerControl(AnimatorState s, VRCAnimatorLayerControl.BlendableLayer playable, int layer, float goal, float duration)
        {
            var b = s.AddStateMachineBehaviour<VRCAnimatorLayerControl>();
            b.playable = playable; b.layer = layer; b.goalWeight = goal; b.blendDuration = duration;
        }

        static void PlayableControl(AnimatorState s, VRCPlayableLayerControl.BlendableLayer layer, float goal, float duration)
        {
            var b = s.AddStateMachineBehaviour<VRCPlayableLayerControl>();
            b.layer = layer; b.goalWeight = goal; b.blendDuration = duration;
        }

        static void Tracking(AnimatorState s, VRC_AnimatorTrackingControl.TrackingType head, VRC_AnimatorTrackingControl.TrackingType hands, VRC_AnimatorTrackingControl.TrackingType hip)
        {
            var b = s.AddStateMachineBehaviour<VRCAnimatorTrackingControl>();
            b.trackingHead = head; b.trackingLeftHand = hands; b.trackingRightHand = hands; b.trackingHip = hip;
        }

        static float[] RestMuscles;

        // A humanoid clip sets every muscle, so each starts from the avatar's rest pose and only the named ones move.
        static void Muscles(AnimationClip c, params (string muscle, float v)[] values)
        {
            Body(c);
            var set = values.Select(x => Regex.Replace(x.muscle, @"^(Left|Right)Hand\.(\w+)\.(\d) ", "$1 $2 $3 ")).ToList();
            foreach (var m in set) if (Array.IndexOf(HumanTrait.MuscleName, m) < 0) throw new Exception("no humanoid muscle " + m);
            for (int i = 0; i < HumanTrait.MuscleCount; i++)
            {
                int k = set.IndexOf(HumanTrait.MuscleName[i]);
                if (k < 0) Const(c, "", typeof(Animator), Binding(HumanTrait.MuscleName[i]), RestMuscles[i]);
            }
            foreach (var (m, v) in values) Const(c, "", typeof(Animator), m, v);
        }

        // A finger muscle's curve name, which differs from Unity's name for the muscle.
        internal static string Binding(string muscle) => Regex.Replace(muscle, @"^(Left|Right) (Thumb|Index|Middle|Ring|Little) (\d Stretched|Spread)$", "$1Hand.$2.$3");

        static void Body(AnimationClip c)
        {
            foreach (var (p, v) in new[] { ("RootT.x", 0f), ("RootT.y", 1f), ("RootT.z", 0f), ("RootQ.x", 0f), ("RootQ.y", 0f), ("RootQ.z", 0f), ("RootQ.w", 1f) })
                Const(c, "", typeof(Animator), p, v);
        }

        static void Stepped(AnimationClip c, string path, Type type, string prop, params (float t, float v)[] keys)
        {
            var curve = new AnimationCurve(keys.Select(k => new Keyframe(k.t, k.v)).ToArray());
            for (int i = 0; i < curve.length; i++)
            {
                AnimationUtility.SetKeyLeftTangentMode(curve, i, AnimationUtility.TangentMode.Constant);
                AnimationUtility.SetKeyRightTangentMode(curve, i, AnimationUtility.TangentMode.Constant);
            }
            AnimationUtility.SetEditorCurve(c, EditorCurveBinding.FloatCurve(path, type, prop), curve);
        }

        static void Weighted(AnimationClip c, string path, Type type, string prop, params (float t, float v)[] keys)
        {
            var curve = new AnimationCurve(keys.Select((k, i) => new Keyframe(k.t, k.v, 0.3f, -0.2f, i % 2 == 0 ? 0.1f : 0.6f, i % 2 == 0 ? 0.7f : 0.15f) { weightedMode = WeightedMode.Both }).ToArray());
            AnimationUtility.SetEditorCurve(c, EditorCurveBinding.FloatCurve(path, type, prop), curve);
        }

        static AnimatorController BaseController(Clips k)
        {
            var b = new Ctl("Base", ("VelocityZ", AnimatorControllerParameterType.Float), ("Seated", AnimatorControllerParameterType.Bool), ("Grounded", AnimatorControllerParameterType.Bool), ("Flip", AnimatorControllerParameterType.Bool));
            var sm = b.Layer("Locomotion").stateMachine;
            var standing = sm.AddState("Standing"); standing.writeDefaultValues = true;
            standing.motion = k.Make("Stand", c => Muscles(c, ("Left Arm Down-Up", 0.3f), ("Right Arm Down-Up", -0.1f), ("Spine Twist Left-Right", 0.2f)),
                settings: s => { s.mirror = true; s.keepOriginalOrientation = false; s.keepOriginalPositionY = true; s.loopBlendPositionXZ = true; s.keepOriginalPositionXZ = false; });
            standing.mirrorParameterActive = true; standing.mirrorParameter = "Flip";
            standing.AddStateMachineBehaviour<VRCAnimatorLocomotionControl>().disableLocomotion = false;
            var moving = sm.AddState("Moving"); moving.writeDefaultValues = true;
            moving.motion = k.Make("Walk", c =>
            {
                Muscles(c);
                Curve(c, "", typeof(Animator), "Left Upper Leg Front-Back", (0, 0.3f), (0.5f, -0.3f), (1, 0.3f));
                Curve(c, "", typeof(Animator), "Right Upper Leg Front-Back", (0, -0.3f), (0.5f, 0.3f), (1, -0.3f));
                Curve(c, "", typeof(Animator), "RootT.x", (0, 0), (1, 0.1f));
                Curve(c, "", typeof(Animator), "RootT.y", (0, 1), (0.5f, 0.97f), (1, 1));
                Curve(c, "", typeof(Animator), "RootT.z", (0, 0), (1, 0.6f));
                Curve(c, "", typeof(Animator), "RootQ.y", (0, 0), (1, 0.130526f));
                Curve(c, "", typeof(Animator), "RootQ.w", (0, 1), (1, 0.991445f));
            }, loop: true, settings: s =>
            {
                s.cycleOffset = 0.25f; s.loopBlend = true;
                s.loopBlendOrientation = true; s.keepOriginalOrientation = true; s.orientationOffsetY = 10;
                s.loopBlendPositionY = true; s.keepOriginalPositionY = false; s.heightFromFeet = true; s.level = 0.05f;
                s.loopBlendPositionXZ = false; s.keepOriginalPositionXZ = true;
            });
            sm.defaultState = standing;
            var toMove = Go(standing, moving, 0.2f); toMove.offset = 0.2f; toMove.AddCondition(AnimatorConditionMode.Greater, 1, "VelocityZ");
            var toStand = moving.AddTransition(standing); toStand.hasExitTime = true; toStand.exitTime = 0.5f; toStand.offset = 0.3f; toStand.duration = 0.25f; toStand.hasFixedDuration = true;
            toStand.AddCondition(AnimatorConditionMode.Less, 0.5f, "VelocityZ");

            var seated = sm.AddStateMachine("Seated");
            var sit = seated.AddState("Sit"); sit.writeDefaultValues = true;
            sit.motion = k.Make("Sit", c => Muscles(c, ("Left Upper Leg Front-Back", 0.8f), ("Right Upper Leg Front-Back", 0.8f), ("Left Lower Leg Stretch", -0.6f), ("Right Lower Leg Stretch", -0.6f)),
                settings: s => { s.keepOriginalOrientation = false; s.keepOriginalPositionY = false; s.heightFromFeet = false; s.keepOriginalPositionXZ = false; });
            sit.AddStateMachineBehaviour<VRCAnimatorLocomotionControl>().disableLocomotion = true;
            var slump = seated.AddState("Slump"); slump.writeDefaultValues = true;
            slump.motion = k.Make("Slump", c => Muscles(c, ("Spine Front-Back", 0.5f), ("Left Upper Leg Front-Back", 0.8f), ("Right Upper Leg Front-Back", 0.8f)));
            seated.defaultState = slump;
            seated.AddEntryTransition(sit).AddCondition(AnimatorConditionMode.If, 0, "Grounded");
            foreach (var s in new[] { sit, slump })
            {
                var leave = s.AddExitTransition(); leave.hasExitTime = false; leave.duration = 0.2f; leave.hasFixedDuration = true;
                leave.AddCondition(AnimatorConditionMode.IfNot, 0, "Seated");
            }
            var enter = standing.AddTransition(seated); enter.hasExitTime = false; enter.duration = 0.2f; enter.hasFixedDuration = true;
            enter.AddCondition(AnimatorConditionMode.If, 0, "Seated");
            sm.AddStateMachineTransition(seated, standing);
            return b.C;
        }

        static AvatarMask Mask(string name, AvatarMaskBodyPart[] parts, params (string path, bool active)[] transforms)
        {
            var m = new AvatarMask();
            for (var p = AvatarMaskBodyPart.Root; p < AvatarMaskBodyPart.LastBodyPart; p++) m.SetHumanoidBodyPartActive(p, parts.Contains(p));
            m.transformCount = transforms.Length;
            for (int i = 0; i < transforms.Length; i++) { m.SetTransformPath(i, transforms[i].path); m.SetTransformActive(i, transforms[i].active); }
            AssetDatabase.CreateAsset(m, $"{Dir}/{name}.mask");
            return m;
        }

        static AnimatorController AdditiveController(Clips k)
        {
            var a = new Ctl("Additive", ("Upright", AnimatorControllerParameterType.Float));
            var sm = a.Layer("Breathe", AnimatorLayerBlendingMode.Additive, Mask("Torso", new[] { AvatarMaskBodyPart.Body, AvatarMaskBodyPart.Head })).stateMachine;
            var breathe = sm.AddState("Breathe"); breathe.writeDefaultValues = false;
            breathe.motion = k.Make("Breathe", c =>
            {
                Curve(c, "", typeof(Animator), "Chest Front-Back", (0, 0), (1.5f, 0.15f), (3, 0));
                Curve(c, "", typeof(Animator), "Left Upper Leg Front-Back", (0, 0), (1.5f, 0.4f), (3, 0));
            }, loop: true);
            return a.C;
        }

        static AnimatorController GestureController(Clips k)
        {
            var g = new Ctl("Gesture", ("GestureLeft", AnimatorControllerParameterType.Int), ("GestureRight", AnimatorControllerParameterType.Int));
            foreach (var (side, part) in new[] { ("Left", AvatarMaskBodyPart.LeftFingers), ("Right", AvatarMaskBodyPart.RightFingers) })
            {
                var sm = g.Layer(side + "Hand", mask: Mask(side + "Fingers", new[] { part })).stateMachine;
                var open = sm.AddState("Open"); open.writeDefaultValues = false;
                open.motion = k.Make(side + "Open", c => Muscles(c, ($"{side}Hand.Index.1 Stretched", 1), ($"{side}Hand.Middle.1 Stretched", 1)));
                var fist = sm.AddState("Fist"); fist.writeDefaultValues = false;
                fist.motion = k.Make(side + "Fist", c => Muscles(c, ($"{side}Hand.Index.1 Stretched", -1), ($"{side}Hand.Middle.1 Stretched", -1), ("Left Arm Down-Up", 0.6f)));
                sm.defaultState = open;
                Go(open, fist, 0.1f).AddCondition(AnimatorConditionMode.Equals, 1, "Gesture" + side);
                Go(fist, open, 0.1f).AddCondition(AnimatorConditionMode.NotEqual, 1, "Gesture" + side);
            }
            return g.C;
        }

        static AnimatorController ActionController(Clips k)
        {
            var a = new Ctl("Action", ("Pose", AnimatorControllerParameterType.Bool));
            var sm = a.Layer("Action").stateMachine;
            var idle = sm.AddState("Wait"); idle.writeDefaultValues = false;
            idle.motion = k.Make("ActionWait", c => Muscles(c, ("Spine Front-Back", 0)));
            var pose = sm.AddState("Posing"); pose.writeDefaultValues = false;
            pose.motion = k.Make("Posing", c => Muscles(c, ("Spine Front-Back", 0.4f), ("Left Arm Down-Up", 0.9f), ("Right Arm Down-Up", 0.9f)));
            PlayableControl(pose, VRCPlayableLayerControl.BlendableLayer.Action, 1, 0.3f);
            Tracking(pose, VRC_AnimatorTrackingControl.TrackingType.Animation, VRC_AnimatorTrackingControl.TrackingType.Animation, VRC_AnimatorTrackingControl.TrackingType.NoChange);
            var release = sm.AddState("Release"); release.writeDefaultValues = false;
            release.motion = idle.motion;
            PlayableControl(release, VRCPlayableLayerControl.BlendableLayer.Action, 0, 0.3f);
            Tracking(release, VRC_AnimatorTrackingControl.TrackingType.Tracking, VRC_AnimatorTrackingControl.TrackingType.Tracking, VRC_AnimatorTrackingControl.TrackingType.NoChange);
            sm.defaultState = idle;
            Go(idle, pose, 0.3f).AddCondition(AnimatorConditionMode.If, 0, "Pose");
            Go(pose, release, 0.3f).AddCondition(AnimatorConditionMode.IfNot, 0, "Pose");
            var back = release.AddTransition(idle); back.hasExitTime = true; back.exitTime = 1; back.duration = 0; back.offset = 0;
            return a.C;
        }

        static AnimatorController SittingController(Clips k)
        {
            var s = new Ctl("Sitting", ("Seated", AnimatorControllerParameterType.Bool));
            var sm = s.Layer("Sit").stateMachine;
            var standing = sm.AddState("Upright"); standing.writeDefaultValues = false;
            standing.motion = k.Make("Upright", c => Muscles(c, ("Left Upper Leg Front-Back", 0)));
            var sit = sm.AddState("Seated"); sit.writeDefaultValues = false;
            sit.motion = k.Make("Seated", c => Muscles(c, ("Left Upper Leg Front-Back", 0.9f), ("Right Upper Leg Front-Back", 0.9f)));
            var space = sit.AddStateMachineBehaviour<VRCAnimatorTemporaryPoseSpace>();
            space.enterPoseSpace = true; space.fixedDelay = true; space.delayTime = 0.2f;
            Tracking(sit, VRC_AnimatorTrackingControl.TrackingType.NoChange, VRC_AnimatorTrackingControl.TrackingType.NoChange, VRC_AnimatorTrackingControl.TrackingType.Animation);
            Tracking(standing, VRC_AnimatorTrackingControl.TrackingType.NoChange, VRC_AnimatorTrackingControl.TrackingType.NoChange, VRC_AnimatorTrackingControl.TrackingType.Tracking);
            var leave = standing.AddStateMachineBehaviour<VRCAnimatorTemporaryPoseSpace>();
            leave.enterPoseSpace = false; leave.fixedDelay = false; leave.delayTime = 0.1f;
            sm.defaultState = standing;
            Go(standing, sit, 0.2f).AddCondition(AnimatorConditionMode.If, 0, "Seated");
            Go(sit, standing, 0.2f).AddCondition(AnimatorConditionMode.IfNot, 0, "Seated");
            return s.C;
        }

        static AnimatorController PoseController(Clips k, string name, float arms)
        {
            var p = new Ctl(name);
            var s = p.Layer(name).stateMachine.AddState(name); s.writeDefaultValues = false;
            s.motion = k.Make(name, c => Muscles(c, ("Left Arm Down-Up", arms), ("Right Arm Down-Up", arms)));
            return p.C;
        }
    }
}
