//! Replays a reference recording (`reference/` in the repository root) through the core's PhysBones, and scores
//! the result as `reference/compare.py` does.
#![allow(dead_code)]

pub mod animator;
pub mod dynamics;
pub mod run;
mod names;
pub use names::{args, names};

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read};
use std::ops::Range;
use std::path::Path;

use avatar_core::contacts::Sender;
use avatar_core::evaluate::{Animated, Evaluator, Field, Input, Output};
use avatar_core::physbones::{Frame, HandCollider, Motion, Nodes, PhysBones, Toucher, Transform};
use avatar_core::replay::Tip;
use avatar_core::Avatar;
use glam::{Quat, Vec3};

/// A recording file, or its gzipped copy beside it.
fn open(path: &Path) -> Box<dyn Read> {
    if let Ok(file) = std::fs::File::open(path) {
        return Box::new(file);
    }
    let gz = path.with_extension("tsv.gz");
    let file = std::fs::File::open(&gz).unwrap_or_else(|e| panic!("{}: {e}", gz.display()));
    Box::new(flate2::read::GzDecoder::new(file))
}

pub fn text(path: &Path) -> String {
    let mut s = String::new();
    open(path).read_to_string(&mut s).unwrap();
    s
}

/// [`text`]'s lines, read as they are used: a probe's tips are hundreds of megabytes.
pub fn lines(path: &Path) -> impl Iterator<Item = String> {
    BufReader::new(open(path)).lines().map(Result::unwrap)
}

pub fn rows(path: &Path) -> Vec<Vec<String>> {
    text(path).lines().map(|l| l.split('\t').map(str::to_string).collect()).collect()
}

pub fn floats(s: &str) -> Vec<f32> {
    avatar_core::replay::floats(s).unwrap()
}

pub fn unity(v: &[f32]) -> Transform {
    avatar_core::replay::unity(v).unwrap()
}

pub use avatar_core::replay::{canonical, paths};

pub struct Grab {
    pub node: usize,
    pub event: String,
    pub at: Option<Vec3>,
}

pub struct Replay {
    pub avatar: Avatar,
    pub nodes: Nodes,
    pub names: Vec<Option<String>>,
    /// The first recorded frame replayed.
    pub first: usize,
    /// [`standing`] for `first`.
    pub standing: u32,
    /// What the host gives the core on the first recorded frame: the root, every node's root-space pose (those the
    /// recording does not hold at rest), its animated local pose, and the active and PhysBone enabled flags.
    first_frame: Frame,
    /// What changes from each recorded frame to the next: a frame of the probe holds every one of its nodes, and only a
    /// few of them move.
    steps: Vec<Step>,
    /// The nodes whose root-space pose the recording holds, and the root node, which it holds at the origin
    /// unscaled: its poses are metres from the root whatever its scale.
    pub posed: Vec<usize>,
    /// Each constraint and contact field a curve drives, by frame when it changes, signed as the model holds it.
    pub fields: BTreeMap<usize, Vec<(Field, f32)>>,
    pub grabs: BTreeMap<usize, Grab>,
    /// Another player's hand colliders the recording moves, each at the identity, and their root-space poses on each
    /// replayed frame.
    pub hands: Vec<HandCollider>,
    pub hand_track: Vec<Vec<Transform>>,
}

struct Step {
    root: Transform,
    moves: Moves,
}

#[derive(Default)]
struct Moves {
    nodes: Vec<(usize, Transform)>,
    locals: Vec<(usize, Transform)>,
    active: Vec<(usize, bool)>,
    enabled: Vec<(usize, bool)>,
}

impl Step {
    fn apply(&self, frame: &mut Frame) {
        frame.root = self.root;
        let m = &self.moves;
        for &(n, t) in &m.nodes {
            frame.nodes[n] = t;
        }
        for &(n, t) in &m.locals {
            frame.locals[n] = t;
        }
        for &(n, a) in &m.active {
            frame.active[n] = a;
        }
        for &(i, e) in &m.enabled {
            frame.enabled[i] = e;
        }
    }
}

