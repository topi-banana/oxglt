//! `oxglt-worldgen`: Minecraft Java Edition 26.4.1 world generation in `no_std`.
//!
//! The crate implements the vanilla overworld generation pipeline:
//!
//! * structure starts and references (`StructureStarts`, `StructureReferences`)
//! * quart-resolution biome generation (`NoiseBiomes`)
//! * biome zooming (`Biomes`)
//! * density functions, noise router, aquifers, carvers and surface material
//!   rules (`Terrain`)
//! * structures, features and post-processing (`Features`)
//!
//! Chunks are stored in [`oxglt_core::chunk::Chunk`] with the vanilla overworld
//! vertical range (min Y = -64, 24 sections).
//!
//! Generation is expressed through the [`WorldGenerator`] trait, which supports
//! flat/plugin generators as well as the vanilla generator:
//!
//! ```
//! use oxglt_worldgen::{OverworldGenerator, WorldGenerator};
//! let mut generator = OverworldGenerator::new(0);
//! let chunk = generator.generate(0, 0);
//! assert_eq!(chunk.min_y(), -64);
//! ```

#![no_std]

extern crate alloc;

pub mod biome;
pub mod blocks;
pub mod carver;
pub mod density;
pub mod feature;
pub mod flat;
pub mod generated;
pub mod generator;
pub mod json;
mod material;
pub mod math;
pub mod noise;
pub mod postprocess;
pub mod structure;
pub mod terrain;

pub use flat::{
    FlatCache, FlatGenerator, FlatGeneratorSettings, FlatLayer, FlatLevelCache, FlatLevelGenerator,
    FlatLevelGeneratorPreset, FlatLevelGeneratorSettings, FlatLevelPreset, FlatLevelSource,
    FlatPreset, FlatSettings, SuperflatCache, SuperflatGenerator, SuperflatPreset,
    SuperflatSettings, VanillaFlatGenerator, VanillaSuperflatGenerator,
};
pub use generator::{
    EndGenerator, GenerationPhase, NetherGenerator, NoiseDimensionCache, OverworldCache,
    OverworldGenerator, TerrainEntry, WorldGenerator,
};
