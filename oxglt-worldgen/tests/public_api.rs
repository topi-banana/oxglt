//! Public API smoke tests for flat and noise-based generators.

use oxglt_util::pos::BlockPos;
use oxglt_worldgen::{
    EndGenerator, FlatGenerator, FlatLayer, GenerationPhase, NetherGenerator, OverworldGenerator,
    WorldGenerator,
};

#[test]
fn flat_generator_public_api_is_usable() {
    let grass = FlatLayer {
        block_state: 9,
        height: 1,
    };
    let dirt = FlatLayer {
        block_state: 10,
        height: 2,
    };
    let mut generator = FlatGenerator::<4>::new(0, vec![grass, dirt]);
    assert_eq!(generator.layers(), &[grass, dirt]);

    let chunk = generator.gen_until(0, 0, GenerationPhase::Full);
    assert_eq!(
        chunk.get_block_state(BlockPos::new(0, 0, 0)).unwrap().raw(),
        9
    );
    assert_eq!(
        chunk.get_block_state(BlockPos::new(0, 2, 0)).unwrap().raw(),
        10
    );
    assert_eq!(generator.cache().generated_chunks, 1);
}

#[test]
fn overworld_generator_public_api_is_usable() {
    // Feature decoration uses several large stack-resident chunks in debug
    // builds, so give this smoke test a larger thread stack.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let mut generator = OverworldGenerator::new(0);
            assert_eq!(generator.seed(), 0);
            generator.set_structures_enabled(false);
            let _ = generator.noise_biome_chunk(0, 0);
            let _ = generator.noise_biome_at_quart(0, 0, 0);
            let _ = generator.biome_at_quart(0, 0, 0);
            let chunk = generator.gen_until(-372, -549, GenerationPhase::Terrain);
            let _ = generator.gen_features(-372, -549, chunk);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn nether_and_end_public_api_is_usable() {
    let mut nether = NetherGenerator::new(0);
    assert_eq!(nether.seed(), 0);
    nether.set_structures_enabled(false);
    let _ = nether.noise_biome_chunk(0, 0);
    let _ = nether.noise_biome_at_quart(0, 0, 0);
    let chunk = nether.gen_noise_biomes(0, 0);
    let chunk = nether.gen_biomes(0, 0, chunk);
    let chunk = nether.gen_terrain(0, 0, chunk);
    let _ = nether.gen_features(0, 0, chunk);
    let _ = nether.gen(0, 0);
    let _ = nether.generate(0, 0);

    let mut end = EndGenerator::new(0);
    assert_eq!(end.seed(), 0);
    end.set_structures_enabled(false);
    let _ = end.noise_biome_chunk(0, 0);
    let _ = end.noise_biome_at_quart(0, 0, 0);
    let chunk = end.gen_noise_biomes(0, 0);
    let chunk = end.gen_biomes(0, 0, chunk);
    let chunk = end.gen_terrain(0, 0, chunk);
    let _ = end.gen_features(0, 0, chunk);
    let _ = end.gen(0, 0);
    let _ = end.generate(0, 0);
}