/// Per host frame (a fractional recording frame at other rates): tips in metres from the root along Unity's
/// axes, as `tips.tsv` holds them, and each PhysBone's `{parameter}_…` values.
pub struct Trace {
    pub frames: Vec<f64>,
    /// Every tip, sorted, once: the probe has thousands, each named by its path.
    names: Vec<String>,
    /// Each frame's tips in the order of `names`.
    points: Vec<Vec3>,
    pub parameters: Vec<BTreeMap<String, f32>>,
}

/// One frame's tips by name.
#[derive(Clone, Copy)]
pub struct Tips<'a> {
    names: &'a [String],
    points: &'a [Vec3],
}

impl<'a> Tips<'a> {
    fn position(&self, name: &str) -> Option<usize> {
        self.names.binary_search_by(|n| n.as_str().cmp(name)).ok()
    }

    pub fn get(&self, name: &str) -> Option<Vec3> {
        self.position(name).map(|i| self.points[i])
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'a str, Vec3)> + 'a {
        self.names.iter().map(String::as_str).zip(self.points.iter().copied())
    }
}

impl<S: AsRef<str>> std::ops::Index<S> for Tips<'_> {
    type Output = Vec3;

    fn index(&self, name: S) -> &Vec3 {
        let name = name.as_ref();
        &self.points[self.position(name).unwrap_or_else(|| panic!("no tip {name}"))]
    }
}

impl Trace {
    /// A trace of `tips` by frame, each frame holding the same tips.
    pub fn new(frames: Vec<f64>, tips: Vec<BTreeMap<String, Vec3>>, parameters: Vec<BTreeMap<String, f32>>) -> Trace {
        let names: Vec<String> = tips.first().map_or(vec![], |t| t.keys().cloned().collect());
        let points = tips
            .iter()
            .flat_map(|t| {
                assert!(t.keys().eq(names.iter()), "every frame holds the same tips");
                t.values().copied()
            })
            .collect();
        Trace { frames, names, points, parameters }
    }

    pub fn tips(&self, frame: usize) -> Tips<'_> {
        let n = self.names.len();
        Tips { names: &self.names, points: &self.points[frame * n..(frame + 1) * n] }
    }

    pub fn all_tips(&self) -> impl Iterator<Item = Tips<'_>> {
        (0..self.frames.len()).map(|f| self.tips(f))
    }
}

