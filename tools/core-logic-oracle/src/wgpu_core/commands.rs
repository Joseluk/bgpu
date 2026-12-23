//! Pure functions out of wgpu-core's `command`, `indirect_validation` and `timestamp_normalization`.

use super::{init_tracker::*, resource::Texture};
use std::{collections::HashMap, ops::Range, sync::Arc};
use thiserror::Error;
use wgt::{BufferAddress, Limits, VertexStepMode};

#[derive(Clone, Copy, Debug)]
pub struct VertexStep {
    pub stride: BufferAddress,
    pub last_stride: BufferAddress,
    pub mode: VertexStepMode,
}

#[derive(Clone, Debug, Error)]
pub enum DrawError {
    #[error("Vertex {last_vertex} extends beyond limit {vertex_limit} imposed by the buffer in slot {slot}. Did you bind the correct `Vertex` step-rate vertex buffer?")]
    VertexBeyondLimit {
        last_vertex: u64,
        vertex_limit: u64,
        slot: u32,
    },
    #[error("Instance {last_instance} extends beyond limit {instance_limit} imposed by the buffer in slot {slot}. Did you bind the correct `Instance` step-rate vertex buffer?")]
    InstanceBeyondLimit {
        last_instance: u64,
        instance_limit: u64,
        slot: u32,
    },
    #[error("Index {last_index} extends beyond limit {index_limit}. Did you bind the correct index buffer?")]
    IndexBeyondLimit { last_index: u64, index_limit: u64 },
    #[error(
        "Mesh shader calls in multiview render passes require enabling the `EXPERIMENTAL_MESH_SHADER_MULTIVIEW` feature, and the highest bit ({highest_view_index}) in the multiview mask must be less than `Limits::max_mesh_multiview_view_count` ({max_multiviews})"
    )]
    MeshPipelineMultiviewLimitsViolated {
        highest_view_index: u32,
        max_multiviews: u32,
    },
}

#[derive(Debug, Default)]
pub struct VertexLimits {
    /// Length of the shortest vertex rate vertex buffer
    pub vertex_limit: u64,
    /// Buffer slot which the shortest vertex rate vertex buffer is bound to
    vertex_limit_slot: u32,
    /// Length of the shortest instance rate vertex buffer
    pub instance_limit: u64,
    /// Buffer slot which the shortest instance rate vertex buffer is bound to
    instance_limit_slot: u32,
}

impl VertexLimits {
    pub fn new(
        buffer_sizes: impl ExactSizeIterator<Item = Option<BufferAddress>>,
        pipeline_steps: &[Option<VertexStep>],
    ) -> Self {
        // Implements the validation from https://gpuweb.github.io/gpuweb/#dom-gpurendercommandsmixin-draw
        // Except that the formula is shuffled to extract the number of vertices in order
        // to carry the bulk of the computation when changing states instead of when producing
        // draws. Draw calls tend to happen at a higher frequency. Here we determine vertex
        // limits that can be cheaply checked for each draw call.

        let mut vertex_limit = u64::MAX;
        let mut vertex_limit_slot = 0;
        let mut instance_limit = u64::MAX;
        let mut instance_limit_slot = 0;

        for (idx, (buffer_size, step)) in buffer_sizes.zip(pipeline_steps).enumerate() {
            let Some(step) = step else {
                continue;
            };

            let Some(buffer_size) = buffer_size else {
                // Missing required vertex buffer
                return Self::default();
            };

            let limit = if buffer_size < step.last_stride {
                // The buffer cannot fit the last vertex.
                0
            } else {
                if step.stride == 0 {
                    // We already checked that the last stride fits, the same
                    // vertex will be repeated so this slot can accommodate any number of
                    // vertices.
                    continue;
                }

                // The general case.
                (buffer_size - step.last_stride) / step.stride + 1
            };

            match step.mode {
                VertexStepMode::Vertex => {
                    if limit < vertex_limit {
                        vertex_limit = limit;
                        vertex_limit_slot = idx as _;
                    }
                }
                VertexStepMode::Instance => {
                    if limit < instance_limit {
                        instance_limit = limit;
                        instance_limit_slot = idx as _;
                    }
                }
            }
        }

        Self {
            vertex_limit,
            vertex_limit_slot,
            instance_limit,
            instance_limit_slot,
        }
    }

