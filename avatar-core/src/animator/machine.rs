use super::hash::HashMap;

use crate::model::{
    AnimatorLayer, AnimatorParameterValue, BehaviourIndex, Condition, ConditionMode, Controller, Destination,
    Duration, EntryTransition, InterruptionSource, LayerContent, Motion, State, StateId, StateMachine,
    StateMachineId, Transition,
};

use super::motion::{leaves, CompiledClip, Leaf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Float,
    Int,
    Bool,
    Trigger,
}

/// A controller's own parameter, as Unity's Animator holds it.
#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub kind: Kind,
    pub value: f32,
    pub default: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    Any(usize),
    State(StateId, usize),
}

struct Flat {
    states: HashMap<StateId, State>,
    /// Each state's machine path from the layer's root machine.
    paths: HashMap<StateId, Vec<StateMachineId>>,
    machines: HashMap<StateMachineId, StateMachine>,
    parent: HashMap<StateMachineId, StateMachineId>,
    root: StateMachineId,
    any: Vec<Transition>,
    picked: HashMap<StateId, Vec<Candidate>>,
    any_picked: Vec<Candidate>,
}

struct Candidate {
    index: usize,
    conditions: Vec<Held>,
}

/// A condition on the parameter at an index, or on none the controller has, which never holds.
#[derive(Clone, Copy)]
struct Held {
    parameter: Option<usize>,
    mode: ConditionMode,
    threshold: f32,
}

fn test(mode: ConditionMode, threshold: f32, v: f32) -> bool {
    match mode {
        ConditionMode::If => v != 0.0,
        ConditionMode::IfNot => v == 0.0,
        ConditionMode::Greater => v > threshold,
        ConditionMode::Less => v < threshold,
        ConditionMode::Equals => v == threshold,
        ConditionMode::NotEqual => v != threshold,
    }
}

fn candidates(list: &[Transition], index: &HashMap<String, usize>) -> Vec<Candidate> {
    pick(list)
        .into_iter()
        .map(|(i, t)| Candidate { index: i, conditions: t.conditions.iter().map(|c| Held { parameter: index.get(&c.parameter).copied(), mode: c.mode, threshold: c.threshold }).collect() })
        .collect()
}

impl Flat {
    fn new(root: &StateMachine, index: &HashMap<String, usize>) -> Flat {
        let mut f = Flat {
            states: HashMap::default(),
            paths: HashMap::default(),
            machines: HashMap::default(),
            parent: HashMap::default(),
            root: root.id,
            any: Vec::new(),
            picked: HashMap::default(),
            any_picked: Vec::new(),
        };
        fn walk(f: &mut Flat, m: &StateMachine, path: &mut Vec<StateMachineId>) {
            path.push(m.id);
            for s in &m.states {
                f.states.insert(s.id, s.clone());
                f.paths.insert(s.id, path.clone());
            }
            f.any.extend(m.any_state_transitions.iter().cloned());
            let mut shallow = m.clone();
            shallow.state_machines.clear();
            shallow.states.clear();
            f.machines.insert(m.id, shallow);
            for c in &m.state_machines {
                f.parent.insert(c.id, m.id);
                walk(f, c, path);
            }
            path.pop();
        }
        walk(&mut f, root, &mut Vec::new());
        f.picked = f.states.iter().map(|(id, s)| (*id, candidates(&s.transitions, index))).collect();
        f.any_picked = candidates(&f.any, index);
        f
    }
}

#[derive(Clone, Debug)]
pub struct Playing {
    pub state: StateId,
    pub time: f32,
    /// Direct-tree children playing now, by `Leaf::branch`, and the state time each began at: a child whose direct
    /// weight rises from zero plays its looping clips from the start.
    pub direct_starts: Vec<(u32, f32)>,
    /// The state time at the last update's end, from which a child whose direct weight rises this update begins.
    prev_time: f32,
}

#[derive(Clone, Debug)]
pub enum From {
    State(Playing),
    /// The blended pose of an interrupted transition, held still; an additive layer's, the offsets it added.
    Frozen(Vec<(u32, f32, f32)>),
}

#[derive(Clone, Debug)]
pub struct Active {
    pub from: From,
    pub to: Playing,
    /// The transition's normalized progress, accumulated per update in single precision as Unity does.
    pub progress: f32,
    pub duration: f32,
    owner: Owner,
    source_state: StateId,
    interruption: InterruptionSource,
    ordered: bool,
}

impl Active {
    pub fn progress(&self) -> f32 {
        if self.duration <= 0.0 {
            1.0
        } else {
            self.progress.clamp(0.0, 1.0)
        }
    }
}

