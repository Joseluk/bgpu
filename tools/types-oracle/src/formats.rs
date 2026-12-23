//! Every texture format, for every aspect and several feature sets.

use crate::{line, Out};
use wgpu_types::*;

/// Every format, in the order of `TextureFormat.all_formats()`.
pub fn all_formats() -> Vec<TextureFormat> {
    use TextureFormat::*;
    let mut all = vec![
        R8Unorm,
        R8Snorm,
        R8Uint,
        R8Sint,
        R16Uint,
        R16Sint,
        R16Unorm,
        R16Snorm,
        R16Float,
        Rg8Unorm,
        Rg8Snorm,
        Rg8Uint,
        Rg8Sint,
        R32Uint,
        R32Sint,
        R32Float,
        Rg16Uint,
        Rg16Sint,
        Rg16Unorm,
        Rg16Snorm,
        Rg16Float,
        Rgba8Unorm,
        Rgba8UnormSrgb,
        Rgba8Snorm,
        Rgba8Uint,
        Rgba8Sint,
        Bgra8Unorm,
        Bgra8UnormSrgb,
        Rgb9e5Ufloat,
        Rgb10a2Uint,
        Rgb10a2Unorm,
        Rg11b10Ufloat,
        R64Uint,
        Rg32Uint,
        Rg32Sint,
        Rg32Float,
        Rgba16Uint,
        Rgba16Sint,
        Rgba16Unorm,
        Rgba16Snorm,
        Rgba16Float,
        Rgba32Uint,
        Rgba32Sint,
        Rgba32Float,
        Stencil8,
        Depth16Unorm,
        Depth24Plus,
        Depth24PlusStencil8,
        Depth32Float,
        Depth32FloatStencil8,
        NV12,
        P010,
        Bc1RgbaUnorm,
        Bc1RgbaUnormSrgb,
        Bc2RgbaUnorm,
        Bc2RgbaUnormSrgb,
        Bc3RgbaUnorm,
        Bc3RgbaUnormSrgb,
        Bc4RUnorm,
        Bc4RSnorm,
        Bc5RgUnorm,
        Bc5RgSnorm,
        Bc6hRgbUfloat,
        Bc6hRgbFloat,
        Bc7RgbaUnorm,
        Bc7RgbaUnormSrgb,
        Etc2Rgb8Unorm,
        Etc2Rgb8UnormSrgb,
        Etc2Rgb8A1Unorm,
        Etc2Rgb8A1UnormSrgb,
        Etc2Rgba8Unorm,
        Etc2Rgba8UnormSrgb,
        EacR11Unorm,
        EacR11Snorm,
        EacRg11Unorm,
        EacRg11Snorm,
    ];
    use AstcBlock::*;
    for block in [
        B4x4, B5x4, B5x5, B6x5, B6x6, B8x5, B8x6, B8x8, B10x5, B10x6, B10x8, B10x10, B12x10, B12x12,
    ] {
        for channel in [AstcChannel::Unorm, AstcChannel::UnormSrgb, AstcChannel::Hdr] {
            all.push(Astc { block, channel });
        }
    }
    all
}

pub fn extent(e: Extent3d) -> String {
    format!("({}, {}, {})", e.width, e.height, e.depth_or_array_layers)
}

pub fn name(format: TextureFormat) -> String {
    let quoted = serde_json::to_string(&format).unwrap();
    quoted.trim_matches('"').to_string()
}

pub const ASPECTS: [TextureAspect; 6] = [
    TextureAspect::All,
    TextureAspect::StencilOnly,
    TextureAspect::DepthOnly,
    TextureAspect::Plane0,
    TextureAspect::Plane1,
    TextureAspect::Plane2,
];

pub fn features(f: &Features) -> String {
    format!(
        "{:x}/{:x}",
        f.features_wgpu.bits(),
        f.features_webgpu.bits()
    )
}

