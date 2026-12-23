//! A device to use, shaders from WGSL, and pixels read back: what `setup.blood` has.

use std::borrow::Cow;
use wgpu_hal::{Adapter as _, CommandEncoder as _, Device as _, Instance as _, Queue as _};

pub use crate::vk;
pub use wgpu_types as wgt;

/// Direct3D has no ray tracing pipelines in wgpu-hal.
pub const IS_DX12: bool = matches!(
    <crate::vk::Api as wgpu_hal::Api>::VARIANT,
    wgt::Backend::Dx12
);

/// Not every context of OpenGL has coherent memory, and none needs it to read what is done.
const IS_GL: bool = matches!(<crate::vk::Api as wgpu_hal::Api>::VARIANT, wgt::Backend::Gl);

pub struct Session {
    pub encoder: vk::CommandEncoder,
    pub fence: vk::Fence,
    pub last: u64,
    pub queue: vk::Queue,
    pub device: vk::Device,
    pub _instance: Option<vk::Instance>,
    /// How many layers one pass can draw on.
    pub views: u32,
}

impl Session {
    pub fn open() -> Self {
        let instance = crate::adapters::instance();
        let exposed = unsafe { instance.enumerate_adapters(None, None) }
            .swap_remove(crate::commands::adapter());
        Self::over(Some(instance), exposed)
    }

    pub fn over(
        instance: Option<vk::Instance>,
        exposed: wgpu_hal::ExposedAdapter<vk::Api>,
    ) -> Self {
        unsafe {
            let limits = exposed.capabilities.limits.clone();
            let open = exposed
                .adapter
                .open(exposed.features, &limits, &wgt::MemoryHints::MemoryUsage, 0)
                .unwrap();
            let encoder = open
                .device
                .create_command_encoder(&wgpu_hal::CommandEncoderDescriptor {
                    label: Some("example"),
                    queue: &open.queue,
                })
                .unwrap();
            let fence = open.device.create_fence().unwrap();
            Self {
                encoder,
                fence,
                last: 0,
                queue: open.queue,
                device: open.device,
                _instance: instance,
                views: limits.max_multiview_view_count,
            }
        }
    }

    pub fn begin(&mut self, label: &str) {
        unsafe { self.encoder.begin_encoding(Some(label)).unwrap() }
    }

    pub fn run(&mut self) {
        unsafe {
            let commands = self.encoder.end_encoding().unwrap();
            self.last += 1;
            self.queue
                .submit(&[&commands], &[], (&self.fence, self.last))
                .unwrap();
            assert!(self.device.wait(&self.fence, self.last, None).unwrap());
            self.encoder.reset_all(std::iter::once(commands));
        }
    }

    pub fn shader(&self, wgsl: &str) -> vk::ShaderModule {
        let module = naga::front::wgsl::Frontend::new().parse(wgsl).unwrap();
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        let shader = wgpu_hal::NagaShader {
            module: Cow::Owned(module),
            info,
            debug_source: None,
        };
        let desc = wgpu_hal::ShaderModuleDescriptor {
            label: None,
            runtime_checks: wgt::ShaderRuntimeChecks::checked(),
        };
        unsafe {
            self.device
                .create_shader_module(&desc, wgpu_hal::ShaderInput::Naga(shader))
                .unwrap()
        }
    }

