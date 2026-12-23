//! The smaller items: alignment, defaults and one-line accessors.

use crate::{line, Out};
use wgpu_types::*;

pub fn print(out: &mut Out) {
    for alignment in [1u64, 2, 4, 8, 256] {
        for value in [0u64, 1, 3, 4, 5, 255, 256, 257, 1 << 40] {
            line!(
                out,
                "O {} {}",
                math::align_to(value, alignment),
                math::align_to(value as u32, alignment as u32)
            );
        }
    }
    let dynamic = BindingType::Buffer {
        ty: BufferBindingType::default(),
        has_dynamic_offset: true,
        min_binding_size: None,
    };
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    line!(
        out,
        "O binding {} {} {:?}",
        dynamic.has_dynamic_offset(),
        sampler.has_dynamic_offset(),
        BufferBindingType::default()
    );
    let transfer = ExternalTextureTransferFunction::default();
    line!(
        out,
        "O transfer {:?}",
        [transfer.a, transfer.b, transfer.g, transfer.k].map(f32::to_bits)
    );
    for format in [
        ExternalTextureFormat::Rgba,
        ExternalTextureFormat::Nv12,
        ExternalTextureFormat::Yu12,
    ] {
        let descriptor = ExternalTextureDescriptor {
            label: (),
            width: 1,
            height: 1,
            format,
            yuv_conversion_matrix: [0.0; 16],
            gamut_conversion_matrix: [0.0; 9],
            src_transfer_function: transfer,
            dst_transfer_function: transfer,
            sample_transform: [0.0; 6],
            load_transform: [0.0; 6],
        };
        line!(out, "O planes {}", descriptor.num_planes());
    }
    let wait = PollType::<u64>::wait_indefinitely();
    let poll = PollType::<u64>::Poll;
    line!(
        out,
        "O poll {} {} {}",
        wait.is_wait(),
        poll.is_wait(),
        wait.map_index(|i| i).is_wait()
    );
    let experimental = [
        ExperimentalFeatures::disabled(),
        ExperimentalFeatures::default(),
    ];
    let enabled = unsafe { ExperimentalFeatures::enabled() };
    line!(
        out,
        "O experimental {} {} {}",
        experimental[0].is_enabled(),
        experimental[1].is_enabled(),
        enabled.is_enabled()
    );
    let copy = TexelCopyBufferLayout::default();
    line!(
        out,
        "O layout {} {:?} {:?}",
        copy.offset,
        copy.bytes_per_row,
        copy.rows_per_image
    );
    let noop = NoopBackendOptions::default();
    line!(
        out,
        "O noop {} {} {}",
        noop.enable,
        noop.limits.is_none(),
        NoopBackendOptions::enabled().enable
    );
    let fence = [GlFenceBehavior::Normal, GlFenceBehavior::AutoFinish];
    for f in fence {
        line!(out, "O fence {} {}", f.is_normal(), f.is_auto_finish());
    }
    line!(
        out,
        "O defaults {:?} {:?} {:?} {:?} {:?}",
        MemoryHints::default(),
        PowerPreference::default(),
        FeatureLevel::default(),
        RayTracingInvocationReorderMode::default(),
        Trace::default()
    );
    line!(
        out,
        "O defaults {:?} {:?} {:?} {:?}",
        TextureDataOrder::default(),
        TextureViewDimension::default(),
        TextureAspect::default(),
        TextureSampleType::default()
    );
}