    pub fn validate_vertex_limit(
        &self,
        first_vertex: u32,
        vertex_count: u32,
    ) -> Result<(), DrawError> {
        let last_vertex = first_vertex as u64 + vertex_count as u64;
        let vertex_limit = self.vertex_limit;
        if last_vertex > vertex_limit {
            return Err(DrawError::VertexBeyondLimit {
                last_vertex,
                vertex_limit,
                slot: self.vertex_limit_slot,
            });
        }

        Ok(())
    }

    pub fn validate_instance_limit(
        &self,
        first_instance: u32,
        instance_count: u32,
    ) -> Result<(), DrawError> {
        let last_instance = first_instance as u64 + instance_count as u64;
        let instance_limit = self.instance_limit;
        if last_instance > instance_limit {
            return Err(DrawError::InstanceBeyondLimit {
                last_instance,
                instance_limit,
                slot: self.instance_limit_slot,
            });
        }

        Ok(())
    }
}

pub fn dispatch_binding_size(buffer_size: u64, limits: &wgt::Limits) -> u64 {
    let alignment = limits.min_storage_buffer_offset_alignment as u64;

    // We need to choose a binding size that can address all possible sets of 12 contiguous bytes in the buffer taking
    // into account that the dynamic offset needs to be a multiple of `min_storage_buffer_offset_alignment`.

    // Given the know variables: `offset`, `buffer_size`, `alignment` and the rule `offset + 12 <= buffer_size`.

    // Let `chunks = floor(buffer_size / alignment)`.
    // Let `chunk` be the interval `[0, chunks]`.
    // Let `offset = alignment * chunk + r` where `r` is the interval [0, alignment - 4].
    // Let `binding` be the interval `[offset, offset + 12]`.
    // Let `aligned_offset = alignment * chunk`.
    // Let `aligned_binding` be the interval `[aligned_offset, aligned_offset + r + 12]`.
    // Let `aligned_binding_size = r + 12 = [12, alignment + 8]`.
    // Let `min_aligned_binding_size = alignment + 8`.

    // `min_aligned_binding_size` is the minimum binding size required to address all 12 contiguous bytes in the buffer
    // but the last aligned_offset + min_aligned_binding_size might overflow the buffer. In order to avoid this we must
    // pick a larger `binding_size` that satisfies: `last_aligned_offset + binding_size = buffer_size` and
    // `binding_size >= min_aligned_binding_size`.

    // Let `buffer_size = alignment * chunks + sr` where `sr` is the interval [0, alignment - 4].
    // Let `last_aligned_offset = alignment * (chunks - u)` where `u` is the interval [0, chunks].
    // => `binding_size = buffer_size - last_aligned_offset`
    // => `binding_size = alignment * chunks + sr - alignment * (chunks - u)`
    // => `binding_size = alignment * chunks + sr - alignment * chunks + alignment * u`
    // => `binding_size = sr + alignment * u`
    // => `min_aligned_binding_size <= sr + alignment * u`
    // => `alignment + 8 <= sr + alignment * u`
    // => `u` must be at least 2
    // => `binding_size = sr + alignment * 2`

    let binding_size = 2 * alignment + (buffer_size % alignment);
    binding_size.min(buffer_size)
}

/// The arithmetic of `ValidationPipeline::params`.
pub fn dispatch_params(limits: &Limits, offset: u64, buffer_size: u64) -> (u64, u64) {
    let alignment = limits.min_storage_buffer_offset_alignment as u64;
    let binding_size = dispatch_binding_size(buffer_size, limits);
    let aligned_offset = offset - offset % alignment;
    // This works because `binding_size` is either `buffer_size` or `alignment * 2 + buffer_size % alignment`.
    let max_aligned_offset = buffer_size - binding_size;
    let aligned_offset = aligned_offset.min(max_aligned_offset);
    let offset_remainder = offset - aligned_offset;
    (aligned_offset, offset_remainder)
}

const BUFFER_SIZE: wgt::BufferSize = wgt::BufferSize::new(1_048_560).unwrap();

/// Returns the alignment of the dynamic offsets into the source buffer.
///
/// The shader reads the source buffer as an array of `u32`, so the alignment is at least 4.
pub fn src_dynamic_offset_alignment(limits: &Limits) -> u64 {
    u64::from(limits.min_storage_buffer_offset_alignment).max(4)
}

