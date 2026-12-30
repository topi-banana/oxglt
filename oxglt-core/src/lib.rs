#![no_std]

extern crate alloc;

pub mod block;
pub mod block_entity;
pub mod chunk;
pub mod cluster;
pub mod entity;
pub mod palette;
pub mod scheduler;

pub use entity::{
    Entity, EntityData, EntityDimensions, EntityState, MoveSimulationType, MovementEmission,
    MoverType, create_insecure_uuid,
};
pub use oxglt_util::math::{AABB, Aabb, BoundingBox, Vec3};
pub use oxglt_util::random::RandomSource;
pub use oxglt_util::shape::{BooleanOp, CollisionContext, Shapes, VoxelShape};
pub use uuid::Uuid;
