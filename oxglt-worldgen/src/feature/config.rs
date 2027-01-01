//! Feature configuration model and embedded JSON loader.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::blocks;
use crate::json::Json;
use crate::math::Direction;

use super::placement::{
    json_f32, json_i32, json_opt_bool, json_opt_i32, json_opt_str, json_str, BlockPredicate,
    CaveSurface, FloatProvider, IntProvider, PlacementModifier, RuleTest,
};
use super::providers::StateProvider;
use super::template::{TemplateEntry, TemplateProcessor};
use super::tree::{TreeConfig, TreeDecorator};

#[derive(Clone, Debug)]
pub enum BlockSet {
    Selectors(Vec<BlockSetEntry>),
}

#[derive(Clone, Debug)]
pub enum BlockSetEntry {
    Block(u16),
    Tag(String),
}

impl BlockSet {
    pub(crate) fn parse(j: &Json) -> Self {
        let mut out = Vec::new();
        fn add_str(s: &str, out: &mut Vec<BlockSetEntry>) {
            let s = s.strip_prefix("minecraft:").unwrap_or(s);
            if let Some(tag) = s.strip_prefix('#') {
                out.push(BlockSetEntry::Tag(tag.to_string()));
            } else if let Some(idx) = blocks::block_name_index(s) {
                out.push(BlockSetEntry::Block(idx as u16));
            }
        }
        match j {
            Json::Str(s) => {
                if let Some(tag) = s.strip_prefix('#') {
                    out.push(BlockSetEntry::Tag(
                        tag.strip_prefix("minecraft:").unwrap_or(tag).to_string(),
                    ));
                } else {
                    add_str(s, &mut out);
                }
            }
            Json::Array(a) => {
                for v in a {
                    if let Some(s) = v.as_str() {
                        add_str(s, &mut out);
                    }
                }
            }
            _ => {}
        }
        BlockSet::Selectors(out)
    }
    pub(crate) fn contains(&self, state: u16) -> bool {
        let BlockSet::Selectors(entries) = self;
        let bi = blocks::block_name_index_for_state(state);
        for e in entries {
            match e {
                BlockSetEntry::Block(idx) => {
                    if *idx == bi {
                        return true;
                    }
                }
                BlockSetEntry::Tag(tag) => {
                    if blocks::is_in_tag(state, tag) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[derive(Clone)]
pub struct OreTarget {
    pub(crate) state: u16,
    pub(crate) target: RuleTest,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct SpringFluid {
    pub(crate) legacy_state: u16,
    water: bool,
}

#[allow(dead_code)]
pub struct PlacedFeature {
    name: Option<String>,
    pub(crate) feature: FeatureConfig,
    pub(crate) placement: Vec<PlacementModifier>,
}

#[derive(Clone, Copy, Debug)]
pub struct EndSpikeDef {
    pub(crate) center_x: i32,
    pub(crate) center_z: i32,
    pub(crate) radius: i32,
    pub(crate) height: i32,
    pub(crate) guarded: bool,
}

#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
pub enum FeatureConfig {
    NoOp,
    SimpleBlock {
        to_place: StateProvider,
        schedule_tick: bool,
    },
    BlockPile {
        state_provider: StateProvider,
    },
    Ore {
        targets: Vec<OreTarget>,
        size: i32,
        discard_chance: f32,
    },
    RandomSelector {
        features: Vec<(f32, Rc<PlacedFeature>)>,
        default: Rc<PlacedFeature>,
    },
    RandomBooleanSelector {
        feature_true: Rc<PlacedFeature>,
        feature_false: Rc<PlacedFeature>,
    },
    SimpleRandomSelector {
        features: Vec<Rc<PlacedFeature>>,
    },
    WeightedRandomSelector {
        features: Vec<(i32, Rc<PlacedFeature>)>,
    },
    Sequence {
        features: Vec<Rc<PlacedFeature>>,
    },
    Overlay {
        features: Vec<Rc<PlacedFeature>>,
    },
    BlockColumn {
        layers: Vec<(IntProvider, StateProvider)>,
        direction: Direction,
        allowed_placement: BlockPredicate,
        prioritize_tip: bool,
    },
    Disk {
        state_provider: StateProvider,
        target: BlockPredicate,
        radius: IntProvider,
        half_height: i32,
    },
    Spring {
        state: SpringFluid,
        requires_block_below: bool,
        rock_count: i32,
        hole_count: i32,
        valid_blocks: BlockSet,
    },
    BlockBlob {
        state: u16,
        can_place_on: BlockPredicate,
    },
    BlueIce,
    Bamboo {
        probability: f32,
    },
    Spike {
        state: u16,
        can_place_on: BlockPredicate,
        can_replace: BlockPredicate,
    },
    Lake {
        fluid: StateProvider,
        barrier: StateProvider,
        can_place_feature: BlockPredicate,
        can_replace_with_air_or_fluid: BlockPredicate,
        can_replace_with_barrier: BlockPredicate,
    },
    HugeBrownMushroom {
        cap_provider: StateProvider,
        stem_provider: StateProvider,
        foliage_radius: i32,
        can_place_on: BlockPredicate,
    },
    HugeRedMushroom {
        cap_provider: StateProvider,
        stem_provider: StateProvider,
        foliage_radius: i32,
        can_place_on: BlockPredicate,
    },
    Tree(Box<TreeConfig>),
    FallenTree {
        trunk_provider: StateProvider,
        log_length: IntProvider,
        stump_decorators: Vec<TreeDecorator>,
        log_decorators: Vec<TreeDecorator>,
    },
    RootSystem {
        tree_feature: Rc<PlacedFeature>,
        required_vertical_space_for_tree: i32,
        level_test_distance: i32,
        max_level_deviation: i32,
        root_radius: i32,
        root_replaceable: BlockSet,
        root_state_provider: StateProvider,
        root_placement_attempts: i32,
        root_column_max_height: i32,
        hanging_root_radius: i32,
        hanging_roots_vertical_span: i32,
        hanging_root_state_provider: StateProvider,
        hanging_root_placement_attempts: i32,
        allowed_vertical_water_for_tree: i32,
        allowed_tree_position: BlockPredicate,
    },
    MultifaceGrowth {
        block_name: String,
        can_be_placed_on: BlockSet,
        can_place_on_floor: bool,
        can_place_on_ceiling: bool,
        can_place_on_wall: bool,
        search_range: i32,
        chance_of_spreading: f32,
    },
    Vines,
    UnderwaterMagma {
        floor_search_range: i32,
        placement_radius_around_floor: i32,
        placement_probability_per_valid_position: f32,
    },
    FreezeTopLayer,
    FillLayer {
        height: i32,
        state: u16,
    },
    VoidStartPlatform,
    MonsterRoom,
    Template {
        templates: Vec<(i32, TemplateEntry)>,
        processors: Vec<TemplateProcessor>,
    },
    VegetationPatch {
        replaceable: BlockSet,
        ground_state: StateProvider,
        vegetation_feature: Rc<PlacedFeature>,
        surface: CaveSurface,
        depth: IntProvider,
        extra_bottom_block_chance: f32,
        vertical_range: i32,
        vegetation_chance: f32,
        xz_radius: IntProvider,
        extra_edge_column_chance: f32,
        waterlogged: bool,
    },
    Speleothem {
        base_block: u16,
        pointed_block: u16,
        replaceable_blocks: BlockSet,
        chance_of_taller_generation: f32,
        chance_of_directional_spread: f32,
        chance_of_spread_radius2: f32,
        chance_of_spread_radius3: f32,
    },
    SpeleothemCluster {
        base_block: u16,
        pointed_block: u16,
        replaceable_blocks: BlockSet,
        floor_to_ceiling_search_range: i32,
        height: IntProvider,
        radius: IntProvider,
        max_stalagmite_stalactite_height_diff: i32,
        height_deviation: i32,
        speleothem_block_layer_thickness: IntProvider,
        density: FloatProvider,
        wetness: FloatProvider,
        chance_of_speleothem_at_max_distance_from_center: f32,
        max_distance_from_edge_affecting_chance_of_speleothem: i32,
        max_distance_from_center_affecting_height_bias: i32,
        placement_mode: SpeleothemPlacementMode,
        set_attached_base: bool,
        allow_water_placement: bool,
    },
    LargeSpeleothem {
        base_block: u16,
        replaceable_blocks: BlockSet,
        floor_to_ceiling_search_range: i32,
        column_radius: IntProvider,
        height_scale: FloatProvider,
        max_column_radius_to_cave_height_ratio: f32,
        stalactite_bluntness: FloatProvider,
        stalagmite_bluntness: FloatProvider,
        wind_speed: FloatProvider,
        min_radius_for_wind: i32,
        min_bluntness_for_wind: f32,
    },
    Iceberg {
        state: u16,
    },
    Fossil {
        fossil_structures: Vec<String>,
        overlay_structures: Vec<String>,
        fossil_processors: Vec<TemplateProcessor>,
        overlay_processors: Vec<TemplateProcessor>,
        max_empty_corners_allowed: i32,
    },
    Crevasse {
        max_width: i32,
        max_length: i32,
        min_footprint: i32,
        cursor_surface_search_range: i32,
        column_surface_search_range: i32,
        twistiness: f32,
        tapering: f32,
        turn_factor: f32,
        carve_depth: IntProvider,
        fill_depth: IntProvider,
        surface_block: StateProvider,
        fill_block: StateProvider,
        carvable_blocks: BlockPredicate,
        acceptable_barrier: BlockPredicate,
    },
    Geode {
        blocks: GeodeBlocks,
        layers: GeodeLayers,
        crack: GeodeCrack,
        use_potential_placements_chance: f64,
        use_alternate_layer0_chance: f64,
        placements_require_layer0_alternate: bool,
        outer_wall_distance: IntProvider,
        distribution_points: IntProvider,
        point_offset: IntProvider,
        min_gen_offset: i32,
        max_gen_offset: i32,
        noise_multiplier: f64,
        invalid_blocks_threshold: i32,
    },
    SculkPatch {
        charge_count: i32,
        amount_per_charge: i32,
        spread_attempts: i32,
        growth_rounds: i32,
        spread_rounds: i32,
    },
    CoralTree {
        feature: Rc<PlacedFeature>,
    },
    CoralClaw {
        feature: Rc<PlacedFeature>,
    },
    ChorusPlant,
    Delta {
        contents: u16,
        rim: u16,
        size: IntProvider,
        rim_size: IntProvider,
    },
    EndGateway {
        exit: Option<[i32; 3]>,
        exact: bool,
    },
    EndIsland,
    EndPlatform,
    EndPodium {
        active: bool,
    },
    EndSpike {
        spikes: Vec<EndSpikeDef>,
        crystal_invulnerable: bool,
        crystal_beam_target: Option<[i32; 3]>,
    },
    HugeFungus {
        valid_base: u16,
        stem_state: u16,
        hat_state: u16,
        decor_state: u16,
        replaceable_blocks: BlockPredicate,
        planted: bool,
    },
    ReplaceBlobs {
        target: u16,
        state: u16,
        radius: IntProvider,
    },
    RandomNeighborSpread {
        block: StateProvider,
        accepted_neighbors: BlockSet,
        can_replace: BlockPredicate,
        attempts: IntProvider,
        xz_offset: IntProvider,
        y_offset: IntProvider,
    },
    ScatteredOre {
        targets: Vec<OreTarget>,
        size: i32,
        discard_chance: f32,
    },
    SingleBlockPillar {
        block: StateProvider,
        can_replace: BlockPredicate,
        direction: Direction,
        chance_to_continue: f32,
        cap_feature: Option<Rc<PlacedFeature>>,
    },
    ProjectedRandomPatchySquare {
        block: StateProvider,
        project_through: BlockPredicate,
        size: IntProvider,
        max_projection_height: i32,
    },
    SteppedColumnCluster {
        block: StateProvider,
        continue_through: BlockPredicate,
        can_replace: BlockPredicate,
        cannot_place_on: BlockSet,
        cluster_reach: IntProvider,
        column_count: IntProvider,
        column_reach: IntProvider,
        height: IntProvider,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeleothemPlacementMode {
    FloorAndCeiling,
    FloorOnly,
    CeilingOnly,
}

impl SpeleothemPlacementMode {
    fn from_name(name: &str) -> Self {
        match name {
            "floor_only" => SpeleothemPlacementMode::FloorOnly,
            "ceiling_only" => SpeleothemPlacementMode::CeilingOnly,
            _ => SpeleothemPlacementMode::FloorAndCeiling,
        }
    }
}

#[derive(Clone)]
pub struct GeodeBlocks {
    pub(crate) filling_provider: StateProvider,
    pub(crate) inner_layer_provider: StateProvider,
    pub(crate) alternate_inner_layer_provider: StateProvider,
    pub(crate) middle_layer_provider: StateProvider,
    pub(crate) outer_layer_provider: StateProvider,
    pub(crate) inner_placements: Vec<u16>,
    pub(crate) cannot_replace: BlockSet,
    pub(crate) invalid_blocks: BlockSet,
}

#[derive(Clone, Copy)]
pub struct GeodeLayers {
    pub(crate) filling: f64,
    pub(crate) inner_layer: f64,
    pub(crate) middle_layer: f64,
    pub(crate) outer_layer: f64,
}

#[derive(Clone, Copy)]
pub struct GeodeCrack {
    pub(crate) generate_crack_chance: f64,
    pub(crate) base_crack_size: f64,
    pub(crate) crack_point_offset: i32,
}

pub struct FeatureRegistry {
    pub(crate) placed: Vec<Rc<PlacedFeature>>,
    features: BTreeMap<String, Rc<FeatureConfig>>,
    pub(crate) info_noise: crate::noise::SimplexNoise,
    pub(crate) climate: crate::biome::BiomeClimateNoises,
}

struct Loader {
    placed_cache: BTreeMap<String, Rc<PlacedFeature>>,
    feature_cache: BTreeMap<String, Rc<FeatureConfig>>,
}

fn placed_json(name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    crate::generated::feature_data::PLACED_JSON
        .binary_search_by_key(&name, |(n, _)| *n)
        .ok()
        .map(|i| crate::generated::feature_data::PLACED_JSON[i].1)
}

fn feature_json(name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    crate::generated::feature_data::FEATURE_JSON
        .binary_search_by_key(&name, |(n, _)| *n)
        .ok()
        .map(|i| crate::generated::feature_data::FEATURE_JSON[i].1)
}

impl Loader {
    fn placed_named(&mut self, name: &str) -> Rc<PlacedFeature> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if let Some(p) = self.placed_cache.get(name) {
            return p.clone();
        }
        let src = placed_json(name).unwrap_or_else(|| panic!("unknown placed feature {name}"));
        let json = Json::parse(src).expect("placed feature json");
        let pf = self.parse_placed_direct(&json, Some(name.to_string()));
        let rc = Rc::new(pf);
        self.placed_cache.insert(name.to_string(), rc.clone());
        rc
    }
    fn placed_holder(&mut self, j: &Json) -> Rc<PlacedFeature> {
        match j {
            Json::Str(s) => self.placed_named(s),
            Json::Object(_) => Rc::new(self.parse_placed_direct(j, None)),
            _ => Rc::new(PlacedFeature {
                name: None,
                feature: FeatureConfig::NoOp,
                placement: Vec::new(),
            }),
        }
    }
    fn feature_holder(&mut self, j: &Json) -> Rc<FeatureConfig> {
        match j {
            Json::Str(s) => self.feature_named(s),
            Json::Object(_) => Rc::new(self.parse_feature_config(j)),
            _ => Rc::new(FeatureConfig::NoOp),
        }
    }
    fn feature_named(&mut self, name: &str) -> Rc<FeatureConfig> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if let Some(f) = self.feature_cache.get(name) {
            return f.clone();
        }
        let src = feature_json(name).unwrap_or_else(|| panic!("unknown feature {name}"));
        let json = Json::parse(src).expect("feature json");
        let cfg = self.parse_feature_config(&json);
        let rc = Rc::new(cfg);
        self.feature_cache.insert(name.to_string(), rc.clone());
        rc
    }
    fn parse_placed_direct(&mut self, j: &Json, name: Option<String>) -> PlacedFeature {
        let feature = self.feature_holder(j.get("feature").expect("placed feature field"));
        let placement = j
            .get("placement")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(PlacementModifier::parse).collect())
            .unwrap_or_default();
        // Unwrap Rc when newly parsed to avoid keeping duplicated Rc cycles in tree
        let feature = match Rc::try_unwrap(feature) {
            Ok(f) => f,
            Err(rc) => clone_feature_config(&rc),
        };
        PlacedFeature {
            name,
            feature,
            placement,
        }
    }
    fn parse_feature_config(&mut self, j: &Json) -> FeatureConfig {
        let ty = json_opt_str(j, "type").unwrap_or("no_op");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "no_op" => FeatureConfig::NoOp,
            "simple_block" => FeatureConfig::SimpleBlock {
                to_place: StateProvider::parse_holder(j.get("to_place").expect("to_place")),
                schedule_tick: json_opt_bool(j, "schedule_tick", false),
            },
            "block_pile" => FeatureConfig::BlockPile {
                state_provider: StateProvider::parse_holder(
                    j.get("state_provider").expect("state_provider"),
                ),
            },
            "ore" => {
                let mut targets = Vec::new();
                if let Some(arr) = j.get("targets").and_then(|v| v.as_array()) {
                    for t in arr {
                        targets.push(OreTarget {
                            state: parse_state(t.get("state").expect("ore state")),
                            target: RuleTest::parse(t.get("target").expect("ore target")),
                        });
                    }
                }
                FeatureConfig::Ore {
                    targets,
                    size: json_i32(j, "size"),
                    discard_chance: json_f32(j, "discard_chance_on_air_exposure"),
                }
            }
            "random_selector" => {
                let mut features = Vec::new();
                if let Some(arr) = j.get("features").and_then(|v| v.as_array()) {
                    for e in arr {
                        features.push((
                            json_f32(e, "chance"),
                            self.placed_holder(e.get("feature").expect("selector feature")),
                        ));
                    }
                }
                let default = self.placed_holder(j.get("default").expect("selector default"));
                FeatureConfig::RandomSelector { features, default }
            }
            "random_boolean_selector" => FeatureConfig::RandomBooleanSelector {
                feature_true: self.placed_holder(j.get("feature_true").expect("feature_true")),
                feature_false: self.placed_holder(j.get("feature_false").expect("feature_false")),
            },
            "simple_random_selector" => {
                let mut features = Vec::new();
                if let Some(arr) = j.get("features").and_then(|v| v.as_array()) {
                    for e in arr {
                        features.push(self.placed_holder(e));
                    }
                }
                FeatureConfig::SimpleRandomSelector { features }
            }
            "weighted_random_selector" => {
                let mut features = Vec::new();
                if let Some(arr) = j.get("features").and_then(|v| v.as_array()) {
                    for e in arr {
                        features.push((
                            json_opt_i32(e, "weight").unwrap_or(1),
                            self.placed_holder(e.get("data").expect("weighted data")),
                        ));
                    }
                }
                FeatureConfig::WeightedRandomSelector { features }
            }
            "sequence" => {
                let mut features = Vec::new();
                if let Some(arr) = j.get("features").and_then(|v| v.as_array()) {
                    for e in arr {
                        features.push(self.placed_holder(e));
                    }
                }
                FeatureConfig::Sequence { features }
            }
            "overlay" => {
                let mut features = Vec::new();
                if let Some(arr) = j.get("features").and_then(|v| v.as_array()) {
                    for e in arr {
                        features.push(self.placed_holder(e));
                    }
                }
                FeatureConfig::Overlay { features }
            }
            "block_column" => {
                let mut layers = Vec::new();
                if let Some(arr) = j.get("layers").and_then(|v| v.as_array()) {
                    for l in arr {
                        layers.push((
                            IntProvider::parse(l.get("height").expect("layer height")),
                            StateProvider::parse_holder(l.get("provider").expect("layer provider")),
                        ));
                    }
                }
                FeatureConfig::BlockColumn {
                    layers,
                    direction: Direction::from_name(json_str(j, "direction")),
                    allowed_placement: BlockPredicate::parse(
                        j.get("allowed_placement").expect("allowed_placement"),
                    ),
                    prioritize_tip: json_opt_bool(j, "prioritize_tip", false),
                }
            }
            "disk" => FeatureConfig::Disk {
                state_provider: StateProvider::parse_holder(
                    j.get("state_provider").expect("state_provider"),
                ),
                target: BlockPredicate::parse(j.get("target").expect("target")),
                radius: IntProvider::parse(j.get("radius").expect("radius")),
                half_height: json_i32(j, "half_height"),
            },
            "spring_feature" => {
                let state_json = j.get("state").expect("spring state");
                let state = parse_spring_fluid(state_json);
                FeatureConfig::Spring {
                    state,
                    requires_block_below: json_opt_bool(j, "requires_block_below", true),
                    rock_count: json_opt_i32(j, "rock_count").unwrap_or(4),
                    hole_count: json_opt_i32(j, "hole_count").unwrap_or(1),
                    valid_blocks: BlockSet::parse(j.get("valid_blocks").expect("valid_blocks")),
                }
            }
            "block_blob" => FeatureConfig::BlockBlob {
                state: parse_state(j.get("state").expect("state")),
                can_place_on: BlockPredicate::parse(j.get("can_place_on").expect("can_place_on")),
            },
            "blue_ice" => FeatureConfig::BlueIce,
            "bamboo" => FeatureConfig::Bamboo {
                probability: json_f32(j, "probability"),
            },
            "spike" => FeatureConfig::Spike {
                state: parse_state(j.get("state").expect("state")),
                can_place_on: BlockPredicate::parse(j.get("can_place_on").expect("can_place_on")),
                can_replace: BlockPredicate::parse(j.get("can_replace").expect("can_replace")),
            },
            "lake" => FeatureConfig::Lake {
                fluid: StateProvider::parse_holder(j.get("fluid").expect("fluid")),
                barrier: StateProvider::parse_holder(j.get("barrier").expect("barrier")),
                can_place_feature: BlockPredicate::parse(
                    j.get("can_place_feature").expect("can_place_feature"),
                ),
                can_replace_with_air_or_fluid: BlockPredicate::parse(
                    j.get("can_replace_with_air_or_fluid")
                        .expect("can_replace_with_air_or_fluid"),
                ),
                can_replace_with_barrier: BlockPredicate::parse(
                    j.get("can_replace_with_barrier")
                        .expect("can_replace_with_barrier"),
                ),
            },
            "huge_brown_mushroom" => FeatureConfig::HugeBrownMushroom {
                cap_provider: StateProvider::parse_holder(
                    j.get("cap_provider").expect("cap_provider"),
                ),
                stem_provider: StateProvider::parse_holder(
                    j.get("stem_provider").expect("stem_provider"),
                ),
                foliage_radius: json_opt_i32(j, "foliage_radius").unwrap_or(2),
                can_place_on: BlockPredicate::parse(j.get("can_place_on").expect("can_place_on")),
            },
            "huge_red_mushroom" => FeatureConfig::HugeRedMushroom {
                cap_provider: StateProvider::parse_holder(
                    j.get("cap_provider").expect("cap_provider"),
                ),
                stem_provider: StateProvider::parse_holder(
                    j.get("stem_provider").expect("stem_provider"),
                ),
                foliage_radius: json_opt_i32(j, "foliage_radius").unwrap_or(2),
                can_place_on: BlockPredicate::parse(j.get("can_place_on").expect("can_place_on")),
            },
            "tree" => FeatureConfig::Tree(Box::new(TreeConfig::parse(j))),
            "fallen_tree" => FeatureConfig::FallenTree {
                trunk_provider: StateProvider::parse_holder(
                    j.get("trunk_provider").expect("trunk_provider"),
                ),
                log_length: IntProvider::parse(j.get("log_length").expect("log_length")),
                stump_decorators: parse_decorators(j, "stump_decorators"),
                log_decorators: parse_decorators(j, "log_decorators"),
            },
            "root_system" => FeatureConfig::RootSystem {
                tree_feature: self.placed_holder(j.get("feature").expect("feature")),
                required_vertical_space_for_tree: json_i32(j, "required_vertical_space_for_tree"),
                level_test_distance: json_i32(j, "level_test_distance"),
                max_level_deviation: json_i32(j, "max_level_deviation"),
                root_radius: json_i32(j, "root_radius"),
                root_replaceable: BlockSet::parse(
                    j.get("root_replaceable").expect("root_replaceable"),
                ),
                root_state_provider: StateProvider::parse_holder(
                    j.get("root_state_provider").expect("root_state_provider"),
                ),
                root_placement_attempts: json_i32(j, "root_placement_attempts"),
                root_column_max_height: json_i32(j, "root_column_max_height"),
                hanging_root_radius: json_i32(j, "hanging_root_radius"),
                hanging_roots_vertical_span: json_i32(j, "hanging_roots_vertical_span"),
                hanging_root_state_provider: StateProvider::parse_holder(
                    j.get("hanging_root_state_provider")
                        .expect("hanging_root_state_provider"),
                ),
                hanging_root_placement_attempts: json_i32(j, "hanging_root_placement_attempts"),
                allowed_vertical_water_for_tree: json_i32(j, "allowed_vertical_water_for_tree"),
                allowed_tree_position: BlockPredicate::parse(
                    j.get("allowed_tree_position")
                        .expect("allowed_tree_position"),
                ),
            },
            "multiface_growth" => FeatureConfig::MultifaceGrowth {
                block_name: json_str(j, "block")
                    .strip_prefix("minecraft:")
                    .unwrap_or(json_str(j, "block"))
                    .to_string(),
                can_be_placed_on: BlockSet::parse(
                    j.get("can_be_placed_on").expect("can_be_placed_on"),
                ),
                can_place_on_floor: json_opt_bool(j, "can_place_on_floor", false),
                can_place_on_ceiling: json_opt_bool(j, "can_place_on_ceiling", false),
                can_place_on_wall: json_opt_bool(j, "can_place_on_wall", false),
                search_range: json_opt_i32(j, "search_range").unwrap_or(10),
                chance_of_spreading: j
                    .get("chance_of_spreading")
                    .and_then(|v| v.as_f64())
                    .map(|v| v as f32)
                    .unwrap_or(0.5),
            },
            "vines" => FeatureConfig::Vines,
            "underwater_magma" => FeatureConfig::UnderwaterMagma {
                floor_search_range: json_i32(j, "floor_search_range"),
                placement_radius_around_floor: json_i32(j, "placement_radius_around_floor"),
                placement_probability_per_valid_position: json_f32(
                    j,
                    "placement_probability_per_valid_position",
                ),
            },
            "freeze_top_layer" => FeatureConfig::FreezeTopLayer,
            "fill_layer" => FeatureConfig::FillLayer {
                height: json_i32(j, "height"),
                state: parse_state(j.get("state").expect("fill_layer state")),
            },
            "void_start_platform" => FeatureConfig::VoidStartPlatform,
            "monster_room" => FeatureConfig::MonsterRoom,
            "template" => {
                let mut entries = Vec::new();
                if let Some(arr) = j.get("templates").and_then(|v| v.as_array()) {
                    for e in arr {
                        let weight = json_opt_i32(e, "weight").unwrap_or(1);
                        let data = e.get("data").unwrap_or(e);
                        entries.push((weight, TemplateEntry::parse(data)));
                    }
                }
                let processors = j
                    .get("processors")
                    .map(TemplateProcessor::parse_holder)
                    .unwrap_or_default();
                FeatureConfig::Template {
                    templates: entries,
                    processors,
                }
            }
            "vegetation_patch" | "waterlogged_vegetation_patch" => {
                let depth = IntProvider::parse(j.get("depth").expect("depth"));
                let replaceable = BlockSet::parse(j.get("replaceable").expect("replaceable"));
                let ground_state =
                    StateProvider::parse_holder(j.get("ground_state").expect("ground_state"));
                let vegetation_feature =
                    self.placed_holder(j.get("vegetation_feature").expect("vegetation_feature"));
                let surface = CaveSurface::from_name(json_str(j, "surface"));
                let extra_bottom_block_chance = json_f32(j, "extra_bottom_block_chance");
                let vertical_range = json_i32(j, "vertical_range");
                let vegetation_chance = json_f32(j, "vegetation_chance");
                let xz_radius = IntProvider::parse(j.get("xz_radius").expect("xz_radius"));
                let extra_edge_column_chance = json_f32(j, "extra_edge_column_chance");
                FeatureConfig::VegetationPatch {
                    replaceable,
                    ground_state,
                    vegetation_feature,
                    surface,
                    depth,
                    extra_bottom_block_chance,
                    vertical_range,
                    vegetation_chance,
                    xz_radius,
                    extra_edge_column_chance,
                    waterlogged: ty.strip_prefix("minecraft:").unwrap_or(ty)
                        == "waterlogged_vegetation_patch",
                }
            }
            "speleothem" => FeatureConfig::Speleothem {
                base_block: parse_state(j.get("base_block").expect("base_block")),
                pointed_block: parse_state(j.get("pointed_block").expect("pointed_block")),
                replaceable_blocks: BlockSet::parse(
                    j.get("replaceable_blocks").expect("replaceable_blocks"),
                ),
                chance_of_taller_generation: j
                    .get("chance_of_taller_generation")
                    .and_then(|v| v.as_f64())
                    .map(|v| v as f32)
                    .unwrap_or(0.2),
                chance_of_directional_spread: j
                    .get("chance_of_directional_spread")
                    .and_then(|v| v.as_f64())
                    .map(|v| v as f32)
                    .unwrap_or(0.7),
                chance_of_spread_radius2: j
                    .get("chance_of_spread_radius2")
                    .and_then(|v| v.as_f64())
                    .map(|v| v as f32)
                    .unwrap_or(0.5),
                chance_of_spread_radius3: j
                    .get("chance_of_spread_radius3")
                    .and_then(|v| v.as_f64())
                    .map(|v| v as f32)
                    .unwrap_or(0.5),
            },
            "speleothem_cluster" => {
                let mut placement_mode = SpeleothemPlacementMode::FloorAndCeiling;
                let mut set_attached_base = false;
                let mut allow_water_placement = true;
                if let Some(po) = j.get("placement_options") {
                    placement_mode = SpeleothemPlacementMode::from_name(
                        json_opt_str(po, "placement_mode").unwrap_or("floor_and_ceiling"),
                    );
                    set_attached_base = json_opt_str(po, "base_block_transformer")
                        .map(|s| s.strip_prefix("minecraft:").unwrap_or(s) == "set_attached")
                        .unwrap_or(false);
                    allow_water_placement = json_opt_bool(po, "allow_water_placement", true);
                }
                FeatureConfig::SpeleothemCluster {
                    base_block: parse_state(j.get("base_block").expect("base_block")),
                    pointed_block: parse_state(j.get("pointed_block").expect("pointed_block")),
                    replaceable_blocks: BlockSet::parse(
                        j.get("replaceable_blocks").expect("replaceable_blocks"),
                    ),
                    floor_to_ceiling_search_range: json_i32(j, "floor_to_ceiling_search_range"),
                    height: IntProvider::parse(j.get("height").expect("height")),
                    radius: IntProvider::parse(j.get("radius").expect("radius")),
                    max_stalagmite_stalactite_height_diff: json_i32(
                        j,
                        "max_stalagmite_stalactite_height_diff",
                    ),
                    height_deviation: json_i32(j, "height_deviation"),
                    speleothem_block_layer_thickness: IntProvider::parse(
                        j.get("speleothem_block_layer_thickness")
                            .expect("layer thickness"),
                    ),
                    density: FloatProvider::parse(j.get("density").expect("density")),
                    wetness: FloatProvider::parse(j.get("wetness").expect("wetness")),
                    chance_of_speleothem_at_max_distance_from_center: json_f32(
                        j,
                        "chance_of_speleothem_at_max_distance_from_center",
                    ),
                    max_distance_from_edge_affecting_chance_of_speleothem: json_i32(
                        j,
                        "max_distance_from_edge_affecting_chance_of_speleothem",
                    ),
                    max_distance_from_center_affecting_height_bias: json_i32(
                        j,
                        "max_distance_from_center_affecting_height_bias",
                    ),
                    placement_mode,
                    set_attached_base,
                    allow_water_placement,
                }
            }
            "large_speleothem" => FeatureConfig::LargeSpeleothem {
                base_block: parse_state(j.get("base_block").expect("base_block")),
                replaceable_blocks: BlockSet::parse(
                    j.get("replaceable_blocks").expect("replaceable_blocks"),
                ),
                floor_to_ceiling_search_range: json_opt_i32(j, "floor_to_ceiling_search_range")
                    .unwrap_or(30),
                column_radius: IntProvider::parse(j.get("column_radius").expect("column_radius")),
                height_scale: FloatProvider::parse(j.get("height_scale").expect("height_scale")),
                max_column_radius_to_cave_height_ratio: json_f32(
                    j,
                    "max_column_radius_to_cave_height_ratio",
                ),
                stalactite_bluntness: FloatProvider::parse(
                    j.get("stalactite_bluntness").expect("stalactite_bluntness"),
                ),
                stalagmite_bluntness: FloatProvider::parse(
                    j.get("stalagmite_bluntness").expect("stalagmite_bluntness"),
                ),
                wind_speed: FloatProvider::parse(j.get("wind_speed").expect("wind_speed")),
                min_radius_for_wind: json_i32(j, "min_radius_for_wind"),
                min_bluntness_for_wind: json_f32(j, "min_bluntness_for_wind"),
            },
            "iceberg" => FeatureConfig::Iceberg {
                state: parse_state(j.get("state").expect("state")),
            },
            "fossil" => {
                let strings = |key: &str| -> Vec<String> {
                    j.get(key)
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str())
                                .map(|s| String::from(s.strip_prefix("minecraft:").unwrap_or(s)))
                                .collect()
                        })
                        .unwrap_or_default()
                };
                let fossil_processors = TemplateProcessor::parse_holder(
                    j.get("fossil_processors").expect("fossil_processors"),
                );
                let overlay_processors = TemplateProcessor::parse_holder(
                    j.get("overlay_processors").expect("overlay_processors"),
                );
                FeatureConfig::Fossil {
                    fossil_structures: strings("fossil_structures"),
                    overlay_structures: strings("overlay_structures"),
                    fossil_processors,
                    overlay_processors,
                    max_empty_corners_allowed: json_i32(j, "max_empty_corners_allowed"),
                }
            }
            "crevasse" => FeatureConfig::Crevasse {
                max_width: json_i32(j, "max_width"),
                max_length: json_i32(j, "max_length"),
                min_footprint: json_i32(j, "min_footprint"),
                cursor_surface_search_range: json_i32(j, "cursor_surface_search_range"),
                column_surface_search_range: json_i32(j, "column_surface_search_range"),
                twistiness: json_f32(j, "twistiness"),
                tapering: json_f32(j, "tapering"),
                turn_factor: json_f32(j, "turn_factor"),
                carve_depth: IntProvider::parse(j.get("carve_depth").expect("carve_depth")),
                fill_depth: IntProvider::parse(j.get("fill_depth").expect("fill_depth")),
                surface_block: StateProvider::parse_holder(
                    j.get("surface_block").expect("surface_block"),
                ),
                fill_block: StateProvider::parse_holder(j.get("fill_block").expect("fill_block")),
                carvable_blocks: BlockPredicate::parse(
                    j.get("carvable_blocks").expect("carvable_blocks"),
                ),
                acceptable_barrier: BlockPredicate::parse(
                    j.get("acceptable_barrier").expect("acceptable_barrier"),
                ),
            },
            "geode" => {
                let blocks_json = j.get("blocks").expect("blocks");
                let blocks = GeodeBlocks {
                    filling_provider: StateProvider::parse_holder(
                        blocks_json
                            .get("filling_provider")
                            .expect("filling_provider"),
                    ),
                    inner_layer_provider: StateProvider::parse_holder(
                        blocks_json
                            .get("inner_layer_provider")
                            .expect("inner_layer_provider"),
                    ),
                    alternate_inner_layer_provider: StateProvider::parse_holder(
                        blocks_json
                            .get("alternate_inner_layer_provider")
                            .expect("alternate_inner_layer_provider"),
                    ),
                    middle_layer_provider: StateProvider::parse_holder(
                        blocks_json
                            .get("middle_layer_provider")
                            .expect("middle_layer_provider"),
                    ),
                    outer_layer_provider: StateProvider::parse_holder(
                        blocks_json
                            .get("outer_layer_provider")
                            .expect("outer_layer_provider"),
                    ),
                    inner_placements: blocks_json
                        .get("inner_placements")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .map(|x| match x {
                                    Json::Str(s) => blocks::resolve_state_string(s),
                                    other => blocks::resolve_state_json(other),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    cannot_replace: BlockSet::parse(
                        blocks_json.get("cannot_replace").expect("cannot_replace"),
                    ),
                    invalid_blocks: BlockSet::parse(
                        blocks_json.get("invalid_blocks").expect("invalid_blocks"),
                    ),
                };
                let layers_json = j.get("layers").unwrap_or(&Json::Null);
                let layers = GeodeLayers {
                    filling: layers_json
                        .get("filling")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.7),
                    inner_layer: layers_json
                        .get("inner_layer")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(2.2),
                    middle_layer: layers_json
                        .get("middle_layer")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(3.2),
                    outer_layer: layers_json
                        .get("outer_layer")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(4.2),
                };
                let crack_json = j.get("crack").unwrap_or(&Json::Null);
                let crack = GeodeCrack {
                    generate_crack_chance: crack_json
                        .get("generate_crack_chance")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0),
                    base_crack_size: crack_json
                        .get("base_crack_size")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(2.0),
                    crack_point_offset: crack_json
                        .get("crack_point_offset")
                        .and_then(|v| v.as_i32())
                        .unwrap_or(2),
                };
                let uniform_or = |key: &str, min: i32, max: i32| -> IntProvider {
                    match j.get(key) {
                        Some(v) => IntProvider::parse(v),
                        None => IntProvider::Uniform { min, max },
                    }
                };
                FeatureConfig::Geode {
                    blocks,
                    layers,
                    crack,
                    use_potential_placements_chance: j
                        .get("use_potential_placements_chance")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.35),
                    use_alternate_layer0_chance: j
                        .get("use_alternate_layer0_chance")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                    placements_require_layer0_alternate: json_opt_bool(
                        j,
                        "placements_require_layer0_alternate",
                        true,
                    ),
                    outer_wall_distance: uniform_or("outer_wall_distance", 4, 5),
                    distribution_points: uniform_or("distribution_points", 3, 4),
                    point_offset: uniform_or("point_offset", 1, 2),
                    min_gen_offset: json_opt_i32(j, "min_gen_offset").unwrap_or(-16),
                    max_gen_offset: json_opt_i32(j, "max_gen_offset").unwrap_or(16),
                    noise_multiplier: j
                        .get("noise_multiplier")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.05),
                    invalid_blocks_threshold: json_i32(j, "invalid_blocks_threshold"),
                }
            }
            "sculk_patch" => FeatureConfig::SculkPatch {
                charge_count: json_i32(j, "charge_count"),
                amount_per_charge: json_i32(j, "amount_per_charge"),
                spread_attempts: json_i32(j, "spread_attempts"),
                growth_rounds: json_i32(j, "growth_rounds"),
                spread_rounds: json_i32(j, "spread_rounds"),
            },
            "coral_tree" => FeatureConfig::CoralTree {
                feature: self.placed_holder(j.get("feature").expect("feature")),
            },
            "coral_claw" => FeatureConfig::CoralClaw {
                feature: self.placed_holder(j.get("feature").expect("feature")),
            },
            "chorus_plant" => FeatureConfig::ChorusPlant,
            "delta_feature" => FeatureConfig::Delta {
                contents: parse_state(j.get("contents").expect("contents")),
                rim: parse_state(j.get("rim").expect("rim")),
                size: IntProvider::parse(j.get("size").expect("size")),
                rim_size: IntProvider::parse(j.get("rim_size").expect("rim_size")),
            },
            "end_gateway" => FeatureConfig::EndGateway {
                exit: j.get("exit").map(crate::feature::placement::json_offset),
                exact: json_opt_bool(j, "exact", false),
            },
            "end_island" => FeatureConfig::EndIsland,
            "end_platform" => FeatureConfig::EndPlatform,
            "end_podium" => FeatureConfig::EndPodium {
                active: json_opt_bool(j, "active", false),
            },
            "end_spike" => {
                let mut spikes = Vec::new();
                if let Some(arr) = j.get("spikes").and_then(|v| v.as_array()) {
                    for e in arr {
                        spikes.push(EndSpikeDef {
                            center_x: json_opt_i32(e, "centerX").unwrap_or(0),
                            center_z: json_opt_i32(e, "centerZ").unwrap_or(0),
                            radius: json_opt_i32(e, "radius").unwrap_or(0),
                            height: json_opt_i32(e, "height").unwrap_or(0),
                            guarded: json_opt_bool(e, "guarded", false),
                        });
                    }
                }
                FeatureConfig::EndSpike {
                    spikes,
                    crystal_invulnerable: json_opt_bool(j, "crystal_invulnerable", false),
                    crystal_beam_target: j
                        .get("crystal_beam_target")
                        .map(crate::feature::placement::json_offset),
                }
            }
            "huge_fungus" => FeatureConfig::HugeFungus {
                valid_base: parse_state(j.get("valid_base_block").expect("valid_base_block")),
                stem_state: parse_state(j.get("stem_state").expect("stem_state")),
                hat_state: parse_state(j.get("hat_state").expect("hat_state")),
                decor_state: parse_state(j.get("decor_state").expect("decor_state")),
                replaceable_blocks: BlockPredicate::parse(
                    j.get("replaceable_blocks").expect("replaceable_blocks"),
                ),
                planted: json_opt_bool(j, "planted", false),
            },
            "netherrack_replace_blobs" => FeatureConfig::ReplaceBlobs {
                target: parse_state(j.get("target").expect("target")),
                state: parse_state(j.get("state").expect("state")),
                radius: IntProvider::parse(j.get("radius").expect("radius")),
            },
            "random_neighbor_spread" => FeatureConfig::RandomNeighborSpread {
                block: StateProvider::parse_holder(j.get("block").expect("block")),
                accepted_neighbors: BlockSet::parse(
                    j.get("accepted_neighbors").expect("accepted_neighbors"),
                ),
                can_replace: BlockPredicate::parse(j.get("can_replace").expect("can_replace")),
                attempts: IntProvider::parse(j.get("attempts").expect("attempts")),
                xz_offset: IntProvider::parse(j.get("xz_offset").expect("xz_offset")),
                y_offset: IntProvider::parse(j.get("y_offset").expect("y_offset")),
            },
            "scattered_ore" => {
                let mut targets = Vec::new();
                if let Some(arr) = j.get("targets").and_then(|v| v.as_array()) {
                    for t in arr {
                        targets.push(OreTarget {
                            state: parse_state(t.get("state").expect("scattered ore state")),
                            target: RuleTest::parse(t.get("target").expect("scattered ore target")),
                        });
                    }
                }
                FeatureConfig::ScatteredOre {
                    targets,
                    size: json_i32(j, "size"),
                    discard_chance: json_f32(j, "discard_chance_on_air_exposure"),
                }
            }
            "single_block_pillar" => FeatureConfig::SingleBlockPillar {
                block: StateProvider::parse_holder(j.get("block").expect("pillar block")),
                can_replace: j
                    .get("can_replace")
                    .map(BlockPredicate::parse)
                    .unwrap_or(BlockPredicate::AlwaysTrue),
                direction: Direction::from_name(json_opt_str(j, "direction").unwrap_or("up")),
                chance_to_continue: crate::feature::placement::json_opt_f32(
                    j,
                    "chance_to_continue",
                    1.0,
                ),
                cap_feature: j.get("cap_feature").map(|v| self.placed_holder(v)),
            },
            "projected_random_patchy_square" => FeatureConfig::ProjectedRandomPatchySquare {
                block: StateProvider::parse_holder(j.get("block").expect("patchy block")),
                project_through: BlockPredicate::parse(
                    j.get("project_through").expect("project_through"),
                ),
                size: IntProvider::parse(j.get("size").expect("patchy size")),
                max_projection_height: json_i32(j, "max_projection_height"),
            },
            "stepped_column_cluster" => FeatureConfig::SteppedColumnCluster {
                block: StateProvider::parse_holder(j.get("block").expect("column block")),
                continue_through: BlockPredicate::parse(
                    j.get("continue_through").expect("continue_through"),
                ),
                can_replace: BlockPredicate::parse(j.get("can_replace").expect("can_replace")),
                cannot_place_on: BlockSet::parse(
                    j.get("cannot_place_on").expect("cannot_place_on"),
                ),
                cluster_reach: IntProvider::parse(j.get("cluster_reach").expect("cluster_reach")),
                column_count: IntProvider::parse(j.get("column_count").expect("column_count")),
                column_reach: IntProvider::parse(j.get("column_reach").expect("column_reach")),
                height: IntProvider::parse(j.get("height").expect("column height")),
            },
            _ => FeatureConfig::NoOp,
        }
    }
}