/// Returns the largest binding size that when combined with dynamic offsets can address the whole buffer.
pub fn calculate_src_buffer_binding_size(buffer_size: u64, limits: &Limits) -> u64 {
    let max_storage_buffer_binding_size = limits.max_storage_buffer_binding_size;
    let min_storage_buffer_offset_alignment = src_dynamic_offset_alignment(limits);

    if buffer_size <= max_storage_buffer_binding_size {
        buffer_size
    } else {
        let buffer_rem = buffer_size % min_storage_buffer_offset_alignment;
        let binding_rem = max_storage_buffer_binding_size % min_storage_buffer_offset_alignment;

        // Can the buffer remainder fit in the binding remainder?
        // If so, align max binding size and add buffer remainder
        if buffer_rem <= binding_rem {
            max_storage_buffer_binding_size - binding_rem + buffer_rem
        }
        // If not, align max binding size, shorten it by a chunk and add buffer remainder
        else {
            max_storage_buffer_binding_size - binding_rem - min_storage_buffer_offset_alignment
                + buffer_rem
        }
    }
}

/// Splits the given `offset` into a dynamic offset & offset.
pub fn calculate_src_offsets(
    buffer_size: u64,
    limits: &Limits,
    offset: u64,
    data_size: u64,
) -> (u64, u64) {
    const MAX_DATA_SIZE: u64 = 20; // indexed indirect draw params are 20B
    let binding_size = calculate_src_buffer_binding_size(buffer_size, limits);
    let min_storage_buffer_offset_alignment = src_dynamic_offset_alignment(limits);

    assert!([16, MAX_DATA_SIZE].contains(&data_size));
    assert!(buffer_size >= data_size);
    assert!(offset <= buffer_size - data_size);
    assert!(binding_size <= buffer_size);

    // Invariants that the outputs of this function must satisfy:
    // - out_dynamic_offset + out_offset = offset
    // - out_dynamic_offset % min_storage_buffer_offset_alignment = 0
    // - out_dynamic_offset + binding_size <= buffer_size
    // - out_offset + data_size <= binding_size

    // Align the max offset in the binding and treat it as the stride between
    // dynamic offsets.
    //
    // `dynamic_offset_stride` could just be `min_storage_buffer_offset_alignment`
    // but we want to make it as large as possible since setting dynamic
    // offsets requires extra calls to setBindGroup and then to dispatch,
    // calls which we want to minimize.
    //
    // Use `MAX_DATA_SIZE` instead of the actual `data_size` so that the
    // resulting stride is the same for both indexed and non-indexed draw calls,
    // reducing the likelihood of `out_dynamic_offset` being different.
    let dynamic_offset_stride = binding_size.saturating_sub(MAX_DATA_SIZE)
        / min_storage_buffer_offset_alignment
        * min_storage_buffer_offset_alignment;
    if dynamic_offset_stride == 0 {
        return (0, offset);
    }

    let max_dynamic_offset = buffer_size - binding_size;
    let out_dynamic_offset =
        max_dynamic_offset.min(offset / dynamic_offset_stride * dynamic_offset_stride);
    let out_offset = offset - out_dynamic_offset;

    (out_dynamic_offset, out_offset)
}

#[derive(Clone)]
pub struct CurrentEntry {
    pub index: usize,
    pub offset: u64,
}

pub fn get_subrange_impl(current_entry: &mut Option<CurrentEntry>, size: u64) -> CurrentEntry {
    let index = if let Some(current_entry) = current_entry.as_mut() {
        if current_entry.offset + size <= BUFFER_SIZE.get() {
            let entry_data = current_entry.clone();
            current_entry.offset += size;
            return entry_data;
        } else {
            current_entry.index + 1
        }
    } else {
        0
    };

    let entry_data = CurrentEntry { index, offset: 0 };

    *current_entry = Some(CurrentEntry {
        index,
        offset: size,
    });

    entry_data
}

#[derive(Debug)]
/// This must match the `MetadataEntry` struct used by the shader.
#[repr(C)]
pub struct MetadataEntry {
    pub src_offset: u32,
    pub dst_offset: u32,
    pub vertex_or_index_limit: u32,
    pub instance_limit: u32,
}

