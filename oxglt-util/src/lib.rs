#![no_std]

extern crate alloc;

pub mod blockstate;
pub mod direction;
pub mod math;
pub mod phys;
pub mod pos;
pub mod random;
pub mod shape;
pub mod vec;

pub use math::{AABB, Aabb, BoundingBox, Vec3};
pub use random::RandomSource;
pub use shape::{CollisionContext, Shapes, VoxelShape};
