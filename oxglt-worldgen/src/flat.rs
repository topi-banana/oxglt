//! Vanilla Minecraft Java 26.4.1 superflat ("flat") world generation.
//!
//! This module implements the 26.4.1 `FlatLevelSource` /
//! `FlatLevelGeneratorSettings` pipeline:
//!
//! * layered terrain starting at the overworld minimum build height (-64)
//! * a fixed biome source (`minecraft:plains` by default)
//! * the vanilla flat presets from `FlatLevelGeneratorPresets`
//! * flat generation settings adjustment: layers that are not
//!   `MOTION_BLOCKING`-blocking are moved to `FillLayerFeature`s in the
//!   `TOP_LAYER_MODIFICATION` step, biome features are filtered by the
//!   selected `lakes`/`features` flags, and lava lake features can be added
//! * structure sets from `structure_overrides` (or all sets when absent),
//!   filtered against the fixed biome, including flat concentric-ring
//!   stronghold placement seeded with 0
//! * features and structure placement/post-processing on the flat terrain
//!
//! The older generic [`FlatGenerator`] remains available for plugin-style
//! layered worlds. [`SuperflatGenerator`] (aliased as
//! [`VanillaFlatGenerator`] and [`FlatLevelGenerator`]) is the vanilla
//! compatible generator over the 24-section overworld vertical range.

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use oxglt_core::chunk::Chunk;
use oxglt_util::{
    blockstate::BlockState,
    pos::{BlockPos, ChunkPos},
};

use crate::biome::{biome_id_by_name, BiomeClimateNoises};
use crate::blocks;
use crate::feature::config::FeatureRegistry;
use crate::feature::features::{place_fill_layer, place_placed_feature, place_void_start_platform};
use crate::feature::region::{
    decoration_random, BiomeResolverChunk, DimensionKind, FeatureRegion, Pos,
};
use crate::generated::flat_data::ALL_BIOME_FEATURE_STEPS;
use crate::generator::{build_structure_references, possible_set, GenerationPhase, WorldGenerator};
use crate::math::{
    floor_f64, LegacyRandom, PositionalRandomFactory, RandomSource, XoroshiroRandom,
};
use crate::postprocess::{run_post_processing, PostProcessMarks};
use crate::structure::bbox::BBox;
use crate::structure::piece::PostProcessContext;
use crate::structure::placement::{ConcentricRingsPlacement, StructurePlacement};
use crate::structure::registry::StructureRegistry;
use crate::structure::structures::{try_generate_set_start, StructureStart};
use crate::structure::world::StructureWorld;

/// Vanilla overworld chunk dimensions used by flat worlds (dimension type
/// `minecraft:overworld`): 24 sections from Y=-64 through Y=319.
const FLAT_SECTIONS: usize = 24;
const FLAT_MIN_Y: i32 = -64;
const FLAT_HEIGHT: i32 = 384;
/// `FlatLevelSource.getSeaLevel()` in 26.4.1.
const FLAT_SEA_LEVEL: i32 = -63;
/// `FlatLevelSource.getMinY()` in 26.4.1 (used by stronghold/mineshaft
/// placement code; note this differs from the chunk height accessor min Y).
const FLAT_GENERATOR_MIN_Y: i32 = 0;
/// `DimensionType.Y_SIZE` upper bound for the total flat layer height.
const FLAT_Y_SIZE: usize = 4064;
const FEATURE_STEPS: usize = 11;
const STEP_LAKES: usize = 1;
const STEP_UNDERGROUND_STRUCTURES: usize = 3;
const STEP_SURFACE_STRUCTURES: usize = 4;
const STEP_TOP_LAYER_MODIFICATION: usize = 10;

// ---------------------------------------------------------------------------
// Public layer/settings/preset model
// ---------------------------------------------------------------------------

/// One horizontal layer of a layered (superflat) world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatLayer {
    pub block_state: u16,
    pub height: u32,
}

impl FlatLayer {
    pub const fn new(block_state: u16, height: u32) -> Self {
        Self {
            block_state,
            height,
        }
    }

    /// Creates a layer from a block name (for example `"minecraft:stone"`).
    pub fn block(name: &str, height: u32) -> Self {
        Self {
            block_state: blocks::default_state(name),
            height,
        }
    }
}

/// Vanilla `FlatLevelGeneratorSettings` for 26.4.1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatLevelGeneratorSettings {
    /// `FlatLevelGeneratorSettings.getLayersInfo()` (bottom-up).
    pub layers_info: Vec<FlatLayer>,
    /// Fixed biome id (`Biome` registry id from the 26.4.1 data tables).
    pub biome: u16,
    /// `structure_overrides`. `None` means all structure sets.
    pub structure_overrides: Option<Vec<String>>,
    /// `lakes` field: adds the vanilla lava lakes to the LAKES step.
    pub lakes: bool,
    /// `features` field: copy biome features (minus underground/surface
    /// structures and optionally lakes) into the adjusted settings.
    pub features: bool,
}

/// Convenience aliases matching common names for the flat settings type.
pub type FlatSettings = FlatLevelGeneratorSettings;
pub type SuperflatSettings = FlatLevelGeneratorSettings;
pub type FlatGeneratorSettings = FlatLevelGeneratorSettings;

impl Default for FlatLevelGeneratorSettings {
    fn default() -> Self {
        Self::default_settings()
    }
}

impl FlatLevelGeneratorSettings {
    /// Creates settings with no structure overrides and lakes/features off.
    pub fn new(biome: u16, layers_info: Vec<FlatLayer>) -> Self {
        Self {
            layers_info,
            biome,
            structure_overrides: None,
            lakes: false,
            features: false,
        }
    }

    /// Creates settings from a biome name (e.g. `"minecraft:plains"`).
    pub fn new_with_biome_name(biome_name: &str, layers_info: Vec<FlatLayer>) -> Self {
        let name = biome_name.strip_prefix("minecraft:").unwrap_or(biome_name);
        let biome = biome_id_by_name(name).unwrap_or(42);
        Self::new(biome, layers_info)
    }