pub struct LayerRt {
    flat: Option<Flat>,
    /// For a synced layer: the layer whose machine it follows, and its own motions and behaviours per state.
    synced: Option<(usize, HashMap<StateId, (Option<Motion>, Vec<BehaviourIndex>)>)>,
    pub current: Option<Playing>,
    pub active: Option<Active>,
    pub weight: f32,
    pub started: bool,
    pub snapped: Option<Playing>,
}

/// A state entered this update, with the behaviours that run on entry.
pub struct Entered {
    pub layer: usize,
    pub state: StateId,
    pub behaviours: Vec<BehaviourIndex>,
}

pub struct ControllerRt {
    pub params: Vec<Param>,
    pub index: HashMap<String, usize>,
    pub layers: Vec<LayerRt>,
    pub layer_defs: Vec<AnimatorLayer>,
    /// Parameters an animator curve of this controller drives.
    pub curve_controlled: Vec<bool>,
    pub names: HashMap<StateId, String>,
    /// Each state's leaves as last walked, with the bits of the parameters its tree read: a walk that would read the
    /// same takes them again.
    leaf_memo: std::cell::RefCell<HashMap<(usize, StateId), LeafMemo>>,
    /// Each state's pose as last sampled, by whether it was the reference pose and for an additive layer, with the
    /// bits of everything it was sampled from but the clips and the defaults, which forgetting covers.
    pose_memo: std::cell::RefCell<HashMap<(usize, StateId, bool, bool), (Vec<u32>, std::rc::Rc<super::Pose>)>>,
    /// Each layer's last pose outside a transition, which the same sample and the same values read give again.
    pub(crate) layer_memo: std::cell::RefCell<Vec<Option<LayerMemo>>>,
    pub(crate) layer_generation: std::cell::Cell<u64>,
    walks: std::cell::Cell<u64>,
    /// Each state's clips, in the order its layer pose fills from them.
    state_clips: std::cell::RefCell<HashMap<(usize, StateId), std::rc::Rc<Vec<u32>>>>,
    /// Each additive layer's offsets outside a transition, with the reference and the sample they came from.
    #[allow(clippy::type_complexity)]
    pub(crate) additive_memo: std::cell::RefCell<Vec<Option<(std::rc::Rc<super::Pose>, std::rc::Rc<super::Pose>, std::rc::Rc<super::Offsets>)>>>,
    /// Whether a direct tree's blend computes again only what changed in it.
    pub(crate) partial: bool,
    /// The target values this controller's motion samples computed since the animator's step began.
    pub(crate) recomputed: std::cell::Cell<usize>,
    /// Reused so building a layer's pose allocates nothing per frame: the Frame's musl malloc is slow.
    pub(crate) scratch: std::cell::RefCell<super::Dense>,
}

pub(crate) struct LayerMemo {
    pub sampled: std::rc::Rc<super::Pose>,
    pub lag: bool,
    /// The walk of the state's leaves it was blended under: their weights decide what a direct tree leaves uncovered.
    pub walked: Option<u64>,
    /// Which value was read, of which target, and its bits.
    pub reads: Vec<(u8, u32, u32)>,
    pub pose: Vec<(u32, f32, f32)>,
    /// Counts the poses remembered, so a reader can tell one from the next.
    pub generation: u64,
}

pub(crate) struct LeafMemo {
    /// Counts the walks, so a reader can tell one from the next.
    walked: u64,
    reads: Vec<usize>,
    key: Vec<u32>,
    pub leaves: Vec<Leaf>,
    /// The leaves' duration, once asked.
    duration: Option<f32>,
    /// What a write-defaults state's direct-tree leaves leave uncovered, keyed on each leaf's clip, mirror, direct and
    /// zero-weight bits, the only leaf fields it reads, so a walk that only moves nonzero weights keeps it.
    pub uncovered: Option<(Vec<u32>, std::rc::Rc<super::Uncovered>)>,
}

