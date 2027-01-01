//! Vanilla tree feature: trunk placers, foliage placers, root placers,
//! feature sizes and tree decorators.

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use crate::blocks;
use crate::json::Json;
use crate::math::{clamp_i32, mth_floor_f32, Direction, RandomSource};

use super::placement::{
    json_f32, json_i32, json_opt_bool, json_opt_i32, json_str, random_between_inclusive,
    IntProvider,
};
use super::providers::StateProvider;
use super::region::{FeatureRegion, HeightmapType, Pos};

// ---------------------------------------------------------------------------
// Java HashSet<BlockPos> iteration order emulation
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct JavaPosSet {
    buckets: Vec<Vec<Pos>>,
    len: usize,
    threshold: usize,
}

#[allow(dead_code)]
impl JavaPosSet {
    pub(crate) fn new() -> Self {
        Self {
            buckets: Vec::new(),
            len: 0,
            threshold: 0,
        }
    }
    fn hash(pos: Pos) -> i32 {
        let h = pos
            .y
            .wrapping_add(pos.z.wrapping_mul(31))
            .wrapping_mul(31)
            .wrapping_add(pos.x);
        let u = h as u32;
        (u ^ (u >> 16)) as i32
    }
    fn contains(&self, pos: Pos) -> bool {
        if self.buckets.is_empty() {
            return false;
        }
        let idx = (Self::hash(pos) as u32 as usize) & (self.buckets.len() - 1);
        self.buckets[idx].contains(&pos)
    }
    pub(crate) fn insert(&mut self, pos: Pos) -> bool {
        if self.buckets.is_empty() {
            self.buckets = vec![Vec::new(); 16];
            self.threshold = 12;
        }
        let idx = (Self::hash(pos) as u32 as usize) & (self.buckets.len() - 1);
        if self.buckets[idx].contains(&pos) {
            return false;
        }
        self.buckets[idx].push(pos);
        self.len += 1;
        if self.len > self.threshold {
            self.resize();
        }
        true
    }
    fn resize(&mut self) {
        let old = core::mem::take(&mut self.buckets);
        let new_len = old.len() * 2;
        let mut new_buckets = vec![Vec::new(); new_len];
        for (j, bucket) in old.into_iter().enumerate() {
            for pos in bucket.into_iter() {
                let idx = (Self::hash(pos) as u32 as usize) & (new_len - 1);
                let _ = j;
                new_buckets[idx].push(pos);
            }
        }
        self.buckets = new_buckets;
        self.threshold = (new_len as f32 * 0.75f32) as usize;
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub(crate) fn len(&self) -> usize {
        self.len
    }
    pub(crate) fn iter_vec(&self) -> Vec<Pos> {
        let mut out = Vec::with_capacity(self.len);
        for b in &self.buckets {
            for &p in b {
                out.push(p);
            }
        }
        out
    }
}

impl Default for JavaPosSet {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn shuffle<T>(list: &mut [T], random: &mut dyn RandomSource) {
    let mut i = list.len();
    while i > 1 {
        let swap_to = random.next_int_bound(i as i32) as usize;
        list.swap(i - 1, swap_to);
        i -= 1;
    }
}

// ---------------------------------------------------------------------------
// Feature size
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub enum FeatureSize {
    TwoLayers {
        limit: i32,
        lower_size: i32,
        upper_size: i32,
        min_clipped_height: Option<i32>,
    },
    ThreeLayers {
        limit: i32,
        upper_limit: i32,
        lower_size: i32,
        middle_size: i32,
        upper_size: i32,
        min_clipped_height: Option<i32>,
    },
}

impl FeatureSize {
    fn parse(j: &Json) -> Self {
        let ty = json_str(j, "type");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "three_layers_feature_size" => FeatureSize::ThreeLayers {
                limit: json_opt_i32(j, "limit").unwrap_or(1),
                upper_limit: json_opt_i32(j, "upper_limit").unwrap_or(1),
                lower_size: json_opt_i32(j, "lower_size").unwrap_or(0),
                middle_size: json_opt_i32(j, "middle_size").unwrap_or(1),
                upper_size: json_opt_i32(j, "upper_size").unwrap_or(1),
                min_clipped_height: json_opt_i32(j, "min_clipped_height"),
            },
            _ => FeatureSize::TwoLayers {
                limit: json_opt_i32(j, "limit").unwrap_or(1),
                lower_size: json_opt_i32(j, "lower_size").unwrap_or(0),
                upper_size: json_opt_i32(j, "upper_size").unwrap_or(1),
                min_clipped_height: json_opt_i32(j, "min_clipped_height"),
            },
        }
    }
    fn size_at_height(&self, tree_height: i32, yo: i32) -> i32 {
        match self {
            FeatureSize::TwoLayers {
                limit,
                lower_size,
                upper_size,
                ..
            } => {
                if yo < *limit {
                    *lower_size
                } else {
                    *upper_size
                }
            }
            FeatureSize::ThreeLayers {
                limit,
                upper_limit,
                lower_size,
                middle_size,
                upper_size,
                ..
            } => {
                if yo < *limit {
                    *lower_size
                } else if yo >= tree_height - *upper_limit {
                    *upper_size
                } else {
                    *middle_size
                }
            }
        }
    }
    fn min_clipped_height(&self) -> Option<i32> {
        match self {
            FeatureSize::TwoLayers {
                min_clipped_height, ..
            }
            | FeatureSize::ThreeLayers {
                min_clipped_height, ..
            } => *min_clipped_height,
        }
    }
}

// ---------------------------------------------------------------------------
// Trunk placers
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub enum TrunkPlacer {
    Straight {
        base: i32,
        rand_a: i32,
        rand_b: i32,
        trunk_width: IntProvider,
    },
    Fancy {
        base: i32,
        rand_a: i32,
        rand_b: i32,
    },
    DarkOak {
        base: i32,
        rand_a: i32,
        rand_b: i32,
    },
    Giant {
        base: i32,
        rand_a: i32,
        rand_b: i32,
    },
    MegaJungle {
        base: i32,
        rand_a: i32,
        rand_b: i32,
    },
    Forking {
        base: i32,
        rand_a: i32,
        rand_b: i32,
    },
    Bending {
        base: i32,
        rand_a: i32,
        rand_b: i32,
        min_height_for_leaves: i32,
        bend_length: IntProvider,
    },
    Cherry {
        base: i32,
        rand_a: i32,
        rand_b: i32,
        branch_count: IntProvider,
        branch_horizontal_length: IntProvider,
        branch_start_offset_from_top: IntProvider,
        branch_end_offset_from_top: IntProvider,
    },
    UpwardsBranching {
        base: i32,
        rand_a: i32,
        rand_b: i32,
        extra_branch_steps: IntProvider,
        place_branch_per_log_probability: f32,
        extra_branch_length: IntProvider,
        can_grow_through: String,
    },
    Poplar {
        base: i32,
        rand_a: i32,
        rand_b: i32,
        trunk_height_above_branches: IntProvider,
        branch_amount: IntProvider,
    },
}

impl TrunkPlacer {
    fn parse(j: &Json) -> Self {
        let ty = json_str(j, "type");
        let base = json_i32(j, "base_height");
        let rand_a = json_i32(j, "height_rand_a");
        let rand_b = json_i32(j, "height_rand_b");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "straight_trunk_placer" => TrunkPlacer::Straight {
                base,
                rand_a,
                rand_b,
                trunk_width: j
                    .get("trunk_width")
                    .map(IntProvider::parse)
                    .unwrap_or(IntProvider::Constant(1)),
            },
            "fancy_trunk_placer" => TrunkPlacer::Fancy {
                base,
                rand_a,
                rand_b,
            },
            "dark_oak_trunk_placer" => TrunkPlacer::DarkOak {
                base,
                rand_a,
                rand_b,
            },
            "giant_trunk_placer" => TrunkPlacer::Giant {
                base,
                rand_a,
                rand_b,
            },
            "mega_jungle_trunk_placer" => TrunkPlacer::MegaJungle {
                base,
                rand_a,
                rand_b,
            },
            "forking_trunk_placer" => TrunkPlacer::Forking {
                base,
                rand_a,
                rand_b,
            },
            "bending_trunk_placer" => TrunkPlacer::Bending {
                base,
                rand_a,
                rand_b,
                min_height_for_leaves: json_opt_i32(j, "min_height_for_leaves").unwrap_or(1),
                bend_length: IntProvider::parse(j.get("bend_length").expect("bend_length")),
            },
            "cherry_trunk_placer" => TrunkPlacer::Cherry {
                base,
                rand_a,
                rand_b,
                branch_count: IntProvider::parse(j.get("branch_count").expect("branch_count")),
                branch_horizontal_length: IntProvider::parse(
                    j.get("branch_horizontal_length")
                        .expect("branch_horizontal_length"),
                ),
                branch_start_offset_from_top: IntProvider::parse(
                    j.get("branch_start_offset_from_top")
                        .expect("branch_start_offset_from_top"),
                ),
                branch_end_offset_from_top: IntProvider::parse(
                    j.get("branch_end_offset_from_top")
                        .expect("branch_end_offset_from_top"),
                ),
            },
            "upwards_branching_trunk_placer" => TrunkPlacer::UpwardsBranching {
                base,
                rand_a,
                rand_b,
                extra_branch_steps: IntProvider::parse(
                    j.get("extra_branch_steps").expect("extra_branch_steps"),
                ),
                place_branch_per_log_probability: json_f32(j, "place_branch_per_log_probability"),
                extra_branch_length: IntProvider::parse(
                    j.get("extra_branch_length").expect("extra_branch_length"),
                ),
                can_grow_through: json_str(j, "can_grow_through")
                    .strip_prefix('#')
                    .unwrap_or(json_str(j, "can_grow_through"))
                    .strip_prefix("minecraft:")
                    .unwrap_or(json_str(j, "can_grow_through"))
                    .to_string(),
            },
            "poplar_trunk_placer" => TrunkPlacer::Poplar {
                base,
                rand_a,
                rand_b,
                trunk_height_above_branches: IntProvider::parse(
                    j.get("trunk_height_above_branches")
                        .expect("trunk_height_above_branches"),
                ),
                branch_amount: IntProvider::parse(j.get("branch_amount").expect("branch_amount")),
            },
            _ => TrunkPlacer::Straight {
                base,
                rand_a,
                rand_b,
                trunk_width: IntProvider::Constant(1),
            },
        }
    }

    fn tree_height(&self, random: &mut dyn RandomSource) -> i32 {
        let (base, a, b) = match self {
            TrunkPlacer::Straight {
                base,
                rand_a,
                rand_b,
                ..
            }
            | TrunkPlacer::Fancy {
                base,
                rand_a,
                rand_b,
            }
            | TrunkPlacer::DarkOak {
                base,
                rand_a,
                rand_b,
            }
            | TrunkPlacer::Giant {
                base,
                rand_a,
                rand_b,
            }
            | TrunkPlacer::MegaJungle {
                base,
                rand_a,
                rand_b,
            }
            | TrunkPlacer::Forking {
                base,
                rand_a,
                rand_b,
            }
            | TrunkPlacer::Bending {
                base,
                rand_a,
                rand_b,
                ..
            }
            | TrunkPlacer::Cherry {
                base,
                rand_a,
                rand_b,
                ..
            }
            | TrunkPlacer::UpwardsBranching {
                base,
                rand_a,
                rand_b,
                ..
            }
            | TrunkPlacer::Poplar {
                base,
                rand_a,
                rand_b,
                ..
            } => (*base, *rand_a, *rand_b),
        };
        base + random.next_int_bound(a + 1) + random.next_int_bound(b + 1)
    }
}

// ---------------------------------------------------------------------------
// Foliage placers
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub enum FoliagePlacer {
    Acacia {
        radius: IntProvider,
        offset: IntProvider,
    },
    Blob {
        radius: IntProvider,
        offset: IntProvider,
        height: IntProvider,
    },
    Bush {
        radius: IntProvider,
        offset: IntProvider,
        height: IntProvider,
    },
    Fancy {
        radius: IntProvider,
        offset: IntProvider,
        height: IntProvider,
    },
    Cherry {
        radius: IntProvider,
        offset: IntProvider,
        height: IntProvider,
        wide_bottom_layer_hole_chance: f32,
        corner_hole_chance: f32,
        hanging_leaves_chance: f32,
        hanging_leaves_extension_chance: f32,
    },
    DarkOak {
        radius: IntProvider,
        offset: IntProvider,
    },
    Jungle {
        radius: IntProvider,
        offset: IntProvider,
        height: i32,
    },
    MegaPine {
        radius: IntProvider,
        offset: IntProvider,
        crown_height: IntProvider,
    },
    Pine {
        radius: IntProvider,
        offset: IntProvider,
        height: IntProvider,
    },
    Poplar {
        radius: IntProvider,
        offset: IntProvider,
        height: IntProvider,
        side_hole_chance: f32,
    },
    RandomSpread {
        radius: IntProvider,
        offset: IntProvider,
        foliage_height: IntProvider,
        leaf_placement_attempts: i32,
    },
    Spruce {
        radius: IntProvider,
        offset: IntProvider,
        trunk_height: IntProvider,
    },
}