    /// Vanilla `FlatLevelGeneratorSettings.getDefault`: classic flat layers,
    /// plains biome, strongholds + villages, no decoration or lakes.
    pub fn default_settings() -> Self {
        Self {
            layers_info: vec![
                FlatLayer::block("bedrock", 1),
                FlatLayer::block("dirt", 2),
                FlatLayer::block("grass_block", 1),
            ],
            biome: biome_id("plains"),
            structure_overrides: Some(vec!["strongholds".to_string(), "villages".to_string()]),
            lakes: false,
            features: false,
        }
    }

    /// Alias for [`Self::default_settings`].
    pub fn get_default() -> Self {
        Self::default_settings()
    }

    pub fn with_biome(mut self, biome: u16) -> Self {
        self.biome = biome;
        self
    }

    pub fn with_biome_name(mut self, biome_name: &str) -> Self {
        let name = biome_name.strip_prefix("minecraft:").unwrap_or(biome_name);
        if let Some(id) = biome_id_by_name(name) {
            self.biome = id;
        }
        self
    }

    pub fn with_layers(mut self, layers_info: Vec<FlatLayer>) -> Self {
        self.layers_info = layers_info;
        self
    }

    pub fn with_lakes(mut self, lakes: bool) -> Self {
        self.lakes = lakes;
        self
    }

    pub fn with_features(mut self, features: bool) -> Self {
        self.features = features;
        self
    }

    pub fn with_structure_overrides(mut self, overrides: Option<Vec<String>>) -> Self {
        self.structure_overrides = overrides;
        self
    }

    pub fn with_structure_override_names<I, S>(mut self, names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.structure_overrides = Some(
            names
                .into_iter()
                .map(|s| {
                    let s: String = s.into();
                    s.strip_prefix("minecraft:")
                        .unwrap_or(s.as_str())
                        .to_string()
                })
                .collect(),
        );
        self
    }

    pub fn from_preset(preset: FlatPreset) -> Self {
        preset.settings()
    }

    pub fn classic_flat() -> Self {
        FlatPreset::ClassicFlat.settings()
    }

    pub fn tunnelers_dream() -> Self {
        FlatPreset::TunnelersDream.settings()
    }

    pub fn water_world() -> Self {
        FlatPreset::WaterWorld.settings()
    }

    pub fn overworld() -> Self {
        FlatPreset::Overworld.settings()
    }

    pub fn snowy_kingdom() -> Self {
        FlatPreset::SnowyKingdom.settings()
    }

    pub fn bottomless_pit() -> Self {
        FlatPreset::BottomlessPit.settings()
    }

    pub fn desert() -> Self {
        FlatPreset::Desert.settings()
    }

    pub fn redstone_ready() -> Self {
        FlatPreset::RedstoneReady.settings()
    }

    pub fn the_void() -> Self {
        FlatPreset::TheVoid.settings()
    }

    pub fn biome_id(&self) -> u16 {
        self.biome
    }

    pub fn get_biome(&self) -> u16 {
        self.biome
    }

    pub fn layers(&self) -> &[FlatLayer] {
        &self.layers_info
    }

    pub fn get_layers_info(&self) -> &[FlatLayer] {
        &self.layers_info
    }

    pub fn structure_overrides(&self) -> Option<&[String]> {
        self.structure_overrides.as_deref()
    }

    /// `FlatLevelGeneratorSettings.getSpawnHeight` contribution: the number of
    /// expanded layers before adjustment.
    pub fn total_height(&self) -> usize {
        self.expanded_layers().len()
    }

    /// Expands `layers_info` the same way `updateLayers()` does, capped at
    /// `DimensionType.Y_SIZE`.
    fn expanded_layers(&self) -> Vec<Option<u16>> {
        let mut layers = Vec::new();
        for layer in &self.layers_info {
            for _ in 0..layer.height {
                if layers.len() >= FLAT_Y_SIZE {
                    break;
                }
                layers.push(Some(layer.block_state));
            }
            if layers.len() >= FLAT_Y_SIZE {
                break;
            }
        }
        layers
    }

    /// Computes the adjusted runtime used by `FlatLevelSource`. Mirrors
    /// `FlatLevelGeneratorSettings.adjustGenerationSettings`.
    fn adjusted(&self) -> FlatAdjusted {
        let mut layers = self.expanded_layers();
        let void_gen = layers.iter().all(|s| {
            s.map(|state| blocks::block_name(state) == "air")
                .unwrap_or(true)
        });

        let mut feature_steps: Vec<Vec<AdjustedFlatFeature>> =
            (0..FEATURE_STEPS).map(|_| Vec::new()).collect();

        if self.lakes {
            feature_steps[STEP_LAKES].push(AdjustedFlatFeature {
                kind: FlatFeatureKind::Placed(placed_idx("lake_lava_underground")),
                global_index: 0,
            });
            feature_steps[STEP_LAKES].push(AdjustedFlatFeature {
                kind: FlatFeatureKind::Placed(placed_idx("lake_lava_surface")),
                global_index: 0,
            });
        }

        let the_void = biome_id("the_void");
        let biome_decoration = (!void_gen || self.biome == the_void) && self.features;
        if biome_decoration {
            if let Some(original) = ALL_BIOME_FEATURE_STEPS.get(self.biome as usize) {
                for (step, list) in original.iter().enumerate() {
                    if step >= FEATURE_STEPS
                        || step == STEP_UNDERGROUND_STRUCTURES
                        || step == STEP_SURFACE_STRUCTURES
                        || (self.lakes && step == STEP_LAKES)
                    {
                        continue;
                    }
                    for &idx in list.iter() {
                        let kind = if idx == u16::MAX {
                            FlatFeatureKind::VoidStartPlatform
                        } else {
                            FlatFeatureKind::Placed(idx as usize)
                        };
                        feature_steps[step].push(AdjustedFlatFeature {
                            kind,
                            global_index: 0,
                        });
                    }
                }
            }
        }

        for (index, layer) in layers.iter_mut().enumerate() {
            let Some(state) = *layer else { continue };
            if !motion_blocking_opaque(state) {
                *layer = None;
                feature_steps[STEP_TOP_LAYER_MODIFICATION].push(AdjustedFlatFeature {
                    kind: FlatFeatureKind::FillLayer {
                        height: index as i32,
                        state,
                    },
                    global_index: 0,
                });
            }
        }

        // FeatureSorter over a single fixed biome yields each step's feature
        // list in biome JSON order. `applyBiomeDecoration` seeds features with
        // their local index within the step's feature list.
        for step in feature_steps.iter_mut() {
            for (local_index, feature) in step.iter_mut().enumerate() {
                feature.global_index = local_index;
            }
        }

        FlatAdjusted {
            layers,
            feature_steps,
        }
    }
}

