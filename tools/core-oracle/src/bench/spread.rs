//! What large programs do: bind groups with a great many textures, and passes recorded on several threads at once. wgpu's own
//! `benches` time them too, with a driver.
use super::{best, open_with, time, wgc, wgt, Cow};
use wgc::binding_model as bind;

const TEXTURES: u32 = 50_000;

/// A device that can have arrays that large.
pub fn textures() {
    let required_limits = wgt::Limits { max_binding_array_elements_per_shader_stage: TEXTURES, ..Default::default() };
    let (d, _q) = open_with(&wgt::DeviceDescriptor { required_features: wgt::Features::TEXTURE_BINDING_ARRAY, required_limits, ..Default::default() });
    let ty = wgt::BindingType::Texture { sample_type: wgt::TextureSampleType::Float { filterable: true }, view_dimension: wgt::TextureViewDimension::D2, multisampled: false };
    let entry = wgt::BindGroupLayoutEntry { binding: 0, visibility: wgt::ShaderStages::FRAGMENT, ty, count: std::num::NonZeroU32::new(TEXTURES) };
    let layout = d.create_bind_group_layout(&bind::BindGroupLayoutDescriptor { label: None, entries: Cow::Owned(vec![entry]) });
    let size = wgt::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
    let desc = wgt::TextureDescriptor {
        label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgt::TextureDimension::D2, format: wgt::TextureFormat::Rgba8Unorm, usage: wgt::TextureUsages::TEXTURE_BINDING, view_formats: vec![],
        texture_binding_view_dimension: None,
    };
    let made: Vec<_> = (0..TEXTURES).map(|_| d.create_texture(&desc).create_view(&Default::default())).collect();
    // Programs seldom make them in the order they bind them. 7919 is a prime, so this goes through all of them.
    let views: Vec<_> = (0..TEXTURES as usize).map(|i| made[i * 7919 % TEXTURES as usize].clone()).collect();
    best("a bind group of 50,000 textures, made and dropped", TEXTURES as u64, || time(|| {
        let entry = bind::BindGroupEntry { binding: 0, resource: bind::BindingResource::TextureViewArray(Cow::Borrowed(&views)) };
        drop(d.create_bind_group(&bind::BindGroupDescriptor { label: None, layout: layout.clone(), entries: Cow::Owned(vec![entry]) }));
    }));
}
