//! The core's reference run of a model under a recording's script ([`avatar_core::replay`]). It writes, per frame,
//! every PhysBone tip, and as change logs the animator's parameters and states and the frame output.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use avatar_core::evaluate::Output;
use avatar_core::physbones::{Nodes, Transform};
use avatar_core::replay::Replay;
use avatar_core::Avatar;

use super::{paths, text, tips};

#[derive(Default, PartialEq, Eq, Debug)]
pub struct Run {
    pub tips: String,
    pub parameters: String,
    pub states: String,
    pub output: String,
}

fn log(out: &mut String, last: &mut BTreeMap<String, String>, frame: usize, key: String, value: String) {
    if last.get(&key) != Some(&value) {
        writeln!(out, "{frame}\t{key}\t{value}").unwrap();
        last.insert(key, value);
    }
}

fn pose(t: &Transform) -> String {
    let (p, q, s) = (t.translation, t.rotation, t.scale);
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, s.x, s.y, s.z].iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join(",")
}

fn output(out: &Output, frame: usize, file: &mut String, last: &mut BTreeMap<String, String>) {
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

/// `avatar` under the script of the recording in `dir`.
pub fn replay(avatar: &Avatar, dir: &Path) -> Replay {
    Replay::new(avatar, |name| {
        let path = dir.join(name);
        if path.exists() || path.with_extension("tsv.gz").exists() {
            Ok(text(&path))
        } else {
            Err(format!("the recording holds no {name}"))
        }
    })
    .unwrap()
}

/// Runs `avatar` under the script in `dir` for at most `frames` frames.
pub fn run(avatar: &Avatar, dir: &Path, frames: Option<usize>) -> Run {
    let nodes = Nodes::read(avatar).unwrap();
    let names = paths(avatar, &nodes);
    let mut replay = replay(avatar, dir);
    let mut run = Run::default();
    let (mut params, mut states, mut outputs) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for _ in 0..frames.unwrap_or(usize::MAX) {
        let Some((f, ev)) = replay.step().unwrap() else { break };
        for (tip, p) in tips(avatar, &nodes, &names, ev, ev.output()) {
            writeln!(run.tips, "{f}\t{tip}\t{:?}\t{:?}\t{:?}", p.x, p.y, p.z).unwrap();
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
    run
}

impl Run {
    pub fn write(&self, out: &Path) {
        std::fs::create_dir_all(out).unwrap();
        for (file, s) in [("tips.tsv", &self.tips), ("params.tsv", &self.parameters), ("states.tsv", &self.states), ("output.tsv", &self.output)] {
            std::fs::write(out.join(file), s).unwrap();
        }
    }
}