impl Replay {
    /// The recording's frames in `frames`, the state before them carried in from the change logs.
    pub fn load(dir: &Path, avatar: Avatar, frames: Range<usize>) -> Replay {
        let nodes = Nodes::read(&avatar).unwrap();
        let names = paths(&avatar, &nodes);
        let index: BTreeMap<&str, usize> = names.iter().enumerate().filter_map(|(i, n)| n.as_deref().map(|n| (n, i))).collect();
        let count = nodes.children.len();
        let root = names.iter().position(|n| n.as_deref() == Some("")).unwrap();
        let mut space = vec![Transform::IDENTITY; count];
        let mut stack = vec![(root, Transform::IDENTITY)];
        while let Some((n, parent)) = stack.pop() {
            space[n] = if n == root { Transform::IDENTITY } else { parent.mul(&nodes.rest[n]) };
            stack.extend(nodes.children[n].iter().map(|&c| (c, space[n])));
        }
        let mut locals = nodes.rest.clone();
        let mut posed = BTreeSet::from([root]);
        let mut active = vec![true; count];
        let mut enabled = vec![true; avatar.model.physbones.len()];
        let physbones: BTreeMap<String, usize> = avatar
            .model
            .physbones
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let k = avatar.model.physbones[..i].iter().filter(|o| o.node == p.node).count();
                (format!("physbone:{}#{k}", names[p.node.0 as usize].as_deref().unwrap_or("")), i)
            })
            .collect();
        let mut changes = BTreeMap::<usize, Vec<Vec<String>>>::new();
        for file in ["poses.tsv", "values.tsv"] {
            for line in text(&dir.join(file)).lines() {
                let r: Vec<String> = line.splitn(4, '\t').map(str::to_string).collect();
                let f: usize = r[0].parse().unwrap();
                if f >= frames.end {
                    break;
                }
                changes.entry(f).or_default().push(r);
            }
        }
        let roots: BTreeMap<usize, Transform> = rows(&dir.join("track.tsv"))[1..]
            .iter()
            .map(|r| (r[0].parse().unwrap(), unity(&floats(&r[1]))))
            .filter(|(f, _)| frames.contains(f))
            .collect();
        let start = changes.keys().next().copied().unwrap_or(0).min(frames.start);
        let end = roots.keys().next_back().map_or(start, |f| f + 1);
        // The recording's first frame writes every bone, one no animation sets where the SDK's load frame left it. A bone
        // of a chain that loads switched on is animated if the next frame writes it again.
        let logged = changes.keys().next().copied().unwrap_or(0);
        let again: BTreeSet<usize> =
            changes.get(&(logged + 1)).into_iter().flatten().filter(|r| r[1] == "local").filter_map(|r| index.get(canonical(&r[2]).as_str()).copied()).collect();
        let mut loader = PhysBones::new(&avatar).unwrap();
        let file = Frame { root: Transform::IDENTITY, nodes: space.clone(), locals: locals.clone(), active: (0..count).map(|n| avatar.model.nodes.get(n).is_none_or(|x| x.active)).collect(), enabled: avatar.model.physbones.iter().map(|p| p.enabled).collect(), hands: vec![] };
        loader.advance(0.0, file);
        let carried: BTreeSet<usize> =
            (0..enabled.len()).filter(|&i| loader.motion(i) == Motion::Running).flat_map(|i| loader.bones(i)).filter(|n| !again.contains(n)).collect();
        let (mut first, mut first_frame, mut steps, mut moves) = (None, None, vec![], Moves::default());
        for f in start..end {
            for r in changes.get(&f).into_iter().flatten() {
                match (r[1].as_str(), r.len()) {
                    ("root", 4) | ("local", 4) => {
                        if let Some(&n) = index.get(canonical(&r[2]).as_str()) {
                            let t = unity(&floats(&r[3]));
                            if r[1] == "root" {
                                space[n] = t;
                                posed.insert(n);
                                moves.nodes.push((n, t));
                            } else if f > logged || !carried.contains(&n) {
                                locals[n] = t;
                                moves.locals.push((n, t));
                            }
                        }
                    }
                    (key, 3) => {
                        if let Some(path) = key.strip_prefix("active:") {
                            if let Some(&n) = index.get(canonical(path).as_str()) {
                                active[n] = r[2] == "1";
                                moves.active.push((n, active[n]));
                            }
                        } else if let Some(&i) = physbones.get(&canonical(key)) {
                            enabled[i] = r[2] == "1";
                            moves.enabled.push((i, enabled[i]));
                        }
                    }
                    _ => {}
                }
            }
            if let Some(&root) = roots.get(&f) {
                let moves = std::mem::take(&mut moves);
                if first_frame.is_none() {
                    first = Some(f);
                    first_frame = Some(Frame { root, nodes: space.clone(), locals: locals.clone(), active: active.clone(), enabled: enabled.clone(), hands: vec![] });
                } else {
                    steps.push(Step { root, moves });
                }
            }
        }
        let first = first.unwrap_or(frames.start);
        let mut grabs = BTreeMap::new();
        if dir.join("grabs.tsv").exists() || dir.join("grabs.tsv.gz").exists() {
            for r in rows(&dir.join("grabs.tsv")) {
                let f: usize = r[0].parse().unwrap();
                if !frames.contains(&f) {
                    continue;
                }
                let node = names.iter().position(|n| n.as_deref().is_some_and(|n| n.ends_with(&format!("/{}", r[2])))).unwrap();
                let at = (r[3] != "-").then(|| unity(&[r[3].parse().unwrap(), r[4].parse().unwrap(), r[5].parse().unwrap(), 0.0, 0.0, 0.0, 1.0]).translation);
                grabs.insert(f, Grab { node, event: r[1].clone(), at });
            }
        }
        let mut replay = Replay {
            avatar,
            nodes,
            names,
            first,
            standing: standing(dir, first),
            first_frame: first_frame.expect("a recorded frame in range"),
            steps,
            posed: posed.into_iter().collect(),
            fields: BTreeMap::new(),
            grabs,
            hands: vec![],
            hand_track: vec![],
        };
        let (hands, poses) = outside_hands(dir, frames.end);
        let mut at = vec![Transform::IDENTITY; hands.len()];
        for (_, p) in poses.range(..replay.first) {
            for (i, t) in p {
                at[*i] = *t;
            }
        }
        replay.hand_track = (replay.first..replay.first + replay.len())
            .map(|f| {
                for (i, t) in poses.get(&f).into_iter().flatten() {
                    at[*i] = *t;
                }
                at.clone()
            })
            .collect();
        replay.hands = hands;
        replay.fields = fields(dir, &replay, frames.end);
        replay
    }

    /// Steps the core at `rate` Hz on the recording's input, interpolated between recorded frames, replaying the
    /// recorded grabs as the wearer's and the recorded constraint and contact fields. `held` gives, by recorded frame,
    /// root-space poses the core holds after PhysBones (each kept until it changes), and `senders` the senders outside
    /// the avatar on a recorded frame. The host poses `posed` (parents first) where the frame places them. `each` sees
    /// every host frame (a fractional recording frame at other rates).
    pub fn drive(
        &self,
        rate: f64,
        posed: &[usize],
        held: &BTreeMap<usize, Vec<(usize, Transform)>>,
        senders: &mut dyn FnMut(usize, &Transform) -> Vec<Sender>,
        each: &mut dyn FnMut(f64, &Evaluator),
    ) {
        let mut ev = Evaluator::new(&self.avatar).unwrap();
        ev.stand(self.standing);
        let mut fields: Vec<(Field, f32)> = vec![];
        let change = |fields: &mut Vec<(Field, f32)>, changes: &[(Field, f32)]| {
            for (f, v) in changes {
                match fields.iter_mut().find(|(g, _)| g == f) {
                    Some((_, w)) => *w = *v,
                    None => fields.push((f.clone(), *v)),
                }
            }
        };
        for (_, changes) in self.fields.range(..self.first) {
            change(&mut fields, changes);
        }
        let last = self.len() - 1;
        let span = last as f64 / 60.0;
        let (mut starts, mut firsts) = (BTreeMap::new(), BTreeMap::new());
        let physbones = &self.avatar.model.physbones;
        let mut holding = BTreeMap::<usize, Transform>::new();
        for (_, poses) in held.range(..self.first) {
            holding.extend(poses.iter().copied());
        }
        let mut outside = vec![];
        let mut hands = vec![];
        let mut frames = self.frames();
        let mut this = frames.next().unwrap();
        let mut next = frames.next().unwrap_or_else(|| this.clone());
        let (mut i, mut written_to) = (0, 0);
        let mut blended;
        for k in 0.. {
            let t = k as f64 / rate;
            if t > span + 1e-9 {
                break;
            }
            let x = t * 60.0;
            while i < (x.floor() as usize).min(last) {
                i += 1;
                this = match frames.next() {
                    Some(after) => std::mem::replace(&mut next, after),
                    None => next.clone(),
                };
            }
            let whole = (x - x.round()).abs() < 1e-6;
            let at = self.first + x.round() as usize;
            let frame = match (whole, i < last) {
                (true, _) if (at - self.first).min(last) == i => &this,
                (true, _) => &next,
                (false, true) => {
                    blended = blend(&this, &next, (x - i as f64) as f32);
                    &blended
                }
                (false, false) => &this,
            };
            if whole {
                change(&mut fields, self.fields.get(&at).map_or(&[][..], Vec::as_slice));
                holding.extend(held.get(&at).into_iter().flatten().copied());
                outside = senders(at, &frame.root);
            }
            let rigid = Transform { scale: glam::Vec3::ONE, ..frame.root };
            let next = (i + 1).min(last);
            let s = if whole { 0.0 } else { (x - i as f64) as f32 };
            let held = if whole { (at - self.first).min(last) } else { i };
            hands.clear();
            hands.extend(self.hands.iter().enumerate().map(|(h, hand)| {
                let (a, b) = (self.hand_track[held][h], self.hand_track[if whole { held } else { next }][h]);
                let mix = Transform { translation: a.translation.lerp(b.translation, s), rotation: a.rotation.slerp(b.rotation, s), scale: a.scale.lerp(b.scale, s) };
                HandCollider { at: rigid.mul(&mix), ..*hand }
            }));
            if let Some(g) = self.grabs.get(&at).filter(|_| whole) {
                let chain = (0..physbones.len()).find(|&c| ev.physbones().bones(c).any(|n| n == g.node)).unwrap();
                let world = g.at.map(|a| frame.root.point(a));
                match g.event.as_str() {
                    "grab" | "miss" => {
                        let held = ev.grab(chain, g.node, world.unwrap(), Toucher::Wearer);
                        assert_eq!(held, g.event == "grab", "frame {}: the reference's grab was a {}", self.first as f64 + x, g.event);
                        starts.insert(chain, world.unwrap());
                        firsts.remove(&chain);
                    }
                    "hold" => {
                        let first = *firsts.entry(chain).or_insert(world.unwrap());
                        ev.hold(chain, world.unwrap() - first + starts[&chain]);
                    }
                    "release" => ev.release(chain, false, Toucher::Wearer),
                    _ => ev.release(chain, true, Toucher::Wearer),
                }
            }
            let poses: Vec<(usize, Transform)> = posed.iter().map(|&n| (n, frame.nodes[n])).collect();
            let pinned: Vec<(usize, Transform)> = holding.iter().map(|(n, t)| (*n, *t)).collect();
            let input = Input {
                dt: if k == 0 { 1.0 / 60.0 } else { (1.0 / rate) as f32 },
                root: frame.root,
                poses: &poses,
                held: &pinned,
                senders: &outside,
                hands: &hands,
                sockets: &[],
            };
            let now = if whole { (at - self.first).min(last) } else { written_to };
            let mut written = vec![false; frame.locals.len()];
            self.steps[written_to..now].iter().flat_map(|s| &s.moves.locals).for_each(|m| written[m.0] = true);
            written_to = now;
            ev.evaluate_animated(&input, &Animated { locals: &frame.locals, active: &frame.active, physbones: &frame.enabled, fields: &fields, written: &written });
            each(self.first as f64 + x, &ev);
        }
    }

    /// The recorded frames replayed.
    pub fn len(&self) -> usize {
        self.steps.len() + 1
    }

    /// Each recorded frame replayed, in order.
    pub fn frames(&self) -> impl Iterator<Item = Frame> + '_ {
        let mut frame = self.first_frame.clone();
        std::iter::once(frame.clone()).chain(self.steps.iter().map(move |s| {
            s.apply(&mut frame);
            frame.clone()
        }))
    }

    /// The PhysBone tips and parameters at `rate` Hz.
    pub fn run(&self, rate: f64) -> Trace {
        let mut trace = Trace { frames: vec![], names: vec![], points: vec![], parameters: vec![] };
        let mut found = None;
        self.drive(rate, &self.posed, &BTreeMap::new(), &mut |_, _| vec![], &mut |f, ev| {
            let found = found.get_or_insert_with(|| {
                let tips = tips(&self.avatar, &self.nodes, &self.names, ev);
                trace.names = tips.iter().map(|t| t.name.clone()).collect();
                tips
            });
            let out = ev.output();
            trace.frames.push(f);
            trace.points.extend(found.iter().map(|t| point(out, t)));
            trace.parameters.push(physbone_parameters(&self.avatar, ev));
        });
        trace
    }
}

