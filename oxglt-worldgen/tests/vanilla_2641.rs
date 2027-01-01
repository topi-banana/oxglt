//! Exactness tests derived from vanilla Minecraft Java 26.4.1 server worlds.
//!
//! The expected hashes were produced by running the official 26.4.1 server with
//! structures and features disabled (via a data pack clearing biome features),
//! saving the chunks, decoding the NBT palettes through the 26.4.1 state
//! registry, and hashing the 98,304 block states of each chunk in
//! `(y, z, x)` order with FNV-1a 64.

use oxglt_util::pos::BlockPos;
use oxglt_worldgen::{
    EndGenerator, GenerationPhase, NetherGenerator, OverworldGenerator, WorldGenerator,
};

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

fn chunk_hash(generator: &mut OverworldGenerator, cx: i32, cz: i32) -> u64 {
    let chunk = generator.gen_until(cx, cz, GenerationPhase::Terrain);
    let mut bytes = Vec::with_capacity(98_304 * 2);
    for y in -64..320 {
        for z in 0..16 {
            for x in 0..16 {
                let state = chunk
                    .get_block_state(BlockPos::new(x, y, z))
                    .expect("overworld section")
                    .raw();
                bytes.extend_from_slice(&state.to_le_bytes());
            }
        }
    }
    fnv1a(&bytes)
}

#[test]
fn terrain_chunk_0_0_matches_vanilla_2641() {
    let mut generator = OverworldGenerator::new(0);
    assert_eq!(chunk_hash(&mut generator, 0, 0), 0xaeb1_05e1_5585_08c2);
}

#[test]
fn terrain_chunks_match_vanilla_2641_across_biomes() {
    // Includes river/forest/plains, eroded badlands, badlands, frozen and deep
    // frozen ocean (iceberg surface extension), snowy peaks (powder snow),
    // sulfur/cinnabar cave bands, lush caves, deep dark and ore veins.
    let cases: &[(i32, i32, u64)] = &[
        (-4, 0, 0x9ac7_690f_0e2e_babe),
        (-2, 0, 0x4ba4_e8d4_cec3_064a),
        (738, 1926, 0xfa76_f478_2b21_ae33),
        (131, -1850, 0x4fd8_ccdb_8443_0737),
        (39, 1311, 0xf07e_c1c6_8723_ccf2),
        (-239, -722, 0x3d11_0539_1e3a_1098),
    ];
    let mut generator = OverworldGenerator::new(0);
    for &(cx, cz, expected) in cases {
        assert_eq!(
            chunk_hash(&mut generator, cx, cz),
            expected,
            "chunk ({cx}, {cz})"
        );
    }
}

#[test]
fn noise_biomes_match_vanilla_2641() {
    let mut generator = OverworldGenerator::new(0);
    for &(cx, cz, expected) in &[
        (0i32, 0i32, 0x2417_c6f0_0647_f0a5u64),
        (-5, 0, 0x8d50_0f7b_eb10_0325),
    ] {
        let chunk = generator.noise_biome_chunk(cx, cz);
        let mut bytes = Vec::with_capacity(chunk.data.len() * 2);
        for &b in &chunk.data {
            bytes.extend_from_slice(&b.to_le_bytes());
        }
        assert_eq!(fnv1a(&bytes), expected, "noise biomes ({cx}, {cz})");
    }
}

#[test]
fn block_biomes_match_vanilla_2641() {
    let mut generator = OverworldGenerator::new(0);
    // River at chunk (0,0)'s west side, forest at its east side.
    let expected = [
        (0, 0, 0, 43u16),
        (0, -64, 0, 43),
        (0, 100, 0, 43),
        (0, 300, 0, 43),
        (4, 64, 4, 43),
        (10, 70, 10, 22),
    ];
    for (x, y, z, biome) in expected {
        assert_eq!(
            generator.biome_at(x, y, z),
            biome,
            "biome at ({x}, {y}, {z})"
        );
    }
}

#[test]
fn phases_compose_like_full_generation() {
    let mut a = OverworldGenerator::new(0);
    let chunk = a.gen_noise_biomes(0, 0);
    let chunk = a.gen_biomes(0, 0, chunk);
    let chunk = a.gen_terrain(0, 0, chunk);
    let mut bytes = Vec::new();
    for y in -64..320 {
        for z in 0..16 {
            for x in 0..16 {
                let s = chunk.get_block_state(BlockPos::new(x, y, z)).unwrap().raw();
                bytes.extend_from_slice(&s.to_le_bytes());
            }
        }
    }
    assert_eq!(fnv1a(&bytes), 0xaeb1_05e1_5585_08c2);

    let mut b = OverworldGenerator::new(0);
    let trait_chunk = WorldGenerator::gen_until(&mut b, 0, 0, GenerationPhase::Terrain);
    let mut bytes2 = Vec::new();
    for y in -64..320 {
        for z in 0..16 {
            for x in 0..16 {
                let s = trait_chunk
                    .get_block_state(BlockPos::new(x, y, z))
                    .unwrap()
                    .raw();
                bytes2.extend_from_slice(&s.to_le_bytes());
            }
        }
    }
    assert_eq!(bytes, bytes2);
}

