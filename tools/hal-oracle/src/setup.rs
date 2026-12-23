//! A device to use, shaders from WGSL, and pixels read back: what `setup.blood` has.

use std::borrow::Cow;
use wgpu_hal::{Adapter as _, CommandEncoder as _, Device as _, Instance as _, Queue as _};

pub use wgpu_hal::vulkan as vk;
pub use wgpu_types as wgt;

pub struct Session {
    pub encoder: vk::CommandEncoder,
    pub fence: vk::Fence,
    pub last: u64,
    pub queue: vk::Queue,
    pub device: vk::Device,
    pub _instance: vk::Instance,
}

impl Session {
    pub fn open() -> Self {
        let instance = crate::adapters::instance();
        unsafe {
            let exposed = instance.enumerate_adapters(None, None).swap_remove(0);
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
            memory_flags: wgpu_hal::MemoryFlags::PREFER_COHERENT,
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
                    texture_binding_view_dimension: None,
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
