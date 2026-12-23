//! `track SEED STEPS`: drives wgpu-core's trackers with random uses, merges and submissions, and prints every barrier
//! and conflict. `bgpu-core-parity track` must print the same.

use crate::random::Random;
use crate::wgpu_core::{
    resource::{Buffer, Texture, TextureView},
    track::{
        BufferBindGroupState, BufferTracker, BufferUsageScope, DeviceBufferTracker,
        DeviceTextureTracker, PendingTransition, ResourceUsageCompatibilityError, TextureTracker,
        TextureUsageScope, TextureViewBindGroupState,
    },
};
use std::{fmt::Write, sync::Arc};
use wgt::{BufferUses, TextureSelector, TextureUses};

const BUFFERS: u32 = 300;
const TEXTURES: u32 = 200;
const SCOPES: u32 = 4;
const TRACKERS: u32 = 3;

struct World {
    r: Random,
    buffers: Vec<Arc<Buffer>>,
    textures: Vec<Arc<Texture>>,
    out: String,
}

fn buffer_use(r: &mut Random) -> BufferUses {
    // Mostly uses that can be together.
    let bit = match r.below(8) {
        0..=5 => [0, 2, 4, 5, 6, 7, 9, 12][r.below(8) as usize],
        _ => r.below(16),
    };
    BufferUses::from_bits_retain(1 << bit)
}

fn texture_use(r: &mut Random) -> TextureUses {
    match r.below(16) {
        0..=8 => TextureUses::from_bits_retain(1 << [2, 4, 6, 8, 10][r.below(5) as usize]),
        9 => TextureUses::RESOURCE | TextureUses::DEPTH_READ | TextureUses::DEPTH_SAMPLED,
        10 => TextureUses::RESOURCE | TextureUses::STENCIL_READ | TextureUses::STENCIL_SAMPLED,
        11 => TextureUses::DEPTH_WRITE | TextureUses::STENCIL_READ,
        12 => TextureUses::STENCIL_WRITE | TextureUses::DEPTH_READ,
        _ => TextureUses::from_bits_retain(1 << r.below(14)),
    }
}

/// Mostly all of the texture.
fn selector(r: &mut Random, t: &Texture) -> TextureSelector {
    let full = &t.full_range;
    if r.below(5) < 2 {
        return full.clone();
    }
    let mip = r.below(full.mips.end);
    let mips = mip..mip + 1 + r.below(full.mips.end - mip);
    let layer = r.below(full.layers.end);
    let layers = layer..layer + 1 + r.below(full.layers.end - layer);
    TextureSelector { mips, layers }
}

impl World {
    fn conflict(&mut self, e: Result<(), ResourceUsageCompatibilityError>) {
        if let Err(e) = e {
            writeln!(self.out, "conflict: {e}").unwrap();
        }
    }

    fn buffer_barriers(&mut self, list: impl IntoIterator<Item = PendingTransition<BufferUses>>) {
        for b in list {
            let (from, to) = (b.usage.from.bits(), b.usage.to.bits());
            writeln!(self.out, "buffer {} {from}>{to}", b.id).unwrap();
        }
    }

    fn texture_barriers(&mut self, list: impl IntoIterator<Item = PendingTransition<TextureUses>>) {
        for b in list {
            let (from, to) = (b.usage.from.bits(), b.usage.to.bits());
            let s = b.selector;
            let (m, l) = (s.mips, s.layers);
            writeln!(self.out, "texture {} {m:?} {l:?} {from}>{to}", b.id).unwrap();
        }
    }

    fn buffer(&mut self) -> Arc<Buffer> {
        self.buffers[self.r.below(BUFFERS) as usize].clone()
    }

    fn texture(&mut self) -> Arc<Texture> {
        // A few are used more than the rest, so that they get split.
        let n = if self.r.one_in(2) { 12 } else { TEXTURES };
        self.textures[self.r.below(n) as usize].clone()
    }
}

fn new_scope(ordered: (BufferUses, TextureUses)) -> (BufferUsageScope, TextureUsageScope) {
    let mut s = (BufferUsageScope::default(), TextureUsageScope::default());
    s.0.set_ordered_uses_mask(ordered.0);
    s.1.set_ordered_uses_mask(ordered.1);
    s.0.set_size(BUFFERS as usize);
    s.1.set_size(TEXTURES as usize);
    s
}

