//! Private parts of wgpu-core, copied from revision 33b2d00cee to run next to their ports. wgpu is
//! Copyright the gfx-rs developers, under MIT or Apache 2.0.
#![allow(dead_code, clippy::too_many_arguments)]

pub mod bind;
pub mod binding_model;
pub mod commands;
pub mod conv;
pub mod init_tracker;
pub mod internal;
pub mod resource;
pub mod track;