impl ControllerRt {
    pub fn new(controller: &Controller, clips: &[CompiledClip], anim_params: &dyn Fn(u32) -> Vec<String>) -> ControllerRt {
        let params: Vec<Param> = controller
            .parameters
            .iter()
            .map(|p| {
                let (kind, value) = match p.default {
                    AnimatorParameterValue::Float(v) => (Kind::Float, v),
                    AnimatorParameterValue::Int(v) => (Kind::Int, v as f32),
                    AnimatorParameterValue::Bool(v) => (Kind::Bool, v as u8 as f32),
                    AnimatorParameterValue::Trigger(v) => (Kind::Trigger, v as u8 as f32),
                };
                Param { name: p.name.clone(), kind, value, default: value }
            })
            .collect();
        let mut index = HashMap::default();
        for (i, p) in params.iter().enumerate() {
            index.entry(p.name.clone()).or_insert(i);
        }
        let mut names = HashMap::default();
        let layers: Vec<LayerRt> = controller
            .layers
            .iter()
            .map(|l| match &l.content {
                LayerContent::StateMachine { state_machine } => {
                    let flat = Flat::new(state_machine, &index);
                    for (id, s) in &flat.states {
                        let mut name = state_machine.name.clone();
                        for m in &flat.paths[id][1..] {
                            name.push('.');
                            name.push_str(&flat.machines[m].name);
                        }
                        name.push('.');
                        name.push_str(&s.name);
                        names.insert(*id, name);
                    }
                    LayerRt { flat: Some(flat), synced: None, current: None, active: None, weight: l.default_weight, started: false, snapped: None }
                }
                LayerContent::Synced { layer, states, .. } => {
                    let map = states.iter().map(|s| (s.state, (s.motion.clone(), s.behaviours.clone()))).collect();
                    LayerRt {
                        flat: None,
                        synced: Some((*layer as usize, map)),
                        current: None,
                        active: None,
                        weight: l.default_weight,
                        started: false,
                        snapped: None,
                    }
                }
            })
            .collect();
        let mut curve_controlled = vec![false; params.len()];
        let mut seen = vec![false; clips.len()];
        for l in &controller.layers {
            let mut motions = Vec::new();
            match &l.content {
                LayerContent::StateMachine { state_machine } => collect_motions(state_machine, &mut motions),
                LayerContent::Synced { states, .. } => motions.extend(states.iter().filter_map(|s| s.motion.clone())),
            }
            let mut ids = Vec::new();
            for m in &motions {
                clip_ids(m, &mut ids);
            }
            for c in ids {
                if std::mem::replace(&mut seen[c as usize], true) {
                    continue;
                }
                for name in anim_params(c) {
                    if let Some(&i) = index.get(&name) {
                        curve_controlled[i] = true;
                    }
                }
            }
        }
        ControllerRt { params, index, layers, layer_defs: controller.layers.clone(), curve_controlled, names, leaf_memo: Default::default(), pose_memo: Default::default(), layer_memo: std::cell::RefCell::new((0..controller.layers.len()).map(|_| None).collect()), layer_generation: Default::default(), walks: Default::default(), state_clips: Default::default(), additive_memo: std::cell::RefCell::new((0..controller.layers.len()).map(|_| None).collect()), partial: true, recomputed: Default::default(), scratch: Default::default() }
    }

