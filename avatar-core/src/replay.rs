//! A reference recording's script (`reference/run.sh` output): what the harness fed the avatar each frame, read so
//! that any runtime feeds the core's [`Evaluator`] the same. Each frame sets the harness's parameter inputs
//! (`inputs.tsv`) and the root (`track.tsv`), and steps PhysBones and contacts by the harness's fixed frame time and
//! the animator by the change in the emulator's graph time (`time.tsv`, which starts at 0 and may first advance frames
//! after the dynamics do). The body stands in the recorded pose (`poses.tsv`): the humanoid trunk and limbs, which
//! VRChat's IK places and the core takes from its host, posed where the recording holds them, their scale included,
//! while fingers, eyes and jaw stay the animator's.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use glam::{Quat, Vec3};

use crate::evaluate::{Evaluator, Input};
use crate::model::HumanBodyBone;
use crate::physbones::{Nodes, Transform};
use crate::Avatar;

/// The harness's frame time (`Time.captureDeltaTime`), on which the SDK's PhysBones and contacts step from the frame
/// the emulator attaches.
const FRAME_DT: f32 = 1.0 / 60.0;

/// A recording's script, fed to an avatar's evaluator one frame at a time from its first frame on.
pub struct Replay {
    head: Option<usize>,
    roots: BTreeMap<usize, Transform>,
    stood: BTreeMap<usize, Vec<(usize, Transform)>>,
    inputs: BTreeMap<usize, Vec<(String, f32)>>,
    time: BTreeMap<usize, f64>,
    attached: usize,
    frames: RangeInclusive<usize>,
    root: Transform,
    poses: Vec<(usize, Transform)>,
    standing: u32,
    fed: Fed,
}

/// What a step fed the evaluator, in the order it fed it, for another runtime to feed its own the same.
#[derive(Clone, Debug)]
pub struct Fed {
    /// Each input as set, and whether it is a built-in.
    pub set: Vec<(String, f32, bool)>,
    pub head: Option<Transform>,
    pub poses: Vec<(usize, Transform)>,
    pub root: Transform,
    pub dt: f32,
    pub animator_dt: f32,
}

impl Default for Fed {
    fn default() -> Fed {
        Fed { set: Vec::new(), head: None, poses: Vec::new(), root: Transform::IDENTITY, dt: 0.0, animator_dt: 0.0 }
    }
}

impl Replay {
    /// `avatar` under the script of a recording, `file` giving each of its files' text by name, played on `ev`, the
    /// avatar's evaluator, which has the avatar stand as the recording's did and must not have evaluated a frame.
    pub fn new(avatar: &Avatar, ev: &mut Evaluator, file: impl Fn(&str) -> Result<String, String>) -> Result<Replay, String> {
        if ev.evaluated() {
            return Err("a replay starts before the avatar's first frame".into());
        }
        let nodes = Nodes::read(avatar).map_err(|e| format!("{e:?}"))?;
        let names = paths(avatar, &nodes);
        let index: BTreeMap<&str, usize> = names.iter().enumerate().filter_map(|(i, n)| n.as_deref().map(|n| (n, i))).collect();
        let body: BTreeSet<usize> = avatar.model.humanoid.bones.iter().filter(|(b, _)| **b <= HumanBodyBone::RightToes).map(|(_, b)| b.node.0 as usize).collect();
        let mut roots = BTreeMap::new();
        for line in file("track.tsv")?.lines().skip(1) {
            let mut f = line.split('\t');
            let (Some(frame), Some(root)) = (f.next(), f.next()) else { return Err(format!("track.tsv: short row {line:?}")) };
            roots.insert(frame_number(frame)?, unity(&floats(root)?)?);
        }
        let mut stood = BTreeMap::<usize, Vec<(usize, Transform)>>::new();
        for line in file("poses.tsv")?.lines() {
            let r: Vec<&str> = line.splitn(4, '\t').collect();
            if r.get(1) != Some(&"root") {
                continue;
            }
            let [frame, _, path, pose] = r[..] else { return Err(format!("poses.tsv: short row {line:?}")) };
            if let Some(&n) = index.get(canonical(path).as_str()).filter(|n| body.contains(n)) {
                stood.entry(frame_number(frame)?).or_default().push((n, unity(&floats(pose)?)?));
            }
        }
        let inputs = inputs(&file("inputs.tsv")?)?;
        let (Some(&first), Some(&last)) = (inputs.keys().next(), inputs.keys().next_back()) else { return Err("inputs.tsv holds no frames".into()) };
        let unstood: Vec<&str> = body.iter().filter(|n| !stood.get(&first).is_some_and(|s| s.iter().any(|(m, _)| m == *n))).map(|&n| names[n].as_deref().unwrap_or("")).collect();
        if !unstood.is_empty() {
            return Err(format!("poses.tsv stands no body bone {unstood:?} on the script's first frame"));
        }
        let time = graph_times(&file("time.tsv")?)?;
        let attached = *time.keys().next().ok_or("time.tsv holds no frames")?;
        let standing = standing(attached, first);
        ev.stand(standing);
        let head = avatar.model.humanoid.bones.get(&HumanBodyBone::Head).map(|b| b.node.0 as usize);
        Ok(Replay { head, roots, stood, inputs, time, attached, frames: first..=last, root: Transform::IDENTITY, poses: Vec::new(), standing, fed: Fed::default() })
    }