    pub fn buffer(&self, label: &str, size: u64, usage: wgt::BufferUses) -> vk::Buffer {
        let desc = wgpu_hal::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            memory_flags: if IS_GL && usage.contains(wgt::BufferUses::MAP_READ) {
                wgpu_hal::MemoryFlags::empty()
            } else {
                wgpu_hal::MemoryFlags::PREFER_COHERENT
            },
        };
        unsafe { self.device.create_buffer(&desc).unwrap().0 }
    }

    pub fn write<T>(&self, buffer: &vk::Buffer, data: &[T]) {
        let bytes = std::mem::size_of_val(data);
        unsafe {
            let m = self.device.map_buffer(buffer, 0..bytes as u64).unwrap();
            assert!(m.is_coherent);
            std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), m.ptr.as_ptr(), bytes);
            self.device.unmap_buffer(buffer);
        }
    }

    pub fn read(&self, buffer: &vk::Buffer, bytes: usize) -> Vec<u8> {
        unsafe {
            let m = self.device.map_buffer(buffer, 0..bytes as u64).unwrap();
            let out = std::slice::from_raw_parts(m.ptr.as_ptr(), bytes).to_vec();
            self.device.unmap_buffer(buffer);
            out
        }
    }

    pub fn target(
        &self,
        label: &str,
        format: wgt::TextureFormat,
        size: [u32; 2],
        sample_count: u32,
        usage: wgt::TextureUses,
    ) -> (vk::Texture, vk::TextureView) {
        unsafe {
            let texture = self
                .device
                .create_texture(&wgpu_hal::TextureDescriptor {
                    label: Some(label),
                    size: wgt::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgt::TextureDimension::D2,
                    format,
                    usage,
                    memory_flags: wgpu_hal::MemoryFlags::empty(),
                    texture_binding_view_dimension: Some(wgt::TextureViewDimension::D2),
                    view_formats: vec![],
                })
                .unwrap();
            let view = self.view(
                &texture,
                format,
                usage - wgt::TextureUses::COPY_SRC - wgt::TextureUses::COPY_DST,
            );
            (texture, view)
        }
    }

    pub fn view(
        &self,
        texture: &vk::Texture,
        format: wgt::TextureFormat,
        usage: wgt::TextureUses,
    ) -> vk::TextureView {
        let desc = wgpu_hal::TextureViewDescriptor {
            label: None,
            format,
            dimension: wgt::TextureViewDimension::D2,
            usage,
            range: wgt::ImageSubresourceRange::default(),
            swizzle: wgt::TextureComponentSwizzle::default(),
        };
        unsafe { self.device.create_texture_view(texture, &desc).unwrap() }
    }

    pub fn change(&mut self, texture: &vk::Texture, from: wgt::TextureUses, to: wgt::TextureUses) {
        let barrier = wgpu_hal::TextureBarrier {
            texture,
            range: wgt::ImageSubresourceRange::default(),
            usage: wgpu_hal::StateTransition { from, to },
            queue_family_ownership_transfer: None,
        };
        unsafe { self.encoder.transition_textures(std::iter::once(barrier)) }
    }

    pub fn change_buffer(
        &mut self,
        buffer: &vk::Buffer,
        from: wgt::BufferUses,
        to: wgt::BufferUses,
    ) {
        let barrier = wgpu_hal::BufferBarrier {
            buffer,
            usage: wgpu_hal::StateTransition { from, to },
        };
        unsafe { self.encoder.transition_buffers(std::iter::once(barrier)) }
    }

    pub fn read_pixels(
        &mut self,
        texture: &vk::Texture,
        usage: wgt::TextureUses,
        size: [u32; 2],
    ) -> Vec<u8> {
        let pitch = (size[0] * 4 + 255) & !255;
        let bytes = pitch as usize * size[1] as usize;
        let out = self.buffer(
            "pixels",
            bytes as u64,
            wgt::BufferUses::MAP_READ | wgt::BufferUses::COPY_DST,
        );
        self.begin("read");
        self.change(texture, usage, wgt::TextureUses::COPY_SRC);
        let region = wgpu_hal::BufferTextureCopy {
            buffer_layout: wgt::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: None,
            },
            texture_base: base(0),
            size: wgpu_hal::CopyExtent {
                width: size[0],
                height: size[1],
                depth: 1,
            },
        };
        unsafe {
            self.encoder.copy_texture_to_buffer(
                texture,
                wgt::TextureUses::COPY_SRC,
                &out,
                std::iter::once(region),
            );
        }
        self.change_buffer(&out, wgt::BufferUses::COPY_DST, wgt::BufferUses::MAP_READ);
        self.run();
        let data = self.read(&out, bytes);
        unsafe { self.device.destroy_buffer(out) };
        data.chunks(pitch as usize)
            .flat_map(|row| row[..size[0] as usize * 4].to_vec())
            .collect()
    }
}

pub fn base(mip_level: u32) -> wgpu_hal::TextureCopyBase {
    wgpu_hal::TextureCopyBase {
        mip_level,
        array_layer: 0,
        origin: wgt::Origin3d::ZERO,
        aspect: wgpu_hal::FormatAspects::COLOR,
    }
}

pub fn stage<'a>(
    module: &'a vk::ShaderModule,
    entry_point: &'a str,
    constants: &'a naga::back::PipelineConstants,
) -> wgpu_hal::ProgrammableStage<'a, vk::ShaderModule> {
    wgpu_hal::ProgrammableStage {
        module,
        entry_point,
        constants,
        zero_initialize_workgroup_memory: true,
    }
}

/// What a compute or ray tracing shader binds, all in one group: first a storage texture, then the rest.
pub struct Bound {
    pub layout: vk::PipelineLayout,
    pub group: vk::BindGroup,
    _group_layout: vk::BindGroupLayout,
}

pub struct Resources<'a> {
    pub visibility: wgt::ShaderStages,
    pub types: &'a [(wgt::BindingType, Option<u32>)],
    pub samplers: &'a [&'a vk::Sampler],
    pub textures: &'a [wgpu_hal::TextureBinding<'a, vk::TextureView>],
    pub structures: &'a [&'a vk::AccelerationStructure],
    pub external: &'a [wgpu_hal::ExternalTextureBinding<'a, vk::Buffer, vk::TextureView>],
    /// Which resource of its kind each binding starts at, and how many it has.
    pub entries: &'a [(u32, u32)],
}

impl Resources<'_> {
    /// Nothing, for a stage.
    pub const fn none(visibility: wgt::ShaderStages) -> Self {
        Resources {
            visibility,
            types: &[],
            samplers: &[],
            textures: &[],
            structures: &[],
            external: &[],
            entries: &[],
        }
    }
}

pub const OUTPUT: wgt::BindingType = wgt::BindingType::StorageTexture {
    access: wgt::StorageTextureAccess::WriteOnly,
    format: wgt::TextureFormat::Rgba8Unorm,
    view_dimension: wgt::TextureViewDimension::D2,
};