impl MetadataEntry {
    pub fn new(
        indexed: bool,
        src_offset: u64,
        dst_offset: u64,
        vertex_or_index_limit: u64,
        instance_limit: u64,
    ) -> Self {
        const U32_MAX_AS_U64: u64 = u32::MAX as u64;

        let src_offset = u64_offset_to_u32_offset(src_offset);
        let src_offset = src_offset / 4; // translate byte offset to offset in u32's

        // `src_offset` needs at most 30 bits,
        // pack `indexed` in bit 31 of `src_offset`
        let src_offset = src_offset | ((indexed as u32) << 31);

        // max value for limits since first_X and X_count indirect draw arguments are u32
        let max_limit = U32_MAX_AS_U64 + U32_MAX_AS_U64; // 1 11111111 11111111 11111111 11111110

        let vertex_or_index_limit = vertex_or_index_limit.min(max_limit);
        let vertex_or_index_limit_bit_32 = (vertex_or_index_limit >> 32) as u32; // extract bit 32
        let vertex_or_index_limit = vertex_or_index_limit as u32; // truncate the limit to a u32

        let instance_limit = instance_limit.min(max_limit);
        let instance_limit_bit_32 = (instance_limit >> 32) as u32; // extract bit 32
        let instance_limit = instance_limit as u32; // truncate the limit to a u32

        let dst_offset = u64_offset_to_u32_offset(dst_offset);
        let dst_offset = dst_offset / 4; // translate byte offset to offset in u32's

        // `dst_offset` needs at most 30 bits,
        // pack `vertex_or_index_limit_bit_32` in bit 30 of `dst_offset` and
        // pack `instance_limit_bit_32` in bit 31 of `dst_offset`
        let dst_offset =
            dst_offset | (vertex_or_index_limit_bit_32 << 30) | (instance_limit_bit_32 << 31);

        Self {
            src_offset,
            dst_offset,
            vertex_or_index_limit,
            instance_limit,
        }
    }
}

/// Indirect draw validation doesn't support u64 offsets.
///
/// This fn should never panic due to the assert in [`Draw::new`].
fn u64_offset_to_u32_offset(offset: u64) -> u32 {
    offset.try_into().unwrap()
}

pub fn compute_timestamp_period(input: f32) -> (u32, u32) {
    let pow2 = input.log2().ceil() as i32;
    let clamped_pow2 = pow2.clamp(-32, 32).unsigned_abs();
    let shift = 32 - clamped_pow2;

    let denominator = (1u64 << shift) as f64;

    // float -> int conversions are defined to saturate.
    let multiplier = (input as f64 * denominator).round() as u32;

    (multiplier, shift)
}

#[derive(Clone)]
/// Surface that was discarded by `StoreOp::Discard` of a preceding renderpass.
/// Any read access to this surface needs to be preceded by a texture initialization.
pub struct TextureSurfaceDiscard {
    pub texture: Arc<Texture>,
    pub mip_level: u32,

    /// For 3D textures, this field is a depth slice, otherwise, it is an array
    /// layer. Unlike the primary initialization tracker, we _do_ track
    /// individual discarded depth slices during encoding of a command buffer.
    pub layer_or_depth_slice: u32,
}

pub type SurfacesInDiscardState = Vec<TextureSurfaceDiscard>;

#[derive(Default)]
pub struct CommandBufferTextureMemoryActions {
    /// The tracker actions that we need to be executed before the command
    /// buffer is executed.
    pub init_actions: Vec<TextureInitTrackerAction>,
    /// Tracks surfaces that were previously discarded within this command buffer.
    ///
    /// If a later pass reads from one of these surfaces, we must insert an immediate
    /// clear operation in the command sequence. (Typically, memory initialization is done
    /// in a dedicated pass prepended to the entire command buffer, but the discards we are
    /// tracking here occur after that). Any discarded surfaces that are not reinitialized
    /// prior to the end of the command buffer, will have their `initialization_status` set
    /// to uninitialized at that point, except for depth slices, which must be reinitialized
    /// prior to the end of the command buffer.
    ///
    /// We do a linear scan of the discarded surface list for _each_ initialization
    /// action, i.e., we assume that most of the time there are no discarded surfaces.
    /// If this list has more than a few items, performance will suffer.
    pub discards: Vec<TextureSurfaceDiscard>,
}