impl FoliagePlacer {
    fn parse(j: &Json) -> Self {
        let ty = json_str(j, "type");
        let radius = IntProvider::parse(j.get("radius").expect("radius"));
        let offset = IntProvider::parse(j.get("offset").expect("offset"));
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "acacia_foliage_placer" => FoliagePlacer::Acacia { radius, offset },
            "blob_foliage_placer" => FoliagePlacer::Blob {
                radius,
                offset,
                height: IntProvider::parse(j.get("height").expect("height")),
            },
            "bush_foliage_placer" => FoliagePlacer::Bush {
                radius,
                offset,
                height: IntProvider::parse(j.get("height").expect("height")),
            },
            "fancy_foliage_placer" => FoliagePlacer::Fancy {
                radius,
                offset,
                height: IntProvider::parse(j.get("height").expect("height")),
            },
            "cherry_foliage_placer" => FoliagePlacer::Cherry {
                radius,
                offset,
                height: IntProvider::parse(j.get("height").expect("height")),
                wide_bottom_layer_hole_chance: json_f32(j, "wide_bottom_layer_hole_chance"),
                corner_hole_chance: json_f32(j, "corner_hole_chance"),
                hanging_leaves_chance: json_f32(j, "hanging_leaves_chance"),
                hanging_leaves_extension_chance: json_f32(j, "hanging_leaves_extension_chance"),
            },
            "dark_oak_foliage_placer" => FoliagePlacer::DarkOak { radius, offset },
            "jungle_foliage_placer" => FoliagePlacer::Jungle {
                radius,
                offset,
                height: json_i32(j, "height"),
            },
            "mega_pine_foliage_placer" => FoliagePlacer::MegaPine {
                radius,
                offset,
                crown_height: IntProvider::parse(j.get("crown_height").expect("crown_height")),
            },
            "pine_foliage_placer" => FoliagePlacer::Pine {
                radius,
                offset,
                height: IntProvider::parse(j.get("height").expect("height")),
            },
            "poplar_foliage_placer" => FoliagePlacer::Poplar {
                radius,
                offset,
                height: IntProvider::parse(j.get("height").expect("height")),
                side_hole_chance: json_f32(j, "side_hole_chance"),
            },
            "random_spread_foliage_placer" => FoliagePlacer::RandomSpread {
                radius,
                offset,
                foliage_height: IntProvider::parse(
                    j.get("foliage_height").expect("foliage_height"),
                ),
                leaf_placement_attempts: json_i32(j, "leaf_placement_attempts"),
            },
            "spruce_foliage_placer" => FoliagePlacer::Spruce {
                radius,
                offset,
                trunk_height: IntProvider::parse(j.get("trunk_height").expect("trunk_height")),
            },
            _ => FoliagePlacer::Blob {
                radius,
                offset,
                height: IntProvider::Constant(3),
            },
        }
    }

    fn radius_sample(&self, random: &mut dyn RandomSource) -> i32 {
        match self {
            FoliagePlacer::Acacia { radius, .. }
            | FoliagePlacer::Blob { radius, .. }
            | FoliagePlacer::Bush { radius, .. }
            | FoliagePlacer::Fancy { radius, .. }
            | FoliagePlacer::Cherry { radius, .. }
            | FoliagePlacer::DarkOak { radius, .. }
            | FoliagePlacer::Jungle { radius, .. }
            | FoliagePlacer::MegaPine { radius, .. }
            | FoliagePlacer::Pine { radius, .. }
            | FoliagePlacer::Poplar { radius, .. }
            | FoliagePlacer::RandomSpread { radius, .. }
            | FoliagePlacer::Spruce { radius, .. } => radius.sample(random),
        }
    }
    fn offset_sample(&self, random: &mut dyn RandomSource) -> i32 {
        match self {
            FoliagePlacer::Acacia { offset, .. }
            | FoliagePlacer::Blob { offset, .. }
            | FoliagePlacer::Bush { offset, .. }
            | FoliagePlacer::Fancy { offset, .. }
            | FoliagePlacer::Cherry { offset, .. }
            | FoliagePlacer::DarkOak { offset, .. }
            | FoliagePlacer::Jungle { offset, .. }
            | FoliagePlacer::MegaPine { offset, .. }
            | FoliagePlacer::Pine { offset, .. }
            | FoliagePlacer::Poplar { offset, .. }
            | FoliagePlacer::RandomSpread { offset, .. }
            | FoliagePlacer::Spruce { offset, .. } => offset.sample(random),
        }
    }
    fn foliage_radius(&self, random: &mut dyn RandomSource, trunk_height: i32) -> i32 {
        let base = self.radius_sample(random);
        match self {
            FoliagePlacer::Pine { .. } => base + random.next_int_bound(trunk_height + 1),
            _ => base,
        }
    }
    fn foliage_height(&self, random: &mut dyn RandomSource, tree_height: i32) -> i32 {
        match self {
            FoliagePlacer::Acacia { .. } => 0,
            FoliagePlacer::Blob { height, .. }
            | FoliagePlacer::Bush { height, .. }
            | FoliagePlacer::Fancy { height, .. } => height.sample(random),
            FoliagePlacer::Cherry { height, .. } => height.sample(random),
            FoliagePlacer::DarkOak { .. } => 4,
            FoliagePlacer::Jungle { height, .. } => *height,
            FoliagePlacer::MegaPine { crown_height, .. } => crown_height.sample(random),
            FoliagePlacer::Pine { height, .. } => height.sample(random),
            FoliagePlacer::Poplar { height, .. } => height.sample(random),
            FoliagePlacer::RandomSpread { foliage_height, .. } => foliage_height.sample(random),
            FoliagePlacer::Spruce { trunk_height, .. } => {
                core::cmp::max(4, tree_height - trunk_height.sample(random))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct FoliageAttachment {
    pos: Pos,
    radius_offset_xz: i32,
    foliage_height_offset: i32,
    size_x: i32,
    size_z: i32,
}

impl FoliageAttachment {
    fn new(pos: Pos, radius_offset_xz: i32, double_trunk: bool) -> Self {
        let s = if double_trunk { 2 } else { 1 };
        Self {
            pos,
            radius_offset_xz,
            foliage_height_offset: 0,
            size_x: s,
            size_z: s,
        }
    }
    fn new_sized(pos: Pos, radius_offset_xz: i32, size_x: i32, size_z: i32) -> Self {
        Self {
            pos,
            radius_offset_xz,
            foliage_height_offset: 0,
            size_x,
            size_z,
        }
    }
    fn double_trunk(&self) -> bool {
        self.size_x == 2 && self.size_z == 2
    }
}

// ---------------------------------------------------------------------------
// Root placers
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct AboveRootPlacement {
    above_root_provider: StateProvider,
    above_root_placement_chance: f32,
}

#[derive(Clone)]
pub struct MangroveRootPlacement {
    can_grow_through: String,
    muddy_roots_in: Vec<String>,
    muddy_roots_provider: StateProvider,
    max_root_width: i32,
    max_root_length: i32,
    random_skew_chance: f32,
}

#[derive(Clone)]
pub enum RootPlacerConfig {
    Mangrove {
        trunk_offset_y: IntProvider,
        root_provider: StateProvider,
        above_root_placement: Option<AboveRootPlacement>,
        placement: MangroveRootPlacement,
    },
}

impl RootPlacerConfig {
    fn parse(j: &Json) -> Self {
        let trunk_offset_y = IntProvider::parse(j.get("trunk_offset_y").expect("trunk_offset_y"));
        let root_provider =
            StateProvider::parse_holder(j.get("root_provider").expect("root_provider"));
        let above_root_placement = j.get("above_root_placement").map(|a| AboveRootPlacement {
            above_root_provider: StateProvider::parse_holder(
                a.get("above_root_provider").expect("above_root_provider"),
            ),
            above_root_placement_chance: json_f32(a, "above_root_placement_chance"),
        });
        let m = j
            .get("mangrove_root_placement")
            .expect("mangrove_root_placement");
        let can_grow = json_str(m, "can_grow_through").to_string();
        let can_grow = can_grow.strip_prefix('#').unwrap_or(&can_grow).to_string();
        let muddy_roots_in = match m.get("muddy_roots_in") {
            Some(Json::Array(a)) => a
                .iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.strip_prefix("minecraft:").unwrap_or(s).to_string())
                .collect(),
            Some(Json::Str(s)) => vec![s.strip_prefix("minecraft:").unwrap_or(s).to_string()],
            _ => Vec::new(),
        };
        let placement = MangroveRootPlacement {
            can_grow_through: can_grow
                .strip_prefix("minecraft:")
                .unwrap_or(&can_grow)
                .to_string(),
            muddy_roots_in,
            muddy_roots_provider: StateProvider::parse_holder(
                m.get("muddy_roots_provider").expect("muddy_roots_provider"),
            ),
            max_root_width: json_i32(m, "max_root_width"),
            max_root_length: json_i32(m, "max_root_length"),
            random_skew_chance: json_f32(m, "random_skew_chance"),
        };
        RootPlacerConfig::Mangrove {
            trunk_offset_y,
            root_provider,
            above_root_placement,
            placement,
        }
    }
}

// ---------------------------------------------------------------------------
// Tree decorators
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub enum TreeDecorator {
    AlterGround {
        provider: StateProvider,
    },
    AttachedToLeaves {
        probability: f32,
        exclusion_radius_xz: i32,
        exclusion_radius_y: i32,
        block_provider: StateProvider,
        required_empty_blocks: i32,
        directions: Vec<Direction>,
    },
    AttachedToLogs {
        probability: f32,
        block_provider: StateProvider,
        directions: Vec<Direction>,
    },
    Beehive {
        probability: f32,
    },
    Cocoa {
        probability: f32,
    },
    CreakingHeart {
        probability: f32,
    },
    LeaveVine {
        probability: f32,
    },
    PaleMoss {
        leaves_probability: f32,
        trunk_probability: f32,
        ground_probability: f32,
    },
    PlaceOnGround {
        tries: i32,
        radius: i32,
        height: i32,
        block_state_provider: StateProvider,
    },
    ShelfMushroom {
        probability: f32,
    },
    TrunkVine,
}

impl TreeDecorator {
    pub(crate) fn parse(j: &Json) -> Self {
        let ty = json_str(j, "type");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "alter_ground" => TreeDecorator::AlterGround {
                provider: StateProvider::parse_holder(j.get("provider").expect("provider")),
            },
            "attached_to_leaves" => TreeDecorator::AttachedToLeaves {
                probability: json_f32(j, "probability"),
                exclusion_radius_xz: json_i32(j, "exclusion_radius_xz"),
                exclusion_radius_y: json_i32(j, "exclusion_radius_y"),
                block_provider: StateProvider::parse_holder(
                    j.get("block_provider").expect("block_provider"),
                ),
                required_empty_blocks: json_i32(j, "required_empty_blocks"),
                directions: parse_directions(j, "directions"),
            },
            "attached_to_logs" => TreeDecorator::AttachedToLogs {
                probability: json_f32(j, "probability"),
                block_provider: StateProvider::parse_holder(
                    j.get("block_provider").expect("block_provider"),
                ),
                directions: parse_directions(j, "directions"),
            },
            "beehive" => TreeDecorator::Beehive {
                probability: json_f32(j, "probability"),
            },
            "cocoa" => TreeDecorator::Cocoa {
                probability: json_f32(j, "probability"),
            },
            "creaking_heart" => TreeDecorator::CreakingHeart {
                probability: json_f32(j, "probability"),
            },
            "leave_vine" => TreeDecorator::LeaveVine {
                probability: json_f32(j, "probability"),
            },
            "pale_moss" => TreeDecorator::PaleMoss {
                leaves_probability: json_f32(j, "leaves_probability"),
                trunk_probability: json_f32(j, "trunk_probability"),
                ground_probability: json_f32(j, "ground_probability"),
            },
            "place_on_ground" => TreeDecorator::PlaceOnGround {
                tries: json_opt_i32(j, "tries").unwrap_or(128),
                radius: json_opt_i32(j, "radius").unwrap_or(2),
                height: json_opt_i32(j, "height").unwrap_or(1),
                block_state_provider: StateProvider::parse_holder(
                    j.get("block_state_provider").expect("block_state_provider"),
                ),
            },
            "shelf_mushroom" => TreeDecorator::ShelfMushroom {
                probability: json_f32(j, "probability"),
            },
            "trunk_vine" => TreeDecorator::TrunkVine,
            _ => TreeDecorator::TrunkVine,
        }
    }
}

fn parse_directions(j: &Json, key: &str) -> Vec<Direction> {
    j.get(key)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str())
                .map(Direction::from_name)
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Tree configuration
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct TreeConfig {
    trunk_provider: StateProvider,
    trunk_placer: TrunkPlacer,
    foliage_provider: StateProvider,
    foliage_placer: FoliagePlacer,
    root_placer: Option<RootPlacerConfig>,
    minimum_size: FeatureSize,
    decorators: Vec<TreeDecorator>,
    ignore_vines: bool,
    below_trunk_provider: StateProvider,
}

impl TreeConfig {
    pub(crate) fn parse(j: &Json) -> Self {
        Self {
            trunk_provider: StateProvider::parse_holder(
                j.get("trunk_provider").expect("trunk_provider"),
            ),
            trunk_placer: TrunkPlacer::parse(j.get("trunk_placer").expect("trunk_placer")),
            foliage_provider: StateProvider::parse_holder(
                j.get("foliage_provider").expect("foliage_provider"),
            ),
            foliage_placer: FoliagePlacer::parse(j.get("foliage_placer").expect("foliage_placer")),
            root_placer: j.get("root_placer").map(RootPlacerConfig::parse),
            minimum_size: FeatureSize::parse(j.get("minimum_size").expect("minimum_size")),
            decorators: j
                .get("decorators")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(TreeDecorator::parse).collect())
                .unwrap_or_default(),
            ignore_vines: json_opt_bool(j, "ignore_vines", false),
            below_trunk_provider: StateProvider::parse_holder(
                j.get("below_trunk_provider").expect("below_trunk_provider"),
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// Tree placement algorithms
// ---------------------------------------------------------------------------

pub struct TreeSets {
    roots: JavaPosSet,
    trunks: JavaPosSet,
    foliage: JavaPosSet,
    decorations: JavaPosSet,
}

impl TreeSets {
    fn new() -> Self {
        Self {
            roots: JavaPosSet::new(),
            trunks: JavaPosSet::new(),
            foliage: JavaPosSet::new(),
            decorations: JavaPosSet::new(),
        }
    }
}

impl Default for TreeSets {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn rel_dir_n(pos: Pos, dir: Direction, n: i32) -> Pos {
    pos.offset(dir.step_x() * n, dir.step_y() * n, dir.step_z() * n)
}

fn tree_valid_pos<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    let s = region.get_block(pos.x, pos.y, pos.z);
    blocks::is_air(s) || blocks::is_in_tag(s, "replaceable_by_trees")
}

fn tree_valid_pos_extra<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    extra_tag: Option<&str>,
) -> bool {
    let s = region.get_block(pos.x, pos.y, pos.z);
    blocks::is_air(s)
        || blocks::is_in_tag(s, "replaceable_by_trees")
        || extra_tag.map(|t| blocks::is_in_tag(s, t)).unwrap_or(false)
}

fn tree_is_free<const N: usize>(region: &FeatureRegion<N>, pos: Pos, trunk: &TrunkPlacer) -> bool {
    let s = region.get_block(pos.x, pos.y, pos.z);
    let extra = match trunk {
        TrunkPlacer::UpwardsBranching {
            can_grow_through, ..
        } => Some(can_grow_through.as_str()),
        _ => None,
    };
    blocks::is_air(s)
        || blocks::is_in_tag(s, "replaceable_by_trees")
        || extra.map(|t| blocks::is_in_tag(s, t)).unwrap_or(false)
        || blocks::is_in_tag(s, "logs")
}

fn tree_is_vine<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    let s = region.get_block(pos.x, pos.y, pos.z);
    blocks::block_name(s) == "vine"
}

fn set_axis_if_present(mut state: u16, axis: crate::math::Axis) -> u16 {
    if blocks::property(state, "axis").is_some() {
        state = blocks::with_property(state, "axis", axis.name());
    }
    state
}

fn place_below_trunk<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) {
    let state = tree
        .below_trunk_provider
        .get_optional_state(region, random, pos);
    if let Some(state) = state {
        sets.trunks.insert(pos);
        region.set_block_pos_no_mark(pos, state);
    }
}

fn place_log<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    axis: Option<crate::math::Axis>,
    extra_tag: Option<&str>,
) -> bool {
    if !tree_valid_pos_extra(region, pos, extra_tag) {
        return false;
    }
    let mut state = tree.trunk_provider.get_state(region, random, pos);
    if let Some(axis) = axis {
        state = set_axis_if_present(state, axis);
    }
    sets.trunks.insert(pos);
    region.set_block_pos_no_mark(pos, state);
    true
}

