//! The core's reference run of a model under a recording's script ([`avatar_core::replay`]). It writes, per frame,
//! every PhysBone tip, and as change logs the animator's parameters and states and the frame output.

use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::path::Path;

use avatar_core::evaluate::{Evaluator, Output};
use avatar_core::physbones::{Nodes, Transform};
use avatar_core::replay::Replay;
use avatar_core::Avatar;

use super::{paths, point, text, tips};

/// The run's four logs, each in `W`: a long recording's run writes gigabytes.
#[derive(Default, PartialEq, Eq, Debug)]
pub struct Run<W = String> {
    pub tips: W,
    pub parameters: W,
    pub states: W,
    pub output: W,
    /// What each frame fed the core, for a runtime to feed its own the same: a `stand` line first, then per frame
    /// `set name value builtin`, `head pose` and `pose node pose` lines and a `frame dt animator_dt root` line, each
    /// value the hex of its f32 bits.
    pub script: W,
}

fn log(out: &mut impl Write, last: &mut BTreeMap<String, String>, frame: usize, key: String, value: String) {
    if last.get(&key) != Some(&value) {
        writeln!(out, "{frame}\t{key}\t{value}").unwrap();
        last.insert(key, value);
    }
}

fn pose(t: &Transform) -> String {
    let (p, q, s) = (t.translation, t.rotation, t.scale);
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, s.x, s.y, s.z].iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(",")
}

fn bits(t: &Transform) -> String {
    let (p, q, s) = (t.translation, t.rotation, t.scale);
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, s.x, s.y, s.z].iter().map(|v| format!("{:08x}", v.to_bits())).collect::<Vec<_>>().join(",")
}

fn output(out: &Output, frame: usize, file: &mut impl Write, last: &mut BTreeMap<String, String>) {
    for (n, t) in out.locals.iter().enumerate() {
        log(file, last, frame, format!("local:{n}"), pose(t));
    }
    for (n, a) in out.active.iter().enumerate() {
        log(file, last, frame, format!("active:{n}"), (*a as u8).to_string());
    }
    for (r, e) in out.renderers.iter().enumerate() {
        log(file, last, frame, format!("enabled:{r}"), (*e as u8).to_string());
    }
    for (n, s, v) in &out.blendshapes {
        log(file, last, frame, format!("shape:{n}:{s}"), format!("{v:?}"));
    }
    for (n, p, v) in &out.materials {
        log(file, last, frame, format!("mat:{n}:{p}"), format!("{v:?}"));
    }
    for (n, s, m) in &out.slots {
        log(file, last, frame, format!("slot:{n}:{s}"), m.to_string());
    }
}

/// `avatar` under the script of the recording in `dir`, played on a new evaluator.
pub fn replay(avatar: &Avatar, dir: &Path) -> (Replay, Evaluator) {
    let mut evaluator = Evaluator::new(avatar).unwrap();
    let replay = Replay::new(avatar, &mut evaluator, |name| {
        let path = dir.join(name);
        if path.exists() || path.with_extension("tsv.gz").exists() {
            Ok(text(&path))
        } else {
            Err(format!("the recording holds no {name}"))
        }
    })
    .unwrap();
    (replay, evaluator)
}

/// Runs `avatar` under the script in `dir` for at most `frames` frames.
pub fn run(avatar: &Avatar, dir: &Path, frames: Option<usize>) -> Run {
    let mut run = Run::<Vec<u8>>::default();
    record(avatar, dir, frames, &mut run);
    let text = |log: Vec<u8>| String::from_utf8(log).unwrap();
    Run { tips: text(run.tips), parameters: text(run.parameters), states: text(run.states), output: text(run.output), script: text(run.script) }
}

/// Runs as [`run`] does, writing the logs to `tips.tsv`, `params.tsv`, `states.tsv`, `output.tsv` and `script.tsv` in
/// `out`; the frames it ran.
pub fn write(avatar: &Avatar, dir: &Path, frames: Option<usize>, out: &Path) -> usize {
    std::fs::create_dir_all(out).unwrap();
    let file = |name: &str| BufWriter::new(std::fs::File::create(out.join(name)).unwrap());
    let mut run = Run { tips: file("tips.tsv"), parameters: file("params.tsv"), states: file("states.tsv"), output: file("output.tsv"), script: file("script.tsv") };
    let ran = record(avatar, dir, frames, &mut run);
    for log in [&mut run.tips, &mut run.parameters, &mut run.states, &mut run.output, &mut run.script] {
        log.flush().unwrap();
    }
    ran
}

fn record(avatar: &Avatar, dir: &Path, frames: Option<usize>, run: &mut Run<impl Write>) -> usize {
    let nodes = Nodes::read(avatar).unwrap();
    let names = paths(avatar, &nodes);
    let (mut replay, mut evaluator) = replay(avatar, dir);
    let (mut params, mut states, mut outputs) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let (mut ran, mut found) = (0, None);
    writeln!(run.script, "0\tstand\t{}", replay.standing()).unwrap();
    for _ in 0..frames.unwrap_or(usize::MAX) {
        let Some(f) = replay.step(&mut evaluator).unwrap() else { break };
        let fed = replay.fed();
        for (name, value, builtin) in &fed.set {
            writeln!(run.script, "{f}\tset\t{name}\t{:08x}\t{}", value.to_bits(), *builtin as u8).unwrap();
        }
        if let Some(h) = &fed.head {
            writeln!(run.script, "{f}\thead\t{}", bits(h)).unwrap();
        }
        for (n, p) in &fed.poses {
            writeln!(run.script, "{f}\tpose\t{n}\t{}", bits(p)).unwrap();
        }
        writeln!(run.script, "{f}\tframe\t{:08x}\t{:08x}\t{}", fed.dt.to_bits(), fed.animator_dt.to_bits(), bits(&fed.root)).unwrap();
        let ev = &evaluator;
        ran += 1;
        for tip in found.get_or_insert_with(|| tips(avatar, &nodes, &names, ev)).iter() {
            let p = point(ev.output(), tip);
            writeln!(run.tips, "{f}\t{}\t{:?}\t{:?}\t{:?}", tip.name, p.x, p.y, p.z).unwrap();
        }
        for p in ev.animator().parameters() {
            log(&mut run.parameters, &mut params, f, p.name.clone(), format!("{:?}", p.value));
        }
        for s in ev.animator().states() {
            let at = match &s.next {
                Some(n) => format!("{} -> {n}", s.current),
                None => s.current.clone(),
            };
            log(&mut run.states, &mut states, f, format!("{}:{}:{}", s.playable, s.layer, s.name), at);
        }
        output(ev.output(), f, &mut run.output, &mut outputs);
    }
    ran
}
