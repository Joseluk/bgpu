//! As much of wgpu-core's resources as its trackers look at.

use super::track::TrackerIndex;
use std::{fmt, sync::Arc};

#[derive(Debug)]
pub struct Buffer {
    pub index: u32,
    pub label: String,
}

#[derive(Debug)]
pub struct Texture {
    pub index: u32,
    pub label: String,
    pub dimension: wgt::TextureDimension,
    pub full_range: wgt::TextureSelector,
}

#[derive(Debug)]
pub struct TextureView {
    pub parent: Arc<Texture>,
    pub selector: wgt::TextureSelector,
}

pub(crate) trait Trackable {
    fn tracker_index(&self) -> TrackerIndex;
}

impl Trackable for Buffer {
    fn tracker_index(&self) -> TrackerIndex {
        TrackerIndex(self.index)
    }
}

impl Trackable for Texture {
    fn tracker_index(&self) -> TrackerIndex {
        TrackerIndex(self.index)
    }
}

#[derive(Clone, Debug)]
pub struct ResourceErrorIdent {
    kind: &'static str,
    label: String,
}

impl fmt::Display for ResourceErrorIdent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} with '{}' label", self.kind, self.label)
    }
}

impl Buffer {
    pub fn error_ident(&self) -> ResourceErrorIdent {
        ResourceErrorIdent {
            kind: "Buffer",
            label: self.label.clone(),
        }
    }
}

impl Texture {
    pub fn error_ident(&self) -> ResourceErrorIdent {
        ResourceErrorIdent {
            kind: "Texture",
            label: self.label.clone(),
        }
    }
}
