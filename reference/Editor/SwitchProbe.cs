using System;
using System.Collections.Generic;
using System.Linq;
using UnityEditor;
using UnityEngine;
using VRC.Dynamics;
using VRC.SDK3.Avatars.Components;
using VRC.SDK3.Avatars.ScriptableObjects;
using VRC.SDK3.Dynamics.PhysBone.Components;

namespace AvatarWorkshop.Reference
{
    // The switch probe: the fixture's body with chains an FX clip switches off and on again, twice, under a parent that
    // stands still and under one that swings from 1 s on.
    public static partial class Fixture
    {
        // Object: the component's object, the chain's root. Component: the component's enabled flag. Both: those two together. Apart: a separate object that
        // holds the component. Bones: the chain's root object, its component apart and left on.
        public enum SwitchWay { Object, Component, Both, Apart, Bones }

        public static readonly float[] SwitchTimes = { 4, 4.5f, 7.5f, 8.1f };
        public const float SwitchSeconds = 11.5f;
        const float SwingStart = 1, SwingPeriod = 1.3f, SwingTilt = 15;
        static readonly Vector3 SwitchDirection = new Vector3(0.4f, -0.85f, 0.3f), SwitchCapsuleAxis = new Vector3(-0.3f, 0.1f, 0.4f);
        const float SwitchBone = 0.08f;

        public static readonly (string name, Action<VRCPhysBone> set)[] SwitchFields =
        {
            ("Plain", p => { }),
            ("Weightless", p => p.gravity = 0),
            ("Falloff", p => { p.gravity = 0.6f; p.gravityFalloff = 0.6f; }),
            ("FalloffFull", p => { p.gravity = 0.9f; p.gravityFalloff = 1; }),
            ("Limit", p => { p.gravity = 0.7f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 20; }),
            ("Advanced", p => { Advanced(p); p.stiffness = 0.3f; }),
            ("AdvancedFalloff", p => { Advanced(p); p.stiffness = 0.4f; p.gravity = 0.5f; p.gravityFalloff = 0.4f; p.immobile = 0.3f; p.endpointPosition = Vector3.up * 0.06f; }),
            ("Immobile", p => p.immobile = 0.5f),
            ("ImmobileWorld", p => { p.immobileType = VRCPhysBoneBase.ImmobileType.World; p.immobile = 0.5f; }),
            ("Stretch", p => { p.maxStretch = 0.5f; p.stretchMotion = 0.5f; p.gravity = 0.6f; }),
            ("Endpoint", p => p.endpointPosition = Vector3.up * 0.06f),
            ("Branches", p => { }),
            ("Collided", p => p.gravity = 0.7f),
            ("CollidedAdvanced", p => { Advanced(p); p.stiffness = 0.5f; p.gravity = 0.5f; p.gravityFalloff = 0.3f; p.immobile = 0.3f; p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 40; }),
            ("CollidedBranches", p => { Advanced(p); p.gravity = 0.7f; }),
            ("Long", Drape),
            ("LongBranches", Drape),
            ("CollidedLongBranches", Drape),
            ("CollidedOut", p => p.gravity = 0.7f),
            ("CollidedLate", p => p.gravity = 0.7f),
            ("CollidedNever", p => p.gravity = 0.7f),
            ("CollidedHolderOut", p => p.gravity = 0.7f),
            ("CollidedRootOut", p => p.gravity = 0.7f),
            ("Version10", p => p.version = VRCPhysBoneBase.Version.Version_1_0),
            ("Animated", p => p.isAnimated = true),
            ("Keyed", p => { }),
            ("KeyedAnimated", p => p.isAnimated = true),
            ("Late", p => { }),
            ("LateKeyed", p => { }),
            ("Early", p => { }),
            ("EarlyFalloff", p => { p.gravity = 0.6f; p.gravityFalloff = 0.6f; }),
            ("EarlyLongBranches", Drape),
            ("LateFalloff", p => { p.gravity = 0.6f; p.gravityFalloff = 0.6f; }),
        };

