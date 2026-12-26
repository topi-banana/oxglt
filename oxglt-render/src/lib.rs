//! `oxglt-render` — a `no_std`, single-threaded CPU renderer for
//! [`oxglt_core::cluster::Cluster`].
//!
//! The crate renders one RGBA image from a cluster and camera without a GPU,
//! graphics API, or worker threads. It supports:
//!
//! * camera position, yaw/pitch and vertical field of view;
//! * Vanilla resource packs supplied in memory or as `.zip`/`.jar` bytes,
//!   including PNG textures, blockstate/model JSON, parent inheritance and
//!   built-in fallback models/textures;
//! * Vanilla, Iris and OptiFine shaderpack layouts, mapped to a deterministic
//!   CPU lighting/fog/post-processing profile (see [`shader`]).
//!
//! ```
//! use oxglt_core::cluster::Cluster;
//! use oxglt_render::{Camera, RenderOptions, Vec3, render_cluster};
//!
//! let cluster: Cluster<'static, 2> = Cluster::default();
//! let image = render_cluster(
//!     &cluster,
//!     &RenderOptions {
//!         width: 64,
//!         height: 64,
//!         camera: Camera::from_degrees(Vec3::new(0.5, 1.62, 0.5), 0.0, 0.0, 70.0),
//!         resource_pack: None,
//!         shader: None,
//!     },
//! );
//! assert_eq!((image.width, image.height), (64, 64));
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod blocks;
pub mod math;
pub mod model;
pub mod pack;
pub mod render;
pub mod shader;
pub mod texture;

pub use blocks::{BRICKS, OAK_PLANKS, STONE, TINTED_GLASS};
pub use math::{Camera, ModelRotation, Vec3};
pub use pack::{PackError, ResourcePack, TextureImage, decode_png};
pub use render::{
    RenderOptions, RenderedImage, Renderer, Scene, render, render_cluster, render_degrees,
};
pub use shader::{ShaderKind, ShaderPack, ShaderSettings, ToneMapping};

#[cfg(test)]
mod tests;