impl Session {
    pub fn bind(&self, r: &Resources) -> Bound {
        let count = |c: Option<u32>| c.map(|c| c.try_into().unwrap());
        let entries: Vec<_> = r
            .types
            .iter()
            .zip(0..)
            .map(|(&(ty, c), binding)| wgt::BindGroupLayoutEntry {
                binding,
                visibility: r.visibility,
                ty,
                count: count(c),
            })
            .collect();
        let bound: Vec<_> = r
            .entries
            .iter()
            .zip(0..)
            .map(
                |(&(resource_index, count), binding)| wgpu_hal::BindGroupEntry {
                    binding,
                    resource_index,
                    count,
                },
            )
            .collect();
        unsafe {
            let group_layout = self
                .device
                .create_bind_group_layout(&wgpu_hal::BindGroupLayoutDescriptor {
                    label: None,
                    flags: wgpu_hal::BindGroupLayoutFlags::PARTIALLY_BOUND,
                    entries: &entries,
                })
                .unwrap();
            let group = self
                .device
                .create_bind_group(&wgpu_hal::BindGroupDescriptor {
                    label: None,
                    layout: &group_layout,
                    buffers: &[],
                    samplers: r.samplers,
                    textures: r.textures,
                    entries: &bound,
                    acceleration_structures: r.structures,
                    external_textures: r.external,
                })
                .unwrap();
            let layout = self
                .device
                .create_pipeline_layout(&wgpu_hal::PipelineLayoutDescriptor {
                    label: None,
                    flags: wgpu_hal::PipelineLayoutFlags::empty(),
                    bind_group_layouts: &[Some(&group_layout)],
                    immediate_size: 0,
                })
                .unwrap();
            Bound {
                layout,
                group,
                _group_layout: group_layout,
            }
        }
    }

    /// The same shader as SPIR-V, whose bindings are the ones in the text.
    pub fn spirv(&self, wgsl: &str) -> vk::ShaderModule {
        let module = naga::front::wgsl::Frontend::new().parse(wgsl).unwrap();
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        let options = naga::back::spv::Options {
            lang_version: (1, 3),
            ..Default::default()
        };
        let words = naga::back::spv::write_vec(&module, &info, &options, None).unwrap();
        let desc = wgpu_hal::ShaderModuleDescriptor {
            label: None,
            runtime_checks: wgt::ShaderRuntimeChecks::checked(),
        };
        unsafe {
            self.device
                .create_shader_module(&desc, wgpu_hal::ShaderInput::SpirV(&words))
                .unwrap()
        }
    }

    /// Runs a compute shader in groups of 8 by 8 over a texture of `size`.
    pub fn compute(&mut self, module: &vk::ShaderModule, bound: &Bound, size: [u32; 2]) {
        let none = naga::back::PipelineConstants::default();
        unsafe {
            let desc = wgpu_hal::ComputePipelineDescriptor {
                label: None,
                layout: &bound.layout,
                stage: stage(module, "main", &none),
                cache: None,
            };
            let pipeline = self.device.create_compute_pipeline(&desc).unwrap();
            self.encoder
                .begin_compute_pass(&wgpu_hal::ComputePassDescriptor {
                    label: None,
                    timestamp_writes: None,
                });
            self.encoder.set_compute_pipeline(&pipeline);
            self.encoder
                .set_bind_group(&bound.layout, 0, &bound.group, &[]);
            self.encoder
                .dispatch_workgroups([size[0] / 8, size[1] / 8, 1]);
            self.encoder.end_compute_pass();
        }
    }

    pub fn write_texture(
        &mut self,
        texture: &vk::Texture,
        format_size: u32,
        size: [u32; 2],
        data: &[u8],
    ) {
        let pitch = (size[0] * format_size + 255) & !255;
        let staging = self.buffer(
            "staging",
            u64::from(pitch * size[1]),
            wgt::BufferUses::MAP_WRITE | wgt::BufferUses::COPY_SRC,
        );
        let mut rows = vec![0u8; (pitch * size[1]) as usize];
        for (row, bytes) in rows
            .chunks_mut(pitch as usize)
            .zip(data.chunks((size[0] * format_size) as usize))
        {
            row[..bytes.len()].copy_from_slice(bytes);
        }
        self.write(&staging, &rows);
        self.begin("write");
        self.change(
            texture,
            wgt::TextureUses::UNINITIALIZED,
            wgt::TextureUses::COPY_DST,
        );
        let region = wgpu_hal::BufferTextureCopy {
            buffer_layout: wgt::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: None,
            },
            texture_base: base(0),
            size: wgpu_hal::CopyExtent {
                width: size[0],
                height: size[1],
                depth: 1,
            },
        };
        unsafe {
            self.encoder
                .copy_buffer_to_texture(&staging, texture, std::iter::once(region))
        };
        self.change(
            texture,
            wgt::TextureUses::COPY_DST,
            wgt::TextureUses::RESOURCE,
        );
        self.run();
        unsafe { self.device.destroy_buffer(staging) };
    }
}