impl CommandBufferTextureMemoryActions {
    pub fn register_init_action(
        &mut self,
        status: &TextureInitTracker,
        action: &TextureInitTrackerAction,
        depth_slices: Option<Range<u32>>,
    ) -> SurfacesInDiscardState {
        let is_3d = action.texture.dimension == wgt::TextureDimension::D3;
        debug_assert!(depth_slices.is_none() || is_3d);

        // Texture subresources from `self.discards` that were discarded earlier in this
        // command buffer and which the present `action` requires be initialized. These
        // require inline initialization, which will be done by `fixup_discarded_surfaces`.
        let mut immediately_necessary_clears = SurfacesInDiscardState::new();

        // Note that within a command buffer we may stack arbitrary memory init
        // actions on the same texture Since we react to them in sequence, they
        // are going to be dropped again at queue submit
        //
        // We don't need to add MemoryInitKind::NeedsInitializedMemory to
        // init_actions if a surface is part of the discard list. But that would
        // mean splitting up the action which is more than we'd win here.
        self.init_actions.extend(status.check_action(action));

        // We expect very few discarded surfaces at any point in time which is
        // why a simple linear search is likely best. (i.e. most of the time
        // self.discards is empty!)
        let init_actions = &mut self.init_actions;
        self.discards.retain(|discarded_surface| {
            if !Arc::ptr_eq(&discarded_surface.texture, &action.texture)
                || !action
                    .range
                    .mip_range
                    .contains(&discarded_surface.mip_level)
            {
                return true;
            }

            let overlaps_discard = if is_3d {
                // The `layer_range` for a `TextureInitTrackerAction` does not identify
                // depth slices, so the caller passed that information separately.
                depth_slices
                    .as_ref()
                    .is_none_or(|slices| slices.contains(&discarded_surface.layer_or_depth_slice))
            } else {
                action
                    .range
                    .layer_range
                    .contains(&discarded_surface.layer_or_depth_slice)
            };
            if !overlaps_discard {
                return true;
            }

            if let MemoryInitKind::NeedsInitializedMemory = action.kind {
                immediately_necessary_clears.push(discarded_surface.clone());

                // Mark surface as implicitly initialized. This matters for non-3D textures
                // where the discarded layer range may differ from the action layer range,
                // and may have been uninitialized prior to discarding. For 3D textures,
                // init state does not vary per layer, so we either emitted an init action
                // above for the whole mip level, or it was already initialized and none
                // is necessary.
                if !is_3d {
                    let layer = discarded_surface.layer_or_depth_slice;
                    init_actions.push(TextureInitTrackerAction {
                        texture: discarded_surface.texture.clone(),
                        range: TextureInitRange {
                            mip_range: discarded_surface.mip_level
                                ..(discarded_surface.mip_level + 1),
                            layer_range: layer..(layer + 1),
                        },
                        kind: MemoryInitKind::ImplicitlyInitialized,
                    });
                }
            }
            false
        });

        immediately_necessary_clears
    }
}

/// What `initialize_buffer_memory` clears, by buffer: the parts of it that do not record.
pub fn buffer_clears(
    actions: Vec<(u32, Range<u64>, MemoryInitKind)>,
    status: &mut HashMap<u32, BufferInitTracker>,
) -> Vec<(u32, Range<u64>)> {
    let mut per_buffer: HashMap<u32, Vec<Range<u64>>> = HashMap::new();
    for (buffer, range, kind) in actions {
        let end_remainder = range.end % wgt::COPY_BUFFER_ALIGNMENT;
        let end = if end_remainder == 0 {
            range.end
        } else {
            range.end + wgt::COPY_BUFFER_ALIGNMENT - end_remainder
        };
        let uninitialized_ranges = status.get_mut(&buffer).unwrap().drain(range.start..end);
        match kind {
            MemoryInitKind::ImplicitlyInitialized => {}
            MemoryInitKind::NeedsInitializedMemory => {
                per_buffer
                    .entry(buffer)
                    .or_default()
                    .extend(uninitialized_ranges);
            }
        }
    }
    let mut out = Vec::new();
    for (buffer, mut ranges) in per_buffer {
        // Collapse touching ranges.
        ranges.sort_by_key(|r| r.start);
        for i in (1..ranges.len()).rev() {
            // The memory init tracker made sure of this!
            assert!(ranges[i - 1].end <= ranges[i].start);
            if ranges[i].start == ranges[i - 1].end {
                ranges[i - 1].end = ranges[i].end;
                ranges.swap_remove(i); // Ordering not important at this point
            }
        }
        out.extend(ranges.into_iter().map(|r| (buffer, r)));
    }
    out.sort_by_key(|(b, r)| (*b, r.start));
    out
}
