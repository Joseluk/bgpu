//! Every set of flags and every feature.

use crate::{line, Out};
use wgpu_types::*;

/// Texts to read back as flags. Hex is left to the names that every set has.
fn inputs(names: &[&str]) -> Vec<String> {
    let mut list: Vec<String> = [
        "",
        "   ",
        "bogus",
        "|",
        "0x",
        "0x1",
        " 0x3 | 0x4 ",
        "0x+2",
        "0xg",
    ]
    .map(String::from)
    .to_vec();
    for name in names {
        list.push(name.to_string());
        list.push(format!("  {name}  |{} ", names[0]));
        list.push(format!("{name}|"));
        list.push(name.to_lowercase());
    }
    list.push(names.join(" | "));
    list
}

macro_rules! flag_set {
    ($out:expr, $ty:ty, $width:expr) => {{
        let tag = stringify!($ty);
        let text = |v: &$ty| {
            let mut s = String::new();
            bitflags::parser::to_writer(v, &mut s).unwrap();
            s
        };
        let mut names = Vec::new();
        for flag in <$ty as bitflags::Flags>::FLAGS {
            line!($out, "B {tag} {}={}", flag.name(), flag.value().bits());
            names.push(flag.name());
        }
        let all = <$ty>::all().bits();
        line!($out, "B {tag} all={all}");
        let mut values = vec![0, all];
        for k in 0..$width {
            values.push(1 << k);
            values.push(all ^ (1 << k));
        }
        for v in values {
            let flags = <$ty>::from_bits_retain(v);
            line!($out, "B {tag} text {v}={}", text(&flags));
        }
        for input in inputs(&names) {
            let parsed = bitflags::parser::from_str::<$ty>(&input)
                .ok()
                .map(|f| f.bits());
            line!($out, "B {tag} parse [{input}]={parsed:?}");
        }
        for name in names.iter().chain(&["bogus", ""]) {
            let found = <$ty>::from_name(name).map(|f| f.bits());
            line!($out, "B {tag} named [{name}]={found:?}");
        }
    }};
}

fn stages(bits: u64) -> ShaderStages {
    ShaderStages::from_bits_retain(ShaderStagesBits([bits as u32, (bits >> 32) as u32]))
}

fn stage_bits(s: ShaderStages) -> u64 {
    u64::from(s.features_webgpu.bits()) | u64::from(s.features_wgpu.bits()) << 32
}

fn usages(bits: u64) -> BufferUsages {
    BufferUsages::from_bits_retain(BufferUsagesBits([bits as u32, (bits >> 32) as u32]))
}

fn usage_bits(u: BufferUsages) -> u64 {
    u64::from(u.buffer_usages_webgpu.bits()) | u64::from(u.buffer_usages_wgpu.bits()) << 32
}

macro_rules! wide_flag_set {
    ($out:expr, $tag:literal, $ty:ty, $from:ident, $bits:ident) => {{
        use bitflags::Flags;
        let tag = $tag;
        for flag in <$ty as Flags>::FLAGS {
            line!($out, "B {tag} {}={}", flag.name(), $bits(*flag.value()));
        }
        let all = $bits(<$ty>::all());
        line!($out, "B {tag} all={all}");
        let mut values = vec![0, all];
        for k in 0..40 {
            values.push(1u64 << k);
            values.push(all ^ (1u64 << k));
        }
        for v in values {
            line!($out, "B {tag} text {v}={}", $from(v));
        }
        for flag in <$ty as Flags>::FLAGS {
            let found = <$ty>::from_name(flag.name()).map($bits);
            line!($out, "B {tag} named [{}]={found:?}", flag.name());
        }
    }};
}

fn feature_line(f: Features) -> String {
    format!("{}[{f}]", crate::formats::features(&f))
}