        // When the object of a chain's collider is on, for the chains that switch theirs: off as the chain first goes off and
        // left so, on for the first time as the chain runs and off again, or never on. HolderOut and RootOut part the
        // component's object from the root transform that places it, and switch the one or the other off.
        static (float time, float on)[] ColliderTimes(string field) => field switch
        {
            "CollidedOut" or "CollidedHolderOut" or "CollidedRootOut" => new[] { (0f, 1f), (SwitchTimes[0], 0f) },
            "CollidedLate" => new[] { (0f, 0f), (6f, 1f), (6.7f, 0f) },
            "CollidedNever" => new[] { (0f, 0f) },
            _ => null,
        };

        static void Drape(VRCPhysBone p)
        {
            Advanced(p);
            p.pull = 0.25f; p.spring = 0.15f; p.stiffness = 0.5f; p.gravity = 0.2f; p.gravityFalloff = 0.3f; p.immobile = 0.3f;
            p.endpointPosition = Vector3.up * 0.05f;
            p.limitType = VRCPhysBoneBase.LimitType.Angle; p.maxAngleX = 40;
        }

        static bool Late(string field) => field.StartsWith("Late");
        // Switched off on its second frame, before it has settled.
        static bool Early(string field) => field.StartsWith("Early");
        static bool Keyed(string field) => field.Contains("Keyed");
        static (int bones, float length) Bones(string field) => field.Contains("Long") ? (7, 0.05f) : (3, SwitchBone);
        static int BranchCount(string field) => field.EndsWith("Branches") ? 3 : 1;

        public static IEnumerable<(string name, bool swung, SwitchWay way, string field, Action<VRCPhysBone> set, bool reset)> SwitchChains =>
            from swung in new[] { false, true }
            from way in (SwitchWay[])Enum.GetValues(typeof(SwitchWay))
            from field in SwitchFields
            from reset in new[] { false, true }
            select ($"{(swung ? "Swung" : "Still")}{way}{field.name}{(reset ? "Reset" : "")}", swung, way, field.name, field.set, reset);