#[test]
fn overworld_vertical_range_and_bedrock() {
    let mut generator = OverworldGenerator::new(0);
    let chunk = generator.gen_until(0, 0, GenerationPhase::Terrain);
    assert_eq!(chunk.min_y(), -64);
    assert_eq!(chunk.max_y(), 319);
    let bedrock = 88;
    let mut bedrock_bottom = 0;
    for z in 0..16 {
        for x in 0..16 {
            if chunk
                .get_block_state(BlockPos::new(x, -64, z))
                .unwrap()
                .raw()
                == bedrock
            {
                bedrock_bottom += 1;
            }
        }
    }
    assert_eq!(bedrock_bottom, 256);
}

fn full_chunk_hash(generator: &mut OverworldGenerator, cx: i32, cz: i32) -> u64 {
    let chunk = generator.gen_until(cx, cz, GenerationPhase::Full);
    let mut bytes = Vec::with_capacity(98_304 * 2);
    for y in -64..320 {
        for z in 0..16 {
            for x in 0..16 {
                let state = chunk
                    .get_block_state(BlockPos::new(x, y, z))
                    .expect("overworld section")
                    .raw();
                bytes.extend_from_slice(&state.to_le_bytes());
            }
        }
    }
    fnv1a(&bytes)
}

#[test]
fn full_features_match_vanilla_2641() {
    let cases: &[(i32, i32, u64)] = &[
        (-372, -549, 0x8479_88c6_2d49_7f08),
        (-31, 328, 0xbc9d_9443_168a_823b),
        (278, 96, 0x4231_c6a6_a620_337a),
    ];
    let mut generator = OverworldGenerator::new_with_structures(0, false);
    for &(cx, cz, expected) in cases {
        assert_eq!(
            full_chunk_hash(&mut generator, cx, cz),
            expected,
            "chunk ({cx}, {cz})"
        );
    }
}

#[test]
fn structures_and_features_match_vanilla_2641() {
    let cases: &[(i32, i32, u64)] = &[
        (-150, -172, 0xa91b_4d78_b6ed_951a), // swamp hut
        (-22, -20, 0x1978_73b4_a20b_b936),   // trial chambers + mineshaft
        (-571, 558, 0x8ed4_ff17_fbbf_cf95),  // desert village
        (-43, 108, 0x87a8_c41d_abd3_8485),   // ancient city
    ];
    let mut generator = OverworldGenerator::new(0);
    for &(cx, cz, expected) in cases {
        assert_eq!(
            full_chunk_hash(&mut generator, cx, cz),
            expected,
            "chunk ({cx}, {cz})"
        );
    }
}

// ---------------------------------------------------------------------------
// Nether and End (Minecraft 26.4.1)
// ---------------------------------------------------------------------------

fn fnv1a16(bytes: &[u8]) -> u64 {
    fnv1a(bytes)
}

fn noise_dim_chunk_hash(
    generator: &mut impl DimensionNoiseGen,
    cx: i32,
    cz: i32,
    phase: GenerationPhase,
) -> u64 {
    let chunk = generator.gen_until_dim(cx, cz, phase);
    let mut bytes = Vec::with_capacity(65_536 * 2);
    for y in 0..256 {
        for z in 0..16 {
            for x in 0..16 {
                let state = chunk
                    .get_block_state(BlockPos::new(x, y, z))
                    .expect("nether/end section")
                    .raw();
                bytes.extend_from_slice(&state.to_le_bytes());
            }
        }
    }
    fnv1a16(&bytes)
}

trait DimensionNoiseGen {
    fn gen_until_dim(
        &mut self,
        cx: i32,
        cz: i32,
        phase: GenerationPhase,
    ) -> oxglt_core::chunk::Chunk<16>;
}

impl DimensionNoiseGen for NetherGenerator {
    fn gen_until_dim(
        &mut self,
        cx: i32,
        cz: i32,
        phase: GenerationPhase,
    ) -> oxglt_core::chunk::Chunk<16> {
        self.gen_until(cx, cz, phase)
    }
}

impl DimensionNoiseGen for EndGenerator {
    fn gen_until_dim(
        &mut self,
        cx: i32,
        cz: i32,
        phase: GenerationPhase,
    ) -> oxglt_core::chunk::Chunk<16> {
        self.gen_until(cx, cz, phase)
    }
}

