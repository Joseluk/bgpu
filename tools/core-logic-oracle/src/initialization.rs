//! `init SEED STEPS`: drives wgpu-core's initialization trackers with random reads, writes and discards, and prints
//! what each one says. `bgpu-core-parity init` must print the same.

use crate::random::Random;
use crate::wgpu_core::{
    init_tracker::{
        BufferInitTracker, MemoryInitKind, TextureInitRange, TextureInitTracker,
        TextureInitTrackerAction,
    },
    resource::Texture,
};
use std::{fmt::Write, ops::Range, sync::Arc};

fn range(r: &mut Random, size: u32) -> Range<u32> {
    let (a, b) = (r.below(size + 1), r.below(size + 1));
    a.min(b)..a.max(b)
}

fn wide(r: Range<u32>) -> Range<u64> {
    u64::from(r.start)..u64::from(r.end)
}

pub fn run(seed: u64, steps: u32) -> String {
    let mut r = Random::new(seed);
    let mut out = String::new();
    let mut size = 1 + r.below(200);
    let mut buffer = BufferInitTracker::new(u64::from(size));
    let (mut mips, mut layers) = (0, 0);
    let mut texture = TextureInitTracker::new(0, 0);
    for step in 0..steps {
        if step % 40 == 0 {
            size = 1 + r.below(200);
            buffer = BufferInitTracker::new(u64::from(size));
            mips = 1 + r.below(16);
            let most = if r.one_in(3) { 200 } else { 5 };
            layers = 1 + r.below(most);
            texture = TextureInitTracker::new(mips, layers);
        }
        let query = range(&mut r, size);
        writeln!(out, "{step}: {:?}", buffer.check(wide(query.clone()))).unwrap();
        let list: Vec<_> = buffer.uninitialized(wide(query)).collect();
        writeln!(out, "{list:?}").unwrap();
        if r.one_in(2) {
            // Sometimes less, so that there are many ranges.
            let mut query = range(&mut r, size);
            if r.below(4) > 0 {
                query.end = query.end.min(query.start + 8);
            }
            let list: Vec<_> = buffer.drain(wide(query)).collect();
            writeln!(out, "{list:?}").unwrap();
        }
        let query = TextureInitRange {
            mip_range: range(&mut r, mips),
            layer_range: range(&mut r, layers),
        };
        let action = TextureInitTrackerAction {
            texture: Arc::new(Texture {
                index: 0,
                label: String::new(),
                dimension: wgt::TextureDimension::D2,
                full_range: wgt::TextureSelector {
                    mips: 0..mips,
                    layers: 0..layers,
                },
            }),
            range: query,
            kind: MemoryInitKind::NeedsInitializedMemory,
        };
        let found = texture
            .check_action(&action)
            .map(|a| (a.range.mip_range, a.range.layer_range));
        writeln!(out, "{found:?}").unwrap();
        for mip in action.range.mip_range.clone() {
            if r.one_in(3) {
                let mut part = action.range.layer_range.clone();
                if r.one_in(2) {
                    part.end = part.end.min(part.start + 5);
                }
                let list: Vec<_> = texture.mips[mip as usize].drain(part).collect();
                writeln!(out, "{mip} {list:?}").unwrap();
            }
        }
        for _ in 0..r.below(5) {
            let mip = r.below(mips);
            let layer = r.below(layers);
            texture.discard(mip, layer);
        }
    }
    out
}
