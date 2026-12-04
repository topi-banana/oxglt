#![no_std]

extern crate alloc;

pub mod piston;
pub mod redstone;

/// Registers every block implementation in this crate into `palette`.
pub fn register<const N: usize>(palette: &mut oxglt_core::palette::Palette<'_, N>) {
    redstone::register(palette);
    piston::register(palette);
}
