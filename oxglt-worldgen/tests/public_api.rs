//! Public API smoke tests for flat and noise-based generators.

use oxglt_util::pos::BlockPos;
use oxglt_worldgen::{
    EndGenerator, FlatGenerator, FlatGeneratorSettings, FlatLayer, FlatLevelCache,
    FlatLevelGenerator, FlatLevelGeneratorPreset, FlatLevelGeneratorSettings, FlatLevelPreset,
    FlatLevelSource, FlatPreset, FlatSettings, GenerationPhase, NetherGenerator,
    OverworldGenerator, SuperflatCache, SuperflatGenerator, SuperflatPreset, SuperflatSettings,
    VanillaFlatGenerator, VanillaSuperflatGenerator, WorldGenerator,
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

#[test]
fn superflat_settings_and_presets_public_api_is_usable() {
    let stone = FlatLayer::block("stone", 1);
    let layer = FlatLayer::new(stone.block_state, 2);
    assert_eq!(layer.block_state, stone.block_state);
    assert_eq!(layer.height, 2);

    let settings = FlatLevelGeneratorSettings {
        layers_info: vec![stone],
        biome: stone.block_state,
        structure_overrides: Some(vec!["villages".to_string()]),
        lakes: true,
        features: true,
    };
    assert_eq!(settings.layers_info, vec![stone]);
    assert_eq!(settings.biome, stone.block_state);
    assert_eq!(
        settings.structure_overrides.as_deref(),
        Some(&["villages".to_string()][..])
    );
    assert!(settings.lakes);
    assert!(settings.features);

    let new_settings = FlatLevelGeneratorSettings::new(42, vec![layer]);
    assert_eq!(new_settings.biome_id(), 42);

    let by_name = FlatLevelGeneratorSettings::new_with_biome_name("minecraft:plains", vec![layer]);
    assert_eq!(by_name.get_biome(), by_name.biome);

    let default = FlatLevelGeneratorSettings::default_settings();
    assert_eq!(FlatLevelGeneratorSettings::get_default(), default);
    assert_eq!(default.layers(), default.get_layers_info());
    assert_eq!(default.total_height(), 4);
    assert_eq!(default.get_biome(), default.biome);
    assert!(default.structure_overrides.is_some());

    let built = default
        .clone()
        .with_biome(by_name.biome)
        .with_biome_name("minecraft:plains")
        .with_layers(vec![stone])
        .with_lakes(true)
        .with_features(true)
        .with_structure_overrides(None)
        .with_structure_override_names(["villages", "minecraft:strongholds"]);
    assert!(built.lakes);
    assert!(built.features);
    let overrides = built.structure_overrides().expect("structure overrides");
    assert_eq!(overrides.len(), 2);
    assert_eq!(overrides[0], "villages");
    assert_eq!(overrides[1], "strongholds");

    assert_eq!(FlatPreset::ALL.len(), 9);
    for preset in FlatPreset::ALL {
        assert_eq!(FlatPreset::from_name(preset.name()), Some(preset));
        let preset_settings = preset.settings();
        assert_eq!(
            FlatLevelGeneratorSettings::from_preset(preset),
            preset_settings
        );
    }

    assert_eq!(
        FlatLevelGeneratorSettings::classic_flat(),
        FlatPreset::ClassicFlat.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::tunnelers_dream(),
        FlatPreset::TunnelersDream.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::water_world(),
        FlatPreset::WaterWorld.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::overworld(),
        FlatPreset::Overworld.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::snowy_kingdom(),
        FlatPreset::SnowyKingdom.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::bottomless_pit(),
        FlatPreset::BottomlessPit.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::desert(),
        FlatPreset::Desert.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::redstone_ready(),
        FlatPreset::RedstoneReady.settings()
    );
    assert_eq!(
        FlatLevelGeneratorSettings::the_void(),
        FlatPreset::TheVoid.settings()
    );
}

#[test]
fn superflat_generator_public_api_is_usable() {
    // Feature decoration uses several large stack-resident chunks in debug
    // builds, so give this smoke test a larger thread stack.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let settings = FlatLevelGeneratorSettings::default_settings();
            let mut generator = SuperflatGenerator::new_with_structures(0, false);
            assert_eq!(generator.seed(), 0);
            assert_eq!(generator.settings(), &settings);
            assert_eq!(generator.layers(), settings.layers());
            assert_eq!(generator.biome(), settings.biome_id());
            assert_eq!(generator.biome_at(0, 0, 0), settings.biome_id());
            assert_eq!(generator.biome_at_quart(0, 0, 0), settings.biome_id());
            assert_eq!(generator.noise_biome_at_quart(0, 0, 0), settings.biome_id());
            assert_eq!(generator.spawn_height(), -60);
            assert_eq!(generator.generator_min_y(), 0);
            generator.set_structures_enabled(false);

            let noise_biomes = generator.gen_noise_biomes(0, 0);
            let biomes = generator.gen_biomes(0, 0, noise_biomes);
            let terrain = generator.gen_terrain(0, 0, biomes);
            let _ = generator.gen_features(0, 0, terrain);
            let _ = generator.gen(0, 0);
            let _ = generator.generate(0, 0);
            let _ = generator.gen_until(0, 0, GenerationPhase::Terrain);
            assert_eq!(generator.cache().generated_chunks, 3);

            assert_eq!(
                SuperflatGenerator::with_settings(0, settings.clone()).seed(),
                0
            );
            assert_eq!(
                SuperflatGenerator::new_with_settings(0, settings.clone()).seed(),
                0
            );
            assert_eq!(
                SuperflatGenerator::with_settings_and_structures(0, settings.clone(), false).seed(),
                0
            );
            assert_eq!(
                SuperflatGenerator::new_with_settings_and_structures(0, settings.clone(), false)
                    .seed(),
                0
            );
            assert_eq!(
                SuperflatGenerator::from_preset(0, FlatPreset::ClassicFlat).layers(),
                settings.layers()
            );
            assert_eq!(
                SuperflatGenerator::with_preset(0, FlatPreset::ClassicFlat).seed(),
                0
            );

            let cache = SuperflatCache::new();
            assert_eq!(cache.generated_chunks, 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn superflat_public_aliases_are_usable() {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let preset: FlatLevelGeneratorPreset = FlatLevelPreset::ClassicFlat;
            let preset: SuperflatPreset = preset;
            assert_eq!(preset.name(), "classic_flat");

            let settings: FlatSettings = FlatGeneratorSettings::classic_flat();
            let settings: SuperflatSettings = settings;
            assert_eq!(settings.total_height(), 4);

            let mut generator: FlatLevelGenerator =
                VanillaFlatGenerator::with_settings(0, settings);
            let _: &FlatLevelSource = &generator;
            let _: &VanillaSuperflatGenerator = &generator;
            assert_eq!(generator.seed(), 0);

            generator.set_structures_enabled(false);
            let _ = generator.gen(0, 0);
            let cache: FlatLevelCache = SuperflatCache::new();
            assert_eq!(cache.generated_chunks, 0);
            assert_eq!(generator.cache().generated_chunks, 1);
        })
        .unwrap()
        .join()
        .unwrap();
}