/// No features, all of them, then each one alone.
fn feature_sets() -> Vec<Features> {
    let mut sets = vec![Features::empty(), Features::all()];
    sets.extend(Features::all().iter_names().map(|(_, f)| f));
    sets
}

// The deprecated `block_size` is part of what the port offers.
#[allow(deprecated)]
pub fn print(out: &mut Out) {
    let formats = all_formats();
    let sets = feature_sets();
    for &f in &formats {
        let n = name(f);
        let back: TextureFormat = serde_json::from_str(&format!("\"{n}\"")).unwrap();
        line!(out, "F {n} read={}", back == f);
        line!(
            out,
            "F {n} planes={:?} channels={} color={} depth={} stencil={}",
            f.planes(),
            f.channels().bits(),
            f.has_color_aspect(),
            f.has_depth_aspect(),
            f.has_stencil_aspect()
        );
        line!(
            out,
            "F {n} combined={} depth_stencil={} multi={} compressed={} bcn={} astc={}",
            f.is_combined_depth_stencil_format(),
            f.is_depth_stencil_format(),
            f.is_multi_planar_format(),
            f.is_compressed(),
            f.is_bcn(),
            f.is_astc()
        );
        line!(
            out,
            "F {n} block={:?} multiple={:?} copy={:?} size={:?} requires={}",
            f.block_dimensions(),
            f.size_multiple_requirement(),
            f.block_copy_size(None),
            f.block_size(None),
            features(&f.required_features())
        );
        line!(
            out,
            "F {n} sample={:?} linear={} srgb={} has_srgb={} cost={:?} align={:?} components={}",
            f.sample_type(None, None),
            name(f.remove_srgb_suffix()),
            name(f.add_srgb_suffix()),
            f.has_srgb_suffix(),
            f.target_pixel_byte_cost(),
            f.target_component_alignment(),
            f.components()
        );
        if !f.is_multi_planar_format() {
            line!(out, "F {n} factors={:?}", f.subsampling_factors(None));
        }
        for plane in 0..f.planes().unwrap_or(0) {
            line!(
                out,
                "F {n} factors{plane}={:?}",
                f.subsampling_factors(Some(plane))
            );
        }
        for &combined in &formats {
            if f.is_depth_stencil_component(combined) {
                line!(out, "F {n} part_of={}", name(combined));
            }
        }
        for aspect in ASPECTS {
            line!(
                out,
                "A {n} {aspect:?} format={} copy={:?} size={:?} sample={:?} components={}",
                f.aspect_specific_format(aspect).map_or("none".into(), name),
                f.block_copy_size(Some(aspect)),
                f.block_size(Some(aspect)),
                f.sample_type(Some(aspect), None),
                f.components_with_aspect(aspect)
            );
        }
        for (width, height, layers) in [(1, 1, 1), (7, 5, 3), (256, 256, 6), (4095, 17, 1)] {
            let size = Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            };
            line!(
                out,
                "F {n} {width}x{height}x{layers} footprint={} physical={}",
                f.theoretical_memory_footprint(size),
                extent(size.physical_size(f))
            );
        }
        for (i, set) in sets.iter().enumerate() {
            let g = f.guaranteed_format_features(*set);
            line!(
                out,
                "G {n} {i} usages={} flags={} sample={:?} depth={:?} counts={:?}",
                g.allowed_usages.bits(),
                g.flags.bits(),
                f.sample_type(None, Some(*set)),
                f.sample_type(Some(TextureAspect::DepthOnly), Some(*set)),
                g.flags.supported_sample_counts()
            );
        }
    }
    for bits in 0..1024u32 {
        let flags = TextureFormatFeatureFlags::from_bits_retain(bits);
        let supported: Vec<bool> = [0, 1, 2, 3, 4, 8, 16, 32]
            .iter()
            .map(|&c| flags.sample_count_supported(c))
            .collect();
        line!(
            out,
            "S {bits} {supported:?} {:?}",
            flags.supported_sample_counts()
        );
    }
}