/// The hand colliders of another player a recording moves (`outside_hands` in `meta.json`), and their poses by frame
/// before `end` in the avatar's root space.
fn outside_hands(dir: &Path, end: usize) -> (Vec<HandCollider>, BTreeMap<usize, Vec<(usize, Transform)>>) {
    let Ok(meta) = std::fs::read_to_string(dir.join("meta.json")) else { return (vec![], BTreeMap::new()) };
    let meta: serde_json::Value = serde_json::from_str(&meta).unwrap();
    let floats = |v: &serde_json::Value| -> Vec<f32> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect() };
    let (mut hands, mut paths) = (vec![], vec![]);
    for (part, h) in meta.get("outside_hands").and_then(|h| h.as_array()).into_iter().flatten().enumerate() {
        let (p, q) = (floats(&h["position"]), floats(&h["rotation"]));
        hands.push(HandCollider {
            player: h["player"].as_u64().unwrap(),
            part,
            at: Transform::IDENTITY,
            radius: h["radius"].as_f64().unwrap() as f32,
            height: h["height"].as_f64().unwrap() as f32,
            position: Vec3::new(-p[0], p[1], p[2]),
            rotation: Quat::from_xyzw(q[0], -q[1], -q[2], q[3]),
        });
        paths.push(h["transform"].as_str().unwrap().to_string());
    }
    let mut poses = BTreeMap::<usize, Vec<(usize, Transform)>>::new();
    if !paths.is_empty() {
        for line in text(&dir.join("poses.tsv")).lines() {
            let r: Vec<&str> = line.split('\t').collect();
            let f: usize = r[0].parse().unwrap();
            if f >= end {
                break;
            }
            if let (true, Some(k)) = (r[1] == "root", paths.iter().position(|p| p == r[2])) {
                poses.entry(f).or_default().push((k, unity(&self::floats(r[3]))));
            }
        }
    }
    (hands, poses)
}

