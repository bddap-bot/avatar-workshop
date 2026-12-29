mod vrm_harness;

use std::path::PathBuf;
use std::sync::Arc;

use avatar_core::model::{HumanBodyBone, ImageIndex, LipSync, MaterialProperty, ShaderFamily, SourceFormat};
use avatar_core::physbones::Nodes;
use avatar_core::{glb, read, vrm as importer, write, Avatar};
use glam::Vec3;
use serde_json::Value;

const FIXTURES: [&str; 4] = ["crimsom-0.x", "crimsom-1.0", "godette-0.x", "twist-1.0"];

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/vrm").join(name)
}

fn source(name: &str) -> (serde_json::Map<String, Value>, Vec<u8>) {
    let file = std::fs::read(fixture(&format!("{name}.vrm"))).unwrap();
    let (gltf, bin) = glb::parts(Arc::new(file)).unwrap();
    (gltf, bin.to_vec())
}

fn import(name: &str) -> Avatar {
    importer::import(&std::fs::read(fixture(&format!("{name}.vrm"))).unwrap()).unwrap()
}

#[test]
fn every_fixture_imports_and_round_trips() {
    for name in FIXTURES {
        let avatar = import(name);
        let again = read(&write(&avatar).unwrap()).unwrap();
        assert_eq!(again.model, avatar.model, "{name}");
        let used = avatar.gltf.get("extensionsUsed").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(used.iter().all(|e| !e.as_str().unwrap().starts_with("VRM")), "{name} keeps a VRM extension: {used:?}");
        let format = if name.ends_with("0.x") { SourceFormat::Vrm0 } else { SourceFormat::Vrm1 };
        assert_eq!(avatar.model.source.format, format, "{name}");
        assert!(avatar.model.humanoid.bones.len() >= 15, "{name}: {} humanoid bones", avatar.model.humanoid.bones.len());
    }
}

#[test]
fn not_a_vrm_is_refused() {
    let bytes = std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic.glb")).unwrap();
    assert!(matches!(importer::import(&bytes), Err(importer::Error::NotVrm)));
}

#[test]
fn an_avatar_file_opens_as_what_it_holds_and_a_broken_one_says_why() {
    let vrm = std::fs::read(fixture("twist-1.0.vrm")).unwrap();
    let imported = importer::import(&vrm).unwrap();
    assert_eq!(avatar_core::open(Arc::new(vrm)).unwrap().model, imported.model);
    let written = write(&imported).unwrap();
    assert_eq!(avatar_core::open(Arc::new(written.clone())).unwrap().model, imported.model);

    let (mut gltf, bin) = glb::parts(Arc::new(written)).unwrap();
    gltf["extensions"]["AW_avatar"]["clips"] = Value::from(3);
    assert!(matches!(avatar_core::open(Arc::new(glb_of(&gltf, &bin))), Err(importer::Error::Glb(_))));
    gltf.remove("extensions");
    assert!(matches!(avatar_core::open(Arc::new(glb_of(&gltf, &bin))), Err(importer::Error::NotVrm)));
}

/// The same local turn on the elbows and knees of the source and of the model skins every vertex to the same
/// place, a VRM 0.x one turned half about Y to face +Z, and every blendshape keeps its targets and its name.
#[test]
fn skinning_and_blendshapes_survive() {
    for name in FIXTURES {
        let avatar = import(name);
        let (src, bin) = source(name);
        let (worst, moved) = vrm_harness::bend(&src, &bin, &avatar);
        assert!(worst < 4e-5, "{name}: a skinned vertex is {worst} m from the source's");
        assert!(moved > 0.05, "{name}: the bend moved no vertex past {moved} m");
        for (m, mesh) in src["meshes"].as_array().unwrap().iter().enumerate() {
            let targets = |mesh: &Value| mesh["primitives"].as_array().unwrap().iter().map(|p| p["targets"].clone()).collect::<Vec<_>>();
            let model_mesh = &avatar.gltf["meshes"][m];
            assert_eq!(targets(mesh), targets(model_mesh), "{name} mesh {m}");
            let count = mesh["primitives"][0]["targets"].as_array().map_or(0, Vec::len);
            assert_eq!(model_mesh["extras"]["targetNames"].as_array().map_or(0, Vec::len), count, "{name} mesh {m} target names");
        }
        assert_eq!(src["accessors"], avatar.gltf["accessors"], "{name}");
        assert_eq!(src["skins"], avatar.gltf["skins"], "{name}");
        assert!(*avatar.bin == *bin, "{name}: the binary chunk changed");
    }
}

/// A VRM 0.x texture's saved vector is its offset, then its tiling, as UniVRM writes them; a texture with none has
/// Unity's identity.
#[test]
fn a_0x_texture_vector_is_offset_then_tiling() {
    let (mut src, mut bin) = source("crimsom-0.x");
    bin.resize(bin.len().next_multiple_of(4), 0);
    let entry = &mut src["extensions"]["VRM"]["materialProperties"][0];
    entry["vectorProperties"]["_MainTex"] = serde_json::json!([0.1, 0.2, 3.0, 4.0]);
    entry["vectorProperties"].as_object_mut().unwrap().remove("_ShadeTexture");
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    let texture = |k: &str| match &avatar.model.materials[0].properties[k] {
        MaterialProperty::Texture(t) => (t.offset, t.tiling),
        other => panic!("{k} became {other:?}"),
    };
    assert_eq!(texture("_MainTex"), ([0.1, 0.2], [3.0, 4.0]));
    assert_eq!(texture("_ShadeTexture"), ([0.0, 0.0], [1.0, 1.0]));
}

/// A VRM 0.x skinned mesh's node keeps its own transform: its joints carry the half turn, and a runtime that also
/// applies the node's transform, as Godot's importer does, would draw the body turned away from its skeleton.
#[test]
fn a_skinned_mesh_node_keeps_its_transform() {
    for name in ["crimsom-0.x", "godette-0.x"] {
        let avatar = import(name);
        let (src, _) = source(name);
        let mut skinned = 0;
        for (i, n) in src["nodes"].as_array().unwrap().iter().enumerate() {
            if n.get("skin").is_none() {
                continue;
            }
            let numbers = |v: Option<&Value>| v.and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>());
            for k in ["translation", "rotation", "scale", "matrix"] {
                assert_eq!(numbers(n.get(k)), numbers(avatar.gltf["nodes"][i].get(k)), "{name} node {i} {k}");
            }
            skinned += 1;
        }
        assert!(skinned > 0, "{name} has no skinned mesh");
    }
}

/// Each fixture's spring tips, moved through the core's PhysBones, stay within 5% of their path length of
/// three-vrm's under the same motion of the avatar and its head.
#[test]
fn springs_follow_three_vrm() {
    for name in ["godette-0.x", "twist-1.0"].into_iter().chain(SYNTHETIC) {
        let avatar = import(name);
        let recording = vrm_harness::parse(&std::fs::read_to_string(fixture(&format!("{name}.springs.tsv"))).unwrap());
        let replayed = vrm_harness::replay(&avatar, &recording, vrm_harness::head(&avatar));
        let errors = vrm_harness::errors(&recording, &replayed);
        assert!(!errors.is_empty(), "{name} has no recorded tips");
        for (tip, e) in errors {
            assert!(e <= 0.05, "{name}: tip node {tip} is {e:.4} of its length from three-vrm's");
        }
        for (tip, e) in vrm_harness::worst(&recording, &replayed) {
            assert!(e <= 0.05, "{name}: tip node {tip} is {e:.4} of its length from three-vrm's on some frame");
        }
        let still = recording.at.iter().zip(&recording.at[1..]).all(|(a, b)| a == b);
        assert!(!still, "{name}: the recording does not move");
    }
}

