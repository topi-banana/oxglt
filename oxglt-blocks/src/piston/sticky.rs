//! Slime and honey blocks (`SlimeBlock`, `HoneyBlock`). Their piston
//! stickiness lives in `PistonStructureResolver` (vanilla hard-codes the two
//! blocks there); the entity bounce/slide effects have no entity system to
//! act on yet.

use oxglt_core::block::{Block, ConductorArgs, ShapeArgs};
use oxglt_util::{
    blockstate::BlockState,
    shape::{Shapes, VoxelShape},
};

pub struct SlimeBlock;

pub static SLIME_BLOCK: SlimeBlock = SlimeBlock;

impl<const N: usize> Block<N> for SlimeBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        // The default conductor predicate is a full-block collision shape;
        // slime has one despite being translucent.
        true
    }

    /// `Blocks.SLIME_BLOCK` registers `.bounceRestitution(1.0F)`.
    fn bounce_restitution(&self, _state: BlockState) -> f32 {
        1.0
    }
}

pub struct HoneyBlock;

pub static HONEY_BLOCK: HoneyBlock = HoneyBlock;

impl<const N: usize> Block<N> for HoneyBlock {
    /// `HoneyBlock#getCollisionShape`: `Block.column(14.0, 0.0, 15.0)`.
    fn collision_shape(&self, _args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        Shapes::column_px(14.0, 0.0, 15.0)
    }

    /// `Blocks.HONEY_BLOCK` registers `.speedFactor(0.4F)`.
    fn speed_factor(&self, _state: BlockState) -> f32 {
        0.4
    }

    /// `Blocks.HONEY_BLOCK` registers `.jumpFactor(0.5F)`.
    fn jump_factor(&self, _state: BlockState) -> f32 {
        0.5
    }

    /// `BlockTags.SUPPRESSES_BOUNCE` contains `minecraft:honey_block`.
    fn suppresses_bounce(&self, _state: BlockState) -> bool {
        true
    }

    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        // Honey's collision shape is inset (14/16 wide, 15/16 tall), so the
        // default full-block conductor predicate fails.
        false
    }
}
