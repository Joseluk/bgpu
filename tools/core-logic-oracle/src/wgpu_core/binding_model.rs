//! As much of wgpu-core's bind groups and layouts as `bind.rs` looks at.

use std::{collections::BTreeMap, error, fmt, sync::Arc};
use thiserror::Error;

/// By binding, where wgpu-core has a sorted `IndexMap`.
#[derive(Debug, Default, PartialEq)]
pub struct EntryMap(pub BTreeMap<u32, wgt::BindGroupLayoutEntry>);

impl EntryMap {
    pub fn get(&self, binding: u32) -> Option<&wgt::BindGroupLayoutEntry> {
        self.0.get(&binding)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u32, &wgt::BindGroupLayoutEntry)> {
        self.0.iter()
    }

    pub fn contains_key(&self, key: u32) -> bool {
        self.0.contains_key(&key)
    }
}

/// The pipelines are only numbers here.
#[derive(Debug, Clone)]
pub enum ExclusivePipeline {
    None,
    Render(u32),
    Compute(u32),
    RayTracing(u32),
}

impl fmt::Display for ExclusivePipeline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Render(_) => f.write_str("RenderPipeline"),
            Self::Compute(_) => f.write_str("ComputePipeline"),
            Self::RayTracing(_) => f.write_str("RayTracingPipeline"),
        }
    }
}

#[derive(Debug)]
pub struct BindGroupLayout {
    pub label: String,
    pub index: u32,
    pub entries: EntryMap,
    pub late_sized_bindings: Vec<u32>,
    pub exclusive_pipeline: ExclusivePipeline,
}

#[derive(Debug)]
pub struct BindGroup {
    pub label: String,
    pub index: u32,
    pub layout: Arc<BindGroupLayout>,
    pub late_buffer_binding_sizes: Vec<wgt::BufferSize>,
}

#[derive(Debug)]
pub struct PipelineLayout {
    pub bind_group_layouts: Vec<Option<Arc<BindGroupLayout>>>,
    pub immediate_size: u32,
}

#[derive(Debug)]
pub struct LateSizedBufferGroup {
    pub shader_sizes: Vec<wgt::BufferAddress>,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
#[error(
    "In bind group index {group_index}, the buffer bound at binding index {binding_index} \
     is bound with size {bound_size} where the shader expects {shader_size}."
)]
pub struct LateMinBufferBindingSizeMismatch {
    pub group_index: u32,
    pub binding_index: u32,
    pub shader_size: wgt::BufferAddress,
    pub bound_size: wgt::BufferAddress,
}

/// Don't use this error type with thiserror's #[error(transparent)]
#[derive(Clone)]
pub struct MultiError {
    inner: Vec<Arc<dyn error::Error + Send + Sync + 'static>>,
}

impl MultiError {
    pub fn new<T: error::Error + Send + Sync + 'static>(
        iter: impl ExactSizeIterator<Item = T>,
    ) -> Option<Self> {
        if iter.len() == 0 {
            return None;
        }
        Some(Self {
            inner: iter.map(Box::from).map(Arc::from).collect(),
        })
    }

    pub fn errors(
        &self,
    ) -> Box<dyn Iterator<Item = &(dyn error::Error + Send + Sync + 'static)> + '_> {
        Box::new(self.inner.iter().map(|e| e.as_ref()))
    }
}

impl fmt::Debug for MultiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        fmt::Debug::fmt(&self.inner[0], f)
    }
}

impl fmt::Display for MultiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        fmt::Display::fmt(&self.inner[0], f)
    }
}

impl error::Error for MultiError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        self.inner[0].source()
    }
}