fn srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Every field of each VRM 1.0 MToon material, and each MToon 0.x saved property, is in its material record.
#[test]
fn every_mtoon_property_survives() {
    let fields: [(&str, &str); 25] = [
        ("transparentWithZWrite", "_TransparentWithZWrite"),
        ("renderQueueOffsetNumber", "_RenderQueueOffset"),
        ("shadeColorFactor", "_ShadeColor"),
        ("shadeMultiplyTexture", "_ShadeTex"),
        ("shadingShiftFactor", "_ShadingShiftFactor"),
        ("shadingShiftTexture", "_ShadingShiftTex"),
        ("shadingToonyFactor", "_ShadingToonyFactor"),
        ("giEqualizationFactor", "_GiEqualization"),
        ("matcapFactor", "_MatcapColor"),
        ("matcapTexture", "_MatcapTex"),
        ("parametricRimColorFactor", "_RimColor"),
        ("rimMultiplyTexture", "_RimTex"),
        ("rimLightingMixFactor", "_RimLightingMix"),
        ("parametricRimFresnelPowerFactor", "_RimFresnelPower"),
        ("parametricRimLiftFactor", "_RimLift"),
        ("outlineWidthMode", "_OutlineWidthMode"),
        ("outlineWidthFactor", "_OutlineWidth"),
        ("outlineWidthMultiplyTexture", "_OutlineWidthTex"),
        ("outlineColorFactor", "_OutlineColor"),
        ("outlineLightingMixFactor", "_OutlineLightingMix"),
        ("uvAnimationMaskTexture", "_UvAnimMaskTex"),
        ("uvAnimationScrollXSpeedFactor", "_UvAnimScrollXSpeed"),
        ("uvAnimationScrollYSpeedFactor", "_UvAnimScrollYSpeed"),
        ("uvAnimationRotationSpeedFactor", "_UvAnimRotationSpeed"),
        ("specVersion", ""),
    ];
    let mut checked = 0;
    for name in ["crimsom-1.0", "twist-1.0"] {
        let avatar = import(name);
        let (src, _) = source(name);
        for (i, m) in src["materials"].as_array().unwrap().iter().enumerate() {
            let Some(Value::Object(x)) = m.pointer("/extensions/VRMC_materials_mtoon") else { continue };
            let record = &avatar.model.materials[i];
            assert_eq!(record.shader, ShaderFamily::Mtoon);
            for (key, value) in x {
                let property = fields.iter().find(|f| f.0 == key).unwrap_or_else(|| panic!("{name} material {i}: MToon field {key} has no property")).1;
                if property.is_empty() {
                    continue;
                }
                let got = record.properties.get(property).unwrap_or_else(|| panic!("{name} material {i}: no {property}"));
                checked += 1;
                match (value, got) {
                    (Value::Number(n), MaterialProperty::Float(f)) => {
                        let n = n.as_f64().unwrap() as f32;
                        let unity = match key.as_str() {
                            "uvAnimationScrollYSpeedFactor" => -n,
                            "uvAnimationRotationSpeedFactor" => n / std::f32::consts::TAU,
                            _ => n,
                        };
                        assert_eq!(*f, unity, "{name} {i} {key}")
                    }
                    (Value::Bool(b), MaterialProperty::Float(f)) => assert_eq!(*f, *b as u8 as f32, "{name} {i} {key}"),
                    (Value::String(_), MaterialProperty::Float(_)) => {}
                    (Value::Array(a), MaterialProperty::Color(c)) => {
                        for k in 0..3 {
                            assert!((c[k] - srgb(a[k].as_f64().unwrap() as f32)).abs() < 1e-6, "{name} {i} {key}");
                        }
                    }
                    (Value::Object(t), MaterialProperty::Texture(p)) => assert_eq!(p.texture.map(|t| t.0 as u64), t["index"].as_u64(), "{name} {i} {key}"),
                    other => panic!("{name} material {i}: {key} became {other:?}"),
                }
            }
            for (key, property) in [("normalTexture", "_BumpMap"), ("emissiveTexture", "_EmissionMap")] {
                if let Some(t) = m.get(key) {
                    let MaterialProperty::Texture(p) = &record.properties[property] else { panic!() };
                    assert_eq!(p.texture.map(|t| t.0 as u64), t["index"].as_u64());
                    checked += 1;
                }
            }
            let emissive = m.get("emissiveFactor").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<_>>()).unwrap_or(vec![0.0; 3]);
            let strength = m.pointer("/extensions/KHR_materials_emissive_strength/emissiveStrength").and_then(Value::as_f64).unwrap_or(1.0) as f32;
            let MaterialProperty::Color(e) = record.properties["_EmissionColor"] else { panic!() };
            assert_eq!(&e[..3], &emissive.iter().map(|x| x * strength).collect::<Vec<_>>()[..], "{name} {i} emission");
            let mode = m.get("alphaMode").and_then(Value::as_str).unwrap_or("OPAQUE");
            assert_eq!(record.properties["_AlphaMode"], MaterialProperty::Float(["OPAQUE", "MASK", "BLEND"].iter().position(|x| *x == mode).unwrap() as f32));
            assert_eq!(record.blend.is_some(), mode == "BLEND", "{name} {i}");
            let sided = m.get("doubleSided").and_then(Value::as_bool) == Some(true);
            assert_eq!(record.cull == avatar_core::model::Cull::Off, sided, "{name} {i}");
            checked += 3;
        }
    }
    for name in ["crimsom-0.x", "godette-0.x"] {
        let avatar = import(name);
        let (src, _) = source(name);
        for entry in src["extensions"]["VRM"]["materialProperties"].as_array().unwrap() {
            if entry["shader"] != "VRM/MToon" {
                continue;
            }
            let i = src["materials"].as_array().unwrap().iter().position(|m| m["name"] == entry["name"]).unwrap();
            let record = &avatar.model.materials[i];
            assert_eq!((record.shader, record.shader_name.as_str()), (ShaderFamily::Mtoon, "VRM/MToon"));
            for (k, v) in entry["floatProperties"].as_object().unwrap() {
                assert_eq!(record.properties[k], MaterialProperty::Float(v.as_f64().unwrap() as f32), "{name} {k}");
                checked += 1;
            }
            let textures = entry["textureProperties"].as_object().unwrap();
            for (k, v) in textures {
                let MaterialProperty::Texture(t) = &record.properties[k] else { panic!("{name} {k}") };
                assert_eq!(t.texture.map(|t| t.0 as u64), v.as_u64(), "{name} {k}");
                checked += 1;
            }
            for (k, v) in entry["vectorProperties"].as_object().unwrap() {
                let v: Vec<f32> = v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect();
                match &record.properties.get(k) {
                    Some(MaterialProperty::Color(c) | MaterialProperty::Vector(c)) => assert_eq!(&c[..], &v[..], "{name} {k}"),
                    Some(MaterialProperty::Texture(t)) => assert_eq!([t.offset, t.tiling].concat(), v, "{name} {k}"),
                    None if k == "_MainTex" => {}
                    other => panic!("{name}: {k} became {other:?}"),
                }
                checked += 1;
            }
            for (k, on) in entry["keywordMap"].as_object().unwrap() {
                assert_eq!(record.keywords.contains(k), on.as_bool().unwrap(), "{name} keyword {k}");
            }
        }
    }
    assert!(checked > 100, "only {checked} properties checked");
}