    /// The PhysBones steps the avatar stood loaded before the first frame ([`Evaluator::stand`]).
    pub fn standing(&self) -> u32 {
        self.standing
    }

    /// What the last step fed the evaluator.
    pub fn fed(&self) -> &Fed {
        &self.fed
    }

    /// Plays the script's next frame on `ev`, the evaluator it was made with: its parameters, the head where the last
    /// frame left it, the root and the body's poses. The frame, or None once the script has ended.
    pub fn step(&mut self, ev: &mut Evaluator) -> Result<Option<usize>, String> {
        let Some(f) = self.frames.next() else { return Ok(None) };
        let at = |f: usize| self.time.get(&f).copied().ok_or(format!("time.tsv holds no graph time for frame {f}"));
        let animator_dt = (at(f)? - if f <= self.attached { 0.0 } else { at(f - 1)? }) as f32;
        if let Some(&r) = self.roots.get(&f) {
            self.root = r;
        }
        for &(n, p) in self.stood.get(&f).into_iter().flatten() {
            match self.poses.iter_mut().find(|(m, _)| *m == n) {
                Some(at) => at.1 = p,
                None => self.poses.push((n, p)),
            }
        }
        let mut fed = Fed { poses: self.poses.clone(), root: self.root, dt: FRAME_DT, animator_dt, ..Fed::default() };
        for (name, value) in self.inputs.get(&f).into_iter().flatten() {
            let builtin = ev.set_builtin(name, *value);
            if !builtin {
                ev.set(name, *value);
            }
            fed.set.push((name.clone(), *value, builtin));
        }
        if let Some(head) = self.head {
            let h = Transform { scale: Vec3::ONE, ..ev.output().space[head] };
            ev.set_head(h);
            fed.head = Some(h);
        }
        ev.evaluate_clocked(&Input { dt: FRAME_DT, root: self.root, poses: &self.poses, held: &[], senders: &[], hands: &[], sockets: &[] }, animator_dt);
        self.fed = fed;
        Ok(Some(f))
    }
}

/// A PhysBone tip a reference run records: a point in a node's frame, named `root|bone` by [`paths`].
pub struct Tip {
    pub name: String,
    pub node: usize,
    pub at: Vec3,
}

/// Every simulated bone below each chain root, and a root with no simulated children, at the chain's endpoint on
/// leaves.
pub fn tips(avatar: &Avatar, nodes: &Nodes, names: &[Option<String>], ev: &Evaluator) -> Vec<Tip> {
    let mut tips = Vec::new();
    for (c, model) in avatar.model.physbones.iter().enumerate() {
        let bones: Vec<usize> = ev.physbones().bones(c).collect();
        let endpoint = Vec3::from(model.endpoint_position);
        let name = |n: usize| names[n].as_deref().expect("a chain's node is under the avatar root");
        let root = name(model.root.0 as usize);
        for (k, &n) in bones.iter().enumerate() {
            let leaf = !nodes.children[n].iter().any(|c| bones.contains(c));
            if k == 0 && !leaf {
                continue;
            }
            tips.push(Tip { name: format!("{root}|{}", name(n)), node: n, at: if leaf { endpoint } else { Vec3::ZERO } });
        }
    }
    tips
}

fn frame_number(s: &str) -> Result<usize, String> {
    s.trim().parse().map_err(|_| format!("not a frame: {s:?}"))
}

pub fn floats(s: &str) -> Result<Vec<f32>, String> {
    s.split(',').map(|x| x.parse().map_err(|_| format!("not a number: {x:?}"))).collect()
}

