//! `bench ROUNDS`: times wgpu-core's trackers on the same work as `bgpu-core-parity bench`.

use crate::random::Random;
use crate::wgpu_core::{
    resource::{Buffer, Texture, TextureView},
    track::{
        BufferBindGroupState, BufferTracker, BufferUsageScope, DeviceBufferTracker,
        DeviceTextureTracker, TextureTracker, TextureUsageScope, TextureViewBindGroupState,
        TrackerIndex,
    },
};
use std::{hint::black_box, sync::Arc, time::Instant};
use wgt::{BufferUses, TextureSelector, TextureUses};

const BUFFERS: u32 = 10_000;
const TEXTURES: u32 = 1_000;
const DRAWS: u32 = 5_000;

type Scope = (BufferUsageScope, TextureUsageScope);

fn sized(mut s: Scope) -> Scope {
    // As `UsageScope::new_pooled` does with one out of the pool.
    s.0.set_size(BUFFERS as usize);
    s.1.set_size(TEXTURES as usize);
    s.0.set_ordered_uses_mask(BufferUses::INCLUSIVE);
    s.1.set_ordered_uses_mask(TextureUses::INCLUSIVE);
    s
}

fn clear(s: &mut Scope) {
    s.0.clear();
    s.1.clear();
}

pub fn run(rounds: u32) {
    let buffers: Vec<_> = (0..BUFFERS)
        .map(|index| {
            Arc::new(Buffer {
                index,
                label: String::new(),
            })
        })
        .collect();
    let textures: Vec<_> = (0..TEXTURES)
        .map(|index| {
            Arc::new(Texture {
                index,
                label: String::new(),
                dimension: wgt::TextureDimension::D2,
                full_range: TextureSelector {
                    mips: 0..1 + index % 8,
                    layers: 0..1,
                },
            })
        })
        .collect();
    let views: Vec<_> = textures
        .iter()
        .map(|t| {
            Arc::new(TextureView {
                parent: t.clone(),
                selector: t.full_range.clone(),
            })
        })
        .collect();
    let mut r = Random::new(7);
    let states = [
        BufferUses::UNIFORM,
        BufferUses::VERTEX,
        BufferUses::INDEX,
        BufferUses::STORAGE_READ_ONLY,
    ];
    let groups: Vec<_> = (0..DRAWS)
        .map(|_| {
            let mut g = (
                BufferBindGroupState::new(),
                TextureViewBindGroupState::new(),
            );
            for state in states {
                g.0.insert_single(buffers[r.below(BUFFERS) as usize].clone(), state);
            }
            for _ in 0..3 {
                g.1.insert_single(
                    views[r.below(TEXTURES) as usize].clone(),
                    TextureUses::RESOURCE,
                );
            }
            g
        })
        .collect();
    let full = |state| {
        let mut s = sized(Scope::default());
        for b in &buffers {
            s.0.merge_single(b, state).unwrap();
        }
        for t in &textures {
            unsafe {
                s.1.merge_single(t, Some(t.full_range.clone()), TextureUses::RESOURCE)
            }
            .unwrap();
        }
        s
    };
    let (reads, more) = (full(BufferUses::UNIFORM), full(BufferUses::VERTEX));
    let new_tracker = || {
        (
            BufferTracker::new(BufferUses::INCLUSIVE),
            TextureTracker::new(TextureUses::INCLUSIVE),
        )
    };
    let mut device = (
        DeviceBufferTracker::new(BufferUses::INCLUSIVE),
        DeviceTextureTracker::new(TextureUses::INCLUSIVE),
    );
    buffers
        .iter()
        .for_each(|b| device.0.insert_single(b, BufferUses::empty()));
    textures
        .iter()
        .for_each(|t| device.1.insert_single(t, TextureUses::UNINITIALIZED));
    let mut best = [u128::MAX; 4];
    let mut barriers = [0; 4];
    let mut scope = sized(Scope::default());
    for _ in 0..rounds {
        clear(&mut scope);
        scope = sized(scope);
        let t0 = Instant::now();
        scope.0.merge_usage_scope(&reads.0).unwrap();
        scope.1.merge_usage_scope(&reads.1).unwrap();
        let t1 = Instant::now();
        scope.0.merge_usage_scope(&more.0).unwrap();
        scope.1.merge_usage_scope(&more.1).unwrap();
        let t2 = Instant::now();
        black_box(&scope);
        best[0] = best[0].min((t1 - t0).as_nanos());
        best[1] = best[1].min((t2 - t1).as_nanos());

        let mut tracker = new_tracker();
        // Its memory is not what is measured.
        tracker.0.set_size(BUFFERS as usize);
        tracker.1.set_size(TEXTURES as usize);
        for b in buffers.iter().step_by(10) {
            tracker.0.set_single(b, BufferUses::COPY_DST);
        }
        for t in textures.iter().step_by(10) {
            drop(
                tracker
                    .1
                    .set_single(t, t.full_range.clone(), TextureUses::COPY_DST),
            );
        }
        clear(&mut scope);
        scope = sized(scope);
        let t3 = Instant::now();
        for g in &groups {
            unsafe { scope.0.merge_bind_group(&g.0) }.unwrap();
            unsafe { scope.1.merge_bind_group(&g.1) }.unwrap();
        }
        tracker.0.set_from_usage_scope(&scope.0);
        tracker.1.set_from_usage_scope(&scope.1);
        let mut found =
            tracker.0.drain_transitions().count() + tracker.1.drain_transitions().count();
        found += device
            .0
            .set_from_tracker_and_drain_transitions(&tracker.0)
            .count();
        found += device
            .1
            .set_from_tracker_and_drain_transitions(&tracker.1)
            .count();
        best[2] = best[2].min(t3.elapsed().as_nanos());
        barriers[2] = found;

        let mut tracker = new_tracker();
        tracker.0.set_size(BUFFERS as usize);
        tracker.1.set_size(TEXTURES as usize);
        clear(&mut scope);
        scope = sized(scope);
        let t5 = Instant::now();
        let mut found = 0;
        for g in &groups {
            unsafe { scope.0.merge_bind_group(&g.0) }.unwrap();
            unsafe { scope.1.merge_bind_group(&g.1) }.unwrap();
            let used = g.0.used_resources().map(|b| TrackerIndex(b.index));
            tracker
                .0
                .set_and_remove_from_usage_scope_sparse(&mut scope.0, used);
            tracker
                .1
                .set_and_remove_from_usage_scope_sparse(&mut scope.1, &g.1);
            found += tracker.0.drain_transitions().count() + tracker.1.drain_transitions().count();
        }
        best[3] = best[3].min(t5.elapsed().as_nanos());
        barriers[3] = found;
    }
    let names = [
        "merge into an empty scope",
        "merge into a full scope",
        "frame of draws in a pass",
        "as many dispatches",
    ];
    for i in 0..4 {
        println!("{}: {} ns, {}", names[i], best[i], barriers[i]);
    }
}