#[test]
fn faces_map_to_the_descriptor_and_clips() {
    for name in FIXTURES {
        let avatar = import(name);
        let d = &avatar.model.descriptor;
        let LipSync::Expressions { visemes } = &d.lip_sync else { panic!("{name}: {:?}", d.lip_sync) };
        let mouths = visemes.map(|v| v.map_or("", |v| avatar.model.clips[v.0 as usize].name.as_str()));
        assert_eq!(mouths, ["", "", "", "ih", "ih", "ih", "ou", "ee", "ih", "ou", "aa", "ee", "ih", "oh", "ou"], "{name}");
        assert_eq!(avatar_core::read(&glb::write(&avatar).unwrap()).unwrap().model, avatar.model, "{name}");
        let head = avatar.model.humanoid.bones[&HumanBodyBone::Head].node.0 as usize;
        let world = { let n = Nodes::read(&avatar).unwrap(); n.world(&n.rest) };
        let view = Vec3::from(d.view_position);
        assert!((view - world[head].translation).length() < 0.3, "{name}: view {view} far from the head");
        assert!(view.y > 0.5, "{name}: view {view}");
        let nodes = Nodes::read(&avatar).unwrap();
        let senders = avatar_core::contacts::standard_senders(d, &avatar.model.humanoid, &nodes);
        let sender = senders.iter().find(|s| s.collision_tags.iter().any(|t| t == "Head")).unwrap();
        let at = world[head].point(Vec3::from(sender.position));
        assert!((at.y - view.y).abs() < 1e-4 || name == "twist-1.0", "{name}: head sender {at} off the view {view}");
        let names: Vec<&str> = avatar.model.clips.iter().map(|c| c.name.as_str()).collect();
        for preset in ["aa", "ih", "ou", "ee", "oh"] {
            assert!(names.contains(&preset), "{name} has no {preset} clip: {names:?}");
        }
        let blinks = if name.starts_with("crimsom-0") { ["blinkLeft", "blinkRight"].as_slice() } else { ["blink"].as_slice() };
        for b in blinks {
            assert!(names.contains(b), "{name} has no {b} clip: {names:?}");
        }
        let lids = matches!(&d.eyes.eyelids, avatar_core::model::Eyelids::BlendShapes { blink: Some(_), .. });
        assert_eq!(lids, name == "twist-1.0", "{name}: {:?}", d.eyes.eyelids);
        let look = d.eyes.look.is_some();
        assert_eq!(look, name == "twist-1.0", "{name}: eye look, which needs eye bones");
    }
}

#[test]
fn moods_come_from_presets_then_from_names_and_the_rest_are_the_files_own() {
    use avatar_core::model::Mood;

    let (mut src, bin) = source("godette-0.x");
    let binds = serde_json::json!([{"mesh": 0, "index": 5, "weight": 100}]);
    let groups = src["extensions"]["VRM"]["blendShapeMaster"]["blendShapeGroups"].as_array_mut().unwrap();
    groups.retain(|g| !["joy", "sorrow", "fun"].contains(&g["presetName"].as_str().unwrap()));
    groups.push(serde_json::json!({"name": "Joy", "presetName": "joy", "binds": binds}));
    groups.push(serde_json::json!({"name": "Fun", "presetName": "fun", "binds": binds}));
    for name in ["HAPPY", "Surprised", "Smug", "Blink", "Neutral"] {
        groups.push(serde_json::json!({"name": name, "presetName": "unknown", "binds": binds}));
    }
    groups.push(serde_json::json!({"name": "Bare", "presetName": "unknown", "binds": []}));
    groups.push(serde_json::json!({"name": "Sorrow", "presetName": "sorrow", "binds": []}));
    let model = importer::import(&glb_of(&src, &bin)).unwrap().model;
    let name = |clip: &avatar_core::model::ClipIndex| model.clips[clip.0 as usize].name.as_str();
    assert_eq!(name(&model.faces.moods[&Mood::Happy]), "happy");
    assert_eq!(name(&model.faces.moods[&Mood::Surprised]), "Surprised");
    assert_eq!(name(&model.faces.moods[&Mood::Relaxed]), "relaxed");
    assert!(!model.faces.moods.contains_key(&Mood::Sad));
    let own: Vec<&str> = model.faces.own.iter().map(name).collect();
    assert!(own.contains(&"Smug") && ["HAPPY", "Surprised", "Blink", "Neutral", "Bare", "aa", "relaxed"].iter().all(|n| !own.contains(n)), "{own:?}");
}

/// Both versions' range maps: the gaze that turns an eye the whole way, and the turn.
#[test]
fn a_bone_look_at_keeps_the_gaze_its_turns_are_reached_at() {
    use avatar_core::model::{EyeLook, EyeRotations, GazeRange};

    let turned = |look: &EyeLook, to: &EyeRotations, left: bool| {
        let of = |r: &EyeRotations| glam::Quat::from_array(if left { r.left } else { r.right });
        of(&look.straight).angle_between(of(to)).to_degrees().round()
    };

    let (mut src, bin) = source("twist-1.0");
    let look = &mut src["extensions"]["VRMC_vrm"]["lookAt"];
    look["type"] = Value::from("bone");
    for (map, input, output) in [("rangeMapHorizontalInner", 40, 8), ("rangeMapHorizontalOuter", 50, 12), ("rangeMapVerticalDown", 60, 10), ("rangeMapVerticalUp", 70, 9)] {
        look[map] = serde_json::json!({"inputMaxValue": input, "outputScale": output});
    }
    let one = importer::import(&glb_of(&src, &bin)).unwrap().model.descriptor.eyes.look.unwrap();
    assert_eq!(one.gaze, Some(GazeRange { inward: 40.0, outward: 50.0, down: 60.0, up: 70.0 }));
    let turns = |look: &EyeLook, left: bool| [&look.left, &look.right, &look.down, &look.up].map(|to| turned(look, to, left));
    assert_eq!([turns(&one, true), turns(&one, false)], [[12.0, 8.0, 10.0, 9.0], [8.0, 12.0, 10.0, 9.0]]);

    src["extensions"]["VRMC_vrm"]["lookAt"]["rangeMapVerticalUp"]["inputMaxValue"] = Value::from(0);
    let still = importer::import(&glb_of(&src, &bin)).unwrap().model.descriptor.eyes.look.unwrap();
    assert_eq!(still.gaze.unwrap().up, 90.0, "a range that maps no gaze");

    let (mut src, bin) = source("godette-0.x");
    let vrm = &mut src["extensions"]["VRM"];
    let head = vrm["humanoid"]["humanBones"].as_array().unwrap().iter().find(|b| b["bone"] == "head").unwrap()["node"].clone();
    let child = src["nodes"][head.as_u64().unwrap() as usize]["children"].as_array().map_or(head.clone(), |c| c[0].clone());
    let vrm = &mut src["extensions"]["VRM"];
    vrm["humanoid"]["humanBones"].as_array_mut().unwrap().push(serde_json::json!({"bone": "leftEye", "node": child}));
    vrm["firstPerson"]["lookAtTypeName"] = Value::from("Bone");
    for (map, input, output) in [("lookAtHorizontalInner", 40, 8), ("lookAtHorizontalOuter", 50, 12), ("lookAtVerticalDown", 60, 9)] {
        vrm["firstPerson"][map] = serde_json::json!({"xRange": input, "yRange": output});
    }
    vrm["firstPerson"].as_object_mut().unwrap().remove("lookAtVerticalUp");
    let zero = importer::import(&glb_of(&src, &bin)).unwrap().model.descriptor.eyes.look.unwrap();
    assert_eq!(zero.gaze, Some(GazeRange { inward: 40.0, outward: 50.0, down: 60.0, up: 90.0 }));
    assert_eq!(turns(&zero, true), [12.0, 8.0, 9.0, 10.0]);
}