#[test]
fn nether_terrain_matches_vanilla_2641() {
    use oxglt_worldgen::NetherGenerator;
    let cases: &[(i32, i32, u64)] = &[
        (0, 0, 0x1b72_a65b_55bd_a9c4),
        (100, 100, 0x4cb3_8618_a57f_657c),
        (200, 50, 0xc44b_4695_931e_daed),
        (-500, 300, 0x39b7_2a79_90f5_9a4d),
        (1000, -1000, 0xbed3_6e0a_08c3_e8ec),
    ];
    for &(cx, cz, expected) in cases {
        let mut g = NetherGenerator::new_with_structures(0, false);
        assert_eq!(
            noise_dim_chunk_hash(&mut g, cx, cz, GenerationPhase::Terrain),
            expected,
            "nether terrain ({cx}, {cz})"
        );
    }
}

#[test]
fn end_terrain_matches_vanilla_2641() {
    use oxglt_worldgen::EndGenerator;
    let cases: &[(i32, i32, u64)] = &[
        (0, 0, 0x5290_cff7_05c9_b33e),
        (-123, 45, 0x06e7_246d_b1a5_f2a6),
        (300, -150, 0xa4ff_3150_46eb_fef5),
    ];
    for &(cx, cz, expected) in cases {
        let mut g = EndGenerator::new_with_structures(0, false);
        assert_eq!(
            noise_dim_chunk_hash(&mut g, cx, cz, GenerationPhase::Terrain),
            expected,
            "end terrain ({cx}, {cz})"
        );
    }
}

#[test]
fn nether_full_features_match_vanilla_2641() {
    use oxglt_worldgen::NetherGenerator;
    let cases: &[(i32, i32, u64)] = &[
        (0, 0, 0x499f_7b9c_62e6_a9f9),
        (-200, -200, 0x5279_4246_f69f_527f),
        (-200, -131, 0x4652_a867_58e4_8eaf),
        (-200, -186, 0xd955_0614_da34_e646),
        (-200, -142, 0x1d16_a161_4c71_77de),
    ];
    for &(cx, cz, expected) in cases {
        let mut g = NetherGenerator::new_with_structures(0, false);
        assert_eq!(
            noise_dim_chunk_hash(&mut g, cx, cz, GenerationPhase::Full),
            expected,
            "nether features ({cx}, {cz})"
        );
    }
}

#[test]
fn end_full_features_match_vanilla_2641() {
    use oxglt_worldgen::EndGenerator;
    let cases: &[(i32, i32, u64)] = &[
        (6, 0, 0x9399_b185_527c_afb1),
        (2, 0, 0x40b7_bd22_95cf_ad29),
        (0, 2, 0xba28_81ea_b6ae_09f7),
        (-100, -220, 0xe44c_f060_0cbe_7570),
        (300, -150, 0x0846_d2fd_3ea3_bc50),
    ];
    for &(cx, cz, expected) in cases {
        let mut g = EndGenerator::new_with_structures(0, false);
        assert_eq!(
            noise_dim_chunk_hash(&mut g, cx, cz, GenerationPhase::Full),
            expected,
            "end features ({cx}, {cz})"
        );
    }
}

#[test]
fn nether_structures_match_vanilla_2641() {
    use oxglt_worldgen::NetherGenerator;
    let cases: &[(i32, i32, u64)] = &[
        (-300, -202, 0x6bb2_1ba0_d81a_1fa7), // nether fossil
        (-299, -299, 0x97ba_0e6a_422e_80c2), // ruined portal (in_nether)
        (-296, -128, 0x3415_eaaf_60e4_e9cb), // bastion remnant
        (-999, -959, 0x2139_70d7_b828_41ba), // nether fortress
    ];
    for &(cx, cz, expected) in cases {
        let mut g = NetherGenerator::new_with_structures(0, true);
        assert_eq!(
            noise_dim_chunk_hash(&mut g, cx, cz, GenerationPhase::Full),
            expected,
            "nether structures ({cx}, {cz})"
        );
    }
}

#[test]
fn end_structures_match_vanilla_2641() {
    use oxglt_worldgen::EndGenerator;
    let cases: &[(i32, i32, u64)] = &[
        (-498, 242, 0x337a_4de7_dc13_1b29), // end city
        (-499, 243, 0x5ec2_0dd3_fc2a_e22a),
    ];
    for &(cx, cz, expected) in cases {
        let mut g = EndGenerator::new_with_structures(0, true);
        assert_eq!(
            noise_dim_chunk_hash(&mut g, cx, cz, GenerationPhase::Full),
            expected,
            "end structures ({cx}, {cz})"
        );
    }
}