/// Unity's left-handed values to glTF's: mirror X.
pub fn unity(v: &[f32]) -> Result<Transform, String> {
    if v.len() < 7 {
        return Err(format!("{v:?} is not a position and rotation"));
    }
    Ok(Transform {
        translation: Vec3::new(-v[0], v[1], v[2]),
        rotation: Quat::from_xyzw(v[3], -v[4], -v[5], v[6]).normalize(),
        scale: if v.len() >= 10 { Vec3::new(v[7], v[8], v[9]) } else { Vec3::ONE },
    })
}

/// A path with VRCFury's per-build object numbers (`[VF12]`) dropped, so an export and a recording of different
/// builds name the same objects alike.
pub fn canonical(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(at) = rest.find("[VF") {
        let digits = rest[at + 3..].bytes().take_while(u8::is_ascii_digit).count();
        let close = at + 3 + digits;
        out.push_str(&rest[..at]);
        if digits > 0 && rest[close..].starts_with(']') {
            out.push_str("[VF]");
            rest = &rest[close + 1..];
        } else {
            out.push_str("[VF");
            rest = &rest[at + 3..];
        }
    }
    out.push_str(rest);
    out
}

/// Each node's path from the avatar root as the harness names it, `#n` marking the n-th same-named sibling. A
/// recording names nodes from the avatar object, an exporter file's one scene node; a scene of several root nodes
/// has no such node, so the scene stands for it.
pub fn paths(avatar: &Avatar, nodes: &Nodes) -> Vec<Option<String>> {
    let scene = avatar.gltf.get("scene").and_then(|s| s.as_u64()).unwrap_or(0) as usize;
    let roots: Vec<usize> = avatar.gltf["scenes"][scene]["nodes"].as_array().into_iter().flatten().filter_map(|n| n.as_u64()).map(|n| n as usize).collect();
    let mut out = vec![None; nodes.children.len()];
    let mut stack = match roots[..] {
        [root] => vec![(root, String::new())],
        _ => siblings(avatar, &roots, ""),
    };
    while let Some((n, path)) = stack.pop() {
        stack.extend(siblings(avatar, &nodes.children[n], &path));
        out[n] = Some(canonical(&path));
    }
    out
}

fn siblings(avatar: &Avatar, nodes: &[usize], prefix: &str) -> Vec<(usize, String)> {
    let mut seen = BTreeMap::<&str, usize>::new();
    nodes
        .iter()
        .map(|&n| {
            let base = avatar.gltf["nodes"][n]["name"].as_str().unwrap_or("");
            let twin = seen.entry(base).or_default();
            let own = if *twin == 0 { base.to_string() } else { format!("{base}#{twin}") };
            *twin += 1;
            (n, if prefix.is_empty() { own } else { format!("{prefix}/{own}") })
        })
        .collect()
}

/// The emulator's playable-graph time after each frame's evaluation (`time.tsv`), from the frame the graph exists.
pub fn graph_times(text: &str) -> Result<BTreeMap<usize, f64>, String> {
    text.lines()
        .map(|l| {
            let (f, t) = l.split_once('\t').ok_or(format!("time.tsv: short row {l:?}"))?;
            Ok((frame_number(f)?, t.parse().map_err(|_| format!("time.tsv: not a time: {t:?}"))?))
        })
        .collect()
}

/// The frames the avatar stood loaded before a replay that starts on `first`, given the frame the emulator attached
/// on (`time.tsv`'s first): the harness counts frames from the editor's
/// first and records from the one the emulator attaches on, and a replay that starts later finds the avatar already
/// animated.
pub fn standing(attached: usize, first: usize) -> u32 {
    if first == attached {
        attached as u32
    } else {
        0
    }
}

fn unescaped(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        let escaped = if c == '\\' { chars.next() } else { None };
        out.push(match escaped {
            Some('t') => '\t',
            Some('n') => '\n',
            Some('r') => '\r',
            Some(other) => other,
            None => c,
        });
    }
    out
}

/// The parameters the harness set on each frame (`inputs.tsv`), in the order it applied them.
pub fn inputs(text: &str) -> Result<BTreeMap<usize, Vec<(String, f32)>>, String> {
    text.lines()
        .map(|l| {
            let mut f = l.split('\t');
            let frame = frame_number(f.next().unwrap_or(""))?;
            let set = f
                .skip(2)
                .map(|kv| {
                    let (k, v) = kv.rsplit_once('=').ok_or(format!("frame {frame}'s input {kv} is not <name>=<value>"))?;
                    Ok((canonical(&unescaped(k)), v.parse().map_err(|_| format!("frame {frame}'s input {kv} is not a number"))?))
                })
                .collect::<Result<_, String>>()?;
            Ok((frame, set))
        })
        .collect()
}
