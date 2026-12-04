//! Slime and honey blocks (`SlimeBlock`, `HoneyBlock`). Their piston
//! stickiness lives in `PistonStructureResolver` (vanilla hard-codes the two
//! blocks there); the entity bounce/slide effects have no entity system to
//! act on yet.

use oxglt_core::block::{Block, ConductorArgs};

pub struct SlimeBlock;

pub static SLIME_BLOCK: SlimeBlock = SlimeBlock;

impl<const N: usize> Block<N> for SlimeBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        // The default conductor predicate is a full-block collision shape;
        // slime has one despite being translucent.
        true
    }
}

pub struct HoneyBlock;

pub static HONEY_BLOCK: HoneyBlock = HoneyBlock;

impl<const N: usize> Block<N> for HoneyBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        // Honey's collision shape is inset (14/16 wide, 15/16 tall), so the
        // default full-block conductor predicate fails.
        false
    }
}