fn place_log_if_free<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    extra_tag: Option<&str>,
) {
    if tree_is_free(region, pos, &tree.trunk_placer) {
        place_log(region, random, pos, tree, sets, None, extra_tag);
    }
}

fn place_log_default<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> bool {
    place_log(region, random, pos, tree, sets, None, None)
}

fn get_tree_height(trunk: &TrunkPlacer, random: &mut dyn RandomSource) -> i32 {
    trunk.tree_height(random)
}

fn get_max_free_tree_height<const N: usize>(
    region: &FeatureRegion<N>,
    max_tree_height: i32,
    tree_pos: Pos,
    tree: &TreeConfig,
) -> i32 {
    for y in 0..=max_tree_height + 1 {
        let r = tree.minimum_size.size_at_height(max_tree_height, y);
        for x in -r..=r {
            for z in -r..=r {
                let pos = tree_pos.offset(x, y, z);
                if !tree_is_free(region, pos, &tree.trunk_placer)
                    || (!tree.ignore_vines && tree_is_vine(region, pos))
                {
                    return y - 2;
                }
            }
        }
    }
    max_tree_height
}

// -- Trunk placers ----------------------------------------------------------

fn place_trunk<const N: usize>(
    trunk: &TrunkPlacer,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> Vec<FoliageAttachment> {
    match trunk {
        TrunkPlacer::Straight { trunk_width, .. } => {
            let trunk_width = trunk_width.sample(random);
            let dist_nw = (trunk_width - 1) / 2;
            let dist_se = trunk_width / 2;
            let nw = rel_dir_n(
                rel_dir_n(origin, Direction::North, dist_nw),
                Direction::West,
                dist_nw,
            );
            let se = rel_dir_n(
                rel_dir_n(origin, Direction::South, dist_se),
                Direction::East,
                dist_se,
            );
            let min_x = nw.x.min(se.x);
            let max_x = nw.x.max(se.x);
            let min_z = nw.z.min(se.z);
            let max_z = nw.z.max(se.z);
            for z in min_z..=max_z {
                for x in min_x..=max_x {
                    let pos = Pos::new(x, nw.y, z);
                    place_below_trunk(region, random, pos.below(), tree, sets);
                }
            }
            for y in 0..tree_height {
                for z in min_z..=max_z {
                    for x in min_x..=max_x {
                        let pos = Pos::new(x, nw.y + y, z);
                        place_log_default(region, random, pos, tree, sets);
                    }
                }
            }
            vec![FoliageAttachment::new_sized(
                nw.above_n(tree_height),
                0,
                trunk_width,
                trunk_width,
            )]
        }
        TrunkPlacer::Fancy { .. } => {
            place_trunk_fancy(region, random, tree_height, origin, tree, sets)
        }
        TrunkPlacer::DarkOak { .. } => {
            place_trunk_dark_oak(region, random, tree_height, origin, tree, sets)
        }
        TrunkPlacer::Giant { .. } => {
            place_trunk_giant(region, random, tree_height, origin, tree, sets)
        }
        TrunkPlacer::MegaJungle { .. } => {
            place_trunk_mega_jungle(region, random, tree_height, origin, tree, sets)
        }
        TrunkPlacer::Forking { .. } => {
            place_trunk_forking(region, random, tree_height, origin, tree, sets)
        }
        TrunkPlacer::Bending {
            min_height_for_leaves,
            bend_length,
            ..
        } => {
            let direction = Direction::random_horizontal(random);
            let log_height = tree_height - 1;
            let mut pos = origin;
            let below_pos = pos.below();
            place_below_trunk(region, random, below_pos, tree, sets);
            let mut foliage = Vec::new();
            for i in 0..=log_height {
                if i + 1 >= log_height + random.next_int_bound(2) {
                    pos = pos.relative(direction);
                }
                if tree_valid_pos(region, pos) {
                    place_log_default(region, random, pos, tree, sets);
                }
                if i >= *min_height_for_leaves {
                    foliage.push(FoliageAttachment::new(pos, 0, false));
                }
                pos = pos.above();
            }
            let dir_length = bend_length.sample(random);
            for _ in 0..=dir_length {
                if tree_valid_pos(region, pos) {
                    place_log_default(region, random, pos, tree, sets);
                }
                foliage.push(FoliageAttachment::new(pos, 0, false));
                pos = pos.relative(direction);
            }
            foliage
        }
        TrunkPlacer::Cherry {
            branch_count,
            branch_horizontal_length,
            branch_start_offset_from_top,
            branch_end_offset_from_top,
            ..
        } => place_trunk_cherry(
            region,
            random,
            tree_height,
            origin,
            tree,
            sets,
            branch_count,
            branch_horizontal_length,
            branch_start_offset_from_top,
            branch_end_offset_from_top,
        ),
        TrunkPlacer::UpwardsBranching {
            extra_branch_steps,
            place_branch_per_log_probability,
            extra_branch_length,
            can_grow_through,
            ..
        } => place_trunk_upwards(
            region,
            random,
            tree_height,
            origin,
            tree,
            sets,
            extra_branch_steps,
            *place_branch_per_log_probability,
            extra_branch_length,
            can_grow_through,
        ),
        TrunkPlacer::Poplar {
            trunk_height_above_branches,
            branch_amount,
            ..
        } => {
            place_below_trunk(region, random, origin.below(), tree, sets);
            let trunk_height_up_to_branches =
                tree_height - trunk_height_above_branches.sample(random);
            for y in 0..tree_height {
                place_log_default(region, random, origin.above_n(y), tree, sets);
                let mut dirs = Vec::from(Direction::VALUES);
                shuffle(&mut dirs, random);
                let directions: Vec<Direction> = dirs
                    .into_iter()
                    .filter(|d| d.axis_is_horizontal())
                    .collect();
                if trunk_height_up_to_branches - 1 == y {
                    let branches = branch_amount.sample(random);
                    for x in 0..branches {
                        let dir = directions[x as usize];
                        let pos = rel_dir_n(origin.above_n(y), dir, 1);
                        place_log(region, random, pos, tree, sets, Some(dir.axis()), None);
                    }
                }
            }
            vec![FoliageAttachment::new(
                origin.above_n(trunk_height_up_to_branches),
                0,
                false,
            )]
        }
    }
}

fn place_trunk_giant<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> Vec<FoliageAttachment> {
    let below = origin.below();
    place_below_trunk(region, random, below, tree, sets);
    place_below_trunk(region, random, below.east(), tree, sets);
    place_below_trunk(region, random, below.south(), tree, sets);
    place_below_trunk(region, random, below.south().east(), tree, sets);
    for hh in 0..tree_height {
        place_log_if_free(region, random, origin.offset(0, hh, 0), tree, sets, None);
        if hh < tree_height - 1 {
            place_log_if_free(region, random, origin.offset(1, hh, 0), tree, sets, None);
            place_log_if_free(region, random, origin.offset(1, hh, 1), tree, sets, None);
            place_log_if_free(region, random, origin.offset(0, hh, 1), tree, sets, None);
        }
    }
    vec![FoliageAttachment::new(origin.above_n(tree_height), 0, true)]
}

fn place_trunk_mega_jungle<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> Vec<FoliageAttachment> {
    let mut attachments = place_trunk_giant(region, random, tree_height, origin, tree, sets);
    let mut branch_height = tree_height - 2 - random.next_int_bound(4);
    while branch_height > tree_height / 2 {
        let angle = random.next_float() * (core::f32::consts::PI * 2.0f32);
        let mut bx = 0;
        let mut bz = 0;
        for b in 0..5 {
            bx = (1.5f32 + crate::math::mth_cos_f32(angle) * b as f32) as i32;
            bz = (1.5f32 + crate::math::mth_sin_f32(angle) * b as f32) as i32;
            let pos = origin.offset(bx, branch_height - 3 + b / 2, bz);
            place_log_default(region, random, pos, tree, sets);
        }
        attachments.push(FoliageAttachment::new(
            origin.offset(bx, branch_height, bz),
            -2,
            false,
        ));
        branch_height -= 2 + random.next_int_bound(4);
    }
    attachments
}

fn place_trunk_dark_oak<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> Vec<FoliageAttachment> {
    let mut attachments = Vec::new();
    let below = origin.below();
    place_below_trunk(region, random, below, tree, sets);
    place_below_trunk(region, random, below.east(), tree, sets);
    place_below_trunk(region, random, below.south(), tree, sets);
    place_below_trunk(region, random, below.south().east(), tree, sets);
    let lean_direction = Direction::random_horizontal(random);
    let lean_height = tree_height - random.next_int_bound(4);
    let mut lean_steps = 2 - random.next_int_bound(3);
    let x = origin.x;
    let y = origin.y;
    let z = origin.z;
    let mut tx = x;
    let mut tz = z;
    let ey = y + tree_height - 1;
    for dy in 0..tree_height {
        if dy >= lean_height && lean_steps > 0 {
            tx += lean_direction.step_x();
            tz += lean_direction.step_z();
            lean_steps -= 1;
        }
        let yy = y + dy;
        let block_pos = Pos::new(tx, yy, tz);
        let state = region.get_block(block_pos.x, block_pos.y, block_pos.z);
        if blocks::is_air(state) || blocks::is_in_tag(state, "leaves") {
            place_log_default(region, random, block_pos, tree, sets);
            place_log_default(region, random, block_pos.east(), tree, sets);
            place_log_default(region, random, block_pos.south(), tree, sets);
            place_log_default(region, random, block_pos.east().south(), tree, sets);
        }
    }
    attachments.push(FoliageAttachment::new(Pos::new(tx, ey, tz), 0, true));
    for ox in -1..=2 {
        for oz in -1..=2 {
            if (!(0..=1).contains(&ox) || !(0..=1).contains(&oz)) && random.next_int_bound(3) <= 0 {
                let length = random.next_int_bound(3) + 2;
                for branch_y in 0..length {
                    let p = Pos::new(x + ox, ey - branch_y - 1, z + oz);
                    place_log_default(region, random, p, tree, sets);
                }
                attachments.push(FoliageAttachment::new(
                    Pos::new(x + ox, ey, z + oz),
                    0,
                    false,
                ));
            }
        }
    }
    attachments
}

fn place_trunk_forking<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> Vec<FoliageAttachment> {
    place_below_trunk(region, random, origin.below(), tree, sets);
    let mut attachments = Vec::new();
    let lean_direction = Direction::random_horizontal(random);
    let lean_height = tree_height - random.next_int_bound(4) - 1;
    let mut lean_steps = 3 - random.next_int_bound(3);
    let mut tx = origin.x;
    let mut tz = origin.z;
    let mut ey: Option<i32> = None;
    for yo in 0..tree_height {
        let yy = origin.y + yo;
        if yo >= lean_height && lean_steps > 0 {
            tx += lean_direction.step_x();
            tz += lean_direction.step_z();
            lean_steps -= 1;
        }
        let pos = Pos::new(tx, yy, tz);
        if place_log_default(region, random, pos, tree, sets) {
            ey = Some(yy + 1);
        }
    }
    if let Some(ey) = ey {
        attachments.push(FoliageAttachment::new(Pos::new(tx, ey, tz), 1, false));
    }
    tx = origin.x;
    tz = origin.z;
    let branch_direction = Direction::random_horizontal(random);
    if branch_direction != lean_direction {
        let branch_pos = lean_height - random.next_int_bound(2) - 1;
        let mut branch_steps = 1 + random.next_int_bound(3);
        ey = None;
        let mut yo = branch_pos;
        while yo < tree_height && branch_steps > 0 {
            if yo >= 1 {
                let yyx = origin.y + yo;
                tx += branch_direction.step_x();
                tz += branch_direction.step_z();
                let pos = Pos::new(tx, yyx, tz);
                if place_log_default(region, random, pos, tree, sets) {
                    ey = Some(yyx + 1);
                }
            }
            yo += 1;
            branch_steps -= 1;
        }
        if let Some(ey) = ey {
            attachments.push(FoliageAttachment::new(Pos::new(tx, ey, tz), 0, false));
        }
    }
    attachments
}

struct FancyCoords {
    attachment: FoliageAttachment,
    branch_base: i32,
}

fn place_trunk_fancy<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> Vec<FoliageAttachment> {
    let height = tree_height + 2;
    let trunk_height = mth_floor_f32(height as f32 * 0.618f32);
    place_below_trunk(region, random, origin.below(), tree, sets);
    let clusters_per_y = core::cmp::min(
        1,
        mth_floor_f32((1.382f64 + libm::pow(height as f64 / 13.0, 2.0)) as f32),
    );
    let trunk_top = origin.y + trunk_height;
    let mut relative_y = height - 5;
    let mut coords = Vec::new();
    coords.push(FancyCoords {
        attachment: FoliageAttachment::new(origin.above_n(relative_y), 0, false),
        branch_base: trunk_top,
    });
    while relative_y >= 0 {
        let tree_shape = fancy_tree_shape(height, relative_y);
        if tree_shape.partial_cmp(&0.0f32) != Some(core::cmp::Ordering::Less) {
            for _ in 0..clusters_per_y {
                let radius = 1.0f64 * tree_shape as f64 * (random.next_float() as f64 + 0.328f64);
                let angle = (random.next_float() * 2.0f32) as f64 * core::f64::consts::PI;
                let x = radius * libm::sin(angle) + 0.5;
                let z = radius * libm::cos(angle) + 0.5;
                let check_start = origin.offset(mth_floor_f64(x), relative_y - 1, mth_floor_f64(z));
                let check_end = check_start.above_n(5);
                if fancy_make_limb(region, random, check_start, check_end, false, tree, sets) {
                    let dx = origin.x - check_start.x;
                    let dz = origin.z - check_start.z;
                    let branch_height =
                        check_start.y as f64 - libm::sqrt((dx * dx + dz * dz) as f64) * 0.381f64;
                    let branch_top = if branch_height > trunk_top as f64 {
                        trunk_top
                    } else {
                        branch_height as i32
                    };
                    let check_branch_base = Pos::new(origin.x, branch_top, origin.z);
                    if fancy_make_limb(
                        region,
                        random,
                        check_branch_base,
                        check_start,
                        false,
                        tree,
                        sets,
                    ) {
                        coords.push(FancyCoords {
                            attachment: FoliageAttachment::new(check_start, 0, false),
                            branch_base: check_branch_base.y,
                        });
                    }
                }
            }
        }
        relative_y -= 1;
    }
    fancy_make_limb(
        region,
        random,
        origin,
        origin.above_n(trunk_height),
        true,
        tree,
        sets,
    );
    // makeBranches
    for end_coord in &coords {
        let branch_base = end_coord.branch_base;
        let base_coord = Pos::new(origin.x, branch_base, origin.z);
        if base_coord != end_coord.attachment.pos
            && fancy_trim_branches(height, branch_base - origin.y)
        {
            fancy_make_limb(
                region,
                random,
                base_coord,
                end_coord.attachment.pos,
                true,
                tree,
                sets,
            );
        }
    }
    let mut attachments = Vec::new();
    for fc in coords {
        if fancy_trim_branches(height, fc.branch_base - origin.y) {
            attachments.push(fc.attachment);
        }
    }
    attachments
}

fn mth_floor_f64(x: f64) -> i32 {
    libm::floor(x) as i32
}

fn fancy_tree_shape(height: i32, y: i32) -> f32 {
    if (y as f32) < (height as f32) * 0.3f32 {
        return -1.0f32;
    }
    let radius = height as f32 / 2.0f32;
    let adjacent = radius - y as f32;
    let mut distance = libm::sqrtf(radius * radius - adjacent * adjacent);
    if adjacent == 0.0f32 {
        distance = radius;
    } else if adjacent.abs() >= radius {
        return 0.0f32;
    }
    distance * 0.5f32
}

#[allow(clippy::too_many_arguments)]
fn fancy_make_limb<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    start_pos: Pos,
    end_pos: Pos,
    do_place: bool,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> bool {
    if !do_place && start_pos == end_pos {
        return true;
    }
    let delta_x = end_pos.x - start_pos.x;
    let delta_y = end_pos.y - start_pos.y;
    let delta_z = end_pos.z - start_pos.z;
    let steps = delta_x.abs().max(delta_y.abs().max(delta_z.abs()));
    let dx = delta_x as f32 / steps as f32;
    let dy = delta_y as f32 / steps as f32;
    let dz = delta_z as f32 / steps as f32;
    for i in 0..=steps {
        let off_x = mth_floor_f32(0.5f32 + i as f32 * dx);
        let off_y = mth_floor_f32(0.5f32 + i as f32 * dy);
        let off_z = mth_floor_f32(0.5f32 + i as f32 * dz);
        let block_pos = start_pos.offset(off_x, off_y, off_z);
        if do_place {
            let axis = fancy_log_axis(start_pos, block_pos);
            place_log(region, random, block_pos, tree, sets, Some(axis), None);
        } else if !tree_is_free(region, block_pos, &tree.trunk_placer) {
            return false;
        }
    }
    true
}

fn fancy_log_axis(start: Pos, pos: Pos) -> crate::math::Axis {
    let xdiff = (pos.x - start.x).abs();
    let zdiff = (pos.z - start.z).abs();
    let maxdiff = xdiff.max(zdiff);
    if maxdiff > 0 {
        if xdiff == maxdiff {
            crate::math::Axis::X
        } else {
            crate::math::Axis::Z
        }
    } else {
        crate::math::Axis::Y
    }
}

fn fancy_trim_branches(height: i32, local_y: i32) -> bool {
    (local_y as f32) >= (height as f32) * 0.2f32
}

#[allow(clippy::too_many_arguments)]
fn place_trunk_cherry<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    branch_count: &IntProvider,
    branch_horizontal_length: &IntProvider,
    branch_start_offset_from_top: &IntProvider,
    branch_end_offset_from_top: &IntProvider,
) -> Vec<FoliageAttachment> {
    place_below_trunk(region, random, origin.below(), tree, sets);
    let first_branch_offset = core::cmp::max(
        0,
        tree_height - 1 + branch_start_offset_from_top.sample(random),
    );
    let second_branch_offset = core::cmp::max(
        0,
        tree_height - 1
            + random_between_inclusive(
                random,
                branch_start_offset_from_top.min_inclusive(),
                branch_start_offset_from_top.max_inclusive() - 1,
            ),
    );
    let mut second_branch_offset = second_branch_offset;
    if second_branch_offset >= first_branch_offset {
        second_branch_offset += 1;
    }
    let branch_count = branch_count.sample(random);
    let has_middle_branch = branch_count == 3;
    let has_both_side_branches = branch_count >= 2;
    let trunk_height = if has_middle_branch {
        tree_height
    } else if has_both_side_branches {
        first_branch_offset.max(second_branch_offset) + 1
    } else {
        first_branch_offset + 1
    };
    for y in 0..trunk_height {
        place_log_default(region, random, origin.above_n(y), tree, sets);
    }
    let mut attachments = Vec::new();
    if has_middle_branch {
        attachments.push(FoliageAttachment::new(
            origin.above_n(trunk_height),
            0,
            false,
        ));
    }
    let tree_direction = Direction::random_horizontal(random);
    let sideways_axis = Some(tree_direction.axis());
    attachments.push(place_cherry_branch(
        region,
        random,
        tree_height,
        origin,
        tree,
        sets,
        sideways_axis,
        tree_direction,
        first_branch_offset,
        first_branch_offset < trunk_height - 1,
        branch_end_offset_from_top,
        branch_horizontal_length,
    ));
    if has_both_side_branches {
        attachments.push(place_cherry_branch(
            region,
            random,
            tree_height,
            origin,
            tree,
            sets,
            sideways_axis,
            tree_direction.opposite(),
            second_branch_offset,
            second_branch_offset < trunk_height - 1,
            branch_end_offset_from_top,
            branch_horizontal_length,
        ));
    }
    attachments
}