fn parse_decorators(j: &Json, key: &str) -> Vec<TreeDecorator> {
    j.get(key)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(TreeDecorator::parse).collect())
        .unwrap_or_default()
}

fn parse_state(j: &Json) -> u16 {
    match j {
        Json::Str(s) => blocks::resolve_state_string(s),
        _ => blocks::resolve_state_json(j),
    }
}

fn parse_spring_fluid(j: &Json) -> SpringFluid {
    let name = j
        .get("id")
        .or_else(|| j.get("Name"))
        .and_then(|v| v.as_str())
        .unwrap_or("minecraft:water");
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let props = j
        .get("properties")
        .or_else(|| j.get("Properties"))
        .and_then(|v| v.as_object());
    let source = props
        .and_then(|p| p.get("source"))
        .and_then(|v| v.as_str())
        .map(|v| v == "true")
        .unwrap_or(true);
    if source {
        let state = blocks::default_state(if name == "lava" { "lava" } else { "water" });
        SpringFluid {
            legacy_state: state,
            water: name != "lava",
        }
    } else {
        let state = match j {
            Json::Str(s) => blocks::resolve_state_string(s),
            _ => blocks::resolve_state_json(j),
        };
        SpringFluid {
            legacy_state: state,
            water: name != "lava",
        }
    }
}