    pub fn clip_ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = (0..self.layer_defs.len()).flat_map(|l| self.layer_clip_ids(l)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The clips one layer's states play.
    pub fn layer_clip_ids(&self, layer: usize) -> Vec<u32> {
        let mut ids = Vec::new();
        for l in &self.layer_defs[layer..=layer] {
            let mut motions = Vec::new();
            match &l.content {
                LayerContent::StateMachine { state_machine } => collect_motions(state_machine, &mut motions),
                LayerContent::Synced { states, .. } => motions.extend(states.iter().filter_map(|s| s.motion.clone())),
            }
            for m in &motions {
                clip_ids(m, &mut ids);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn get(&self, name: &str) -> f32 {
        self.index.get(name).map_or(0.0, |&i| self.params[i].value)
    }

    fn holds(&self, c: &Condition) -> bool {
        let Some(&i) = self.index.get(&c.parameter) else { return false };
        let p = &self.params[i];
        test(c.mode, c.threshold, p.value)
    }

    fn all_hold(&self, conds: &[Condition]) -> bool {
        conds.iter().all(|c| self.holds(c))
    }

    fn all_held(&self, conds: &[Held]) -> bool {
        conds.iter().all(|c| {
            let Some(i) = c.parameter else { return false };
            test(c.mode, c.threshold, self.params[i].value)
        })
    }

    fn consume_triggers(&mut self, conds: &[Condition]) {
        for c in conds {
            if let Some(&i) = self.index.get(&c.parameter) {
                if self.params[i].kind == Kind::Trigger {
                    self.params[i].value = 0.0;
                }
            }
        }
    }

    /// A state's motion as this layer plays it, a synced layer's own motion replacing its source's.
    pub fn motion(&self, layer: usize, state: StateId) -> Option<&Motion> {
        let l = &self.layers[layer];
        if let Some((_, map)) = &l.synced {
            return map.get(&state).and_then(|m| m.0.as_ref());
        }
        l.flat.as_ref()?.states.get(&state)?.motion.as_ref()
    }

    pub fn default_state(&self, layer: usize) -> Option<StateId> {
        let src = self.layers[layer].synced.as_ref().map_or(layer, |s| s.0);
        let flat = self.layers[src].flat.as_ref()?;
        flat.machines.get(&flat.root)?.default_state
    }

    pub fn state(&self, layer: usize, id: StateId) -> Option<&State> {
        let l = &self.layers[layer];
        let src = match &l.synced {
            Some((s, _)) => *s,
            None => layer,
        };
        self.layers[src].flat.as_ref()?.states.get(&id)
    }

    /// The states of a layer, a synced layer's being its source's.
    pub fn state_ids(&self, layer: usize) -> Vec<StateId> {
        let src = self.layers[layer].synced.as_ref().map_or(layer, |s| s.0);
        self.layers[src].flat.as_ref().map_or(Vec::new(), |f| f.states.keys().copied().collect())
    }

    /// The leaves of a state's motion with the state's own time settings applied.
    pub fn state_leaves(&self, layer: usize, id: StateId, out: &mut Vec<Leaf>) {
        self.with_leaves(layer, id, |m| out.extend_from_slice(&m.leaves));
    }

    /// Calls `f` with a state's leaves as remembered, walking its motion again only when what the walk reads changed;
    /// nothing for a state without a motion.
    pub(crate) fn with_leaves<R>(&self, layer: usize, id: StateId, f: impl FnOnce(&mut LeafMemo) -> R) -> Option<R> {
        let m = self.motion(layer, id)?;
        let mirror = self.state_mirrors(layer, id);
        let mut memo = self.leaf_memo.borrow_mut();
        let entry = memo.entry((layer, id)).or_insert_with(|| {
            let mut names = Vec::new();
            motion_parameters(m, &mut names);
            let mut reads: Vec<usize> = names.iter().filter_map(|n| self.index.get(*n).copied()).collect();
            reads.sort_unstable();
            reads.dedup();
            LeafMemo { walked: 0, reads, key: vec![u32::MAX; 1], leaves: Vec::new(), duration: None, uncovered: None }
        });
        let fresh = entry.key.len() == entry.reads.len() + 1
            && entry.key[0] == mirror as u32
            && entry.reads.iter().zip(&entry.key[1..]).all(|(&i, &k)| self.params[i].value.to_bits() == k);
        if !fresh {
            entry.key.clear();
            entry.key.push(mirror as u32);
            entry.key.extend(entry.reads.iter().map(|&i| self.params[i].value.to_bits()));
            entry.leaves.clear();
            entry.duration = None;
            entry.walked = self.walks.get() + 1;
            self.walks.set(entry.walked);
            let get = |n: &str| self.get(n);
            leaves(m, &get, Leaf { clip: 0, weight: 1.0, time_scale: 1.0, cycle_offset: 0.0, direct: false, id: 0, mirror, gate: 1.0, branch: 0 }, &mut entry.leaves);
        }
        Some(f(entry))
    }

    /// The pose sampled under `key`: the last one sampled under the same key, else what `anew` makes of the key and
    /// the last key and pose.
    pub(crate) fn pose_memo(&self, at: (usize, StateId, bool, bool), key: Vec<u32>, anew: impl FnOnce(&[u32], Option<(&[u32], &super::Pose)>) -> super::Pose) -> std::rc::Rc<super::Pose> {
        if let Some((k, pose)) = self.pose_memo.borrow().get(&at) {
            // Not `==`, which calls memcmp: musl's, on the Frame, compares a byte at a time.
            if k.iter().eq(&key) {
                return pose.clone();
            }
        }
        let last = self.pose_memo.borrow_mut().remove(&at);
        let anew = anew(&key, last.as_ref().map(|(k, p)| (k.as_slice(), &**p)));
        // A resample that gives what the last one gave keeps its identity, so a layer memo over it still holds.
        let pose = match last {
            Some((_, old)) if old.bits_eq(&anew) => old,
            _ => std::rc::Rc::new(anew),
        };
        self.pose_memo.borrow_mut().insert(at, (key, pose.clone()));
        pose
    }

    /// Calls `f` with a state's leaves as [`with_leaves`](Self::with_leaves) remembers them, none without a motion.
    pub(crate) fn leaves<R>(&self, layer: usize, id: StateId, f: impl FnOnce(&[Leaf]) -> R) -> R {
        let mut f = Some(f);
        self.with_leaves(layer, id, |m| f.take().unwrap()(&m.leaves)).unwrap_or_else(|| f.take().unwrap()(&[]))
    }

    /// Which walk of a state's leaves is current, walking again if what it reads changed; none without a motion.
    pub(crate) fn leaves_walked(&self, layer: usize, id: StateId) -> Option<u64> {
        self.with_leaves(layer, id, |m| m.walked)
    }

    /// The clips a state's motion plays, ordered once by `order`.
    pub(crate) fn state_clips(&self, layer: usize, id: StateId, order: impl FnOnce(&mut Vec<u32>)) -> std::rc::Rc<Vec<u32>> {
        self.state_clips
            .borrow_mut()
            .entry((layer, id))
            .or_insert_with(|| {
                let mut ids = Vec::new();
                if let Some(m) = self.motion(layer, id) {
                    clip_ids(m, &mut ids);
                }
                order(&mut ids);
                std::rc::Rc::new(ids)
            })
            .clone()
    }

    /// Drops every remembered pose, which the defaults they were sampled with no longer give.
    pub(crate) fn forget_poses(&mut self) {
        self.pose_memo.get_mut().clear();
        self.layer_memo.get_mut().iter_mut().for_each(|m| *m = None);
        self.additive_memo.get_mut().iter_mut().for_each(|m| *m = None);
    }

    pub fn state_mirrors(&self, layer: usize, id: StateId) -> bool {
        self.state(layer, id).is_some_and(|s| s.mirror_parameter.as_ref().map_or(s.mirror, |n| self.get(n) != 0.0))
    }

    /// Seconds of the state's motion at speed 1.
    pub fn duration(&self, layer: usize, id: StateId, clips: &[CompiledClip]) -> f32 {
        self.with_leaves(layer, id, |m| *m.duration.get_or_insert_with(|| Self::leaves_duration(&m.leaves, clips))).unwrap_or_else(|| Self::leaves_duration(&[], clips))
    }

    fn leaves_duration(ls: &[Leaf], clips: &[CompiledClip]) -> f32 {
        let mut d = 0.0;
        for l in ls {
            if l.time_scale != 0.0 {
                d += l.weight * clips[l.clip as usize].length / l.time_scale.abs();
            }
        }
        let total: f32 = ls.iter().map(|l| l.weight).sum();
        if d > 0.0 {
            if total > 0.0 && total < 1.0 { d / total } else { d }
        } else {
            1.0
        }
    }

    fn speed(&self, layer: usize, id: StateId) -> f32 {
        let Some(s) = self.state(layer, id) else { return 0.0 };
        match &s.speed_parameter {
            Some(p) => s.speed * self.get(p),
            None => s.speed,
        }
    }

    fn rate(&self, layer: usize, id: StateId, clips: &[CompiledClip]) -> f32 {
        self.speed(layer, id) / self.duration(layer, id, clips)
    }

    /// A playing state's normalized time after `dt`, which runs on under a time parameter. Multiplying by speed before
    /// dividing by the duration rounds as Unity's clock does; a rate computed first drifts from it by an ulp.
    fn advanced(&self, layer: usize, state: StateId, time: f32, dt: f32, clips: &[CompiledClip]) -> f32 {
        time + dt * self.speed(layer, state) / self.duration(layer, state, clips)
    }

    /// The normalized time a state's motion is sampled at: its time parameter's value when it has one.
    pub fn sampled(&self, layer: usize, id: StateId, time: f32) -> f32 {
        match self.state(layer, id).and_then(|s| s.time_parameter.as_ref()) {
            Some(n) => self.get(n),
            None => time,
        }
    }

    /// A state's cycle offset: its cycle-offset parameter's value when it has one.
    pub fn cycle_offset(&self, layer: usize, id: StateId) -> f32 {
        match self.state(layer, id) {
            Some(s) => s.cycle_offset_parameter.as_ref().map_or(s.cycle_offset, |n| self.get(n)),
            None => 0.0,
        }
    }

    fn behaviours_of(&self, layer: usize, id: StateId) -> Vec<BehaviourIndex> {
        let l = &self.layers[layer];
        if let Some((_, map)) = &l.synced {
            return map.get(&id).map(|m| m.1.clone()).unwrap_or_default();
        }
        let Some(f) = &l.flat else { return vec![] };
        let mut out = Vec::new();
        for m in &f.paths[&id] {
            out.extend(f.machines[m].behaviours.iter().copied());
        }
        out.extend(f.states[&id].behaviours.iter().copied());
        out
    }

    /// The state an entry into `machine` lands in, following entry transitions into sub-machines.
    fn enter_machine(&self, flat: &Flat, machine: StateMachineId) -> Option<StateId> {
        let m = flat.machines.get(&machine)?;
        for t in pick_entry(&m.entry_transitions) {
            if self.all_hold(&t.conditions) {
                return self.resolve(flat, &t.destination, machine);
            }
        }
        m.default_state
    }

    fn resolve(&self, flat: &Flat, d: &Destination, from_machine: StateMachineId) -> Option<StateId> {
        match d {
            Destination::State { id } => Some(*id),
            Destination::StateMachine { id } => self.enter_machine(flat, *id),
            Destination::Exit {} => {
                let Some(&parent) = flat.parent.get(&from_machine) else {
                    return self.enter_machine(flat, flat.root);
                };
                let p = &flat.machines[&parent];
                for t in pick_entry(&p.state_machine_transitions_for(from_machine, flat)) {
                    if self.all_hold(&t.conditions) {
                        return self.resolve(flat, &t.destination, parent);
                    }
                }
                p.default_state
            }
        }
    }

    pub fn update(&mut self, dt: f32, clips: &[CompiledClip], entered: &mut Vec<Entered>, frozen: &dyn Fn(&ControllerRt, usize) -> Vec<(u32, f32, f32)>) {
        for li in 0..self.layers.len() {
            if self.layers[li].synced.is_some() {
                continue;
            }
            self.update_layer(li, dt, clips, entered, frozen);
            self.track_direct_leaves(li);
        }
        for li in 0..self.layers.len() {
            let Some((src, _)) = self.layers[li].synced.clone().map(|(s, _)| (s, ())) else { continue };
            let (cur, act) = (self.layers[src].current.clone(), self.layers[src].active.clone());
            let before = self.layers[li].current.as_ref().map(|p| p.state);
            let before_to = self.layers[li].active.as_ref().map(|a| a.to.state);
            self.layers[li].snapped = self.layers[src].snapped.clone();
            self.layers[li].current = cur.map(|mut p| {
                p.direct_starts.clear();
                p
            });
            self.layers[li].active = act.map(|mut a| {
                a.to.direct_starts.clear();
                if let From::State(p) = &mut a.from {
                    p.direct_starts.clear();
                }
                a
            });
            let now = self.layers[li].current.as_ref().map(|p| p.state);
            let now_to = self.layers[li].active.as_ref().map(|a| a.to.state);
            if let Some(s) = now_to.filter(|s| Some(*s) != before_to && Some(*s) != before) {
                entered.push(Entered { layer: li, state: s, behaviours: self.behaviours_of(li, s) });
            } else if let Some(s) = now.filter(|s| !self.layers[li].started || (Some(*s) != before && Some(*s) != before_to)) {
                entered.push(Entered { layer: li, state: s, behaviours: self.behaviours_of(li, s) });
            }
            self.layers[li].started = true;
        }
    }

    fn track_direct_leaves(&mut self, li: usize) {
        let track = |rt: &Self, p: &mut Playing| {
            let scrubbed = rt.state(li, p.state).is_some_and(|s| s.time_parameter.is_some());
            if scrubbed || !matches!(rt.motion(li, p.state), Some(Motion::BlendTree(_))) {
                return;
            }
            let live: Vec<u32> = rt.leaves(li, p.state, |ls| ls.iter().filter(|l| l.direct && l.gate > 0.0).map(|l| l.branch).collect());
            p.direct_starts.retain(|(id, _)| live.contains(id));
            let began = p.prev_time;
            for id in live {
                if !p.direct_starts.iter().any(|(i, _)| *i == id) {
                    p.direct_starts.push((id, began));
                }
            }
            p.prev_time = p.time;
        };
        let mut layer_cur = self.layers[li].current.take();
        let mut layer_act = self.layers[li].active.take();
        if let Some(p) = layer_cur.as_mut() {
            track(self, p);
        }
        if let Some(a) = layer_act.as_mut() {
            track(self, &mut a.to);
            if let From::State(p) = &mut a.from {
                track(self, p);
            }
        }
        self.layers[li].current = layer_cur;
        self.layers[li].active = layer_act;
    }

    fn update_layer(&mut self, li: usize, dt: f32, clips: &[CompiledClip], entered: &mut Vec<Entered>, frozen: &dyn Fn(&ControllerRt, usize) -> Vec<(u32, f32, f32)>) {
        self.layers[li].snapped = None;
        if !self.layers[li].started {
            self.layers[li].started = true;
            if let Some(s) = self.default_state(li) {
                self.layers[li].current = Some(Playing { state: s, time: 0.0, direct_starts: Vec::new(), prev_time: 0.0 });
                entered.push(Entered { layer: li, state: s, behaviours: self.behaviours_of(li, s) });
            }
        }
        let Some((state, prev)) = self.layers[li].current.as_ref().map(|p| (p.state, p.time)) else { return };
        if let Some(a) = &self.layers[li].active {
            if matches!(a.from, From::State(_)) {
                let t = self.advanced(li, state, prev, dt, clips);
                self.layers[li].current.as_mut().unwrap().time = t;
            }
            if self.interrupt(li, clips, entered, frozen) {
                return;
            }
            let mut a = self.layers[li].active.take().unwrap();
            if a.duration > 0.0 {
                a.progress += dt / a.duration;
            }
            if let From::State(p) = &mut a.from {
                p.time = self.advanced(li, p.state, p.time, dt, clips);
            }
            a.to.time = self.advanced(li, a.to.state, a.to.time, dt, clips);
            if a.duration <= 0.0 || a.progress >= 1.0 {
                self.layers[li].current = Some(a.to.clone());
            } else {
                if let From::State(p) = &a.from {
                    self.layers[li].current = Some(p.clone());
                }
                self.layers[li].active = Some(a);
            }
            return;
        } else {
            let t = self.advanced(li, state, prev, dt, clips);
            self.layers[li].current.as_mut().unwrap().time = t;
        }
        self.try_start(li, prev, clips, entered);
    }

    fn candidates_from(&self, li: usize, state: StateId) -> impl Iterator<Item = (Owner, &Transition, &[Held])> {
        let f = self.layers[li].flat.as_ref().unwrap();
        let transitions = &f.states[&state].transitions;
        f.picked[&state].iter().map(move |c| (Owner::State(state, c.index), &transitions[c.index], &c.conditions[..]))
    }

    fn any_candidates(&self, li: usize) -> impl Iterator<Item = (Owner, &Transition, &[Held])> {
        let f = self.layers[li].flat.as_ref().unwrap();
        f.any_picked.iter().map(|c| (Owner::Any(c.index), &f.any[c.index], &c.conditions[..]))
    }

    /// Whether a transition fires now, given the state's normalized time before and after this update; returns
    /// the seconds past its exit time already spent.
    fn fires(&self, t: &Transition, conditions: &[Held], prev: f32, now: f32, rate: f32) -> Option<f32> {
        if t.exit_time.is_none() && conditions.is_empty() {
            return None;
        }
        if !self.all_held(conditions) {
            return None;
        }
        match t.exit_time {
            None => Some(0.0),
            Some(e) => {
                let crossing = if e <= 1.0 {
                    let k = (now - e).floor();
                    let at = k + e;
                    (at > prev && at <= now).then_some(at)
                } else {
                    (e <= now).then_some(e)
                };
                let at = crossing?;
                Some(if rate > 0.0 { (now - at) / rate } else { 0.0 })
            }
        }
    }

    fn try_start(&mut self, li: usize, prev: f32, clips: &[CompiledClip], entered: &mut Vec<Entered>) {
        let (state, now) = self.layers[li].current.as_ref().map(|p| (p.state, p.time)).unwrap();
        let rate = self.rate(li, state, clips);
        let fired = self.any_candidates(li).chain(self.candidates_from(li, state)).find_map(|(owner, t, conditions)| {
            let spent = self.fires(t, conditions, prev, now, rate)?;
            let flat = self.layers[li].flat.as_ref().unwrap();
            let machine = *flat.paths[&state].last().unwrap();
            let dest = self.resolve(flat, &t.destination, machine)?;
            if matches!(owner, Owner::Any(_)) && !t.can_transition_to_self && dest == state {
                return None;
            }
            Some((owner, t.clone(), dest, spent))
        });
        if let Some((owner, t, dest, spent)) = fired {
            let cur = self.layers[li].current.clone().unwrap();
            self.start(li, owner, &t, From::State(cur), state, dest, spent, clips, entered);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start(&mut self, li: usize, owner: Owner, t: &Transition, from: From, source_state: StateId, dest: StateId, spent: f32, clips: &[CompiledClip], entered: &mut Vec<Entered>) {
        self.consume_triggers(&t.conditions);
        let duration = match t.duration {
            Duration::Fixed(s) => s,
            Duration::Normalized(n) => {
                let r = self.rate(li, source_state, clips);
                if r > 0.0 {
                    n / r
                } else {
                    0.0
                }
            }
        };
        let dr = self.rate(li, dest, clips);
        let time = t.offset + spent * dr;
        let to = Playing { state: dest, time, direct_starts: Vec::new(), prev_time: 0.0 };
        let a = Active {
            from,
            to,
            progress: if duration > 0.0 { spent / duration } else { 1.0 },
            duration,
            owner,
            source_state,
            interruption: t.interruption_source,
            ordered: t.ordered_interruption,
        };
        entered.push(Entered { layer: li, state: dest, behaviours: self.behaviours_of(li, dest) });
        if a.duration <= 0.0 {
            if let From::State(p) = &a.from {
                self.layers[li].snapped = Some(p.clone());
            }
            self.layers[li].current = Some(a.to.clone());
            self.layers[li].active = None;
            return;
        }
        self.layers[li].active = Some(a);
    }

    fn interrupt(&mut self, li: usize, clips: &[CompiledClip], entered: &mut Vec<Entered>, frozen: &dyn Fn(&ControllerRt, usize) -> Vec<(u32, f32, f32)>) -> bool {
        let a = self.layers[li].active.clone().unwrap();
        let src = a.source_state;
        let dst = a.to.state;
        let any = || {
            let mut c: Vec<_> = self.any_candidates(li).collect();
            if a.ordered {
                if let Owner::Any(k) = a.owner {
                    c.retain(|(o, ..)| matches!(o, Owner::Any(i) if *i < k));
                }
            }
            c
        };
        let source_list = || {
            let mut c = any();
            let mut own: Vec<_> = self.candidates_from(li, src).collect();
            if a.ordered {
                match a.owner {
                    Owner::State(s, k) if s == src => own.retain(|(o, ..)| matches!(o, Owner::State(_, i) if *i < k)),
                    Owner::Any(_) => own.clear(),
                    _ => {}
                }
            }
            c.extend(own);
            c
        };
        let dest_list = || self.candidates_from(li, dst);
        let mut cands = Vec::new();
        match a.interruption {
            InterruptionSource::None => {}
            InterruptionSource::Source => cands.extend(source_list()),
            InterruptionSource::Destination => cands.extend(dest_list()),
            InterruptionSource::SourceThenDestination => {
                cands.extend(source_list());
                cands.extend(dest_list());
            }
            InterruptionSource::DestinationThenSource => {
                cands.extend(dest_list());
                cands.extend(source_list());
            }
        }
        let fired = cands.into_iter().find_map(|(owner, t, conditions)| {
            if t.mute || (t.exit_time.is_none() && t.conditions.is_empty()) || !self.all_held(conditions) || t.exit_time.is_some() {
                return None;
            }
            let flat = self.layers[li].flat.as_ref().unwrap();
            let machine = *flat.paths[&dst].last().unwrap();
            let dest = self.resolve(flat, &t.destination, machine)?;
            Some((owner, t.clone(), dest))
        });
        let Some((owner, t, dest)) = fired else { return false };
        let pose = frozen(self, li);
        self.start(li, owner, &t, From::Frozen(pose), src, dest, 0.0, clips, entered);
        true
    }
}

trait MachineTransitions {
    fn state_machine_transitions_for(&self, child: StateMachineId, flat: &Flat) -> Vec<EntryTransition>;
}

impl MachineTransitions for StateMachine {
    /// Unity keeps a sub-machine's exit transitions on its parent; the model lists them on the child.
    fn state_machine_transitions_for(&self, child: StateMachineId, flat: &Flat) -> Vec<EntryTransition> {
        flat.machines.get(&child).map(|c| c.state_machine_transitions.clone()).unwrap_or_default()
    }
}

fn pick(list: &[Transition]) -> Vec<(usize, &Transition)> {
    let solo = list.iter().any(|t| t.solo);
    list.iter().enumerate().filter(|(_, t)| !t.mute && (!solo || t.solo)).collect()
}

fn pick_entry(list: &[EntryTransition]) -> Vec<EntryTransition> {
    let solo = list.iter().any(|t| t.solo);
    list.iter().filter(|t| !t.mute && (!solo || t.solo)).cloned().collect()
}

fn collect_motions(m: &StateMachine, out: &mut Vec<Motion>) {
    for s in &m.states {
        if let Some(mo) = &s.motion {
            out.push(mo.clone());
        }
    }
    for c in &m.state_machines {
        collect_motions(c, out);
    }
}

/// The parameters a motion's blend trees read.
fn motion_parameters<'a>(m: &'a Motion, out: &mut Vec<&'a str>) {
    use crate::model::BlendAlgorithm::*;
    let Motion::BlendTree(t) = m else { return };
    let kids: Vec<&Option<Motion>> = match &t.algorithm {
        Simple1D { blend_parameter, children } => {
            out.push(blend_parameter);
            children.iter().map(|c| &c.motion).collect()
        }
        SimpleDirectional2D { blend_parameter, blend_parameter_y, children }
        | FreeformDirectional2D { blend_parameter, blend_parameter_y, children }
        | FreeformCartesian2D { blend_parameter, blend_parameter_y, children } => {
            out.extend([blend_parameter.as_str(), blend_parameter_y]);
            children.iter().map(|c| &c.motion).collect()
        }
        Direct { children, .. } => {
            out.extend(children.iter().map(|c| c.direct_blend_parameter.as_str()));
            children.iter().map(|c| &c.motion).collect()
        }
    };
    for k in kids.into_iter().flatten() {
        motion_parameters(k, out);
    }
}

pub fn clip_ids(m: &Motion, out: &mut Vec<u32>) {
    each_clip(m, &mut |c| out.push(c));
}

/// Calls `f` with each clip a motion plays, in order.
pub fn each_clip(m: &Motion, f: &mut impl FnMut(u32)) {
    use crate::model::BlendAlgorithm::*;
    match m {
        Motion::Clip(c) => f(c.0),
        Motion::BlendTree(t) => match &t.algorithm {
            Simple1D { children, .. } => children.iter().filter_map(|c| c.motion.as_ref()).for_each(|k| each_clip(k, f)),
            SimpleDirectional2D { children, .. } | FreeformDirectional2D { children, .. } | FreeformCartesian2D { children, .. } => {
                children.iter().filter_map(|c| c.motion.as_ref()).for_each(|k| each_clip(k, f))
            }
            Direct { children, .. } => children.iter().filter_map(|c| c.motion.as_ref()).for_each(|k| each_clip(k, f)),
        },
    }
}
