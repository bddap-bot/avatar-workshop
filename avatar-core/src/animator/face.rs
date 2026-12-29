//! The descriptor's lip sync and eyelids, which VRChat applies over the animator's output unless a
//! tracking-control behaviour has handed the mouth or the eyes to animation.

use glam::Quat;

use crate::model::{ClipIndex, Descriptor, EyeRotations, Eyelids, LipSync, NodeIndex, Quat as ModelQuat};

use super::motion::{Target, Targets};
use crate::model::{Axis, Binding, Clip};

enum Lips {
    None,
    /// The shapes of each viseme in VRChat's order, with their weights; several visemes may share a shape.
    Visemes(Vec<Vec<(u32, f32)>>),
    JawShape(u32),
    JawBone { rotation: [u32; 4], closed: Quat, open: Quat },
}

struct Lid {
    rotation: [u32; 4],
    rest: Quat,
    closed: Quat,
    up: Quat,
    down: Quat,
}

enum Lids {
    None,
    Shapes([Vec<(u32, f32)>; 5]),
    Bones(Vec<Lid>),
}

pub struct Face {
    lips: Lips,
    lids: Lids,
}

fn quat(q: ModelQuat) -> Quat {
    Quat::from_xyzw(q[0], q[1], q[2], q[3])
}

fn rotation(targets: &mut Targets, node: NodeIndex) -> [u32; 4] {
    [Axis::X, Axis::Y, Axis::Z, Axis::W].map(|a| targets.id(Target::Rotation(node.0, a)))
}

fn write(out: &mut [f32], ids: [u32; 4], q: Quat) {
    for (i, v) in ids.into_iter().zip([q.x, q.y, q.z, q.w]) {
        out[i as usize] = v;
    }
}

impl Face {
    pub fn new(d: &Descriptor, clips: &[Clip], targets: &mut Targets) -> Face {
        let shape = |targets: &mut Targets, mesh: NodeIndex, name: &str| targets.id(Target::BlendShape(mesh.0, name.to_string()));
        let pose = |targets: &mut Targets, index: &Option<ClipIndex>| {
            index.and_then(|i| clips.get(i.0 as usize)).into_iter().flat_map(|c| &c.curves)
                .filter_map(|c| {
                    let Binding::BlendShape { node, name } = &c.binding else { return None };
                    Some((shape(targets, *node, name), c.curve.evaluate(0.0)))
                }).collect::<Vec<_>>()
        };
        let lips = match &d.lip_sync {
            LipSync::VisemeBlendShape { mesh, visemes: v } => Lips::Visemes(
                [&v.sil, &v.pp, &v.ff, &v.th, &v.dd, &v.kk, &v.ch, &v.ss, &v.nn, &v.rr, &v.aa, &v.e, &v.ih, &v.oh, &v.ou]
                    .into_iter()
                    .map(|n| if n.is_empty() { vec![] } else { vec![(shape(targets, *mesh, n), 100.0)] })
                    .collect(),
            ),
            LipSync::Expressions { visemes } => Lips::Visemes(visemes.iter().map(|v| pose(targets, v)).collect()),
            LipSync::JawFlapBlendShape { mesh, blend_shape } => Lips::JawShape(shape(targets, *mesh, blend_shape)),
            LipSync::JawFlapBone { bone, closed, open } => {
                Lips::JawBone { rotation: rotation(targets, *bone), closed: quat(*closed), open: quat(*open) }
            }
            LipSync::Default {} | LipSync::VisemeParameterOnly {} => Lips::None,
        };
        let lids = match &d.eyes.eyelids {
            Eyelids::None {} => Lids::None,
            Eyelids::BlendShapes { mesh, blink, looking_up, looking_down } => {
                let mut named = |n: &Option<String>| n.iter().filter(|n| !n.is_empty())
                    .map(|n| (shape(targets, *mesh, n), 100.0)).collect();
                Lids::Shapes([named(blink), named(looking_up), named(looking_down), vec![], vec![]])
            }
            Eyelids::Expressions { blink, up, down, left, right } => {
                Lids::Shapes([blink, up, down, left, right].map(|index| pose(targets, index)))
            }
            Eyelids::Bones { left_upper, right_upper, left_lower, right_lower, default, closed, looking_up, looking_down } => {
                let side = |r: &EyeRotations, left: bool| quat(if left { r.left } else { r.right });
                let lids = [(left_upper, true, true), (right_upper, true, false), (left_lower, false, true), (right_lower, false, false)];
                Lids::Bones(
                    lids.into_iter()
                        .filter_map(|(node, upper, left)| {
                            let pick = |r: &crate::model::EyelidRotations| side(if upper { &r.upper } else { &r.lower }, left);
                            Some(Lid {
                                rotation: rotation(targets, (*node)?),
                                rest: pick(default),
                                closed: pick(closed),
                                up: pick(looking_up),
                                down: pick(looking_down),
                            })
                        })
                        .collect(),
                )
            }
        };
        Face { lips, lids }
    }

    /// The blend shapes lip sync and the eyelids write.
    pub fn shapes(&self) -> (Vec<u32>, Vec<u32>) {
        let mouth = match &self.lips {
            Lips::Visemes(poses) => poses.iter().flatten().map(|&(id, _)| id).collect(),
            Lips::JawShape(t) => vec![*t],
            Lips::None | Lips::JawBone { .. } => vec![],
        };
        let lids = match &self.lids {
            Lids::Shapes(poses) => poses.iter().flatten().map(|&(id, _)| id).collect(),
            Lids::None | Lids::Bones(_) => vec![],
        };
        (mouth, lids)
    }

    /// Shapes the mouth for a viseme index, 0 being silence.
    pub fn speak(&self, viseme: usize, out: &mut [f32]) {
        match &self.lips {
            Lips::None => {}
            Lips::Visemes(poses) => {
                for &(id, _) in poses.iter().flatten() {
                    out[id as usize] = 0.0;
                }
                for &(id, value) in poses.get(viseme).into_iter().flatten() {
                    out[id as usize] += value;
                }
            }
            Lips::JawShape(t) => out[*t as usize] = if viseme == 0 { 0.0 } else { 100.0 },
            Lips::JawBone { rotation, closed, open } => write(out, *rotation, if viseme == 0 { *closed } else { *open }),
        }
    }

    pub fn look(&self, blink: f32, look_x: f32, look_y: f32, out: &mut [f32]) {
        match &self.lids {
            Lids::None => {}
            Lids::Shapes(poses) => {
                // Several poses may contribute to the same shape.
                for &(id, _) in poses.iter().flatten() {
                    out[id as usize] = 0.0;
                }
                for (pose, weight) in poses.iter().zip([blink, look_y, -look_y, look_x, -look_x]) {
                    for &(id, value) in pose {
                        out[id as usize] += value * weight.clamp(0.0, 1.0);
                    }
                }
            }
            Lids::Bones(lids) => {
                for l in lids {
                    let toward = if look_y < 0.0 { l.down } else { l.up };
                    write(out, l.rotation, l.rest.slerp(toward, look_y.abs().min(1.0)).slerp(l.closed, blink.clamp(0.0, 1.0)));
                }
            }
        }
    }
}