fn features(out: &mut Out) {
    let named: Vec<(&str, Features)> = Features::all().iter_names().collect();
    line!(out, "E count={}", named.len());
    let mut candidates: Vec<String> = vec![
        "".into(),
        "bogus".into(),
        "wgpu-".into(),
        "shader-primitive-index".into(),
        "wgpu-shader-primitive-index".into(),
    ];
    for &(name, f) in &named {
        let webgpu = f.as_str();
        line!(
            out,
            "E {name}={} as_str={webgpu:?}",
            crate::formats::features(&f)
        );
        let webgpu = webgpu.unwrap();
        candidates.push(webgpu.to_string());
        candidates.push(webgpu.to_uppercase());
        candidates.push(name.to_string());
        candidates.push(match webgpu.strip_prefix("wgpu-") {
            Some(bare) => bare.to_string(),
            None => format!("wgpu-{webgpu}"),
        });
    }
    for c in &candidates {
        let parsed = c
            .parse::<Features>()
            .ok()
            .map(|f| crate::formats::features(&f));
        let by_name = Features::from_name(c).map(|f| crate::formats::features(&f));
        line!(out, "E parse [{c}]={parsed:?} name={by_name:?}");
    }
    let sets = [
        Features::empty(),
        Features::all(),
        Features::all_webgpu_mask(),
        Features::all_native_mask(),
        Features::all_experimental_mask(),
        Features::ALLOWED_ON_WEB_BACKEND,
        named[0].1 | named[1].1 | named[40].1,
        named[0].1 | named[50].1 | named[81].1,
    ];
    for (i, a) in sets.iter().enumerate() {
        line!(
            out,
            "E set{i}={} empty={} all={} complement={}",
            feature_line(*a),
            a.is_empty(),
            a.is_all(),
            feature_line(a.complement())
        );
        line!(out, "E set{i} as_str={:?}", a.as_str());
        let blas: Vec<String> = a
            .allowed_vertex_formats_for_blas()
            .iter()
            .map(|f| format!("{f:?}"))
            .collect();
        line!(out, "E set{i} blas={}", blas.join(","));
        for (j, b) in sets.iter().enumerate() {
            line!(
                out,
                "E set{i},{j} or={} and={} less={} xor={} contains={} intersects={}",
                crate::formats::features(&a.union(*b)),
                crate::formats::features(&a.intersection(*b)),
                crate::formats::features(&a.difference(*b)),
                crate::formats::features(&a.symmetric_difference(*b)),
                a.contains(*b),
                a.intersects(*b)
            );
        }
    }
    let downlevel = [
        DownlevelFlags::empty(),
        DownlevelFlags::all(),
        DownlevelFlags::compliant(),
        DownlevelFlags::all() - DownlevelFlags::ANISOTROPIC_FILTERING,
        DownlevelFlags::all() - DownlevelFlags::COMPUTE_SHADERS,
    ];
    for flags in downlevel {
        for shader_model in [ShaderModel::Sm2, ShaderModel::Sm4, ShaderModel::Sm5] {
            let caps = DownlevelCapabilities {
                flags,
                shader_model,
                ..Default::default()
            };
            line!(
                out,
                "E downlevel {} {shader_model:?} compliant={}",
                flags.bits(),
                caps.is_webgpu_compliant()
            );
        }
    }
    let defaults = DownlevelCapabilities::default();
    line!(
        out,
        "E downlevel default {} {:?}",
        defaults.flags.bits(),
        defaults.shader_model
    );
}

pub fn print(out: &mut Out) {
    flag_set!(out, TextureChannel, 16);
    flag_set!(out, TextureFormatFeatureFlags, 32);
    flag_set!(out, TextureUsages, 32);
    flag_set!(out, TextureUses, 32);
    flag_set!(out, Backends, 32);
    flag_set!(out, InstanceFlags, 32);
    flag_set!(out, DownlevelFlags, 32);
    flag_set!(out, QueueFlags, 32);
    flag_set!(out, ColorWrites, 32);
    flag_set!(out, PipelineStatisticsTypes, 8);
    flag_set!(out, SurfaceColorSpaces, 32);
    flag_set!(out, BufferUses, 16);
    flag_set!(out, AccelerationStructureFlags, 8);
    flag_set!(out, AccelerationStructureGeometryFlags, 8);
    flag_set!(out, AccelerationStructureInstanceFlags, 8);
    wide_flag_set!(out, "ShaderStages", ShaderStages, stages, stage_bits);
    wide_flag_set!(out, "BufferUsages", BufferUsages, usages, usage_bits);
    features(out);
}
