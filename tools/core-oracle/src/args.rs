//! One line of a file: an operation, then words, some of them `key=value`.
use wgpu_types as wgt;

pub struct Line<'a> {
    pub op: &'a str,
    pub words: Vec<&'a str>,
    keys: Vec<(&'a str, &'a str)>,
}

impl<'a> Line<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut parts = text.split_ascii_whitespace();
        let mut line = Line { op: parts.next().unwrap_or(""), words: vec![], keys: vec![] };
        for p in parts {
            match p.split_once('=') {
                Some((k, v)) => line.keys.push((k, v)),
                None => line.words.push(p),
            }
        }
        line
    }
    pub fn key(&self, k: &str) -> Option<&'a str> {
        self.keys.iter().find(|x| x.0 == k).map(|x| x.1)
    }
    pub fn has(&self, word: &str) -> bool {
        self.words.contains(&word)
    }
    pub fn word(&self, i: usize) -> &'a str {
        self.words.get(i).copied().unwrap_or("")
    }
    pub fn num(&self, i: usize) -> u64 {
        number(self.word(i))
    }
    pub fn label(&self) -> Option<std::borrow::Cow<'a, str>> {
        self.key("label").map(Into::into)
    }
    pub fn n<T: TryFrom<u64>>(&self, k: &str, default: T) -> T {
        self.key(k).map_or(default, narrow)
    }
    pub fn opt<T: TryFrom<u64>>(&self, k: &str) -> Option<T> {
        self.key(k).map(narrow)
    }
    pub fn list(&self, k: &str) -> Vec<&'a str> {
        list(self.key(k).unwrap_or(""))
    }
}

pub fn list(s: &str) -> Vec<&str> {
    if s.is_empty() { vec![] } else { s.split(',').collect() }
}

/// Decimal, or hexadecimal after `0x`.
pub fn number(s: &str) -> u64 {
    match s.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).unwrap_or_else(|_| panic!("not a number: {s}")),
        None => s.parse().unwrap_or_else(|_| panic!("not a number: {s:?}")),
    }
}

pub fn narrow<T: TryFrom<u64>>(s: &str) -> T {
    T::try_from(number(s)).unwrap_or_else(|_| panic!("too large: {s}"))
}

/// `A|B|0x10`. What no name covers is kept.
macro_rules! flags {
    ($name:ident, $t:ty, $bits:ty) => {
        pub fn $name(s: &str) -> $t {
            let mut out = <$t>::empty();
            for part in s.split('|').filter(|p| !p.is_empty()) {
                out |= match <$t>::from_name(part) {
                    Some(f) => f,
                    None => <$t>::from_bits_retain(narrow::<$bits>(part)),
                };
            }
            out
        }
    };
}
flags!(texture_usages, wgt::TextureUsages, u32);
flags!(buffer_uses, wgt::BufferUses, u16);
flags!(texture_uses, wgt::TextureUses, u32);
flags!(downlevel_flags, wgt::DownlevelFlags, u32);
flags!(instance_flags, wgt::InstanceFlags, u32);
flags!(statistics, wgt::PipelineStatisticsTypes, u8);
flags!(color_writes, wgt::ColorWrites, u32);
flags!(structure_flags, wgt::AccelerationStructureFlags, u8);
flags!(geometry_flags, wgt::AccelerationStructureGeometryFlags, u8);
flags!(tlas_instance_flags, wgt::AccelerationStructureInstanceFlags, u8);

/// The 32 bits that WebGPU has a say in, and wgpu's own.
fn halves(s: &str) -> [u32; 2] {
    [number(s) as u32, (number(s) >> 32) as u32]
}

pub fn buffer_usages(s: &str) -> wgt::BufferUsages {
    let mut out = wgt::BufferUsages::empty();
    for part in s.split('|').filter(|p| !p.is_empty()) {
        out |= wgt::BufferUsages::from_name(part).unwrap_or_else(|| wgt::BufferUsages::from_bits_retain(wgt::BufferUsagesBits(halves(part))));
    }
    out
}
pub fn stages(s: &str) -> wgt::ShaderStages {
    let mut out = wgt::ShaderStages::empty();
    for part in s.split('|').filter(|p| !p.is_empty()) {
        out |= wgt::ShaderStages::from_name(part).unwrap_or_else(|| wgt::ShaderStages::from_bits_retain(wgt::ShaderStagesBits(halves(part))));
    }
    out
}

pub fn features(s: &str) -> wgt::Features {
    let mut out = wgt::Features::empty();
    for part in s.split('|').filter(|p| !p.is_empty()) {
        // `-NAME` takes one away.
        if let Some(name) = part.strip_prefix('-') { out = out.difference(wgt::Features::from_name(name).unwrap_or_else(|| panic!("no feature {name}"))); continue; }
        out |= if part == "ALL" { wgt::Features::all() } else { wgt::Features::from_name(part).unwrap_or_else(|| panic!("no feature {part}")) };
    }
    out
}