        static void SwitchLayers(VRCAvatarDescriptor d, Transform root)
        {
            var parents = new[] { "SwitchStill", "SwitchSwung" }.Select((name, i) =>
            {
                var p = new GameObject(name).transform;
                p.SetParent(root, false);
                p.localPosition = new Vector3(3 + 2 * i, 1.5f, 0);
                return p;
            }).ToArray();
            var holders = new GameObject("SwitchHolders").transform;
            holders.SetParent(root, false);
            var switched = new List<(string path, Type type, string property, string field)>();
            var keyed = new List<string>();
            var colliders = new List<(string path, (float, float)[] times)>();
            int count = 0;
            foreach (var (name, swung, way, field, set, reset) in SwitchChains)
            {
                var start = new GameObject(name);
                start.transform.SetParent(parents[swung ? 1 : 0], false);
                start.transform.localPosition = new Vector3(0.05f * (count % 13 - 6), 0, -0.3f * (count / 13 % 24));
                start.transform.localRotation = Quaternion.FromToRotation(Vector3.up, SwitchDirection);
                count++;
                int branches = BranchCount(field);
                var (bones, length) = Bones(field);
                for (int b = 0; b < branches; b++)
                {
                    var at = start.transform;
                    for (int k = 1; k <= bones; k++)
                    {
                        var bone = new GameObject(branches == 1 ? $"{name}.{k}" : $"{name}.{b}.{k}").transform;
                        bone.SetParent(at, false);
                        bone.localPosition = (k == 1 ? BranchTilt(b, branches) : Quaternion.identity) * Vector3.up * length;
                        at = bone;
                    }
                }
                var holder = start;
                if (way == SwitchWay.Apart || way == SwitchWay.Bones)
                {
                    holder = new GameObject(name + "Holder");
                    holder.transform.SetParent(holders, false);
                }
                var pb = holder.AddComponent<VRCPhysBone>();
                pb.version = VRCPhysBoneBase.Version.Version_1_1;
                pb.rootTransform = start.transform;
                pb.pull = 0.15f; pb.spring = 0.4f; pb.gravity = 0.3f;
                pb.allowCollision = VRCPhysBoneBase.AdvancedBool.False;
                pb.allowGrabbing = VRCPhysBoneBase.AdvancedBool.False;
                pb.allowPosing = VRCPhysBoneBase.AdvancedBool.False;
                pb.resetWhenDisabled = reset;
                set(pb);
                if (field.StartsWith("Collided"))
                {
                    GameObject carrier = start.transform.parent.gameObject, place = carrier;
                    if (ColliderTimes(field) is { } times)
                    {
                        GameObject Part(string part) => Node(start.transform.parent, name + part, Vector3.zero).gameObject;
                        carrier = place = Part("Collider");
                        var toggled = carrier;
                        if (field == "CollidedHolderOut") place = Part("ColliderRoot");
                        if (field == "CollidedRootOut") toggled = place = Part("ColliderRoot");
                        toggled.SetActive(times[0].on == 1);
                        colliders.Add((AnimationUtility.CalculateTransformPath(toggled.transform, root), times));
                    }
                    var capsule = carrier.AddComponent<VRCPhysBoneCollider>();
                    if (place != carrier) capsule.rootTransform = place.transform;
                    capsule.shapeType = VRCPhysBoneColliderBase.ShapeType.Capsule;
                    capsule.radius = 0.03f; capsule.height = 0.3f;
                    capsule.position = start.transform.localPosition + new Vector3(0.02f, -0.14f, 0.015f);
                    capsule.rotation = Quaternion.FromToRotation(Vector3.up, SwitchCapsuleAxis);
                    pb.radius = 0.01f;
                    pb.colliders = new List<VRCPhysBoneColliderBase> { capsule };
                }
                var target = way == SwitchWay.Bones ? start : holder;
                var path = AnimationUtility.CalculateTransformPath(target.transform, root);
                bool flag = way == SwitchWay.Component || way == SwitchWay.Both, active = way != SwitchWay.Component;
                if (flag) switched.Add((path, typeof(VRCPhysBone), "m_Enabled", field));
                if (active) switched.Add((path, typeof(GameObject), "m_IsActive", field));
                if (Late(field))
                {
                    if (flag) pb.enabled = false;
                    if (active) target.SetActive(false);
                }
                if (Keyed(field)) keyed.Add(AnimationUtility.CalculateTransformPath(start.transform.GetChild(0), root));
            }

            AssetDatabase.CreateFolder(Dir, "Clips");
            var clip = new Clips(Dir + "/Clips").Make("Switch", c =>
            {
                foreach (var (path, type, property, field) in switched)
                    Stepped(c, path, type, property, new[] { (0f, Late(field) ? 0f : 1f) }.Concat(Early(field) ? new[] { (1 / 60f, 0f) } : new (float, float)[0])
                        .Concat(SwitchTimes.Select((t, i) => (t, i % 2 == 0 ? 0f : 1f))).Append((SwitchSeconds, 1f)).ToArray());
                foreach (var (path, times) in colliders)
                    Stepped(c, path, typeof(GameObject), "m_IsActive", times.Append((SwitchSeconds, times.Last().Item2)).ToArray());
                var swings = Enumerable.Range(0, 1 + 2 * Mathf.CeilToInt((SwitchSeconds - SwingStart) / SwingPeriod)).Select(i => (SwingStart + i * SwingPeriod / 2, i == 0 ? 0 : i % 2 == 0 ? SwingTilt : -SwingTilt)).ToArray();
                Curve(c, "SwitchSwung", typeof(Transform), "localEulerAnglesRaw.z", new[] { (0f, 0f) }.Concat(swings).ToArray());
                foreach (var axis in "xy") Const(c, "SwitchSwung", typeof(Transform), "localEulerAnglesRaw." + axis, 0);
                foreach (var path in keyed)
                {
                    Curve(c, path, typeof(Transform), "localEulerAnglesRaw.x", (0, 0), (3, 20), (6, -20), (9, 20), (SwitchSeconds, 0));
                    foreach (var axis in "yz") Const(c, path, typeof(Transform), "localEulerAnglesRaw." + axis, 0);
                }
            });
            var parameters = ScriptableObject.CreateInstance<VRCExpressionParameters>();
            parameters.parameters = new VRCExpressionParameters.Parameter[0];
            AssetDatabase.CreateAsset(parameters, $"{Dir}/Parameters.asset");
            var fx = new Ctl("SwitchFX");
            var state = fx.Layer("Switch").stateMachine.AddState("Play");
            state.writeDefaultValues = false; state.motion = clip;
            InstallFx(d, parameters, fx);
        }
    }
}