fn biome_id(name: &str) -> u16 {
    biome_id_by_name(name).expect("known 26.4.1 biome")
}

fn placed_idx(name: &str) -> usize {
    crate::generated::feature_data::placed_name_index(name).expect("known placed feature")
}

fn motion_blocking_opaque(state: u16) -> bool {
    blocks::is_in_tag(state, "blocks_motion_in_heightmap") || !blocks::fluid_state(state).is_empty()
}

/// Vanilla `FlatLevelGeneratorPresets` entries (26.4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlatPreset {
    ClassicFlat,
    TunnelersDream,
    WaterWorld,
    Overworld,
    SnowyKingdom,
    BottomlessPit,
    Desert,
    RedstoneReady,
    TheVoid,
}

pub type FlatLevelPreset = FlatPreset;
pub type SuperflatPreset = FlatPreset;
pub type FlatLevelGeneratorPreset = FlatPreset;

impl FlatPreset {
    pub const ALL: [FlatPreset; 9] = [
        FlatPreset::ClassicFlat,
        FlatPreset::TunnelersDream,
        FlatPreset::WaterWorld,
        FlatPreset::Overworld,
        FlatPreset::SnowyKingdom,
        FlatPreset::BottomlessPit,
        FlatPreset::Desert,
        FlatPreset::RedstoneReady,
        FlatPreset::TheVoid,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            FlatPreset::ClassicFlat => "classic_flat",
            FlatPreset::TunnelersDream => "tunnelers_dream",
            FlatPreset::WaterWorld => "water_world",
            FlatPreset::Overworld => "overworld",
            FlatPreset::SnowyKingdom => "snowy_kingdom",
            FlatPreset::BottomlessPit => "bottomless_pit",
            FlatPreset::Desert => "desert",
            FlatPreset::RedstoneReady => "redstone_ready",
            FlatPreset::TheVoid => "the_void",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// Builds the exact 26.4.1 `FlatLevelGeneratorSettings` for this preset.
    pub fn settings(self) -> FlatLevelGeneratorSettings {
        let layers = |layers: &[(&str, u32)]| -> Vec<FlatLayer> {
            layers
                .iter()
                .map(|&(name, height)| FlatLayer::block(name, height))
                .collect()
        };
        let overrides = |names: &[&str]| -> Option<Vec<String>> {
            Some(names.iter().map(|s| s.to_string()).collect())
        };
        match self {
            FlatPreset::ClassicFlat => FlatLevelGeneratorSettings {
                layers_info: layers(&[("bedrock", 1), ("dirt", 2), ("grass_block", 1)]),
                biome: biome_id("plains"),
                structure_overrides: overrides(&["villages"]),
                lakes: false,
                features: false,
            },
            FlatPreset::TunnelersDream => FlatLevelGeneratorSettings {
                layers_info: layers(&[
                    ("bedrock", 1),
                    ("stone", 230),
                    ("dirt", 5),
                    ("grass_block", 1),
                ]),
                biome: biome_id("windswept_hills"),
                structure_overrides: overrides(&["mineshafts", "strongholds"]),
                lakes: false,
                features: true,
            },
            FlatPreset::WaterWorld => FlatLevelGeneratorSettings {
                layers_info: layers(&[
                    ("bedrock", 1),
                    ("deepslate", 64),
                    ("stone", 5),
                    ("dirt", 5),
                    ("gravel", 5),
                    ("water", 90),
                ]),
                biome: biome_id("deep_ocean"),
                structure_overrides: overrides(&["ocean_ruins", "shipwrecks", "ocean_monuments"]),
                lakes: false,
                features: false,
            },
            FlatPreset::Overworld => FlatLevelGeneratorSettings {
                layers_info: layers(&[
                    ("bedrock", 1),
                    ("stone", 59),
                    ("dirt", 3),
                    ("grass_block", 1),
                ]),
                biome: biome_id("plains"),
                structure_overrides: overrides(&[
                    "villages",
                    "mineshafts",
                    "pillager_outposts",
                    "ruined_portals",
                    "strongholds",
                ]),
                lakes: true,
                features: true,
            },
            FlatPreset::SnowyKingdom => FlatLevelGeneratorSettings {
                layers_info: layers(&[
                    ("bedrock", 1),
                    ("stone", 59),
                    ("dirt", 3),
                    ("grass_block", 1),
                    ("snow", 1),
                ]),
                biome: biome_id("snowy_plains"),
                structure_overrides: overrides(&["villages", "igloos"]),
                lakes: false,
                features: false,
            },
            FlatPreset::BottomlessPit => FlatLevelGeneratorSettings {
                layers_info: layers(&[("cobblestone", 2), ("dirt", 3), ("grass_block", 1)]),
                biome: biome_id("plains"),
                structure_overrides: overrides(&["villages"]),
                lakes: false,
                features: false,
            },
            FlatPreset::Desert => FlatLevelGeneratorSettings {
                layers_info: layers(&[
                    ("bedrock", 1),
                    ("stone", 3),
                    ("sandstone", 52),
                    ("sand", 8),
                ]),
                biome: biome_id("desert"),
                structure_overrides: overrides(&[
                    "villages",
                    "desert_pyramids",
                    "mineshafts",
                    "strongholds",
                ]),
                lakes: false,
                features: true,
            },
            FlatPreset::RedstoneReady => FlatLevelGeneratorSettings {
                layers_info: layers(&[("bedrock", 1), ("stone", 3), ("sandstone", 116)]),
                biome: biome_id("desert"),
                structure_overrides: Some(Vec::new()),
                lakes: false,
                features: false,
            },
            FlatPreset::TheVoid => FlatLevelGeneratorSettings {
                layers_info: layers(&[("air", 1)]),
                biome: biome_id("the_void"),
                structure_overrides: Some(Vec::new()),
                lakes: false,
                features: true,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Adjusted runtime model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlatFeatureKind {
    Placed(usize),
    FillLayer { height: i32, state: u16 },
    VoidStartPlatform,
}

#[derive(Clone, Copy, Debug)]
struct AdjustedFlatFeature {
    kind: FlatFeatureKind,
    global_index: usize,
}

struct FlatAdjusted {
    /// Expanded layer list after `adjustGenerationSettings` nulls non-opaque
    /// layers (those placed later by `FillLayerFeature`).
    layers: Vec<Option<u16>>,
    feature_steps: Vec<Vec<AdjustedFlatFeature>>,
}

// ---------------------------------------------------------------------------
// Vanilla superflat generator
// ---------------------------------------------------------------------------

/// Persistent cache for [`SuperflatGenerator`].
pub struct SuperflatCache {
    pub generated_chunks: usize,
    feature_registry: Option<FeatureRegistry>,
    terrain_chunks: BTreeMap<ChunkPos, Chunk<FLAT_SECTIONS>>,
    structure_starts: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>>,
    structure_references: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>>,
    stronghold_rings: Option<Vec<(i32, i32)>>,
}

impl Default for SuperflatCache {
    fn default() -> Self {
        Self::new()
    }
}

impl SuperflatCache {
    pub fn new() -> Self {
        Self {
            generated_chunks: 0,
            feature_registry: None,
            terrain_chunks: BTreeMap::new(),
            structure_starts: BTreeMap::new(),
            structure_references: BTreeMap::new(),
            stronghold_rings: None,
        }
    }
}

pub type FlatLevelCache = SuperflatCache;

/// Vanilla Minecraft Java 26.4.1 superflat chunk generator.
pub struct SuperflatGenerator {
    seed: i64,
    settings: FlatLevelGeneratorSettings,
    adjusted: FlatAdjusted,
    main_random_factory: PositionalRandomFactory,
    biome_climate: BiomeClimateNoises,
    structures: Option<StructureRegistry>,
    structures_enabled: bool,
    cache: SuperflatCache,
}

/// Aliases for the vanilla superflat generator.
pub type FlatLevelGenerator = SuperflatGenerator;
pub type VanillaFlatGenerator = SuperflatGenerator;
pub type FlatLevelSource = SuperflatGenerator;
pub type VanillaSuperflatGenerator = SuperflatGenerator;

impl SuperflatGenerator {
    /// Creates the default vanilla flat generator (`level-type=minecraft:flat`:
    /// classic flat layers, plains biome, strongholds + villages).
    pub fn new(seed: i64) -> Self {
        Self::with_settings(seed, FlatLevelGeneratorSettings::default_settings())
    }

    /// Creates a generator with the given flat settings.
    pub fn with_settings(seed: i64, settings: FlatLevelGeneratorSettings) -> Self {
        Self::with_settings_and_structures(seed, settings, true)
    }

    /// Alias for [`Self::with_settings`].
    pub fn new_with_settings(seed: i64, settings: FlatLevelGeneratorSettings) -> Self {
        Self::with_settings(seed, settings)
    }

    /// Creates the default flat generator with structures optionally disabled
    /// (vanilla `generate-structures=false`).
    pub fn new_with_structures(seed: i64, structures_enabled: bool) -> Self {
        Self::with_settings_and_structures(
            seed,
            FlatLevelGeneratorSettings::default_settings(),
            structures_enabled,
        )
    }

    pub fn with_settings_and_structures(
        seed: i64,
        settings: FlatLevelGeneratorSettings,
        structures_enabled: bool,
    ) -> Self {
        let mut xr = XoroshiroRandom::new(seed);
        let main_random_factory = xr.fork_positional();
        let adjusted = settings.adjusted();
        Self {
            seed,
            settings,
            adjusted,
            main_random_factory,
            biome_climate: BiomeClimateNoises::new(),
            structures: None,
            structures_enabled,
            cache: SuperflatCache::new(),
        }
    }

    pub fn new_with_settings_and_structures(
        seed: i64,
        settings: FlatLevelGeneratorSettings,
        structures_enabled: bool,
    ) -> Self {
        Self::with_settings_and_structures(seed, settings, structures_enabled)
    }

    pub fn from_preset(seed: i64, preset: FlatPreset) -> Self {
        Self::with_settings(seed, preset.settings())
    }

    pub fn with_preset(seed: i64, preset: FlatPreset) -> Self {
        Self::from_preset(seed, preset)
    }

    pub fn from_preset_with_structures(
        seed: i64,
        preset: FlatPreset,
        structures_enabled: bool,
    ) -> Self {
        Self::with_settings_and_structures(seed, preset.settings(), structures_enabled)
    }

    pub fn set_structures_enabled(&mut self, enabled: bool) {
        self.structures_enabled = enabled;
    }

    pub fn seed(&self) -> i64 {
        self.seed
    }

    pub fn settings(&self) -> &FlatLevelGeneratorSettings {
        &self.settings
    }

    pub fn layers(&self) -> &[FlatLayer] {
        &self.settings.layers_info
    }

    pub fn biome(&self) -> u16 {
        self.settings.biome
    }

    /// Biome at a block position after biome zooming: a fixed biome source
    /// always returns the configured biome.
    pub fn biome_at(&mut self, _block_x: i32, _block_y: i32, _block_z: i32) -> u16 {
        self.settings.biome
    }

    /// Biome at a quart coordinate (fixed biome source).
    pub fn biome_at_quart(&mut self, _quart_x: i32, _quart_y: i32, _quart_z: i32) -> u16 {
        self.settings.biome
    }

    pub fn noise_biome_at_quart(&mut self, _quart_x: i32, _quart_y: i32, _quart_z: i32) -> u16 {
        self.settings.biome
    }

    /// `FlatLevelSource.getSpawnHeight` for the overworld height accessor.
    pub fn spawn_height(&self) -> i32 {
        FLAT_MIN_Y + FLAT_HEIGHT.min(self.adjusted.layers.len() as i32)
    }

    /// `FlatLevelSource.getMinY()` (generator vertical origin, not the chunk
    /// height accessor minimum).
    pub fn generator_min_y(&self) -> i32 {
        FLAT_GENERATOR_MIN_Y
    }

    fn terrain_chunk(&mut self, cx: i32, cz: i32) -> Chunk<FLAT_SECTIONS> {
        let pos = ChunkPos::new(cx, cz);
        if let Some(chunk) = self.cache.terrain_chunks.get(&pos) {
            return chunk.clone();
        }
        let chunk = self.build_terrain_chunk();
        self.cache.terrain_chunks.insert(pos, chunk.clone());
        chunk
    }

    fn build_terrain_chunk(&self) -> Chunk<FLAT_SECTIONS> {
        let mut chunk = Chunk::with_min_y(FLAT_MIN_Y);
        let limit = FLAT_HEIGHT.min(self.adjusted.layers.len() as i32);
        for layer_index in 0..limit {
            let Some(state) = self.adjusted.layers[layer_index as usize] else {
                continue;
            };
            let y = FLAT_MIN_Y + layer_index;
            for z in 0..16 {
                for x in 0..16 {
                    chunk.set_block_state(BlockPos::new(x, y, z), BlockState::new(state));
                }
            }
        }
        chunk
    }

    /// Terrain-stage chunk containing all configured layers (including those
    /// that `adjustGenerationSettings` moves to `FillLayerFeature`s).
    fn build_raw_terrain_chunk(&self) -> Chunk<FLAT_SECTIONS> {
        let mut chunk = Chunk::with_min_y(FLAT_MIN_Y);
        let layers = self.settings.expanded_layers();
        let limit = FLAT_HEIGHT.min(layers.len() as i32);
        for layer_index in 0..limit {
            let Some(state) = layers[layer_index as usize] else {
                continue;
            };
            if state == 0 {
                continue;
            }
            let y = FLAT_MIN_Y + layer_index;
            for z in 0..16 {
                for x in 0..16 {
                    chunk.set_block_state(BlockPos::new(x, y, z), BlockState::new(state));
                }
            }
        }
        chunk
    }

    fn ensure_feature_registry(&mut self) {
        if self.cache.feature_registry.is_none() {
            self.cache.feature_registry = Some(FeatureRegistry::load());
        }
    }

    fn ensure_structure_registry(&mut self) {
        if !self.structures_enabled {
            return;
        }
        if self.structures.is_none() {
            self.structures = Some(StructureRegistry::load());
        }
    }

    fn possible_structure_sets(
        &self,
        registry: &StructureRegistry,
    ) -> Vec<Rc<crate::structure::registry::StructureSetDef>> {
        let possible = [self.settings.biome];
        if let Some(names) = &self.settings.structure_overrides {
            let mut out = Vec::new();
            for name in names {
                let key = name.strip_prefix("minecraft:").unwrap_or(name);
                if let Some(set) = registry.sets_by_name.get(key) {
                    if possible_set(set, registry, &possible) {
                        out.push(set.clone());
                    }
                }
            }
            out
        } else {
            registry
                .sets
                .iter()
                .filter(|set| possible_set(set, registry, &possible))
                .cloned()
                .collect()
        }
    }

    fn ensure_stronghold_rings(&mut self) {
        if !self.structures_enabled || self.cache.stronghold_rings.is_some() {
            return;
        }
        self.ensure_structure_registry();
        let placement = self.structures.as_ref().and_then(|registry| {
            self.possible_structure_sets(registry)
                .into_iter()
                .find_map(|set| match &set.placement {
                    StructurePlacement::ConcentricRings(p) => Some(p.clone()),
                    _ => None,
                })
        });
        let rings = if let Some(p) = placement {
            compute_flat_ring_positions(&p, self.settings.biome)
        } else {
            Vec::new()
        };
        self.cache.stronghold_rings = Some(rings);
    }

    fn ensure_structure_starts(&mut self, cx: i32, cz: i32, rings: Option<Vec<(i32, i32)>>) {
        if !self.structures_enabled {
            return;
        }
        if self.cache.structure_starts.contains_key(&(cx, cz)) {
            return;
        }
        self.ensure_structure_registry();
        let seed = self.seed;
        let Some(registry) = self.structures.as_ref() else {
            self.cache.structure_starts.insert((cx, cz), Vec::new());
            return;
        };
        let sets = self.possible_structure_sets(registry);
        let mut world = FlatStructureWorld {
            layers: &self.adjusted.layers,
            biome: self.settings.biome,
            climate: &self.biome_climate,
            top_y: flat_top_block_y(&self.adjusted.layers),
            solid_y: flat_top_solid_block_y(&self.adjusted.layers),
        };
        let mut starts = Vec::new();
        for set in sets {
            if !set
                .placement
                .is_structure_chunk(registry, seed, cx, cz, rings.as_ref())
            {
                continue;
            }
            if let Some(start) = try_generate_set_start(registry, &set, &mut world, seed, cx, cz) {
                starts.push(Rc::new(start));
            }
        }
        self.cache.structure_starts.insert((cx, cz), starts);
    }

    fn ensure_structure_starts_cached(&mut self, cx: i32, cz: i32) {
        if !self.structures_enabled {
            return;
        }
        if self.cache.structure_starts.contains_key(&(cx, cz)) {
            return;
        }
        self.ensure_stronghold_rings();
        let rings = self.cache.stronghold_rings.clone();
        self.ensure_structure_starts(cx, cz, rings);
    }

    fn structure_references_for(&mut self, cx: i32, cz: i32) -> Vec<Rc<StructureStart>> {
        if !self.structures_enabled {
            return Vec::new();
        }
        if let Some(r) = self.cache.structure_references.get(&(cx, cz)) {
            return r.clone();
        }
        for sx in (cx - 8)..=(cx + 8) {
            for sz in (cz - 8)..=(cz + 8) {
                self.ensure_structure_starts_cached(sx, sz);
            }
        }
        let refs = build_structure_references(&self.cache.structure_starts, cx, cz);
        self.cache
            .structure_references
            .insert((cx, cz), refs.clone());
        refs
    }

    fn build_feature_region(
        &mut self,
        cx: i32,
        cz: i32,
        _center_chunk: &Chunk<FLAT_SECTIONS>,
    ) -> FeatureRegion<FLAT_SECTIONS> {
        let biome = self.settings.biome;
        let mut region = FeatureRegion::new(cx, cz, FLAT_MIN_Y, FLAT_HEIGHT);
        region.seed = self.seed;
        region.main_random_factory = self.main_random_factory;
        region.configure_dimension(
            DimensionKind::Overworld,
            FLAT_GENERATOR_MIN_Y,
            FLAT_HEIGHT,
            FLAT_SEA_LEVEL,
        );
        region.flat_biome_features = true;
        for dx in -2..=2 {
            for dz in -2..=2 {
                let ccx = cx + dx;
                let ccz = cz + dz;
                let chunk = self.terrain_chunk(ccx, ccz);
                region.insert_chunk_with_marks(ccx, ccz, chunk, PostProcessMarks::new());
                region.biomes.insert(
                    (ccx, ccz),
                    BiomeResolverChunk::new_fixed(ccx, ccz, FLAT_MIN_Y, FLAT_HEIGHT, biome),
                );
            }
        }
        region
    }

    fn apply_flat_decoration(
        &self,
        region: &mut FeatureRegion<FLAT_SECTIONS>,
        cx: i32,
        cz: i32,
        structure_refs: Option<&[Rc<StructureStart>]>,
    ) {
        let registry = self
            .cache
            .feature_registry
            .as_ref()
            .expect("feature registry");
        let structure_registry = if self.structures_enabled {
            self.structures.as_ref()
        } else {
            None
        };
        let (mut random, decoration_seed) = decoration_random(self.seed, cx, cz);
        let origin = Pos::new(cx * 16, FLAT_MIN_Y, cz * 16);
        for step in 0..FEATURE_STEPS {
            if let Some(sreg) = structure_registry {
                let mut structure_index = 0i32;
                for structure in sreg.structures.iter() {
                    if structure.step as usize != step {
                        continue;
                    }
                    random.set_feature_seed(decoration_seed, structure_index, step as i32);
                    if let Some(refs) = structure_refs {
                        let ctx = PostProcessContext {
                            registry: sreg,
                            feature_registry: registry,
                            world_seed: self.seed,
                        };
                        let chunk_bb = BBox::new(
                            cx * 16,
                            FLAT_MIN_Y + 1,
                            cz * 16,
                            cx * 16 + 15,
                            FLAT_MIN_Y + FLAT_HEIGHT - 1,
                            cz * 16 + 15,
                        );
                        for start in refs {
                            if start.structure.name == structure.name {
                                start.place_in_chunk(region, &ctx, &mut random, &chunk_bb, cx, cz);
                            }
                        }
                    }
                    structure_index += 1;
                }
            }
            if let Some(step_features) = self.adjusted.feature_steps.get(step) {
                for feature in step_features {
                    random.set_feature_seed(
                        decoration_seed,
                        feature.global_index as i32,
                        step as i32,
                    );
                    match feature.kind {
                        FlatFeatureKind::Placed(idx) => {
                            let placed = &registry.placed[idx];
                            let _ = place_placed_feature(
                                placed,
                                registry,
                                region,
                                &mut random,
                                origin,
                                Some(idx),
                                &registry.info_noise,
                            );
                        }
                        FlatFeatureKind::FillLayer { height, state } => {
                            let _ = place_fill_layer(region, origin, height, state);
                        }
                        FlatFeatureKind::VoidStartPlatform => {
                            let _ = place_void_start_platform(region, origin);
                        }
                    }
                }
            }
        }
    }

    fn decorate_features_center(&mut self, cx: i32, cz: i32, chunk: &mut Chunk<FLAT_SECTIONS>) {
        self.ensure_feature_registry();
        let mut region = self.build_feature_region(cx, cz, chunk);
        // Vanilla `ChunkGenerationTask` schedules each ChunkStatus layer in
        // ascending X then ascending Z order. Restricting that global raster
        // order to the 3x3 centers whose write radius reaches this chunk gives
        // dx ascending (outer), dz ascending (inner).
        let order = [
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 0),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ];
        let mut refs_by_center: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>> = BTreeMap::new();
        if self.structures_enabled {
            for &(dx, dz) in &order {
                let center_cx = cx + dx;
                let center_cz = cz + dz;
                refs_by_center.insert(
                    (center_cx, center_cz),
                    self.structure_references_for(center_cx, center_cz),
                );
            }
        }
        for starts in refs_by_center.values() {
            for start in starts {
                start.reset_post_process_state();
            }
        }
        for &(dx, dz) in &order {
            let center_cx = cx + dx;
            let center_cz = cz + dz;
            region.center_cx = center_cx;
            region.center_cz = center_cz;
            let region_factory = region
                .main_random_factory
                .from_hash_of("minecraft:worldgen_region_random")
                .fork_positional();
            region.level_random = region_factory.at(center_cx * 16, 0, center_cz * 16);
            let refs = refs_by_center
                .get(&(center_cx, center_cz))
                .map(|v| v.as_slice());
            self.apply_flat_decoration(&mut region, center_cx, center_cz, refs);
        }
        for dx in -1..=1 {
            for dz in -1..=1 {
                run_post_processing(&mut region, cx + dx, cz + dz);
            }
        }
        if let Some(rc) = region.chunks.remove(&(cx, cz)) {
            *chunk = rc.chunk;
        }
        self.cache.generated_chunks += 1;
    }

    // Inherent convenience methods mirroring OverworldGenerator.
    pub fn gen(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<FLAT_SECTIONS> {
        self.gen_until(chunk_x, chunk_z, GenerationPhase::Full)
    }

    pub fn generate(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<FLAT_SECTIONS> {
        self.gen(chunk_x, chunk_z)
    }

    pub fn gen_until(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        phase: GenerationPhase,
    ) -> Chunk<FLAT_SECTIONS> {
        let mut chunk = Chunk::with_min_y(FLAT_MIN_Y);
        let pos = ChunkPos::new(chunk_x, chunk_z);
        for p in GenerationPhase::ALL {
            if p > phase {
                break;
            }
            self.generate_phase(pos, p, &mut chunk);
        }
        chunk
    }

    pub fn gen_noise_biomes(&mut self, _chunk_x: i32, _chunk_z: i32) -> Chunk<FLAT_SECTIONS> {
        Chunk::with_min_y(FLAT_MIN_Y)
    }

    pub fn gen_biomes(
        &mut self,
        _chunk_x: i32,
        _chunk_z: i32,
        chunk: Chunk<FLAT_SECTIONS>,
    ) -> Chunk<FLAT_SECTIONS> {
        chunk
    }

    pub fn gen_terrain(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        mut chunk: Chunk<FLAT_SECTIONS>,
    ) -> Chunk<FLAT_SECTIONS> {
        self.generate_phase(
            ChunkPos::new(chunk_x, chunk_z),
            GenerationPhase::Terrain,
            &mut chunk,
        );
        chunk
    }

    pub fn gen_features(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        mut chunk: Chunk<FLAT_SECTIONS>,
    ) -> Chunk<FLAT_SECTIONS> {
        self.generate_phase(
            ChunkPos::new(chunk_x, chunk_z),
            GenerationPhase::Features,
            &mut chunk,
        );
        chunk
    }

    fn generate_phase(
        &mut self,
        pos: ChunkPos,
        phase: GenerationPhase,
        chunk: &mut Chunk<FLAT_SECTIONS>,
    ) {
        match phase {
            GenerationPhase::StructureStarts => {
                self.ensure_structure_starts_cached(pos.x, pos.z);
            }
            GenerationPhase::StructureReferences => {
                let _ = self.structure_references_for(pos.x, pos.z);
            }
            GenerationPhase::NoiseBiomes | GenerationPhase::Biomes => {}
            GenerationPhase::Terrain => {
                *chunk = self.build_raw_terrain_chunk();
            }
            GenerationPhase::Features => {
                self.decorate_features_center(pos.x, pos.z, chunk);
            }
            GenerationPhase::Full => {}
        }
    }
}

impl WorldGenerator<FLAT_SECTIONS> for SuperflatGenerator {
    type Cache = SuperflatCache;

    fn cache(&self) -> &Self::Cache {
        &self.cache
    }

    fn cache_mut(&mut self) -> &mut Self::Cache {
        &mut self.cache
    }

    fn min_y(&self) -> i32 {
        FLAT_MIN_Y
    }

    fn generate_phase(
        &mut self,
        pos: ChunkPos,
        phase: GenerationPhase,
        chunk: &mut Chunk<FLAT_SECTIONS>,
    ) {
        SuperflatGenerator::generate_phase(self, pos, phase, chunk);
    }
}

// ---------------------------------------------------------------------------
// Flat structure world / ring placement
// ---------------------------------------------------------------------------

fn flat_block_is_liquid(state: u16) -> bool {
    matches!(blocks::block_name(state), "water" | "lava")
}

fn flat_top_block_y(layers: &[Option<u16>]) -> i32 {
    let mut top = FLAT_MIN_Y - 1;
    for (i, layer) in layers.iter().enumerate() {
        if let Some(state) = *layer {
            if !blocks::is_air(state) {
                top = FLAT_MIN_Y + i as i32;
            }
        }
    }
    top
}

fn flat_top_solid_block_y(layers: &[Option<u16>]) -> i32 {
    let mut top = FLAT_MIN_Y - 1;
    for (i, layer) in layers.iter().enumerate() {
        if let Some(state) = *layer {
            if !blocks::is_air(state) && !flat_block_is_liquid(state) {
                top = FLAT_MIN_Y + i as i32;
            }
        }
    }
    top
}

struct FlatStructureWorld<'a> {
    layers: &'a [Option<u16>],
    biome: u16,
    climate: &'a BiomeClimateNoises,
    top_y: i32,
    solid_y: i32,
}

impl<'a> StructureWorld for FlatStructureWorld<'a> {
    fn min_y(&self) -> i32 {
        FLAT_MIN_Y
    }
    fn generator_min_y(&self) -> i32 {
        FLAT_GENERATOR_MIN_Y
    }
    fn height(&self) -> i32 {
        FLAT_HEIGHT
    }
    fn sea_level(&self) -> i32 {
        FLAT_SEA_LEVEL
    }
    fn gen_depth(&self) -> i32 {
        FLAT_HEIGHT
    }
    fn first_free_height(
        &mut self,
        _x: i32,
        _z: i32,
        heightmap: crate::feature::region::HeightmapType,
    ) -> i32 {
        match heightmap {
            crate::feature::region::HeightmapType::WorldSurfaceWg
            | crate::feature::region::HeightmapType::WorldSurface => self.top_y + 1,
            _ => self.solid_y + 1,
        }
    }
    fn base_column_heights(&mut self, _x: i32, _z: i32) -> (i32, i32) {
        (self.top_y, self.solid_y)
    }
    fn noise_biome(&mut self, _quart_x: i32, _quart_y: i32, _quart_z: i32) -> u16 {
        self.biome
    }
    fn biomes_within(&mut self, _x: i32, _y: i32, _z: i32, _radius: i32) -> Vec<u16> {
        vec![self.biome]
    }
    fn base_column_flags(&mut self, _x: i32, _z: i32) -> Vec<u8> {
        let mut out = vec![0u8; self.layers.len()];
        for (i, layer) in self.layers.iter().enumerate() {
            if let Some(state) = *layer {
                if !blocks::is_air(state) {
                    out[i] = if flat_block_is_liquid(state) { 2 } else { 1 };
                }
            }
        }
        out
    }
    fn cold_enough_to_snow(&mut self, biome: u16, x: i32, y: i32, z: i32, sea_level: i32) -> bool {
        self.climate.cold_enough_to_snow(biome, x, y, z, sea_level)
    }
}

fn compute_flat_ring_positions(
    placement: &ConcentricRingsPlacement,
    biome: u16,
) -> Vec<(i32, i32)> {
    if placement.count == 0 {
        return Vec::new();
    }
    let distance = placement.distance;
    let count = placement.count;
    let mut out = Vec::with_capacity(count as usize);
    // ChunkGeneratorStructureState.createForFlat passes concentricRingsSeed=0.
    let mut random = LegacyRandom::new(0);
    random.set_seed(0);
    let mut angle = random.next_double() * core::f64::consts::PI * 2.0;
    let mut position_in_circle = 0;
    let mut circle = 0;
    let mut spread = placement.spread;
    for i in 0..count {
        let dist = (4 * distance + distance * circle * 6) as f64
            + (random.next_double() - 0.5) * (distance as f64 * 2.5);
        let initial_x = floor_f64(libm::cos(angle) * dist + 0.5) as i64 as i32;
        let initial_z = floor_f64(libm::sin(angle) * dist + 0.5) as i64 as i32;
        let mut biome_random = random.fork();
        let found = if placement.preferred_biomes.contains(&biome) {
            const R: i32 = 112;
            let origin_x = initial_x * 16 + 8;
            let origin_z = initial_z * 16 + 8;
            let pos_x = origin_x - R + biome_random.next_int_bound(R * 2 + 1);
            let pos_z = origin_z - R + biome_random.next_int_bound(R * 2 + 1);
            Some((pos_x >> 4, pos_z >> 4))
        } else {
            None
        };
        out.push(found.unwrap_or((initial_x, initial_z)));
        angle += (core::f64::consts::PI * 2.0) / spread as f64;
        position_in_circle += 1;
        if position_in_circle == spread {
            circle += 1;
            position_in_circle = 0;
            spread += 2 * spread / (circle + 1);
            spread = spread.min(count - i);
            angle += random.next_double() * core::f64::consts::PI * 2.0;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Legacy example layered generator (kept for plugin-style flat worlds)
// ---------------------------------------------------------------------------

/// Persistent cache for [`FlatGenerator`].
#[derive(Default)]
pub struct FlatCache {
    /// Number of chunks generated through this instance.
    pub generated_chunks: usize,
}

/// A layered generator, suitable for superflat or plugin worlds.
pub struct FlatGenerator<const N: usize> {
    min_y: i32,
    layers: Vec<FlatLayer>,
    cache: FlatCache,
}

impl<const N: usize> FlatGenerator<N> {
    /// Creates a generator whose layer 0 starts at `min_y`. `layers` are
    /// stacked upward in order; anything above them is air.
    pub fn new(min_y: i32, layers: Vec<FlatLayer>) -> Self {
        Self {
            min_y,
            layers,
            cache: FlatCache::default(),
        }
    }

    pub fn layers(&self) -> &[FlatLayer] {
        &self.layers
    }
}

impl<const N: usize> WorldGenerator<N> for FlatGenerator<N> {
    type Cache = FlatCache;

    fn cache(&self) -> &Self::Cache {
        &self.cache
    }

    fn cache_mut(&mut self) -> &mut Self::Cache {
        &mut self.cache
    }

    fn min_y(&self) -> i32 {
        self.min_y
    }

    fn generate_phase(&mut self, _pos: ChunkPos, phase: GenerationPhase, chunk: &mut Chunk<N>) {
        if phase == GenerationPhase::Features || phase == GenerationPhase::Full {
            self.cache.generated_chunks += 1;
            return;
        }
        if phase != GenerationPhase::Terrain {
            return;
        }
        let mut y = self.min_y;
        for layer in &self.layers {
            let state = BlockState::new(layer.block_state);
            for _ in 0..layer.height {
                for z in 0..16 {
                    for x in 0..16 {
                        chunk.set_block_state(BlockPos::new(x, y, z), state);
                    }
                }
                y += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layered_generator_uses_core_chunk() {
        let mut g = FlatGenerator::<4>::new(
            0,
            alloc::vec![
                FlatLayer {
                    block_state: 88,
                    height: 1
                },
                FlatLayer {
                    block_state: 10,
                    height: 2
                },
                FlatLayer {
                    block_state: 9,
                    height: 1
                },
            ],
        );
        let chunk = g.gen_until(2, -3, GenerationPhase::Full);
        assert_eq!(chunk.min_y(), 0);
        assert_eq!(
            chunk.get_block_state(BlockPos::new(0, 0, 0)).unwrap().raw(),
            88
        );
        assert_eq!(
            chunk
                .get_block_state(BlockPos::new(15, 2, 15))
                .unwrap()
                .raw(),
            10
        );
        assert_eq!(
            chunk.get_block_state(BlockPos::new(5, 3, 5)).unwrap().raw(),
            9
        );
        assert_eq!(
            chunk.get_block_state(BlockPos::new(5, 4, 5)).unwrap().raw(),
            0
        );
        assert_eq!(g.cache().generated_chunks, 1);
    }
}