/// [`avatar_core::replay::tips`] sorted by name, the last of a repeated name kept.
pub fn tips(avatar: &Avatar, nodes: &Nodes, names: &[Option<String>], ev: &Evaluator) -> Vec<Tip> {
    let mut tips = avatar_core::replay::tips(avatar, nodes, names, ev);
    tips.reverse();
    tips.sort_by(|a, b| a.name.cmp(&b.name));
    tips.dedup_by(|a, b| a.name == b.name);
    tips
}

/// Where `out` leaves `tip`, in metres from the root along Unity's axes.
pub fn point(out: &Output, tip: &Tip) -> Vec3 {
    let p = out.space[tip.node].point(tip.at);
    Vec3::new(-p.x, p.y, p.z)
}

/// Each PhysBone's `{parameter}_…` values.
pub fn physbone_parameters(avatar: &Avatar, ev: &Evaluator) -> BTreeMap<String, f32> {
    let mut parameters = BTreeMap::new();
    for (c, model) in avatar.model.physbones.iter().enumerate() {
        let Some(name) = model.parameter.as_ref().filter(|_| !ev.physbones().shadowed(c)) else { continue };
        let p = ev.physbones().parameters(c);
        for (suffix, value) in [("IsGrabbed", p.is_grabbed as u8 as f32), ("IsPosed", p.is_posed as u8 as f32), ("Angle", p.angle), ("Stretch", p.stretch), ("Squish", p.squish)] {
            parameters.insert(format!("{name}_{suffix}"), value);
        }
    }
    parameters
}