#[allow(clippy::too_many_arguments)]
fn place_cherry_branch<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    sideways_axis: Option<crate::math::Axis>,
    branch_direction: Direction,
    offset_from_origin: i32,
    middle_continues_upwards: bool,
    branch_end_offset_from_top: &IntProvider,
    branch_horizontal_length: &IntProvider,
) -> FoliageAttachment {
    let mut log_pos = origin.above_n(offset_from_origin);
    let branch_end_offset = tree_height - 1 + branch_end_offset_from_top.sample(random);
    let extend_away = middle_continues_upwards || branch_end_offset < offset_from_origin;
    let distance_to_trunk =
        branch_horizontal_length.sample(random) + if extend_away { 1 } else { 0 };
    let branch_end_pos =
        rel_dir_n(origin, branch_direction, distance_to_trunk).above_n(branch_end_offset);
    let steps_horizontally = if extend_away { 2 } else { 1 };
    for _ in 0..steps_horizontally {
        log_pos = log_pos.relative(branch_direction);
        place_log(region, random, log_pos, tree, sets, sideways_axis, None);
    }
    let vertical_direction = if branch_end_pos.y > log_pos.y {
        Direction::Up
    } else {
        Direction::Down
    };
    loop {
        let distance = log_pos.dist_manhattan(branch_end_pos);
        if distance == 0 {
            return FoliageAttachment::new(branch_end_pos.above(), 0, false);
        }
        let chance = (branch_end_pos.y - log_pos.y).abs() as f32 / distance as f32;
        let grow_vertically = random.next_float() < chance;
        log_pos = log_pos.relative(if grow_vertically {
            vertical_direction
        } else {
            branch_direction
        });
        let axis = if grow_vertically { None } else { sideways_axis };
        place_log(region, random, log_pos, tree, sets, axis, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn place_trunk_upwards<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    origin: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    extra_branch_steps: &IntProvider,
    place_branch_per_log_probability: f32,
    extra_branch_length: &IntProvider,
    can_grow_through: &str,
) -> Vec<FoliageAttachment> {
    let mut attachments = Vec::new();
    let extra_tag = Some(can_grow_through);
    for height_pos in 0..tree_height {
        let current_height = origin.y + height_pos;
        let log_pos = Pos::new(origin.x, current_height, origin.z);
        if place_log(region, random, log_pos, tree, sets, None, extra_tag)
            && height_pos < tree_height - 1
            && random.next_float() < place_branch_per_log_probability
        {
            let branch_dir = Direction::random_horizontal(random);
            let branch_len = extra_branch_length.sample(random);
            let branch_pos = core::cmp::max(0, branch_len - extra_branch_length.sample(random) - 1);
            let branch_steps = extra_branch_steps.sample(random);
            place_upwards_branch(
                region,
                random,
                tree_height,
                tree,
                sets,
                &mut attachments,
                log_pos,
                current_height,
                branch_dir,
                branch_pos,
                branch_steps,
                extra_tag,
            );
        }
        if height_pos == tree_height - 1 {
            attachments.push(FoliageAttachment::new(
                Pos::new(origin.x, current_height + 1, origin.z),
                0,
                false,
            ));
        }
    }
    attachments
}

#[allow(clippy::too_many_arguments)]
fn place_upwards_branch<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    attachments: &mut Vec<FoliageAttachment>,
    log_pos: Pos,
    current_height: i32,
    branch_dir: Direction,
    branch_pos: i32,
    mut branch_steps: i32,
    extra_tag: Option<&str>,
) {
    let mut height_along_branch = current_height + branch_pos;
    let mut log_x = log_pos.x;
    let mut log_z = log_pos.z;
    let mut branch_placement_index = branch_pos;
    while branch_placement_index < tree_height && branch_steps > 0 {
        if branch_placement_index >= 1 {
            let placement_height = current_height + branch_placement_index;
            log_x += branch_dir.step_x();
            log_z += branch_dir.step_z();
            height_along_branch = placement_height;
            let pos = Pos::new(log_x, placement_height, log_z);
            if place_log(region, random, pos, tree, sets, None, extra_tag) {
                height_along_branch = placement_height + 1;
            }
            attachments.push(FoliageAttachment::new(pos, 0, false));
        }
        branch_placement_index += 1;
        branch_steps -= 1;
    }
    if height_along_branch - current_height > 1 {
        let foliage_pos = Pos::new(log_x, height_along_branch, log_z);
        attachments.push(FoliageAttachment::new(foliage_pos, 0, false));
        attachments.push(FoliageAttachment::new(
            foliage_pos.below().below(),
            0,
            false,
        ));
    }
}

// -- Foliage placers --------------------------------------------------------

fn foliage_set_contains(sets: &TreeSets, pos: Pos) -> bool {
    sets.foliage.contains(pos)
}

fn try_place_leaf<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) -> bool {
    let existing = region.get_block(pos.x, pos.y, pos.z);
    let is_persistent = blocks::property(existing, "persistent") == Some("true");
    if !is_persistent && tree_valid_pos(region, pos) {
        let mut state = tree.foliage_provider.get_state(region, random, pos);
        if blocks::property(state, "waterlogged").is_some() {
            let fluid = region.get_fluid(pos.x, pos.y, pos.z);
            let wl = fluid.is_water() && fluid.is_source();
            state = blocks::with_property(state, "waterlogged", if wl { "true" } else { "false" });
        }
        sets.foliage.insert(pos);
        region.set_block_pos_no_mark(pos, state);
        true
    } else {
        false
    }
}