#[allow(dead_code)]
impl FeatureRegistry {
    pub(crate) fn load() -> Self {
        let mut loader = Loader {
            placed_cache: BTreeMap::new(),
            feature_cache: BTreeMap::new(),
        };
        let mut placed = Vec::with_capacity(crate::generated::feature_data::PLACED_NAMES.len());
        for name in crate::generated::feature_data::PLACED_NAMES {
            placed.push(loader.placed_named(name));
        }
        // Ensure frequently referenced feature configs are parsed & cached.
        let _ = loader.feature_named("pale_moss_patch");
        let _ = loader.feature_named("moss_patch");
        let mut info_random = crate::math::LegacyRandom::new(2345);
        let info_noise = crate::noise::SimplexNoise::new(&mut info_random, true);
        Self {
            placed,
            features: loader.feature_cache,
            info_noise,
            climate: crate::biome::BiomeClimateNoises::new(),
        }
    }

    pub(crate) fn placed_by_name(&self, name: &str) -> Option<Rc<PlacedFeature>> {
        let idx = crate::generated::feature_data::placed_name_index(name)?;
        self.placed.get(idx).cloned()
    }

    pub(crate) fn pale_moss_patch(&self) -> Option<&FeatureConfig> {
        self.features.get("pale_moss_patch").map(|f| f.as_ref())
    }
}

fn clone_feature_config(rc: &Rc<FeatureConfig>) -> FeatureConfig {
    rc.as_ref().clone()
}
