//! Exactness tests derived from vanilla Minecraft Java 26.4.1 superflat worlds.

use oxglt_util::pos::BlockPos;
use oxglt_worldgen::{FlatLevelGeneratorSettings, FlatPreset, GenerationPhase, SuperflatGenerator};

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

fn chunk_hash_phase(
    generator: &mut SuperflatGenerator,
    cx: i32,
    cz: i32,
    phase: GenerationPhase,
) -> u64 {
    let chunk = generator.gen_until(cx, cz, phase);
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

fn chunk_hash(generator: &mut SuperflatGenerator, cx: i32, cz: i32) -> u64 {
    chunk_hash_phase(generator, cx, cz, GenerationPhase::Full)
}

#[test]
fn default_classic_flat_matches_vanilla_2641() {
    let mut generator = SuperflatGenerator::new(0);
    assert_eq!(
        chunk_hash_phase(&mut generator, 0, 0, GenerationPhase::Terrain),
        0x8b78_b0c6_7033_a725
    );
    let mut generator = SuperflatGenerator::new(0);
    assert_eq!(chunk_hash(&mut generator, 0, 0), 0x8b78_b0c6_7033_a725);
}

struct PresetChunkCases {
    preset: FlatPreset,
    chunks: &'static [(i32, i32, u64)],
}

#[test]
fn flat_presets_match_vanilla_2641_without_structures() {
    let cases = [
        PresetChunkCases {
            preset: FlatPreset::ClassicFlat,
            chunks: &[
                (0, 0, 0x8b78_b0c6_7033_a725),
                (1, 0, 0x8b78_b0c6_7033_a725),
                (0, 1, 0x8b78_b0c6_7033_a725),
            ],
        },
        PresetChunkCases {
            preset: FlatPreset::TunnelersDream,
            chunks: &[(0, 0, 0x48cb_3ecd_08c9_cfdb), (1, 0, 0xc4d2_1ff9_4be7_1437)],
        },
        PresetChunkCases {
            preset: FlatPreset::WaterWorld,
            chunks: &[
                (0, 0, 0x98f5_378d_8f90_9325),
                (1, 0, 0x98f5_378d_8f90_9325),
                (0, 1, 0x98f5_378d_8f90_9325),
            ],
        },
        PresetChunkCases {
            preset: FlatPreset::Overworld,
            chunks: &[
                (0, 0, 0xc998_a155_193e_2df8),
                (1, 0, 0x456d_3a23_7ec9_97e1),
                (0, 1, 0xc2dd_0132_5a86_be09),
            ],
        },
        PresetChunkCases {
            preset: FlatPreset::SnowyKingdom,
            chunks: &[(0, 0, 0x16f0_0f16_a73a_9d25), (1, 0, 0x16f0_0f16_a73a_9d25)],
        },
        PresetChunkCases {
            preset: FlatPreset::BottomlessPit,
            chunks: &[(0, 0, 0x84f4_d035_77cd_7f25)],
        },
        PresetChunkCases {
            preset: FlatPreset::Desert,
            chunks: &[
                (0, 0, 0x5cc8_d20f_bb18_8f81),
                (1, 0, 0x7564_8b76_e9e6_ba37),
                (0, 1, 0x3f77_2392_c835_bb0f),
            ],
        },
        PresetChunkCases {
            preset: FlatPreset::RedstoneReady,
            chunks: &[(0, 0, 0x6f50_a7fc_4f61_2725)],
        },
        PresetChunkCases {
            preset: FlatPreset::TheVoid,
            chunks: &[
                (0, 0, 0x6e30_30d6_decc_b4aa),
                (1, 0, 0xe412_6d40_710a_9f25),
                (0, 1, 0xf8a3_2f6c_a9cb_87e5),
            ],
        },
    ];
    for case in cases {
        let mut generator = SuperflatGenerator::from_preset_with_structures(0, case.preset, false);
        for &(cx, cz, expected) in case.chunks {
            assert_eq!(
                chunk_hash(&mut generator, cx, cz),
                expected,
                "{} ({cx}, {cz})",
                case.preset.name()
            );
        }
    }
}

#[test]
fn flat_far_chunk_matches_vanilla_2641() {
    let mut generator =
        SuperflatGenerator::from_preset_with_structures(0, FlatPreset::TunnelersDream, false);
    assert_eq!(chunk_hash(&mut generator, 100, 100), 0x5e85_75e0_75f6_fa0f);
}

#[test]
fn flat_structures_match_vanilla_2641() {
    let cases: &[(i32, i32, u64)] = &[
        // Village chunks around chunk (15, 2).
        (15, 2, 0x0b4b_8de2_99f2_f902),
        (14, 1, 0x5e58_8999_4341_5ba9),
        // Stronghold chunks around chunk (-19, -108).
        (-19, -108, 0x6b31_76a8_30ea_23fc),
        (-20, -109, 0x0646_221f_c253_f0d2),
        (-19, -106, 0xec8d_b879_ea06_6856),
    ];
    let mut generator = SuperflatGenerator::new(0);
    for &(cx, cz, expected) in cases {
        assert_eq!(chunk_hash(&mut generator, cx, cz), expected, "({cx}, {cz})");
    }
}

#[test]
fn flat_settings_api_and_terrain_layers() {
    let settings = FlatLevelGeneratorSettings::default_settings();
    assert_eq!(settings.layers().len(), 3);
    assert_eq!(settings.total_height(), 4);

    let mut generator =
        SuperflatGenerator::from_preset_with_structures(0, FlatPreset::WaterWorld, false);
    let terrain = generator.gen_until(0, 0, GenerationPhase::Terrain);
    let water = oxglt_worldgen::FlatLayer::block("water", 1).block_state;
    let gravel = oxglt_worldgen::FlatLayer::block("gravel", 1).block_state;
    assert_eq!(
        terrain
            .get_block_state(BlockPos::new(0, 15, 0))
            .unwrap()
            .raw(),
        gravel
    );
    assert_eq!(
        terrain
            .get_block_state(BlockPos::new(0, 16, 0))
            .unwrap()
            .raw(),
        water
    );
    assert_eq!(
        terrain
            .get_block_state(BlockPos::new(0, 105, 0))
            .unwrap()
            .raw(),
        water
    );
    assert_eq!(
        terrain
            .get_block_state(BlockPos::new(0, 106, 0))
            .unwrap()
            .raw(),
        0
    );

    let full = generator.gen_until(0, 0, GenerationPhase::Full);
    assert_eq!(
        full.get_block_state(BlockPos::new(0, 16, 0)).unwrap().raw(),
        water
    );
    assert_eq!(
        full.get_block_state(BlockPos::new(0, 105, 0))
            .unwrap()
            .raw(),
        water
    );
}