pub fn run(seed: u64, steps: u32) -> String {
    let mut r = Random::new(seed);
    let buffers = (0..BUFFERS)
        .map(|index| {
            Arc::new(Buffer {
                index,
                label: format!("b{index}"),
            })
        })
        .collect();
    let textures = (0..TEXTURES)
        .map(|index| {
            let most = if r.one_in(4) { 16 } else { 4 };
            let mips = 1 + r.below(most);
            let most = if r.one_in(3) { 9 } else { 2 };
            let layers = 1 + r.below(most);
            Arc::new(Texture {
                index,
                label: format!("t{index}"),
                dimension: wgt::TextureDimension::D2,
                full_range: TextureSelector {
                    mips: 0..mips,
                    layers: 0..layers,
                },
            })
        })
        .collect();
    let mut w = World {
        r,
        buffers,
        textures,
        out: String::new(),
    };
    // As `Adapter::get_ordered_buffer_usages` may answer.
    let ordered = if seed.is_multiple_of(2) {
        (
            BufferUses::INCLUSIVE | BufferUses::MAP_WRITE,
            TextureUses::INCLUSIVE
                | TextureUses::COLOR_TARGET
                | TextureUses::DEPTH_WRITE
                | TextureUses::STENCIL_WRITE,
        )
    } else {
        (BufferUses::INCLUSIVE, TextureUses::INCLUSIVE)
    };
    let mut scopes: Vec<_> = (0..SCOPES).map(|_| new_scope(ordered)).collect();
    let mut trackers: Vec<_> = (0..TRACKERS)
        .map(|_| {
            (
                BufferTracker::new(ordered.0),
                TextureTracker::new(ordered.1),
            )
        })
        .collect();
    let mut device = (
        DeviceBufferTracker::new(ordered.0),
        DeviceTextureTracker::new(ordered.1),
    );
    for b in &w.buffers {
        device.0.insert_single(b, BufferUses::empty());
    }
    for t in &w.textures {
        device.1.insert_single(t, TextureUses::UNINITIALIZED);
    }
    for step in 0..steps {
        let op = w.r.below(20);
        writeln!(w.out, "{step}: {op}").unwrap();
        let s = w.r.below(SCOPES) as usize;
        let t = w.r.below(TRACKERS) as usize;
        match op {
            0..=2 => {
                for _ in 0..w.r.below(6) {
                    let b = w.buffer();
                    let state = buffer_use(&mut w.r);
                    let e = scopes[s].0.merge_single(&b, state);
                    w.conflict(e);
                }
            }
            3..=5 => {
                for _ in 0..w.r.below(6) {
                    let tex = w.texture();
                    let part = selector(&mut w.r, &tex);
                    let state = texture_use(&mut w.r);
                    let e = unsafe { scopes[s].1.merge_single(&tex, Some(part), state) };
                    w.conflict(e);
                }
            }
            6 => {
                // Many at once, for whole words.
                let state = buffer_use(&mut w.r);
                let from = w.r.below(BUFFERS);
                let to = from + w.r.below(BUFFERS - from + 1);
                for i in from..to {
                    let b = w.buffers[i as usize].clone();
                    let e = scopes[s].0.merge_single(&b, state);
                    w.conflict(e);
                }
                let state = texture_use(&mut w.r);
                let from = w.r.below(TEXTURES);
                let to = from + w.r.below(TEXTURES - from + 1);
                for i in from..to {
                    let tex = w.textures[i as usize].clone();
                    let e = unsafe { scopes[s].1.merge_single(&tex, None, state) };
                    w.conflict(e);
                }
            }
            7 | 8 => {
                let other = (s + 1 + w.r.below(SCOPES - 1) as usize) % SCOPES as usize;
                let from = std::mem::replace(&mut scopes[other], new_scope(ordered));
                let e = scopes[s].0.merge_usage_scope(&from.0);
                w.conflict(e);
                let e = scopes[s].1.merge_usage_scope(&from.1);
                w.conflict(e);
                scopes[other] = from;
            }
            9 => {
                let b = w.buffer();
                let state = buffer_use(&mut w.r);
                let made = trackers[t].0.set_single(&b, state);
                w.buffer_barriers(made);
                let tex = w.texture();
                let part = selector(&mut w.r, &tex);
                let state = texture_use(&mut w.r);
                let made: Vec<_> = trackers[t].1.set_single(&tex, part, state).collect();
                w.texture_barriers(made);
            }
            10 | 11 => {
                trackers[t].0.set_from_usage_scope(&scopes[s].0);
                w.buffer_barriers(trackers[t].0.drain_transitions());
                trackers[t].1.set_from_usage_scope(&scopes[s].1);
                w.texture_barriers(trackers[t].1.drain_transitions());
            }
            12 | 13 => {
                let other = (t + 1 + w.r.below(TRACKERS - 1) as usize) % TRACKERS as usize;
                let new = (
                    BufferTracker::new(ordered.0),
                    TextureTracker::new(ordered.1),
                );
                let from = std::mem::replace(&mut trackers[other], new);
                trackers[t].0.set_from_tracker(&from.0);
                w.buffer_barriers(trackers[t].0.drain_transitions());
                trackers[t].1.set_from_tracker(&from.1);
                w.texture_barriers(trackers[t].1.drain_transitions());
                trackers[other] = from;
            }
            14 | 15 => {
                let mut group = (
                    BufferBindGroupState::new(),
                    TextureViewBindGroupState::new(),
                );
                for _ in 0..w.r.below(20) {
                    let b = w.buffer();
                    group.0.insert_single(b, BufferUses::UNIFORM);
                    let tex = w.texture();
                    let selector = selector(&mut w.r, &tex);
                    let view = Arc::new(TextureView {
                        parent: tex,
                        selector,
                    });
                    group.1.insert_single(view, TextureUses::RESOURCE);
                }
                let e = unsafe { scopes[s].0.merge_bind_group(&group.0) };
                w.conflict(e);
                let e = unsafe { scopes[s].1.merge_bind_group(&group.1) };
                w.conflict(e);
                let used: Vec<_> = group.0.used_resources().map(|b| b.index).collect();
                let used = used.into_iter().map(crate::wgpu_core::track::TrackerIndex);
                trackers[t]
                    .0
                    .set_and_remove_from_usage_scope_sparse(&mut scopes[s].0, used);
                w.buffer_barriers(trackers[t].0.drain_transitions());
                trackers[t]
                    .1
                    .set_and_remove_from_usage_scope_sparse(&mut scopes[s].1, &group.1);
                w.texture_barriers(trackers[t].1.drain_transitions());
            }
            16 => {
                let made: Vec<_> = device
                    .0
                    .set_from_tracker_and_drain_transitions(&trackers[t].0)
                    .collect();
                w.buffer_barriers(made);
                let made: Vec<_> = device
                    .1
                    .set_from_tracker_and_drain_transitions(&trackers[t].1)
                    .collect();
                w.texture_barriers(made);
                trackers[t] = (
                    BufferTracker::new(ordered.0),
                    TextureTracker::new(ordered.1),
                );
            }
            17 => {
                let made: Vec<_> = device
                    .1
                    .set_from_usage_scope_and_drain_transitions(&scopes[s].1)
                    .collect();
                w.texture_barriers(made);
                let b = w.buffer();
                let state = buffer_use(&mut w.r);
                let made = device.0.set_single(&b, state);
                w.buffer_barriers(made);
                let tex = w.texture();
                let part = selector(&mut w.r, &tex);
                let state = texture_use(&mut w.r);
                let made: Vec<_> = device.1.set_single(&tex, part, state).collect();
                w.texture_barriers(made);
            }
            18 => {
                scopes[s].0.clear();
                scopes[s].1.clear();
                scopes[s].0.set_size(BUFFERS as usize);
                scopes[s].1.set_size(TEXTURES as usize);
            }
            _ => {
                let b = w.buffer();
                let state = buffer_use(&mut w.r);
                scopes[s].0.remove_usage(&b, state);
                let tex = w.texture();
                let has = (trackers[t].0.contains(&b), trackers[t].1.contains(&tex));
                let empty = scopes[s].1.is_empty();
                let list: Vec<_> = trackers[t].0.used_resources().map(|b| b.index).collect();
                writeln!(w.out, "{} {} {empty} {list:?}", has.0, has.1).unwrap();
                let list: Vec<_> = trackers[t].1.used_resources().map(|t| t.index).collect();
                writeln!(w.out, "{list:?}").unwrap();
                // As a new texture in the place of an old one.
                device.1.insert_single(&tex, TextureUses::UNINITIALIZED);
                device.0.insert_single(&b, BufferUses::empty());
            }
        }
    }
    w.out
}