#[test]
fn a_viseme_draws_its_expression_whole_and_lets_the_last_go() {
    use avatar_core::animator::{motion::Target, Animator};

    let (mut src, bin) = source("godette-0.x");
    let groups = src["extensions"]["VRM"]["blendShapeMaster"]["blendShapeGroups"].as_array_mut().unwrap();
    for (preset, binds) in [("a", serde_json::json!([{"mesh": 0, "index": 5, "weight": 60}, {"mesh": 0, "index": 6, "weight": 40}])), ("o", serde_json::json!([{"mesh": 0, "index": 6, "weight": 100}]))] {
        groups.iter_mut().find(|g| g["presetName"] == preset).unwrap()["binds"] = binds;
    }
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    let names = &avatar.gltf["meshes"][0]["extras"]["targetNames"];
    let mut animator = Animator::new(&avatar);
    for (viseme, expected) in [(10, [60., 40.]), (13, [0., 100.]), (1, [0., 0.])] {
        assert!(animator.set_builtin("Viseme", viseme as f32));
        animator.step(1.0 / 60.0);
        let weight = [5, 6].map(|i: usize| animator.values()[animator.targets().iter().position(|t| matches!(t, Target::BlendShape(_, name) if names[i] == *name)).unwrap()]);
        assert_eq!(weight, expected, "viseme {viseme}");
    }
}

#[test]
fn a_mouth_no_shape_draws_is_none_and_a_file_without_any_has_no_lip_sync() {
    let (mut src, bin) = source("godette-0.x");
    let material = src["extensions"]["VRM"]["materialProperties"][0]["name"].clone();
    let groups = |src: &mut serde_json::Map<String, Value>, change: &dyn Fn(&mut Value)| {
        src["extensions"]["VRM"]["blendShapeMaster"]["blendShapeGroups"].as_array_mut().unwrap().iter_mut().filter(|g| ["a", "i", "u", "e"].contains(&g["presetName"].as_str().unwrap())).for_each(change)
    };
    groups(&mut src, &|g| {
        g["binds"] = serde_json::json!([]);
        g["materialValues"] = serde_json::json!([{"materialName": material, "propertyName": "_Color", "targetValue": [1, 0, 0, 1]}]);
    });
    let sync = |src: &serde_json::Map<String, Value>| importer::import(&glb_of(src, &bin)).unwrap().model.descriptor.lip_sync;
    let LipSync::Expressions { visemes } = sync(&src) else { panic!("oh still draws") };
    assert_eq!((0..15).filter(|&v| visemes[v].is_some()).collect::<Vec<_>>(), [13]);
    src["extensions"]["VRM"]["blendShapeMaster"]["blendShapeGroups"].as_array_mut().unwrap().retain(|g| g["presetName"] != "o");
    assert!(matches!(sync(&src), LipSync::Default {}));
}

#[test]
fn a_0x_mtoon_material_declares_what_mtoon_10_draws_the_same_from() {
    let (mut src, mut bin) = source("crimsom-0.x");
    bin.resize(bin.len().next_multiple_of(4), 0);
    let vrm = &mut src["extensions"]["VRM"];
    let entry = &mut vrm["materialProperties"][0];
    entry["textureProperties"] = serde_json::json!({"_MainTex": 0, "_ShadeTexture": 0, "_SphereAdd": 0, "_RimTexture": 0, "_OutlineWidthTexture": 0, "_UvAnimMaskTexture": 0, "_BumpMap": 0, "_EmissionMap": 0});
    entry["vectorProperties"] = serde_json::json!({"_ShadeColor": [0.5, 0.25, 0.0, 1.0], "_EmissionColor": [0.5, 0.0, 1.0, 0.5], "_RimColor": [0.1, 0.2, 0.3, 1.0], "_OutlineColor": [0.4, 0.5, 0.6, 1.0], "_RimTexture": [0.0, 0.0, 5.0, 5.0], "_ShadeTexture": [0.1, 0.2, 3.0, 4.0]});
    entry["floatProperties"] = serde_json::json!({
        "_ShadeShift": -0.2, "_ShadeToony": 0.8, "_IndirectLightIntensity": 0.3, "_BlendMode": 3, "_CullMode": 0, "_OutlineWidthMode": 1, "_OutlineWidth": 0.5,
        "_OutlineColorMode": 1, "_OutlineLightingMix": 0.5, "_OutlineScaledMaxDistance": 2, "_UvAnimScrollX": 0.1, "_UvAnimScrollY": 0.25, "_UvAnimRotation": 0.5,
        "_BumpScale": 0.6, "_RimFresnelPower": 3, "_RimLift": 0.15, "_RimLightingMix": 0.35,
    });
    let material = entry["name"].clone();
    vrm["blendShapeMaster"]["blendShapeGroups"] = serde_json::json!([{"name": "Glow", "presetName": "unknown", "binds": [], "materialValues": [
        {"materialName": material, "propertyName": "_EmissionColor", "targetValue": [1.0, 0.5, 0.0, 1.0]},
        {"materialName": material, "propertyName": "_ShadeTexture_ST", "targetValue": [1.0, 2.0, 3.0, 4.0]},
    ]}]);
    let read = |src: &serde_json::Map<String, Value>| importer::import(&glb_of(src, &bin)).unwrap();
    let avatar = read(&src);
    let record = &avatar.model.materials[0];
    let half = avatar_core::srgb::decode(0.5);
    let toony = 0.8 + 0.2 * 0.4;
    for (name, expected) in [
        ("_ShadingToonyFactor", toony), ("_ShadingShiftFactor", 0.2 - (1.0 - toony)), ("_GiEqualization", 0.7), ("_AlphaMode", 2.0), ("_TransparentWithZWrite", 1.0),
        ("_DoubleSided", 1.0), ("_OutlineWidth", 0.005), ("_OutlineLightingMix", 0.5), ("_OutlineScaledMaxDistance", 2.0), ("_UvAnimScrollXSpeed", 0.1),
        ("_UvAnimScrollYSpeed", 0.25), ("_UvAnimRotationSpeed", 0.5), ("_Cutoff", 0.5), ("_BumpScale", 0.6), ("_RimFresnelPower", 3.0),
        ("_RimLift", 0.15), ("_RimLightingMix", 0.35), ("_ShadingShiftTexScale", 1.0),
    ] {
        let MaterialProperty::Float(value) = record.declared[name] else { panic!("{name}") };
        assert!((value - expected).abs() < 1e-6, "{name}: {value}, not {expected}");
    }
    for (name, expected) in [("_ShadeColor", [0.5, 0.25, 0.0, 1.0]), ("_EmissionColor", [half, 0.0, 1.0, 0.5]), ("_RimColor", [0.1, 0.2, 0.3, 1.0]), ("_OutlineColor", [0.4, 0.5, 0.6, 1.0]), ("_MatcapColor", [1.0; 4])] {
        assert_eq!(record.declared[name], MaterialProperty::Color(expected), "{name}");
    }
    for name in ["_ShadeTex", "_MatcapTex", "_RimTex", "_OutlineWidthTex", "_UvAnimMaskTex", "_BumpMap", "_EmissionMap"] {
        let MaterialProperty::Texture(texture) = &record.declared[name] else { panic!("{name}") };
        assert!(texture.texture.is_some(), "{name}");
        assert_eq!(texture.tiling == [3.0, 4.0] && texture.offset == [0.1, 0.2], name == "_ShadeTex", "{name}");
        assert_eq!(texture.tiling == [5.0, 5.0], name == "_RimTex", "{name}");
    }
    assert!(matches!(&record.declared["_ShadingShiftTex"], MaterialProperty::Texture(t) if t.texture.is_none()));
    let old = ["_ShadeTexture", "_SphereAdd", "_ShadeToony", "_ShadeShift", "_BlendMode"];
    assert!(old.iter().all(|name| !record.declared.contains_key(*name) && (record.properties.contains_key(*name))), "0.x's own names stay in what the file saved alone");
    let curves = |property: &str| -> Vec<f32> {
        let of = avatar.model.clips[0].curves.iter().filter(|c| matches!(&c.binding, avatar_core::model::Binding::MaterialProperty { property: p, .. } if p.starts_with(property)));
        of.take(4).map(|c| c.curve.keys[0].value).collect()
    };
    assert_eq!(curves("_EmissionColor."), [1.0, half, 0.0, 1.0]);
    assert_eq!(curves("_ShadeTex_ST."), [1.0, 2.0, 3.0, 4.0]);

    let entry = &mut src["extensions"]["VRM"]["materialProperties"][0];
    for (name, value) in [("_OutlineWidthMode", 2), ("_OutlineColorMode", 0), ("_BlendMode", 1), ("_CullMode", 1)] {
        entry["floatProperties"][name] = Value::from(value);
    }
    entry["textureProperties"].as_object_mut().unwrap().remove("_SphereAdd");
    let record = &read(&src).model.materials[0];
    for (name, expected) in [("_OutlineWidth", 0.0025), ("_OutlineLightingMix", 0.0), ("_AlphaMode", 1.0), ("_TransparentWithZWrite", 0.0), ("_DoubleSided", 0.0)] {
        assert_eq!(record.declared[name], MaterialProperty::Float(expected), "{name}");
    }
    assert_eq!(record.declared["_MatcapColor"], MaterialProperty::Color([0.0, 0.0, 0.0, 1.0]));
}