/// Each constraint and contact field a curve drives, by frame before `end`.
fn fields(dir: &Path, replay: &Replay, end: usize) -> BTreeMap<usize, Vec<(Field, f32)>> {
    let m = &replay.avatar.model;
    let index: BTreeMap<&str, usize> = replay.names.iter().enumerate().filter_map(|(i, n)| n.as_deref().map(|n| (n, i))).collect();
    let mut out = BTreeMap::<usize, Vec<_>>::new();
    for line in text(&dir.join("values.tsv")).lines() {
        let r: Vec<&str> = line.split('\t').collect();
        let f: usize = r[0].parse().unwrap();
        if f >= end {
            break;
        }
        let Some((kind, rest)) = r[1].split_once(':') else { continue };
        let nodes: Vec<u32> = match kind {
            "constraint" => m.constraints.iter().map(|c| c.node.0).collect(),
            "sender" => m.contacts.senders.iter().map(|c| c.node.0).collect(),
            "receiver" => m.contacts.receivers.iter().map(|c| c.node.0).collect(),
            _ => continue,
        };
        let Some((rest, field)) = rest.rsplit_once(':') else { continue };
        let Some((path, k)) = rest.rsplit_once('#') else { continue };
        let Some(&node) = index.get(canonical(path).as_str()) else { continue };
        let k: usize = k.parse().unwrap();
        let Some(index) = nodes.iter().enumerate().filter(|(_, n)| **n as usize == node).nth(k).map(|(i, _)| i) else { continue };
        let v: f32 = r[2].parse().unwrap();
        let field = match kind {
            "constraint" => Field::Constraint(index, field.to_string()),
            "sender" => Field::Sender(index, field.to_string()),
            _ => Field::Receiver(index, field.to_string()),
        };
        out.entry(f).or_default().push((field, v));
    }
    out
}