fn foliage_should_skip_signed(
    placer: &FoliagePlacer,
    random: &mut dyn RandomSource,
    dx: i32,
    y: i32,
    dz: i32,
    current_radius: i32,
    double_trunk: bool,
) -> bool {
    if let FoliagePlacer::DarkOak { .. } = placer {
        let cond = y != 0
            || !double_trunk
            || (dx != -current_radius && dx < current_radius)
            || (dz != -current_radius && dz < current_radius);
        if !cond {
            return true;
        }
    }
    let (min_dx, min_dz) = if double_trunk {
        (dx.abs().min((dx - 1).abs()), dz.abs().min((dz - 1).abs()))
    } else {
        (dx.abs(), dz.abs())
    };
    foliage_should_skip(
        placer,
        random,
        min_dx,
        y,
        min_dz,
        current_radius,
        double_trunk,
    )
}

fn foliage_should_skip(
    placer: &FoliagePlacer,
    random: &mut dyn RandomSource,
    dx: i32,
    y: i32,
    dz: i32,
    current_radius: i32,
    double_trunk: bool,
) -> bool {
    match placer {
        FoliagePlacer::Acacia { .. } => {
            if y == 0 {
                (dx > 1 || dz > 1) && dx != 0 && dz != 0
            } else {
                dx == current_radius && dz == current_radius && current_radius > 0
            }
        }
        FoliagePlacer::Blob { .. } => {
            dx == current_radius
                && dz == current_radius
                && (random.next_int_bound(2) == 0 || y == 0)
        }
        FoliagePlacer::Bush { .. } => {
            dx == current_radius && dz == current_radius && random.next_int_bound(2) == 0
        }
        FoliagePlacer::Fancy { .. } => {
            let a = dx as f32 + 0.5f32;
            let b = dz as f32 + 0.5f32;
            a * a + b * b > (current_radius * current_radius) as f32
        }
        FoliagePlacer::Cherry {
            wide_bottom_layer_hole_chance,
            corner_hole_chance,
            ..
        } => {
            if y == -1
                && (dx == current_radius || dz == current_radius)
                && random.next_float() < *wide_bottom_layer_hole_chance
            {
                true
            } else {
                let corner = dx == current_radius && dz == current_radius;
                let wide_layer = current_radius > 2;
                if wide_layer {
                    corner
                        || (dx + dz > current_radius * 2 - 2
                            && random.next_float() < *corner_hole_chance)
                } else {
                    corner && random.next_float() < *corner_hole_chance
                }
            }
        }
        FoliagePlacer::DarkOak { .. } => {
            if y == -1 && !double_trunk {
                dx == current_radius && dz == current_radius
            } else if y == 1 {
                dx + dz > current_radius * 2 - 2
            } else {
                false
            }
        }
        FoliagePlacer::Jungle { .. } | FoliagePlacer::MegaPine { .. } => {
            dx + dz >= 7 || dx * dx + dz * dz > current_radius * current_radius
        }
        FoliagePlacer::Pine { .. } | FoliagePlacer::Spruce { .. } => {
            dx == current_radius && dz == current_radius && current_radius > 0
        }
        FoliagePlacer::RandomSpread { .. } => false,
        FoliagePlacer::Poplar { .. } => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn place_leaves_row<const N: usize>(
    placer: &FoliagePlacer,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    current_radius: i32,
    y: i32,
    double_trunk: bool,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) {
    let offset = if double_trunk { 1 } else { 0 };
    for dx in -current_radius..=current_radius + offset {
        for dz in -current_radius..=current_radius + offset {
            if !foliage_should_skip_signed(placer, random, dx, y, dz, current_radius, double_trunk)
            {
                let pos = origin.offset(dx, y, dz);
                try_place_leaf(region, random, pos, tree, sets);
            }
        }
    }
}

fn try_place_extension<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    chance: f32,
    log_pos: Pos,
    pos: Pos,
) -> bool {
    if pos.dist_manhattan(log_pos) >= 7 || random.next_float() > chance {
        false
    } else {
        try_place_leaf(region, random, pos, tree, sets)
    }
}

#[allow(clippy::too_many_arguments)]
fn place_leaves_row_with_hanging_leaves_below<const N: usize>(
    placer: &FoliagePlacer,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    origin: Pos,
    current_radius: i32,
    y: i32,
    double_trunk: bool,
    hanging_chance: f32,
    hanging_extension_chance: f32,
) {
    place_leaves_row(
        placer,
        region,
        random,
        origin,
        current_radius,
        y,
        double_trunk,
        tree,
        sets,
    );
    let offset = if double_trunk { 1 } else { 0 };
    let log_pos = origin.below();
    for along_edge in Direction::HORIZONTAL {
        let to_edge = along_edge.clockwise();
        let offset_to_edge = if matches!(to_edge, Direction::East | Direction::South) {
            current_radius + offset
        } else {
            current_radius
        };
        let mut pos = origin.offset(0, y - 1, 0);
        pos = rel_dir_n(pos, to_edge, offset_to_edge);
        pos = rel_dir_n(pos, along_edge, -current_radius);
        let mut offset_along_edge = -current_radius;
        while offset_along_edge < current_radius + offset {
            pos = pos.above();
            let leaves_above = foliage_set_contains(sets, pos);
            pos = pos.below();
            if leaves_above
                && try_place_extension(region, random, tree, sets, hanging_chance, log_pos, pos)
            {
                pos = pos.below();
                try_place_extension(
                    region,
                    random,
                    tree,
                    sets,
                    hanging_extension_chance,
                    log_pos,
                    pos,
                );
                pos = pos.above();
            }
            offset_along_edge += 1;
            pos = rel_dir_n(pos, along_edge, 1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn create_foliage<const N: usize>(
    placer: &FoliagePlacer,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree_height: i32,
    attachment: FoliageAttachment,
    foliage_height: i32,
    leaf_radius: i32,
    tree: &TreeConfig,
    sets: &mut TreeSets,
) {
    let offset = placer.offset_sample(random);
    let double_trunk = attachment.double_trunk();
    match placer {
        FoliagePlacer::Acacia { .. } => {
            let foliage_pos = attachment.pos.above_n(offset);
            let fh = foliage_height + attachment.foliage_height_offset;
            place_leaves_row(
                placer,
                region,
                random,
                foliage_pos,
                leaf_radius + attachment.radius_offset_xz,
                -1 - fh,
                double_trunk,
                tree,
                sets,
            );
            place_leaves_row(
                placer,
                region,
                random,
                foliage_pos,
                leaf_radius - 1,
                -fh,
                double_trunk,
                tree,
                sets,
            );
            place_leaves_row(
                placer,
                region,
                random,
                foliage_pos,
                leaf_radius + attachment.radius_offset_xz - 1,
                0,
                double_trunk,
                tree,
                sets,
            );
        }
        FoliagePlacer::Blob { .. } => {
            let fh = foliage_height + attachment.foliage_height_offset;
            let mut yo = offset;
            while yo >= offset - fh {
                let current_radius =
                    core::cmp::max(leaf_radius + attachment.radius_offset_xz - 1 - yo / 2, 0);
                place_leaves_row(
                    placer,
                    region,
                    random,
                    attachment.pos,
                    current_radius,
                    yo,
                    double_trunk,
                    tree,
                    sets,
                );
                yo -= 1;
            }
        }
        FoliagePlacer::Bush { .. } => {
            let fh = foliage_height + attachment.foliage_height_offset;
            let mut yo = offset;
            while yo >= offset - fh {
                let current_radius = leaf_radius + attachment.radius_offset_xz - 1 - yo;
                place_leaves_row(
                    placer,
                    region,
                    random,
                    attachment.pos,
                    current_radius,
                    yo,
                    double_trunk,
                    tree,
                    sets,
                );
                yo -= 1;
            }
        }
        FoliagePlacer::Fancy { .. } => {
            let mut yo = offset;
            while yo >= offset - foliage_height {
                let current_radius = leaf_radius
                    + if yo != offset && yo != offset - foliage_height {
                        1
                    } else {
                        0
                    };
                place_leaves_row(
                    placer,
                    region,
                    random,
                    attachment.pos,
                    current_radius,
                    yo,
                    double_trunk,
                    tree,
                    sets,
                );
                yo -= 1;
            }
        }
        FoliagePlacer::Cherry {
            hanging_leaves_chance,
            hanging_leaves_extension_chance,
            ..
        } => {
            let foliage_pos = attachment.pos.above_n(offset);
            let current_radius = leaf_radius + attachment.radius_offset_xz - 1;
            let fh = foliage_height + attachment.foliage_height_offset;
            place_leaves_row(
                placer,
                region,
                random,
                foliage_pos,
                current_radius - 2,
                fh - 3,
                double_trunk,
                tree,
                sets,
            );
            place_leaves_row(
                placer,
                region,
                random,
                foliage_pos,
                current_radius - 1,
                fh - 4,
                double_trunk,
                tree,
                sets,
            );
            let mut y = fh - 5;
            while y >= 0 {
                place_leaves_row(
                    placer,
                    region,
                    random,
                    foliage_pos,
                    current_radius,
                    y,
                    double_trunk,
                    tree,
                    sets,
                );
                y -= 1;
            }
            place_leaves_row_with_hanging_leaves_below(
                placer,
                region,
                random,
                tree,
                sets,
                foliage_pos,
                current_radius,
                -1,
                double_trunk,
                *hanging_leaves_chance,
                *hanging_leaves_extension_chance,
            );
            place_leaves_row_with_hanging_leaves_below(
                placer,
                region,
                random,
                tree,
                sets,
                foliage_pos,
                current_radius - 1,
                -2,
                double_trunk,
                *hanging_leaves_chance,
                *hanging_leaves_extension_chance,
            );
        }
        FoliagePlacer::DarkOak { .. } => {
            let pos = attachment.pos.above_n(offset);
            if double_trunk {
                place_leaves_row(
                    placer,
                    region,
                    random,
                    pos,
                    leaf_radius + 2,
                    -1,
                    double_trunk,
                    tree,
                    sets,
                );
                place_leaves_row(
                    placer,
                    region,
                    random,
                    pos,
                    leaf_radius + 3,
                    0,
                    double_trunk,
                    tree,
                    sets,
                );
                place_leaves_row(
                    placer,
                    region,
                    random,
                    pos,
                    leaf_radius + 2,
                    1,
                    double_trunk,
                    tree,
                    sets,
                );
                if random.next_bool() {
                    place_leaves_row(
                        placer,
                        region,
                        random,
                        pos,
                        leaf_radius,
                        2,
                        double_trunk,
                        tree,
                        sets,
                    );
                }
            } else {
                place_leaves_row(
                    placer,
                    region,
                    random,
                    pos,
                    leaf_radius + 2,
                    -1,
                    double_trunk,
                    tree,
                    sets,
                );
                place_leaves_row(
                    placer,
                    region,
                    random,
                    pos,
                    leaf_radius + 1,
                    0,
                    double_trunk,
                    tree,
                    sets,
                );
            }
        }
        FoliagePlacer::Jungle { .. } => {
            let leaf_height = (if double_trunk {
                foliage_height
            } else {
                1 + random.next_int_bound(2)
            }) + attachment.foliage_height_offset;
            let mut yo = offset;
            while yo >= offset - leaf_height {
                let current_radius = leaf_radius + attachment.radius_offset_xz + 1 - yo;
                place_leaves_row(
                    placer,
                    region,
                    random,
                    attachment.pos,
                    current_radius,
                    yo,
                    double_trunk,
                    tree,
                    sets,
                );
                yo -= 1;
            }
        }
        FoliagePlacer::MegaPine { .. } => {
            let foliage_pos = attachment.pos;
            let mut prev_radius = 0;
            let fh = foliage_height + attachment.foliage_height_offset;
            let mut yy = foliage_pos.y - fh + offset;
            while yy <= foliage_pos.y + offset {
                let yo = foliage_pos.y - yy;
                let smooth_radius = leaf_radius
                    + attachment.radius_offset_xz
                    + mth_floor_f32(yo as f32 / fh as f32 * 3.5f32);
                let jagged_radius = if yo > 0 && smooth_radius == prev_radius && (yy & 1) == 0 {
                    smooth_radius + 1
                } else {
                    smooth_radius
                };
                place_leaves_row(
                    placer,
                    region,
                    random,
                    Pos::new(foliage_pos.x, yy, foliage_pos.z),
                    jagged_radius,
                    0,
                    double_trunk,
                    tree,
                    sets,
                );
                prev_radius = smooth_radius;
                yy += 1;
            }
        }
        FoliagePlacer::Pine { .. } => {
            let mut current_radius = 0;
            let fh = foliage_height + attachment.foliage_height_offset;
            let mut yo = offset;
            while yo >= offset - fh {
                place_leaves_row(
                    placer,
                    region,
                    random,
                    attachment.pos,
                    current_radius,
                    yo,
                    double_trunk,
                    tree,
                    sets,
                );
                if current_radius >= 1 && yo == offset - fh + 1 {
                    current_radius -= 1;
                } else if current_radius < leaf_radius + attachment.radius_offset_xz {
                    current_radius += 1;
                }
                yo -= 1;
            }
        }
        FoliagePlacer::Poplar {
            side_hole_chance, ..
        } => {
            let foliage_pos = attachment.pos.above_n(offset);
            let current_radius = leaf_radius + attachment.radius_offset_xz - 1;
            let flip_rhombus = random.next_bool();
            let fh = foliage_height + attachment.foliage_height_offset;
            poplar_place_leaves_row(
                region,
                random,
                tree,
                sets,
                foliage_pos,
                current_radius - 2,
                fh - 1,
                double_trunk,
                fh,
                flip_rhombus,
                *side_hole_chance,
            );
            poplar_place_leaves_row(
                region,
                random,
                tree,
                sets,
                foliage_pos,
                current_radius - 1,
                fh - 2,
                double_trunk,
                fh,
                flip_rhombus,
                *side_hole_chance,
            );
            poplar_place_leaves_row(
                region,
                random,
                tree,
                sets,
                foliage_pos,
                current_radius - 1,
                fh - 3,
                double_trunk,
                fh,
                flip_rhombus,
                *side_hole_chance,
            );
            let mut y = fh - 4;
            while y >= 1 {
                poplar_place_leaves_row(
                    region,
                    random,
                    tree,
                    sets,
                    foliage_pos,
                    current_radius,
                    y,
                    double_trunk,
                    fh,
                    flip_rhombus,
                    *side_hole_chance,
                );
                y -= 1;
            }
            poplar_replace_leaves_with_log(
                region,
                random,
                tree,
                sets,
                foliage_pos,
                current_radius,
                fh - 4,
                double_trunk,
                fh,
                flip_rhombus,
            );
            poplar_place_leaves_row(
                region,
                random,
                tree,
                sets,
                foliage_pos,
                current_radius - 1,
                0,
                double_trunk,
                fh,
                flip_rhombus,
                *side_hole_chance,
            );
            poplar_place_leaves_row(
                region,
                random,
                tree,
                sets,
                foliage_pos,
                clamp_i32(current_radius - 2, 1, 2),
                -1,
                double_trunk,
                fh,
                flip_rhombus,
                *side_hole_chance,
            );
        }
        FoliagePlacer::RandomSpread {
            leaf_placement_attempts,
            ..
        } => {
            let origin = attachment.pos;
            for _ in 0..*leaf_placement_attempts {
                let dx = random.next_int_bound(leaf_radius) - random.next_int_bound(leaf_radius);
                let dy =
                    random.next_int_bound(foliage_height) - random.next_int_bound(foliage_height);
                let dz = random.next_int_bound(leaf_radius) - random.next_int_bound(leaf_radius);
                let pos = origin.offset(dx, dy, dz);
                try_place_leaf(region, random, pos, tree, sets);
            }
        }
        FoliagePlacer::Spruce { .. } => {
            let foliage_pos = attachment.pos;
            let mut current_radius = random.next_int_bound(2);
            let mut max_radius = 1;
            let mut min_radius = 0;
            let fh = foliage_height + attachment.foliage_height_offset;
            let mut yo = offset;
            while yo >= -fh {
                place_leaves_row(
                    placer,
                    region,
                    random,
                    foliage_pos,
                    current_radius,
                    yo,
                    double_trunk,
                    tree,
                    sets,
                );
                if current_radius >= max_radius {
                    current_radius = min_radius;
                    min_radius = 1;
                    max_radius =
                        core::cmp::min(max_radius + 1, leaf_radius + attachment.radius_offset_xz);
                } else {
                    current_radius += 1;
                }
                yo -= 1;
            }
        }
    }
    let _ = tree_height;
}

#[allow(clippy::too_many_arguments)]
fn poplar_place_leaves_row<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    origin: Pos,
    current_radius: i32,
    y: i32,
    double_trunk: bool,
    foliage_height: i32,
    flip_rhombus_shape: bool,
    side_hole_chance: f32,
) {
    let offset = if double_trunk { 1 } else { 0 };
    for dx in -current_radius..=current_radius + offset {
        for dz in -current_radius..=current_radius + offset {
            if !poplar_should_skip(
                random,
                dx,
                y,
                dz,
                current_radius,
                double_trunk,
                foliage_height,
                flip_rhombus_shape,
                side_hole_chance,
            ) {
                let pos = origin.offset(dx, y, dz);
                try_place_leaf(region, random, pos, tree, sets);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn poplar_should_skip(
    random: &mut dyn RandomSource,
    dx: i32,
    y: i32,
    dz: i32,
    current_radius: i32,
    double_trunk: bool,
    foliage_height: i32,
    flip_rhombus_shape: bool,
    side_hole_chance: f32,
) -> bool {
    let _ = double_trunk;
    let partial = poplar_row_partial(foliage_height, y);
    let corner_cut =
        poplar_corner_blocks_to_cut(dx, dz, current_radius, partial, flip_rhombus_shape);
    let abs_dx = dx.abs();
    let abs_dz = dz.abs();
    let is_rhombus_edge = abs_dx == current_radius || abs_dz == current_radius;
    if partial && is_rhombus_edge {
        return true;
    }
    let additional = if random.next_float() <= side_hole_chance {
        1
    } else {
        0
    };
    !(abs_dx + abs_dz <= current_radius * 2 - (corner_cut + additional))
}

fn poplar_row_partial(foliage_height: i32, y: i32) -> bool {
    foliage_height - 1 == y || foliage_height - 2 == y
}

fn poplar_corner_blocks_to_cut(
    dx: i32,
    dz: i32,
    current_radius: i32,
    partial: bool,
    flip: bool,
) -> i32 {
    let small_corner = if flip {
        (dx > 0 && dz > 0) || (dz < 0 && dx < 0)
    } else {
        (dx > 0 && dz < 0) || (dz > 0 && dx < 0)
    };
    if small_corner {
        current_radius - 1
    } else if partial {
        current_radius + 1
    } else {
        current_radius
    }
}

#[allow(clippy::too_many_arguments)]
fn poplar_replace_leaves_with_log<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    tree: &TreeConfig,
    sets: &mut TreeSets,
    origin: Pos,
    current_radius: i32,
    y: i32,
    double_trunk: bool,
    foliage_height: i32,
    flip_rhombus_shape: bool,
) {
    let offset = if double_trunk { 1 } else { 0 };
    for dx in -current_radius..=current_radius + offset {
        for dz in -current_radius..=current_radius + offset {
            let abs_dz = dz.abs();
            let abs_dx = dx.abs();
            let partial = poplar_row_partial(foliage_height, y);
            let corner =
                poplar_corner_blocks_to_cut(dx, dz, current_radius, partial, flip_rhombus_shape);
            if abs_dx + abs_dz <= current_radius * 2 - (corner + 2)
                && ((abs_dz == 0 && current_radius - abs_dx >= 4)
                    || (abs_dx == 0 && current_radius - abs_dz >= 4))
            {
                let pos = origin.offset(dx, y, dz);
                let existing = region.get_block(pos.x, pos.y, pos.z);
                let foliage_state = tree.foliage_provider.get_state(region, random, pos);
                if existing == foliage_state {
                    let axis = if abs_dz == 0 {
                        crate::math::Axis::X
                    } else {
                        crate::math::Axis::Z
                    };
                    let mut trunk_state = tree.trunk_provider.get_state(region, random, pos);
                    trunk_state = set_axis_if_present(trunk_state, axis);
                    sets.foliage.insert(pos);
                    region.set_block_pos_no_mark(pos, trunk_state);
                }
            }
        }
    }
}

// -- Root placers -----------------------------------------------------------

fn root_get_trunk_origin(
    root: &RootPlacerConfig,
    origin: Pos,
    random: &mut dyn RandomSource,
) -> Pos {
    match root {
        RootPlacerConfig::Mangrove { trunk_offset_y, .. } => {
            origin.above_n(trunk_offset_y.sample(random))
        }
    }
}

fn potentially_waterlogged<const N: usize>(region: &FeatureRegion<N>, pos: Pos, state: u16) -> u16 {
    if blocks::property(state, "waterlogged").is_some() {
        let water = region.get_fluid(pos.x, pos.y, pos.z).is_water();
        blocks::with_property(state, "waterlogged", if water { "true" } else { "false" })
    } else {
        state
    }
}

fn root_set<const N: usize>(
    region: &mut FeatureRegion<N>,
    sets: &mut TreeSets,
    pos: Pos,
    state: u16,
) {
    sets.roots.insert(pos);
    region.set_block_pos_no_mark(pos, state);
}

fn root_place_roots<const N: usize>(
    root: &RootPlacerConfig,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    trunk_origin: Pos,
    sets: &mut TreeSets,
) -> bool {
    match root {
        RootPlacerConfig::Mangrove {
            root_provider,
            above_root_placement,
            placement,
            ..
        } => {
            let mut root_positions = Vec::new();
            let mut column_pos = origin;
            while column_pos.y < trunk_origin.y {
                if !mangrove_can_place_root(region, column_pos, placement) {
                    return false;
                }
                column_pos.y += 1;
            }
            root_positions.push(trunk_origin.below());
            for dir in Direction::HORIZONTAL {
                let pos = trunk_origin.relative(dir);
                let mut positions_in_direction = Vec::new();
                if !mangrove_simulate_roots(
                    region,
                    random,
                    pos,
                    dir,
                    trunk_origin,
                    &mut positions_in_direction,
                    0,
                    placement,
                ) {
                    return false;
                }
                root_positions.extend(positions_in_direction);
                root_positions.push(trunk_origin.relative(dir));
            }
            for root_pos in root_positions {
                mangrove_place_root(
                    region,
                    random,
                    root_pos,
                    placement,
                    root_provider,
                    above_root_placement.as_ref(),
                    sets,
                );
            }
            true
        }
    }
}

fn mangrove_can_place_root<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    placement: &MangroveRootPlacement,
) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    tree_valid_pos(region, pos) || blocks::is_in_tag(state, &placement.can_grow_through)
}

#[allow(clippy::too_many_arguments)]
fn mangrove_simulate_roots<const N: usize>(
    region: &FeatureRegion<N>,
    random: &mut dyn RandomSource,
    root_pos: Pos,
    dir: Direction,
    root_origin: Pos,
    root_positions: &mut Vec<Pos>,
    layer: i32,
    placement: &MangroveRootPlacement,
) -> bool {
    let max_root_length = placement.max_root_length;
    if layer != max_root_length && (root_positions.len() as i32) <= max_root_length {
        let candidates =
            mangrove_potential_root_positions(root_pos, dir, random, root_origin, placement);
        for pos in candidates {
            if mangrove_can_place_root(region, pos, placement) {
                root_positions.push(pos);
                if !mangrove_simulate_roots(
                    region,
                    random,
                    pos,
                    dir,
                    root_origin,
                    root_positions,
                    layer + 1,
                    placement,
                ) {
                    return false;
                }
            }
        }
        true
    } else {
        false
    }
}

fn mangrove_potential_root_positions(
    pos: Pos,
    prev_dir: Direction,
    random: &mut dyn RandomSource,
    root_origin: Pos,
    placement: &MangroveRootPlacement,
) -> Vec<Pos> {
    let below = pos.below();
    let next_to = pos.relative(prev_dir);
    let width = pos.dist_manhattan(root_origin);
    let max_root_width = placement.max_root_width;
    let skew = placement.random_skew_chance;
    if width > max_root_width - 3 && width <= max_root_width {
        if random.next_float() < skew {
            vec![below, next_to.below()]
        } else {
            vec![below]
        }
    } else if width > max_root_width || random.next_float() < skew {
        vec![below]
    } else if random.next_bool() {
        vec![next_to]
    } else {
        vec![below]
    }
}

#[allow(clippy::too_many_arguments)]
fn mangrove_place_root<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    placement: &MangroveRootPlacement,
    root_provider: &StateProvider,
    above_root_placement: Option<&AboveRootPlacement>,
    sets: &mut TreeSets,
) {
    let existing = region.get_block(pos.x, pos.y, pos.z);
    let existing_name = blocks::block_name(existing);
    if placement.muddy_roots_in.iter().any(|n| n == existing_name) {
        let state = placement
            .muddy_roots_provider
            .get_state(region, random, pos);
        let state = potentially_waterlogged(region, pos, state);
        root_set(region, sets, pos, state);
    } else if mangrove_can_place_root(region, pos, placement) {
        let state = root_provider.get_state(region, random, pos);
        let state = potentially_waterlogged(region, pos, state);
        root_set(region, sets, pos, state);
        if let Some(above_placement) = above_root_placement {
            let above = pos.above();
            if random.next_float() < above_placement.above_root_placement_chance
                && region.is_empty_block(above.x, above.y, above.z)
            {
                let state = above_placement
                    .above_root_provider
                    .get_state(region, random, above);
                let state = potentially_waterlogged(region, above, state);
                root_set(region, sets, above, state);
            }
        }
    }
}

// -- Leaf distance update ---------------------------------------------------

fn leaf_optional_distance(state: u16) -> Option<i32> {
    if blocks::is_in_tag(state, "prevents_nearby_leaf_decay") {
        Some(0)
    } else {
        blocks::property(state, "distance").and_then(|v| v.parse::<i32>().ok())
    }
}

type LeafUpdate = (Vec<bool>, i32, i32, i32, usize, usize, usize);

fn update_leaves<const N: usize>(
    region: &mut FeatureRegion<N>,
    sets: &TreeSets,
) -> Option<LeafUpdate> {
    let root_list = sets.roots.iter_vec();
    let log_list = sets.trunks.iter_vec();
    let foliage_list = sets.foliage.iter_vec();
    let decor_list = sets.decorations.iter_vec();
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut min_z = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    let mut max_z = i32::MIN;
    for pos in root_list
        .iter()
        .chain(log_list.iter())
        .chain(foliage_list.iter())
        .chain(decor_list.iter())
    {
        min_x = min_x.min(pos.x);
        min_y = min_y.min(pos.y);
        min_z = min_z.min(pos.z);
        max_x = max_x.max(pos.x);
        max_y = max_y.max(pos.y);
        max_z = max_z.max(pos.z);
    }
    if min_x == i32::MAX {
        return None;
    }
    let sx = (max_x - min_x + 1) as usize;
    let sy = (max_y - min_y + 1) as usize;
    let sz = (max_z - min_z + 1) as usize;
    let mut shape = vec![false; sx * sy * sz];
    let idx = |p: Pos| -> usize {
        ((p.x - min_x) as usize) + sx * (((p.y - min_y) as usize) + sy * ((p.z - min_z) as usize))
    };
    for p in root_list.iter() {
        shape[idx(*p)] = true;
    }
    for p in log_list.iter() {
        shape[idx(*p)] = true;
    }
    for p in decor_list.iter() {
        shape[idx(*p)] = true;
    }
    let mut blocks_to_check: Vec<Pos> = log_list.clone();
    let mut next_blocks: Vec<Pos> = Vec::new();
    let mut distance = 0i32;
    while !blocks_to_check.is_empty() || !next_blocks.is_empty() {
        if blocks_to_check.is_empty() {
            blocks_to_check.append(&mut next_blocks);
            distance += 1;
        }
        let pos = blocks_to_check.pop().unwrap();
        let neighbor_distance = distance + 1;
        for dir in Direction::VALUES {
            let neighbor = pos.relative(dir);
            if neighbor.x < min_x
                || neighbor.x > max_x
                || neighbor.y < min_y
                || neighbor.y > max_y
                || neighbor.z < min_z
                || neighbor.z > max_z
            {
                continue;
            }
            let i = idx(neighbor);
            if !shape[i] {
                let state = region.get_block(neighbor.x, neighbor.y, neighbor.z);
                if let Some(existing) = leaf_optional_distance(state) {
                    if existing >= neighbor_distance {
                        let value = neighbor_distance.to_string();
                        let new_state = blocks::with_property(state, "distance", &value);
                        region.set_block_pos_no_mark(neighbor, new_state);
                        shape[i] = true;
                        if neighbor_distance + 1 < 7 {
                            next_blocks.push(neighbor);
                        }
                    }
                }
            }
        }
    }
    for p in foliage_list.iter() {
        let i = idx(*p);
        if !shape[i] {
            shape[i] = true;
        }
    }
    Some((shape, min_x, min_y, min_z, sx, sy, sz))
}

// -- Tree decorators --------------------------------------------------------

struct DecoCtx<'a, const N: usize> {
    region: &'a mut FeatureRegion<N>,
    random: &'a mut dyn RandomSource,
    logs: Vec<Pos>,
    leaves: Vec<Pos>,
    roots: Vec<Pos>,
    decorations: &'a mut JavaPosSet,
}

impl<'a, const N: usize> DecoCtx<'a, N> {
    fn is_air(&self, pos: Pos) -> bool {
        blocks::is_air(self.region.get_block(pos.x, pos.y, pos.z))
    }
    fn state(&self, pos: Pos) -> u16 {
        self.region.get_block(pos.x, pos.y, pos.z)
    }
    fn check_block(&self, pos: Pos, pred: impl Fn(u16) -> bool) -> bool {
        pred(self.state(pos))
    }
    fn is_replaceable(&self, pos: Pos) -> bool {
        blocks::can_be_replaced(self.state(pos))
    }
    fn is_water_or_water_nearby(&self, pos: Pos) -> bool {
        let is_water = |p: Pos| blocks::block_name(self.state(p)) == "water";
        is_water(pos)
            || is_water(pos.east())
            || is_water(pos.west())
            || is_water(pos.north())
            || is_water(pos.south())
    }
    fn set_block(&mut self, pos: Pos, state: u16) {
        self.decorations.insert(pos);
        self.region.set_block_pos_no_mark(pos, state);
    }
    fn place_vine(&mut self, pos: Pos, dir_prop: &str) {
        let state = blocks::with_property(blocks::default_state("vine"), dir_prop, "true");
        self.set_block(pos, state);
    }
    fn lowest_trunk_or_root(&self) -> Vec<Pos> {
        let mut out = Vec::new();
        if self.roots.is_empty() {
            out.extend_from_slice(&self.logs);
        } else if !self.logs.is_empty() && self.roots[0].y == self.logs[0].y {
            out.extend_from_slice(&self.logs);
            out.extend_from_slice(&self.roots);
        } else {
            out.extend_from_slice(&self.roots);
        }
        out
    }
}

fn decorated<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    decorator: &TreeDecorator,
    sets: &mut TreeSets,
    pale_patch: &mut dyn FnMut(&mut FeatureRegion<N>, &mut dyn RandomSource, Pos) -> bool,
) {
    let mut logs = sets.trunks.iter_vec();
    logs.sort_by_key(|p| p.y);
    let mut leaves = sets.foliage.iter_vec();
    leaves.sort_by_key(|p| p.y);
    let mut roots = sets.roots.iter_vec();
    roots.sort_by_key(|p| p.y);
    let mut ctx = DecoCtx {
        region,
        random,
        logs,
        leaves,
        roots,
        decorations: &mut sets.decorations,
    };
    match decorator {
        TreeDecorator::AlterGround { provider } => {
            let positions = ctx.lowest_trunk_or_root();
            if !positions.is_empty() {
                let min_y = positions[0].y;
                let min_positions: Vec<Pos> =
                    positions.iter().copied().filter(|p| p.y == min_y).collect();
                for pos in min_positions {
                    alter_place_circle(&mut ctx, provider, pos.west().north());
                    alter_place_circle(&mut ctx, provider, pos.east_n(2).north());
                    alter_place_circle(&mut ctx, provider, pos.west().south_n(2));
                    alter_place_circle(&mut ctx, provider, pos.east_n(2).south_n(2));
                    for _ in 0..5 {
                        let placement = ctx.random.next_int_bound(64);
                        let xx = placement % 8;
                        let zz = placement / 8;
                        if xx == 0 || xx == 7 || zz == 0 || zz == 7 {
                            alter_place_circle(&mut ctx, provider, pos.offset(-3 + xx, 0, -3 + zz));
                        }
                    }
                }
            }
        }
        TreeDecorator::AttachedToLeaves {
            probability,
            exclusion_radius_xz,
            exclusion_radius_y,
            block_provider,
            required_empty_blocks,
            directions,
        } => {
            let mut blacklist: alloc::collections::BTreeSet<Pos> =
                alloc::collections::BTreeSet::new();
            let mut leaf_copy = ctx.leaves.clone();
            shuffle(&mut leaf_copy, ctx.random);
            for leaf_pos in leaf_copy {
                let direction =
                    directions[ctx.random.next_int_bound(directions.len() as i32) as usize];
                let placement_pos = leaf_pos.relative(direction);
                if !blacklist.contains(&placement_pos)
                    && ctx.random.next_float() < *probability
                    && attached_has_required_empty(
                        &ctx,
                        leaf_pos,
                        direction,
                        *required_empty_blocks,
                    )
                {
                    let corner1 = placement_pos.offset(
                        -*exclusion_radius_xz,
                        -*exclusion_radius_y,
                        -*exclusion_radius_xz,
                    );
                    let corner2 = placement_pos.offset(
                        *exclusion_radius_xz,
                        *exclusion_radius_y,
                        *exclusion_radius_xz,
                    );
                    for z in corner1.z.min(corner2.z)..=corner1.z.max(corner2.z) {
                        for y in corner1.y.min(corner2.y)..=corner1.y.max(corner2.y) {
                            for x in corner1.x.min(corner2.x)..=corner1.x.max(corner2.x) {
                                blacklist.insert(Pos::new(x, y, z));
                            }
                        }
                    }
                    let state = block_provider.get_state(ctx.region, ctx.random, placement_pos);
                    ctx.set_block(placement_pos, state);
                }
            }
        }
        TreeDecorator::AttachedToLogs {
            probability,
            block_provider,
            directions,
        } => {
            let mut logs_copy = ctx.logs.clone();
            shuffle(&mut logs_copy, ctx.random);
            for logs_pos in logs_copy {
                let direction =
                    directions[ctx.random.next_int_bound(directions.len() as i32) as usize];
                let placement_pos = logs_pos.relative(direction);
                if ctx.random.next_float() <= *probability && ctx.is_air(placement_pos) {
                    let state = block_provider.get_state(ctx.region, ctx.random, placement_pos);
                    ctx.set_block(placement_pos, state);
                }
            }
        }
        TreeDecorator::Beehive { probability } => {
            if !ctx.logs.is_empty()
                && !matches!(
                    ctx.random.next_float().partial_cmp(probability),
                    Some(core::cmp::Ordering::Greater | core::cmp::Ordering::Equal)
                )
            {
                let hive_y = if !ctx.leaves.is_empty() {
                    core::cmp::max(ctx.leaves[0].y - 1, ctx.logs[0].y + 1)
                } else {
                    core::cmp::min(
                        ctx.logs[0].y + 1 + ctx.random.next_int_bound(3),
                        ctx.logs[ctx.logs.len() - 1].y,
                    )
                };
                let mut hive_placements = Vec::new();
                for pos in &ctx.logs {
                    if pos.y == hive_y {
                        for d in [Direction::East, Direction::South, Direction::West] {
                            hive_placements.push(pos.relative(d));
                        }
                    }
                }
                if !hive_placements.is_empty() {
                    shuffle(&mut hive_placements, ctx.random);
                    let mut hive_pos = None;
                    for pos in hive_placements {
                        if ctx.is_air(pos) && ctx.is_air(pos.south()) {
                            hive_pos = Some(pos);
                            break;
                        }
                    }
                    if let Some(pos) = hive_pos {
                        let mut state = blocks::default_state("bee_nest");
                        state = blocks::with_property(state, "facing", "south");
                        ctx.set_block(pos, state);
                        let num_bees = 2 + ctx.random.next_int_bound(2);
                        for _ in 0..num_bees {
                            ctx.random.next_int_bound(599);
                        }
                    }
                }
            }
        }
        TreeDecorator::Cocoa { probability } => {
            if !matches!(
                ctx.random.next_float().partial_cmp(probability),
                Some(core::cmp::Ordering::Greater | core::cmp::Ordering::Equal)
            ) && !ctx.logs.is_empty()
            {
                let tree_y = ctx.logs[0].y;
                let eligible: Vec<Pos> = ctx
                    .logs
                    .iter()
                    .copied()
                    .filter(|p| p.y - tree_y <= 2)
                    .collect();
                for pos in eligible {
                    for direction in Direction::HORIZONTAL {
                        if ctx.random.next_float() <= 0.25f32 {
                            let opposite = direction.opposite();
                            let cocoa_pos = pos.offset(opposite.step_x(), 0, opposite.step_z());
                            if ctx.is_air(cocoa_pos) {
                                let age = ctx.random.next_int_bound(3).to_string();
                                let mut state = blocks::default_state("cocoa");
                                state = blocks::with_property(state, "age", &age);
                                state = blocks::with_property(
                                    state,
                                    "facing",
                                    direction_name(direction),
                                );
                                ctx.set_block(cocoa_pos, state);
                            }
                        }
                    }
                }
            }
        }
        TreeDecorator::CreakingHeart { probability } => {
            if !ctx.logs.is_empty()
                && !matches!(
                    ctx.random.next_float().partial_cmp(probability),
                    Some(core::cmp::Ordering::Greater | core::cmp::Ordering::Equal)
                )
            {
                let mut placements = ctx.logs.clone();
                shuffle(&mut placements, ctx.random);
                let target = placements.into_iter().find(|pos| {
                    Direction::VALUES.iter().all(|dir| {
                        let s = ctx.state(pos.relative(*dir));
                        blocks::is_in_tag(s, "logs")
                    })
                });
                if let Some(pos) = target {
                    let mut state = blocks::default_state("creaking_heart");
                    state = blocks::with_property(state, "creaking_heart_state", "dormant");
                    state = blocks::with_property(state, "natural", "true");
                    ctx.set_block(pos, state);
                }
            }
        }
        TreeDecorator::LeaveVine { probability } => {
            let leaves = ctx.leaves.clone();
            for pos in leaves {
                if ctx.random.next_float() < *probability {
                    let west = pos.west();
                    if ctx.is_air(west) {
                        add_hanging_vine(&mut ctx, west, "east");
                    }
                }
                if ctx.random.next_float() < *probability {
                    let east = pos.east();
                    if ctx.is_air(east) {
                        add_hanging_vine(&mut ctx, east, "west");
                    }
                }
                if ctx.random.next_float() < *probability {
                    let north = pos.north();
                    if ctx.is_air(north) {
                        add_hanging_vine(&mut ctx, north, "south");
                    }
                }
                if ctx.random.next_float() < *probability {
                    let south = pos.south();
                    if ctx.is_air(south) {
                        add_hanging_vine(&mut ctx, south, "north");
                    }
                }
            }
        }
        TreeDecorator::PaleMoss {
            leaves_probability,
            trunk_probability,
            ground_probability,
        } => {
            let mut logs_copy = ctx.logs.clone();
            shuffle(&mut logs_copy, ctx.random);
            if !logs_copy.is_empty() {
                let mut origin = logs_copy[0];
                for p in logs_copy.iter().skip(1) {
                    if p.y < origin.y {
                        origin = *p;
                    }
                }
                if ctx.random.next_float() < *ground_probability {
                    pale_patch(ctx.region, ctx.random, origin.above());
                }
                for pos in ctx.logs.clone() {
                    if ctx.random.next_float() < *trunk_probability {
                        let down = pos.below();
                        if ctx.is_air(down) {
                            add_moss_hanger(&mut ctx, down);
                        }
                    }
                }
                for pos in ctx.leaves.clone() {
                    if ctx.random.next_float() < *leaves_probability {
                        let down = pos.below();
                        if ctx.is_air(down) {
                            add_moss_hanger(&mut ctx, down);
                        }
                    }
                }
            }
        }
        TreeDecorator::PlaceOnGround {
            tries,
            radius,
            height,
            block_state_provider,
        } => {
            let positions = ctx.lowest_trunk_or_root();
            if !positions.is_empty() {
                let origin = positions[0];
                let min_y = origin.y;
                let mut min_x = origin.x;
                let mut max_x = origin.x;
                let mut min_z = origin.z;
                let mut max_z = origin.z;
                for p in &positions {
                    if p.y == min_y {
                        min_x = min_x.min(p.x);
                        max_x = max_x.max(p.x);
                        min_z = min_z.min(p.z);
                        max_z = max_z.max(p.z);
                    }
                }
                let bb_min_x = min_x - *radius;
                let bb_max_x = max_x + *radius;
                let bb_min_y = min_y - *height;
                let bb_max_y = min_y + *height;
                let bb_min_z = min_z - *radius;
                let bb_max_z = max_z + *radius;
                for _ in 0..*tries {
                    let x = random_between_inclusive(ctx.random, bb_min_x, bb_max_x);
                    let y = random_between_inclusive(ctx.random, bb_min_y, bb_max_y);
                    let z = random_between_inclusive(ctx.random, bb_min_z, bb_max_z);
                    let pos = Pos::new(x, y, z);
                    let above_pos = pos.above();
                    let above_state = ctx.state(above_pos);
                    if (blocks::is_air(above_state) || blocks::block_name(above_state) == "vine")
                        && ctx.check_block(pos, blocks::is_solid_render)
                        && ctx.region.get_height(
                            HeightmapType::MotionBlockingNoLeaves,
                            pos.x,
                            pos.z,
                        ) <= above_pos.y
                    {
                        let state =
                            block_state_provider.get_state(ctx.region, ctx.random, above_pos);
                        ctx.set_block(above_pos, state);
                    }
                }
            }
        }
        TreeDecorator::ShelfMushroom { probability } => {
            if !matches!(
                ctx.random.next_float().partial_cmp(probability),
                Some(core::cmp::Ordering::Greater | core::cmp::Ordering::Equal)
            ) && !ctx.logs.is_empty()
            {
                let fallen = ctx.logs[0].y == ctx.logs[ctx.logs.len() - 1].y;
                if fallen {
                    shelf_on_fallen_log(&mut ctx);
                } else {
                    shelf_on_standing_tree(&mut ctx);
                }
            }
        }
        TreeDecorator::TrunkVine => {
            for pos in ctx.logs.clone() {
                if ctx.random.next_int_bound(3) > 0 {
                    let west = pos.west();
                    if ctx.is_air(west) {
                        ctx.place_vine(west, "east");
                    }
                }
                if ctx.random.next_int_bound(3) > 0 {
                    let east = pos.east();
                    if ctx.is_air(east) {
                        ctx.place_vine(east, "west");
                    }
                }
                if ctx.random.next_int_bound(3) > 0 {
                    let north = pos.north();
                    if ctx.is_air(north) {
                        ctx.place_vine(north, "south");
                    }
                }
                if ctx.random.next_int_bound(3) > 0 {
                    let south = pos.south();
                    if ctx.is_air(south) {
                        ctx.place_vine(south, "north");
                    }
                }
            }
        }
    }
}

fn direction_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn alter_place_circle<const N: usize>(
    ctx: &mut DecoCtx<'_, N>,
    provider: &StateProvider,
    pos: Pos,
) {
    for xx in -2i32..=2 {
        for zz in -2i32..=2 {
            if xx.abs() != 2 || zz.abs() != 2 {
                alter_place_block_at(ctx, provider, pos.offset(xx, 0, zz));
            }
        }
    }
}

fn alter_place_block_at<const N: usize>(
    ctx: &mut DecoCtx<'_, N>,
    provider: &StateProvider,
    pos: Pos,
) {
    let mut dy = 2;
    while dy >= -3 {
        let cursor = pos.above_n(dy);
        let replace_with = provider.get_optional_state(ctx.region, ctx.random, cursor);
        if let Some(state) = replace_with {
            ctx.set_block(cursor, state);
            break;
        }
        if !ctx.is_air(cursor) && dy < 0 {
            break;
        }
        dy -= 1;
    }
}

fn attached_has_required_empty<const N: usize>(
    ctx: &DecoCtx<'_, N>,
    leaf_pos: Pos,
    direction: Direction,
    required: i32,
) -> bool {
    for i in 1..=required {
        if !ctx.is_air(rel_dir_n(leaf_pos, direction, i)) {
            return false;
        }
    }
    true
}

fn add_hanging_vine<const N: usize>(ctx: &mut DecoCtx<'_, N>, pos: Pos, dir_prop: &str) {
    ctx.place_vine(pos, dir_prop);
    let mut max_dir = 4;
    let mut cursor = pos.below();
    while ctx.is_air(cursor) && max_dir > 0 {
        ctx.place_vine(cursor, dir_prop);
        cursor = cursor.below();
        max_dir -= 1;
    }
}

fn add_moss_hanger<const N: usize>(ctx: &mut DecoCtx<'_, N>, pos: Pos) {
    let mut cursor = pos;
    while ctx.is_air(cursor.below())
        && ctx.random.next_float().partial_cmp(&0.5f32) != Some(core::cmp::Ordering::Less)
    {
        let state =
            blocks::with_property(blocks::default_state("pale_hanging_moss"), "tip", "false");
        ctx.set_block(cursor, state);
        cursor = cursor.below();
    }
    let state = blocks::with_property(blocks::default_state("pale_hanging_moss"), "tip", "true");
    ctx.set_block(cursor, state);
}

fn shelf_on_standing_tree<const N: usize>(ctx: &mut DecoCtx<'_, N>) {
    let first = Direction::random_horizontal(ctx.random);
    let directions = [first, first.clockwise()];
    let tree_base_y = ctx.logs[0].y;
    let logs = ctx.logs.clone();
    for log_pos in logs {
        let dy = log_pos.y - tree_base_y;
        if (1..=4).contains(&dy) {
            for facing in directions {
                if ctx.random.next_float().partial_cmp(&0.25f32)
                    != Some(core::cmp::Ordering::Greater)
                    && shelf_try_place_standing(ctx, log_pos, facing)
                {
                    break;
                }
            }
        }
    }
}

fn shelf_on_fallen_log<const N: usize>(ctx: &mut DecoCtx<'_, N>) {
    let first = ctx.logs[0];
    let last = ctx.logs[ctx.logs.len() - 1];
    let log_axis_x = first.x != last.x;
    let directions = if log_axis_x {
        [Direction::North, Direction::South]
    } else {
        [Direction::East, Direction::West]
    };
    let logs = ctx.logs.clone();
    for log_pos in logs {
        for facing in directions {
            if ctx.random.next_float().partial_cmp(&0.25f32) != Some(core::cmp::Ordering::Greater) {
                shelf_try_place_fallen(ctx, log_pos, facing);
            }
        }
    }
}

fn shelf_mushroom_pos(log_pos: Pos, facing: Direction) -> Pos {
    log_pos.offset(facing.step_x(), 0, facing.step_z())
}

fn shelf_replaceable<const N: usize>(ctx: &DecoCtx<'_, N>, pos: Pos) -> bool {
    ctx.is_replaceable(pos) && !ctx.is_water_or_water_nearby(pos)
}

fn shelf_try_place_standing<const N: usize>(
    ctx: &mut DecoCtx<'_, N>,
    log_pos: Pos,
    facing: Direction,
) -> bool {
    let mushroom_pos = shelf_mushroom_pos(log_pos, facing);
    if !shelf_replaceable(ctx, mushroom_pos) {
        return false;
    }
    if shelf_has_mushroom(ctx, mushroom_pos.below()) {
        return false;
    }
    shelf_place(ctx, mushroom_pos, facing);
    true
}

fn shelf_try_place_fallen<const N: usize>(
    ctx: &mut DecoCtx<'_, N>,
    log_pos: Pos,
    facing: Direction,
) {
    let mushroom_pos = shelf_mushroom_pos(log_pos, facing);
    if shelf_replaceable(ctx, mushroom_pos)
        && !shelf_has_horizontal_adjacent(ctx, mushroom_pos)
        && !shelf_has_horizontal_adjacent(ctx, log_pos)
    {
        shelf_place(ctx, mushroom_pos, facing);
    }
}

fn shelf_place<const N: usize>(ctx: &mut DecoCtx<'_, N>, pos: Pos, facing: Direction) {
    let age = ctx.random.next_int_bound(2).to_string();
    let mut state = blocks::default_state("shelf_mushroom");
    state = blocks::with_property(state, "age", &age);
    state = blocks::with_property(state, "facing", direction_name(facing));
    ctx.set_block(pos, state);
}

fn shelf_has_mushroom<const N: usize>(ctx: &DecoCtx<'_, N>, pos: Pos) -> bool {
    blocks::block_name(ctx.state(pos)) == "shelf_mushroom"
}

fn shelf_has_horizontal_adjacent<const N: usize>(ctx: &DecoCtx<'_, N>, pos: Pos) -> bool {
    for dir in Direction::HORIZONTAL {
        if shelf_has_mushroom(ctx, pos.relative(dir)) {
            return true;
        }
    }
    false
}

impl TreeConfig {
    pub(crate) fn place<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        origin: Pos,
        pale_patch: &mut dyn FnMut(&mut FeatureRegion<N>, &mut dyn RandomSource, Pos) -> bool,
    ) -> bool {
        let mut sets = TreeSets::new();
        let tree_height = get_tree_height(&self.trunk_placer, random);
        let foliage_height = self.foliage_placer.foliage_height(random, tree_height);
        let trunk_height = tree_height - foliage_height;
        let leaf_radius = self.foliage_placer.foliage_radius(random, trunk_height);
        let trunk_origin = match &self.root_placer {
            Some(root) => root_get_trunk_origin(root, origin, random),
            None => origin,
        };
        let min_y = origin.y.min(trunk_origin.y);
        let max_y = origin.y.max(trunk_origin.y) + tree_height + 1;
        if min_y < region.min_y + 1 || max_y > region.min_y + region.height - 1 + 1 {
            return false;
        }
        let clipped_tree_height = get_max_free_tree_height(region, tree_height, trunk_origin, self);
        let min_clipped = self.minimum_size.min_clipped_height();
        if !(clipped_tree_height >= tree_height
            || min_clipped
                .map(|m| clipped_tree_height >= m)
                .unwrap_or(false))
        {
            return false;
        }
        if let Some(root) = &self.root_placer {
            if !root_place_roots(root, region, random, origin, trunk_origin, &mut sets) {
                return false;
            }
        }
        let attachments = place_trunk(
            &self.trunk_placer,
            region,
            random,
            clipped_tree_height,
            trunk_origin,
            self,
            &mut sets,
        );
        for attachment in attachments {
            create_foliage(
                &self.foliage_placer,
                region,
                random,
                clipped_tree_height,
                attachment,
                foliage_height,
                leaf_radius,
                self,
                &mut sets,
            );
        }
        if sets.trunks.is_empty() && sets.foliage.is_empty() {
            return false;
        }
        for decorator in &self.decorators {
            decorated(region, random, decorator, &mut sets, pale_patch);
        }
        if let Some((shape, min_x, min_y, min_z, sx, sy, sz)) = update_leaves(region, &sets) {
            crate::postprocess::update_tree_shape_at_edge(
                region, &shape, min_x, min_y, min_z, sx, sy, sz,
            );
        }
        true
    }
}

pub(crate) fn decorate_logs_set<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    logs: &JavaPosSet,
    decorators: &[TreeDecorator],
    pale_patch: &mut dyn FnMut(&mut FeatureRegion<N>, &mut dyn RandomSource, Pos) -> bool,
) {
    let mut sets = TreeSets {
        roots: JavaPosSet::new(),
        trunks: logs.clone(),
        foliage: JavaPosSet::new(),
        decorations: JavaPosSet::new(),
    };
    for decorator in decorators {
        decorated(region, random, decorator, &mut sets, pale_patch);
    }
}