/// An expression's clip is no controller's, so its materials stay as they are saved.
#[test]
fn the_evaluator_writes_no_material_only_an_expression_binds() {
    let (mut src, mut bin) = source("crimsom-0.x");
    bin.resize(bin.len().next_multiple_of(4), 0);
    let vrm = &mut src["extensions"]["VRM"];
    let material = vrm["materialProperties"][0]["name"].clone();
    vrm["blendShapeMaster"]["blendShapeGroups"] = serde_json::json!([{"name": "Red", "presetName": "unknown", "materialValues": [{"materialName": material, "propertyName": "_Color", "targetValue": [1, 0, 0, 1]}]}]);
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    assert!(!avatar.model.clips[0].curves.is_empty());
    assert!(avatar_core::evaluate::Evaluator::new(&avatar).unwrap().output().materials.is_empty());
}

#[test]
fn a_humanoids_text_is_the_files_own_spelling() {
    let text = r#"{ "extensions": { "VRM": { "a": 1, "humanoid": { "x" : 1.50 } }, "other": {} } }"#;
    assert_eq!(importer::humanoid_text(text).unwrap(), ["", r#"{ "x" : 1.50 }"#]);
    assert_eq!(importer::humanoid_text(r#"{"extensions":{"VRMC_vrm":{"humanoid":{}}}}"#).unwrap(), ["{}", ""]);
    assert_eq!(importer::humanoid_text("{}").unwrap(), ["", ""]);
}

#[test]
fn custom_names_cannot_supply_or_displace_gaze() {
    use avatar_core::animator::{motion::Target, Animator};

    let weights = [false, true].map(|has_preset| {
        let (mut src, bin) = source("godette-0.x");
        let groups = src["extensions"]["VRM"]["blendShapeMaster"]["blendShapeGroups"].as_array_mut().unwrap();
        if !has_preset {
            groups.retain(|g| g["presetName"] != "lookup");
        }
        groups.insert(0, serde_json::json!({
            "name": "lookUp", "presetName": "unknown", "binds": [{"mesh": 0, "index": 5, "weight": 100}]
        }));
        let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
        assert_eq!(avatar.model.clips.iter().filter(|c| c.name == "lookUp").count(), 1);
        let names = &avatar.gltf["meshes"][0]["extras"]["targetNames"];
        let mut animator = Animator::new(&avatar);
        animator.set_eyes(0., 0., 1.);
        animator.step(1.0 / 60.0);
        let weight = |i: usize| animator.targets().iter().position(|t| matches!(t, Target::BlendShape(_, name) if names[i] == *name))
            .map_or(0., |slot| animator.values()[slot]);
        (weight(5), weight(10))
    });
    assert_eq!(weights, [(0., 0.), (0., 100.)]);
}

#[test]
fn vrm1_custom_expressions_are_not_eye_presets() {
    let (mut src, bin) = source("twist-1.0");
    let vrm = &mut src["extensions"]["VRMC_vrm"];
    vrm["lookAt"]["type"] = Value::from("expression");
    let custom = vrm["expressions"]["preset"]["aa"].clone();
    vrm["expressions"] = serde_json::json!({"custom": {"lookUp": custom, "blink": custom}});
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    assert_eq!(avatar.model.clips.len(), 2);
    assert!(matches!(avatar.model.descriptor.eyes.eyelids, avatar_core::model::Eyelids::None {}));

    let mut preset = custom;
    preset["morphTargetBinds"][0]["weight"] = Value::from(0.25);
    src["extensions"]["VRMC_vrm"]["expressions"]["preset"] = serde_json::json!({"lookUp": preset});
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    let avatar_core::model::Eyelids::Expressions { up: Some(up), blink: None, .. } = avatar.model.descriptor.eyes.eyelids else {
        panic!("only the authored gaze should bind");
    };
    assert_eq!(avatar.model.clips[up.0 as usize].curves[0].curve.keys[0].value, 25.);
}

#[test]
fn eye_inputs_mix_authored_weights_and_release() {
    use avatar_core::animator::{motion::Target, Animator};

    let (mut src, bin) = source("godette-0.x");
    let groups = src["extensions"]["VRM"]["blendShapeMaster"]["blendShapeGroups"].as_array_mut().unwrap();
    let blink = groups.iter_mut().find(|g| g["presetName"] == "blink").unwrap();
    blink["binds"][0]["weight"] = Value::from(60);
    let left = groups.iter_mut().find(|g| g["presetName"] == "lookleft").unwrap();
    left["binds"].as_array_mut().unwrap().push(serde_json::json!({"mesh": 0, "index": 3, "weight": 40}));
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    let names = &avatar.gltf["meshes"][0]["extras"]["targetNames"];
    let mut animator = Animator::new(&avatar);
    for (blink, x, y, expected) in [
        (0.5, 0.25, -0.75, [40., 50., 0., 75., 25., 0.]),
        (0., -1., 1., [0., 0., 100., 0., 0., 100.]),
        (0., 0., 0., [0.; 6]),
    ] {
        animator.set_eyes(blink, x, y);
        animator.step(1.0 / 60.0);
        for (i, value) in [3usize, 4, 10, 11, 12, 13].into_iter().zip(expected) {
            let slot = animator.targets().iter().position(|t| matches!(t, Target::BlendShape(_, name) if names[i] == *name)).unwrap();
            assert_eq!(animator.values()[slot], value, "shape {i}");
        }
    }
}

/// The model faces +Z, so an avatar's left is +X, for VRM 0.x and 1.0 alike.
#[test]
fn every_fixture_faces_forward() {
    for name in FIXTURES {
        let avatar = import(name);
        let world = { let n = Nodes::read(&avatar).unwrap(); n.world(&n.rest) };
        let bones = &avatar.model.humanoid.bones;
        let at = |b: HumanBodyBone| world[bones[&b].node.0 as usize].translation;
        let left = at(HumanBodyBone::LeftUpperArm).x;
        let right = at(HumanBodyBone::RightUpperArm).x;
        assert!(left > right, "{name}: its left arm is not at +X");
    }
}

/// Every node of a VRM file has a path from the avatar root, a scene of several root nodes being that root, so each
/// spring's tips are named.
#[test]
fn every_spring_tip_is_named() {
    for name in FIXTURES.into_iter().chain(SYNTHETIC) {
        let avatar = import(name);
        let nodes = Nodes::read(&avatar).unwrap();
        let names = avatar_core::replay::paths(&avatar, &nodes);
        assert!(names.iter().all(Option::is_some), "{name}: a node has no path");
        let ev = avatar_core::evaluate::Evaluator::new(&avatar).unwrap();
        let tips = avatar_core::replay::tips(&avatar, &nodes, &names, &ev);
        assert_eq!(tips.is_empty(), avatar.model.physbones.is_empty(), "{name}");
    }
}

/// A VRM 0.x file turns half about Y about the scene's origin, as three-vrm turns it: every node but a skinned
/// mesh's lands where the source's turned would, skinned nodes between it and the scene included.
#[test]
fn a_0x_scene_turns_whole() {
    let half = glam::Quat::from_xyzw(0.0, 1.0, 0.0, 0.0);
    let sources = ["crimsom-0.x", "godette-0.x"].map(|name| (name, std::fs::read(fixture(&format!("{name}.vrm"))).unwrap()));
    for (name, bytes) in sources.into_iter().chain([("spring-skinned-root-0.x", synthetic("spring-skinned-root-0.x"))]) {
        let (src, _) = glb::parts(Arc::new(bytes.clone())).unwrap();
        let before = { let n = Nodes::of(&src).unwrap(); n.world(&n.rest) };
        let avatar = importer::import(&bytes).unwrap();
        let after = { let n = Nodes::read(&avatar).unwrap(); n.world(&n.rest) };
        for (i, n) in src["nodes"].as_array().unwrap().iter().enumerate() {
            if n.get("skin").is_some() {
                continue;
            }
            let (want, got) = (half * before[i].translation, after[i].translation);
            assert!(want.distance(got) < 1e-4, "{name} node {i} rests at {got}, not {want}");
            assert!((half * before[i].rotation).angle_between(after[i].rotation) < 1e-3, "{name} node {i} turned wrong");
        }
    }
}

#[test]
fn unsupported_vrm_features_are_reported() {
    let count = |a: &Avatar, kind: &str| a.model.unsupported.iter().find(|u| u.kind == kind).map_or(0, |u| u.count);
    let twist = import("twist-1.0");
    let (src, _) = source("twist-1.0");
    for kind in ["aim", "roll", "rotation"] {
        let n = src["nodes"].as_array().unwrap().iter().filter(|n| n.pointer(&format!("/extensions/VRMC_node_constraint/constraint/{kind}")).is_some()).count() as u32;
        assert_eq!(count(&twist, &format!("vrm node constraint: {kind}")), n, "{kind}");
    }
    assert!(count(&twist, "vrm node constraint: aim") > 0);
    let godette = import("godette-0.x");
    assert_eq!(count(&godette, "vrm look-at by expression"), 0);
}

fn glb_of(gltf: &serde_json::Map<String, Value>, bin: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(gltf).unwrap();
    json.resize(json.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(&json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

/// Players supply these files: each malformed variant is refused with a reason, none panics, and an unchanged
/// copy written the same way imports.
#[test]
fn malformed_files_are_refused() {
    let (src, bin) = source("twist-1.0");
    let mut bin = bin;
    bin.resize(bin.len().next_multiple_of(4), 0);
    assert!(importer::import(&glb_of(&src, &bin)).is_ok());
    type Edit = Box<dyn Fn(&mut Value)>;
    let edits: Vec<(&str, Edit)> = vec![
        ("huge stiffness", Box::new(|j| j["extensions"]["VRMC_springBone"]["springs"][0]["joints"][0]["stiffness"] = serde_json::json!(1e39))),
        ("huge collider radius", Box::new(|j| j["extensions"]["VRMC_springBone"]["colliders"][0]["shape"]["sphere"]["radius"] = serde_json::json!(1e39))),
        ("huge translation", Box::new(|j| j["nodes"][3]["translation"] = serde_json::json!([1e39, 0, 0]))),
        ("no humanoid", Box::new(|j| _ = j["extensions"]["VRMC_vrm"].as_object_mut().unwrap().remove("humanoid"))),
        ("bone on a missing node", Box::new(|j| j["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"]["hips"]["node"] = serde_json::json!(100000))),
        ("unknown bone", Box::new(|j| j["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"][""] = serde_json::json!({ "node": 1 }))),
        ("missing collider group", Box::new(|j| j["extensions"]["VRMC_springBone"]["springs"][0]["colliderGroups"] = serde_json::json!([999]))),
        ("missing collider", Box::new(|j| j["extensions"]["VRMC_springBone"]["colliderGroups"][0]["colliders"] = serde_json::json!([999]))),
        ("spring center on a missing node", Box::new(|j| j["extensions"]["VRMC_springBone"]["springs"][0]["center"] = serde_json::json!(100000))),
        ("missing morph target", Box::new(|j| j["extensions"]["VRMC_vrm"]["expressions"]["preset"]["aa"]["morphTargetBinds"][0]["index"] = serde_json::json!(9999))),
        ("missing texture", Box::new(|j| j["materials"][0]["extensions"]["VRMC_materials_mtoon"]["shadeMultiplyTexture"] = serde_json::json!({ "index": 9999 }))),
        ("node cycle", Box::new(|j| {
            let parent = j["nodes"].as_array().unwrap().iter().position(|n| n["children"].as_array().is_some_and(|c| !c.is_empty())).unwrap();
            let child = j["nodes"][parent]["children"][0].as_u64().unwrap() as usize;
            j["nodes"][child]["children"] = serde_json::json!([parent]);
        })),
    ];
    for (what, edit) in edits {
        let mut json = Value::Object(src.clone());
        edit(&mut json);
        let Value::Object(gltf) = json else { unreachable!() };
        let result = std::panic::catch_unwind(|| importer::import(&glb_of(&gltf, &bin)));
        match result {
            Ok(Err(importer::Error::Malformed(_))) => {}
            Ok(Err(e)) => panic!("{what} refused as {e}, not as a malformed file"),
            Ok(Ok(_)) => panic!("{what} imported"),
            Err(_) => panic!("{what} panicked"),
        }
    }
}

#[test]
fn bones_slots_and_target_names_follow_the_file() {
    for name in ["crimsom-1.0", "twist-1.0"] {
        let avatar = import(name);
        let (src, _) = source(name);
        let human = &src["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"];
        for (side, s) in [(HumanBodyBone::LeftThumbProximal, "leftThumbMetacarpal"), (HumanBodyBone::LeftThumbIntermediate, "leftThumbProximal"), (HumanBodyBone::LeftThumbDistal, "leftThumbDistal"), (HumanBodyBone::RightThumbProximal, "rightThumbMetacarpal"), (HumanBodyBone::RightThumbIntermediate, "rightThumbProximal"), (HumanBodyBone::RightThumbDistal, "rightThumbDistal")] {
            let Some(node) = human[s]["node"].as_u64() else { continue };
            assert_eq!(avatar.model.humanoid.bones[&side].node.0 as u64, node, "{name} {s}");
        }
    }
    for name in FIXTURES {
        let avatar = import(name);
        let (src, _) = source(name);
        for r in &avatar.model.renderers {
            let mesh = src["nodes"][r.node.0 as usize]["mesh"].as_u64().unwrap() as usize;
            let slots: Vec<u64> = src["meshes"][mesh]["primitives"].as_array().unwrap().iter().map(|p| p["material"].as_u64().unwrap()).collect();
            assert_eq!(r.materials.iter().map(|m| m.0 as u64).collect::<Vec<_>>(), slots, "{name} renderer {}", r.node.0);
        }
        for (m, mesh) in src["meshes"].as_array().unwrap().iter().enumerate() {
            let given = mesh["extras"].get("targetNames").or(mesh.pointer("/primitives/0/extras/targetNames"));
            if let Some(given) = given {
                assert_eq!(&avatar.gltf["meshes"][m]["extras"]["targetNames"], given, "{name} mesh {m}");
            }
        }
    }
}

#[test]
fn texture_transforms_flip_to_unity_v() {
    let (mut src, bin) = source("twist-1.0");
    let mut bin = bin;
    bin.resize(bin.len().next_multiple_of(4), 0);
    let texture = src["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"].clone();
    src["materials"].as_array_mut().unwrap()[0]["pbrMetallicRoughness"]["baseColorTexture"] =
        serde_json::json!({ "index": texture, "extensions": { "KHR_texture_transform": { "offset": [0.25, 0.125], "scale": [0.5, 0.25] } } });
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    let MaterialProperty::Texture(t) = &avatar.model.materials[0].properties["_MainTex"] else { panic!() };
    assert_eq!((t.tiling, t.offset), ([0.5, 0.25], [0.25, 0.625]));
}

/// A bone without stretch that a collider pushes keeps its length: every simulated bone's local offset stays
/// its rest length through twist's colliding hair.
#[test]
fn collided_bones_keep_their_length() {
    use avatar_core::physbones::{Frame, PhysBones, STEP};
    let avatar = import("twist-1.0");
    let recording = vrm_harness::parse(&std::fs::read_to_string(fixture("twist-1.0.springs.tsv")).unwrap());
    let nodes = Nodes::read(&avatar).unwrap();
    let head = vrm_harness::head(&avatar).unwrap();
    let mut pb = PhysBones::new(&avatar).unwrap();
    let mut worst = 0.0f32;
    for (f, root) in recording.roots.iter().enumerate() {
        let mut locals = nodes.rest.clone();
        locals[head].rotation = recording.heads[f];
        let frame = Frame { root: *root, nodes: nodes.world(&locals), locals: locals.clone(), active: vec![true; locals.len()], enabled: vec![true; avatar.model.physbones.len()], hands: vec![] };
        pb.advance(if f == 0 { 0.0 } else { STEP }, frame);
        for p in 0..avatar.model.physbones.len() {
            for (n, t) in pb.bones(p).collect::<Vec<_>>().into_iter().zip(pb.local(p)).skip(1) {
                worst = worst.max((t.translation.length() - nodes.rest[n].translation.length()).abs());
            }
        }
    }
    assert!(worst < 1e-5, "a simulated bone's length moved {worst} m from its rest");
}

#[test]
fn malformed_vrm0_collider_group_is_refused() {
    let (mut src, bin) = source("godette-0.x");
    let mut bin = bin;
    bin.resize(bin.len().next_multiple_of(4), 0);
    src["extensions"]["VRM"]["secondaryAnimation"]["boneGroups"][0]["colliderGroups"] = serde_json::json!([999]);
    assert!(matches!(importer::import(&glb_of(&src, &bin)), Err(importer::Error::Malformed(_))));
}

/// A texture's tiling-and-offset bind reaches the material holding the texture.
#[test]
fn texture_transform_binds_become_curves() {
    let (mut src, bin) = source("twist-1.0");
    let mut bin = bin;
    bin.resize(bin.len().next_multiple_of(4), 0);
    let renderer = src["nodes"].as_array().unwrap().iter().position(|n| n["mesh"].is_u64()).unwrap();
    let mesh = src["nodes"][renderer]["mesh"].as_u64().unwrap() as usize;
    let material = src["meshes"][mesh]["primitives"][0]["material"].clone();
    src["extensions"]["VRMC_vrm"]["expressions"]["custom"] = serde_json::json!({ "scroll": { "textureTransformBinds": [{ "material": material, "scale": [1.0, 1.0], "offset": [0.5, 0.0] }] } });
    let avatar = importer::import(&glb_of(&src, &bin)).unwrap();
    let clip = avatar.model.clips.iter().find(|c| c.name == "scroll").unwrap();
    let z = clip.curves.iter().find(|c| matches!(&c.binding, avatar_core::model::Binding::MaterialProperty { property, .. } if property == "_MainTex_ST.z")).expect("an offset curve");
    assert_eq!(z.curve.keys[0].value, 0.5);
    let MaterialProperty::Texture(t) = &avatar.model.materials[material.as_u64().unwrap() as usize].properties["_MainTex"] else { panic!() };
    let (targets, rest) = {
        let mut targets = avatar_core::animator::motion::Targets::default();
        let ids: Vec<u32> = "xyzw".chars().map(|c| targets.id(avatar_core::animator::motion::Target::MaterialProperty(renderer as u32, format!("_MainTex_ST.{c}")))).collect();
        let all = avatar_core::animator::authored_all(&avatar, &targets);
        (ids, all)
    };
    let authored: Vec<f32> = targets.iter().map(|&i| rest[i as usize]).collect();
    assert_eq!(authored, vec![t.tiling[0], t.tiling[1], t.offset[0], t.offset[1]], "an idle offset bind holds the texture's own tiling and offset");
}

/// A node of a synthetic VRM: its offset from its parent, its children and its scale.
fn node(translation: [f32; 3], children: &[usize], scale: f32) -> Value {
    let mut n = serde_json::json!({ "translation": translation, "children": children });
    if scale != 1.0 {
        n["scale"] = serde_json::json!([scale, scale, scale]);
    }
    n
}

/// A VRM with a root, hips at node 1 and a head at node 2 whose children are `hung`, followed by `rest`, and the
/// spring extension `springs`: VRM 0.x's `secondaryAnimation` for `v0`, else VRM 1.0's `VRMC_springBone`.
fn synthetic_vrm(v0: bool, hung: &[usize], rest: Vec<Value>, springs: Value) -> Vec<u8> {
    let mut nodes = vec![node([0.0, 0.0, 0.0], &[1], 1.0), node([0.0, 0.9, 0.0], &[2], 1.0), node([0.0, 0.6, 0.0], hung, 1.0)];
    nodes.extend(rest);
    let meta = serde_json::json!({ "name": "synthetic", "authors": ["synthetic"], "licenseUrl": "https://vrm.dev/licenses/1.0/" });
    let (used, extensions) = if v0 {
        let humanoid = serde_json::json!({ "humanBones": [{ "bone": "hips", "node": 1 }, { "bone": "head", "node": 2 }] });
        (serde_json::json!(["VRM"]), serde_json::json!({ "VRM": { "specVersion": "0.0", "meta": meta, "humanoid": humanoid, "secondaryAnimation": springs } }))
    } else {
        let humanoid = serde_json::json!({ "humanBones": { "hips": { "node": 1 }, "head": { "node": 2 } } });
        (serde_json::json!(["VRMC_vrm", "VRMC_springBone"]), serde_json::json!({ "VRMC_vrm": { "specVersion": "1.0", "meta": meta, "humanoid": humanoid }, "VRMC_springBone": springs }))
    };
    let gltf = serde_json::json!({ "asset": { "version": "2.0" }, "extensionsUsed": used, "scene": 0, "scenes": [{ "nodes": [0] }], "nodes": nodes, "extensions": extensions });
    glb_of(gltf.as_object().unwrap(), &[])
}

/// VRM 1.0 joints on `nodes`, each with these settings.
fn joints(nodes: std::ops::Range<usize>, settings: Value) -> Value {
    Value::Array(
        nodes
            .map(|n| {
                let mut j = settings.clone();
                j["node"] = serde_json::json!(n);
                j
            })
            .collect(),
    )
}

/// A chain of `count` nodes from node `first`, the first at `start` from its parent, each next one `step` on.
fn chain(first: usize, count: usize, start: [f32; 3], step: [f32; 3], scale: f32) -> Vec<Value> {
    (0..count)
        .map(|k| {
            let next: Vec<usize> = (k + 1 < count).then_some(first + k + 1).into_iter().collect();
            node(if k == 0 { start } else { step }, &next, if k == 0 { scale } else { 1.0 })
        })
        .collect()
}

/// `vrm` with its scene led by two skinned mesh nodes: a leaf, then one placed off the origin whose skinned child
/// parents the skeleton.
fn skinned_roots(vrm: &[u8]) -> Vec<u8> {
    let (mut gltf, _) = glb::parts(Arc::new(vrm.to_vec())).unwrap();
    let mut bin = Vec::new();
    for p in [[0.0f32, 0.0, 0.0], [0.1, 0.0, 0.0], [0.0, 0.1, 0.0]] {
        bin.extend(p.iter().flat_map(|x| x.to_le_bytes()));
    }
    bin.extend([0u8; 12]);
    for _ in 0..3 {
        bin.extend([1.0f32, 0.0, 0.0, 0.0].iter().flat_map(|x| x.to_le_bytes()));
    }
    let count = gltf["nodes"].as_array().unwrap().len();
    gltf["nodes"].as_array_mut().unwrap().extend([
        serde_json::json!({ "name": "leaf", "mesh": 0, "skin": 0 }),
        serde_json::json!({ "name": "body", "mesh": 0, "skin": 0, "translation": [0.0, 0.1, 0.2], "rotation": [0.0, 0.258819, 0.0, 0.9659258], "children": [count + 2] }),
        serde_json::json!({ "name": "inner", "mesh": 0, "skin": 0, "translation": [0.05, 0.0, -0.1], "children": [0] }),
    ]);
    gltf.insert("scenes".into(), serde_json::json!([{ "nodes": [count, count + 1] }]));
    gltf.insert("buffers".into(), serde_json::json!([{ "byteLength": bin.len() }]));
    gltf.insert("bufferViews".into(), serde_json::json!([{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }, { "buffer": 0, "byteOffset": 36, "byteLength": 12 }, { "buffer": 0, "byteOffset": 48, "byteLength": 48 }]));
    gltf.insert(
        "accessors".into(),
        serde_json::json!([
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, 0.0, 0.0], "max": [0.1, 0.1, 0.0] },
            { "bufferView": 1, "componentType": 5121, "count": 3, "type": "VEC4" },
            { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4" },
        ]),
    );
    gltf.insert("meshes".into(), serde_json::json!([{ "primitives": [{ "attributes": { "POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2 } }] }]));
    gltf.insert("skins".into(), serde_json::json!([{ "joints": [1] }]));
    glb_of(&gltf, &bin)
}

/// Synthetic VRMs, one per spring feature three-vrm simulates and the PhysBones must match: built here, kept
/// beside their `vrm-reference/run.sh` recordings.
fn synthetic(name: &str) -> Vec<u8> {
    let hanging = || chain(3, 4, [0.0, 0.05, -0.1], [0.0, -0.1, 0.0], 1.0);
    let loose = serde_json::json!({ "stiffness": 0.8, "dragForce": 0.3, "gravityPower": 0.2, "gravityDir": [0, -1, 0], "hitRadius": 0.02 });
    match name {
        "spring-center-0.x" => synthetic_vrm(
            true,
            &[3],
            hanging(),
            serde_json::json!({ "boneGroups": [{ "bones": [3], "center": 1, "stiffiness": 0.8, "dragForce": 0.3, "gravityPower": 0.2, "gravityDir": { "x": 0, "y": -1, "z": 0 }, "hitRadius": 0.02, "colliderGroups": [] }], "colliderGroups": [] }),
        ),
        "spring-center-1.0" => synthetic_vrm(false, &[3], hanging(), serde_json::json!({ "specVersion": "1.0", "springs": [{ "joints": joints(3..7, loose), "center": 1 }] })),
        "spring-nested-1.0" => {
            let mut nodes = hanging();
            nodes[1]["children"] = serde_json::json!([5, 7]);
            nodes.extend(chain(7, 3, [0.06, -0.03, 0.0], [0.0, -0.1, 0.0], 1.0));
            let firm = serde_json::json!({ "stiffness": 2.0, "dragForce": 0.5, "gravityPower": 0.0, "hitRadius": 0.0 });
            synthetic_vrm(false, &[3], nodes, serde_json::json!({ "specVersion": "1.0", "springs": [{ "joints": joints(3..7, loose) }, { "joints": joints(7..10, firm) }] }))
        }
        "spring-short-gravity-1.0" => {
            let weighted = serde_json::json!({ "stiffness": 0.5, "dragForce": 0.4, "gravityPower": 1.0, "gravityDir": [0, -1, 0], "hitRadius": 0.0 });
            synthetic_vrm(false, &[3], chain(3, 8, [0.0, 0.05, -0.1], [0.0, 0.0, -0.01], 1.0), serde_json::json!({ "specVersion": "1.0", "springs": [{ "joints": joints(3..11, weighted) }] }))
        }
        "spring-up-gravity-1.0" => {
            let up = serde_json::json!({ "stiffness": 0.5, "dragForce": 0.4, "gravityPower": 0.5, "gravityDir": [0, 1, 0], "hitRadius": 0.0 });
            synthetic_vrm(false, &[3], chain(3, 4, [0.0, 0.05, -0.1], [0.0, 0.0, -0.08], 1.0), serde_json::json!({ "specVersion": "1.0", "springs": [{ "joints": joints(3..7, up) }] }))
        }
        "spring-scaled-collider-1.0" => {
            let mut nodes = vec![node([0.0, 0.05, -0.1], &[4], 0.5)];
            nodes.extend(chain(4, 4, [0.0, 0.0, 0.0], [0.0, -0.2, 0.0], 1.0));
            nodes.push(node([0.0, -0.1, -0.05], &[], 2.0));
            let springs = serde_json::json!({
                "specVersion": "1.0",
                "colliders": [{ "node": 8, "shape": { "sphere": { "offset": [0.0, -0.02, 0.0], "radius": 0.04 } } }],
                "colliderGroups": [{ "colliders": [0] }],
                "springs": [{ "joints": joints(4..8, serde_json::json!({ "stiffness": 0.8, "dragForce": 0.3, "gravityPower": 0.2, "gravityDir": [0, -1, 0], "hitRadius": 0.03 })), "colliderGroups": [0] }],
            });
            synthetic_vrm(false, &[3, 8], nodes, springs)
        }
        "spring-skinned-root-0.x" => skinned_roots(&synthetic("spring-center-0.x")),
        other => panic!("no synthetic VRM {other}"),
    }
}

const SYNTHETIC: [&str; 7] = ["spring-center-0.x", "spring-skinned-root-0.x", "spring-center-1.0", "spring-nested-1.0", "spring-short-gravity-1.0", "spring-up-gravity-1.0", "spring-scaled-collider-1.0"];

/// Each synthetic VRM is the file checked in beside its recording; `AW_BLESS=1` rewrites it from the code.
#[test]
fn synthetic_vrms_are_generated() {
    for name in SYNTHETIC {
        let file = fixture(&format!("{name}.vrm"));
        let generated = synthetic(name);
        if std::env::var_os("AW_BLESS").is_some() {
            std::fs::write(&file, &generated).unwrap();
        }
        assert!(std::fs::read(&file).unwrap_or_default() == generated, "{name}.vrm differs from the generated one; regenerate with `AW_BLESS=1 cargo test`, then record it with vrm-reference/run.sh");
    }
}

#[test]
fn colour_images_are_srgb_normal_maps_and_masks_not() {
    let mut linear = 0;
    for name in FIXTURES {
        let avatar = import(name);
        let textures = avatar.gltf.get("textures").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut colour = 0;
        for (k, p) in avatar.model.materials.iter().flat_map(|m| &m.properties) {
            let MaterialProperty::Texture(t) = p else { continue };
            let Some(t) = t.texture else { continue };
            let image = ImageIndex(textures[t.0 as usize]["source"].as_u64().unwrap() as u32);
            let srgb = avatar.model.srgb_images.contains(&image);
            match k.as_str() {
                "_BumpMap" | "_ShadingGradeTexture" | "_ShadingShiftTex" | "_OutlineWidthTexture" | "_OutlineWidthTex" => {
                    assert!(!srgb, "{name} {k}");
                    linear += 1;
                }
                "_MainTex" | "_ShadeTexture" | "_ShadeTex" | "_EmissionMap" => {
                    assert!(srgb, "{name} {k}");
                    colour += 1;
                }
                _ => {}
            }
        }
        assert!(colour > 0, "{name} samples a colour texture");
    }
    assert!(linear > 0, "a fixture samples a normal map or mask");
}