fn blend(a: &Frame, b: &Frame, s: f32) -> Frame {
    let mix = |x: &Transform, y: &Transform| {
        if x == y {
            return *x;
        }
        Transform { translation: x.translation.lerp(y.translation, s), rotation: x.rotation.slerp(y.rotation, s), scale: x.scale.lerp(y.scale, s) }
    };
    Frame {
        root: mix(&a.root, &b.root),
        nodes: a.nodes.iter().zip(&b.nodes).map(|(x, y)| mix(x, y)).collect(),
        locals: a.locals.iter().zip(&b.locals).map(|(x, y)| mix(x, y)).collect(),
        active: b.active.clone(),
        enabled: b.enabled.clone(),
        hands: b.hands.clone(),
    }
}

/// The first frame of the step labelled `label`.
pub fn step(dir: &Path, label: &str) -> usize {
    rows(&dir.join("steps.tsv")).iter().find(|r| r[4] == label).map(|r| r[1].parse().unwrap()).unwrap()
}

/// The scored window: from the motion step's start to the settle step's end.
pub fn window(dir: &Path) -> Range<usize> {
    let steps = rows(&dir.join("steps.tsv"));
    let step = |label: &str| steps.iter().find(|r| r[4] == label).map(|r| (r[1].parse::<usize>().unwrap(), r[2].parse::<usize>().unwrap())).unwrap();
    let (motion, _) = step("motion");
    let (settle, frames) = step("settle");
    motion..settle + frames
}

/// [`avatar_core::replay::standing`] for the recording in `dir`; one without a `time.tsv` attached on frame 0.
pub fn standing(dir: &Path, first: usize) -> u32 {
    let timed = dir.join("time.tsv").exists() || dir.join("time.tsv.gz").exists();
    let attached = if timed { *animator::graph_times(dir).keys().next().expect("time.tsv holds no frames") } else { 0 };
    avatar_core::replay::standing(attached, first)
}

/// Each tip's RMS error over its rest chain length in `window`, a tip the replay lacks counting as unmoving, as
/// `compare.py` scores it; sorted by error.
pub fn errors(dir: &Path, trace: &Trace, window: Range<usize>) -> Vec<(f32, String)> {
    let lengths: BTreeMap<String, f32> = rows(&dir.join("chains.tsv"))[1..].iter().map(|r| (canonical(&r[0]), r[1].parse().unwrap())).collect();
    let ours: BTreeMap<usize, Tips> =
        trace.frames.iter().zip(trace.all_tips()).filter(|(f, _)| (*f - f.round()).abs() < 1e-6).map(|(f, t)| (f.round() as usize, t)).collect();
    let mut sums = BTreeMap::<String, (Vec3, f64, usize)>::new();
    let mut score = |f: usize, recorded: BTreeMap<String, Vec3>| {
        for (tip, p) in recorded {
            let ours = ours.get(&f).and_then(|t| t.get(&tip));
            let (rest, sum, n) = sums.entry(tip).or_insert((p, 0.0, 0));
            *sum += (ours.unwrap_or(*rest) - p).length_squared() as f64;
            *n += 1;
        }
    };
    let (mut at, mut recorded) = (window.start, BTreeMap::new());
    for line in lines(&dir.join("tips.tsv")) {
        let r: Vec<&str> = line.split('\t').collect();
        let f: usize = r[0].parse().unwrap();
        if f >= window.end {
            break;
        }
        if window.contains(&f) {
            if f != at {
                score(at, std::mem::take(&mut recorded));
                at = f;
            }
            recorded.insert(canonical(r[1]), Vec3::new(r[2].parse().unwrap(), r[3].parse().unwrap(), r[4].parse().unwrap()));
        }
    }
    score(at, recorded);
    let mut errors = vec![];
    for (tip, length) in &lengths {
        let Some((_, sum, n)) = sums.get(tip).filter(|_| *length > 0.0) else { continue };
        errors.push(((sum / *n as f64).sqrt() as f32 / length, tip.clone()));
    }
    errors.sort_by(|a, b| a.0.total_cmp(&b.0));
    errors
}

pub fn median(errors: &[(f32, String)]) -> f32 {
    let n = errors.len();
    if n % 2 == 1 { errors[n / 2].0 } else { (errors[n / 2 - 1].0 + errors[n / 2].0) / 2.0 }
}