/// By the name of the variant.
macro_rules! names {
    ($name:ident, $t:ty, $($v:ident),*) => {
        pub fn $name(s: &str) -> $t {
            match s { $(stringify!($v) => <$t>::$v,)* _ => panic!("no such {}: {s:?}", stringify!($name)) }
        }
    };
}
names!(texture_dimension, wgt::TextureDimension, D1, D2, D3);
names!(view_dimension, wgt::TextureViewDimension, D1, D2, D2Array, Cube, CubeArray, D3);
names!(aspect, wgt::TextureAspect, All, StencilOnly, DepthOnly, Plane0, Plane1, Plane2);
names!(address, wgt::AddressMode, ClampToEdge, Repeat, MirrorRepeat, ClampToBorder);
names!(filter, wgt::FilterMode, Nearest, Linear);
names!(mip_filter, wgt::MipmapFilterMode, Nearest, Linear);
names!(compare, wgt::CompareFunction, Never, Less, Equal, LessEqual, Greater, NotEqual, GreaterEqual, Always);
names!(border, wgt::SamplerBorderColor, TransparentBlack, OpaqueBlack, OpaqueWhite, Zero);
names!(device_type, wgt::DeviceType, Other, IntegratedGpu, DiscreteGpu, VirtualGpu, Cpu);
names!(preference, wgt::PowerPreference, None, LowPower, HighPerformance);
names!(external_format, wgt::ExternalTextureFormat, Rgba, Nv12, Yu12);
names!(topology, wgt::PrimitiveTopology, PointList, LineList, LineStrip, TriangleList, TriangleStrip);
names!(vertex_format, wgt::VertexFormat, Uint8, Uint8x2, Uint8x4, Sint8, Sint8x2, Sint8x4, Unorm8, Unorm8x2, Unorm8x4, Snorm8, Snorm8x2, Snorm8x4,
    Uint16, Uint16x2, Uint16x4, Sint16, Sint16x2, Sint16x4, Unorm16, Unorm16x2, Unorm16x4, Snorm16, Snorm16x2, Snorm16x4,
    Float16, Float16x2, Float16x4, Float32, Float32x2, Float32x3, Float32x4, Uint32, Uint32x2, Uint32x3, Uint32x4,
    Sint32, Sint32x2, Sint32x3, Sint32x4, Float64, Float64x2, Float64x3, Float64x4, Unorm10_10_10_2, Unorm8x4Bgra, Snorm10_10_10_2);
names!(polygon, wgt::PolygonMode, Fill, Line, Point);
names!(blend_factor, wgt::BlendFactor, Zero, One, Src, OneMinusSrc, SrcAlpha, OneMinusSrcAlpha, Dst, OneMinusDst, DstAlpha, OneMinusDstAlpha, SrcAlphaSaturated, Constant, OneMinusConstant, Src1, OneMinusSrc1, Src1Alpha, OneMinusSrc1Alpha);
names!(blend_op, wgt::BlendOperation, Add, Subtract, ReverseSubtract, Min, Max);
names!(stencil_op, wgt::StencilOperation, Keep, Zero, Replace, Invert, IncrementClamp, DecrementClamp, IncrementWrap, DecrementWrap);

pub fn swizzle(s: &str) -> wgt::TextureComponentSwizzle {
    let one = |c| match c {
        '0' => wgt::ComponentSwizzle::Zero,
        '1' => wgt::ComponentSwizzle::One,
        'r' => wgt::ComponentSwizzle::R,
        'g' => wgt::ComponentSwizzle::G,
        'b' => wgt::ComponentSwizzle::B,
        'a' => wgt::ComponentSwizzle::A,
        _ => panic!("no swizzle {s:?}"),
    };
    let c: Vec<_> = s.chars().map(one).collect();
    wgt::TextureComponentSwizzle { r: c[0], g: c[1], b: c[2], a: c[3] }
}

/// By WebGPU's name.
pub fn format(s: &str) -> wgt::TextureFormat {
    serde_json::from_value(serde_json::Value::String(s.into())).unwrap_or_else(|_| panic!("no format {s:?}"))
}

/// `name:value,name:value`, on top of `base`.
pub fn limits(base: wgt::Limits, s: &str) -> wgt::Limits {
    let mut all = serde_json::to_value(base).unwrap();
    for one in list(s) {
        let (name, value) = one.split_once(':').unwrap();
        let mut key = String::new();
        for (i, w) in name.split('_').enumerate() {
            match i { 0 => key += w, _ => { key += &w[..1].to_uppercase(); key += &w[1..] } }
        }
        let slot = all.get_mut(&key).unwrap_or_else(|| panic!("no limit {name}"));
        *slot = number(value).into();
    }
    serde_json::from_value(all).unwrap()
}

/// `4x4x1`
pub fn extent(s: &str) -> wgt::Extent3d {
    let v: Vec<u32> = s.split('x').map(narrow).collect();
    wgt::Extent3d { width: v[0], height: v.get(1).copied().unwrap_or(1), depth_or_array_layers: v.get(2).copied().unwrap_or(1) }
}

pub fn origin(s: &str) -> wgt::Origin3d {
    let v: Vec<u32> = s.split('x').map(narrow).collect();
    wgt::Origin3d { x: v[0], y: v[1], z: v[2] }
}

/// `1` for the rest from there, `1+2` for a count.
pub fn span<T: TryFrom<u64>>(s: &str) -> (T, Option<T>) {
    match s.split_once('+') {
        Some((a, b)) => (narrow(a), Some(narrow(b))),
        None => (narrow(s), None),
    }
}