/// Each animator parameter the recording logs, as a value per frame from its first change.
pub fn parameters(dir: &Path) -> BTreeMap<String, BTreeMap<usize, f32>> {
    let mut out = BTreeMap::<String, BTreeMap<usize, f32>>::new();
    for r in rows(&dir.join("params.tsv")) {
        let value = match r[2].as_str() {
            "True" => 1.0,
            "False" => 0.0,
            v => v.parse().unwrap_or(0.0),
        };
        out.entry(r[1].clone()).or_default().insert(r[0].parse().unwrap(), value);
    }
    out
}

/// The value a change log holds at `frame`.
pub fn at(log: &BTreeMap<usize, f32>, frame: usize) -> f32 {
    log.range(..=frame).next_back().map_or(0.0, |(_, v)| *v)
}

/// Where a recording's stand-ins for the wearer's hand and finger colliders (`wearer_hands` in `meta.json`) differ
/// from the hand colliders the core puts on the avatar, one line each, and how many stand-ins it holds; a recording
/// without them differs by that line.
pub fn wearer_hand_mismatches(dir: &Path, avatar: &Avatar) -> (usize, Vec<String>) {
    let Ok(meta) = std::fs::read_to_string(dir.join("meta.json")) else { return (0, vec!["no meta.json".into()]) };
    let meta: serde_json::Value = serde_json::from_str(&meta).unwrap();
    let Some(stood) = meta.get("wearer_hands").and_then(|h| h.as_array()) else { return (0, vec!["no wearer_hands".into()]) };
    let nodes = Nodes::read(avatar).unwrap();
    let names = paths(avatar, &nodes);
    let m = &avatar.model;
    let core: Vec<_> = avatar_core::contacts::standard_senders(&m.descriptor, &m.humanoid, &nodes)
        .into_iter()
        .filter(|s| s.collision_tags.first().is_some_and(|t| t == "Hand" || t.starts_with("Finger")))
        .collect();
    let mut out = vec![];
    for c in &core {
        let tag = &c.collision_tags[1];
        if !stood.iter().any(|h| h["slot"].as_str().is_some_and(|s| slot_tag(s) == *tag)) {
            out.push(format!("{tag}: no stand-in where the core puts a collider"));
        }
    }
    let floats = |v: &serde_json::Value| -> Vec<f32> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect() };
    for h in stood {
        let slot = h["slot"].as_str().unwrap();
        let tag = slot_tag(slot);
        let Some(c) = core.iter().find(|s| s.collision_tags.get(1) == Some(&tag)) else {
            out.push(format!("{slot}: the core puts no collider there"));
            continue;
        };
        let avatar_core::model::ContactShape::Capsule { radius, height } = c.shape else { unreachable!("hand colliders are capsules") };
        let (p, q) = (floats(&h["position"]), floats(&h["rotation"]));
        let position = Vec3::new(-p[0], p[1], p[2]);
        let axis = Quat::from_xyzw(q[0], -q[1], -q[2], q[3]).normalize() * Vec3::Y;
        let core_axis = Quat::from_array(c.rotation).normalize() * Vec3::Y;
        let node = names[c.node.0 as usize].as_deref().unwrap_or("");
        let off = [
            ("node", (node != canonical(h["transform"].as_str().unwrap())) as u8 as f32, 0.0),
            ("radius", (h["radius"].as_f64().unwrap() as f32 - radius).abs(), 1e-4),
            ("height", (h["height"].as_f64().unwrap() as f32 - height).abs(), 1e-4),
            ("position", position.distance(Vec3::from(c.position)), 1e-4),
            ("axis", 1.0 - axis.dot(core_axis).abs(), 1e-5),
        ];
        for (what, by, bound) in off {
            if by > bound {
                out.push(format!("{slot}: {what} off by {by}"));
            }
        }
    }
    (stood.len(), out)
}

/// A descriptor collider slot's side tag, as the client tags its standard sender: `fingerIndexLeft` is `FingerIndexL`.
fn slot_tag(slot: &str) -> String {
    let (part, side) = slot.strip_suffix("Left").map(|p| (p, "L")).or_else(|| slot.strip_suffix("Right").map(|p| (p, "R"))).unwrap();
    format!("{}{}{side}", part[..1].to_uppercase(), &part[1..])
}
