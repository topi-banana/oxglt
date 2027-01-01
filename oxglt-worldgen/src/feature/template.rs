//! Structure template NBT data, processors and placement for feature templates.

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::blocks::{self, Mirror, Rotation};
use crate::generated::template_data::{template_by_name, TemplateDef};
use crate::json::Json;
use crate::math::{get_seed, LegacyRandom, RandomSource};

use super::config::BlockSet;
use super::placement::{json_opt_f32, json_opt_str, RuleTest};
use super::region::{FeatureRegion, Pos};

#[derive(Clone)]
pub struct TemplateEntry {
    template: String,
    pub(crate) rotations: Vec<Rotation>,
}

impl TemplateEntry {
    pub(crate) fn parse(j: &Json) -> Self {
        let data = j.get("data");
        let id = j
            .get("id")
            .or_else(|| data.and_then(|d| d.get("id")))
            .and_then(|v| v.as_str())
            .unwrap_or("minecraft:desert_well/well");
        let rot_arr = j.get("rotations").and_then(|v| v.as_array()).or_else(|| {
            data.and_then(|d| d.get("rotations"))
                .and_then(|v| v.as_array())
        });
        let rotations = match rot_arr {
            Some(arr) if !arr.is_empty() => arr
                .iter()
                .filter_map(|v| v.as_str())
                .map(Rotation::from_name)
                .collect(),
            _ => Rotation::VALUES.to_vec(),
        };
        Self {
            template: id.strip_prefix("minecraft:").unwrap_or(id).to_string(),
            rotations,
        }
    }
}

#[derive(Clone)]
pub enum TemplateProcessor {
    NoOp,
    BlockRot {
        integrity: f32,
        rottable: Option<BlockSet>,
    },
    ProtectedBlocks(BlockSet),
    Rule(Vec<ProcessorRule>),
}

#[derive(Clone)]
pub struct ProcessorRule {
    input_predicate: RuleTest,
    location_predicate: RuleTest,
    output_state: u16,
}

impl TemplateProcessor {
    fn parse_list(j: &Json) -> Vec<TemplateProcessor> {
        let mut out = Vec::new();
        let list = j
            .get("processors")
            .and_then(|v| v.as_array())
            .or_else(|| j.as_array());
        if let Some(arr) = list {
            for p in arr {
                out.push(Self::parse_one(p));
            }
        }
        out
    }

    fn parse_named(name: &str) -> Vec<TemplateProcessor> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        let json = crate::generated::processor_data::processor_list_json(name)
            .unwrap_or_else(|| panic!("unknown processor list {name}"));
        let parsed = Json::parse(json).expect("processor list json");
        Self::parse_list(&parsed)
    }

    pub(crate) fn parse_holder(j: &Json) -> Vec<TemplateProcessor> {
        match j {
            Json::Str(s) => Self::parse_named(s),
            Json::Object(_) => Self::parse_list(j),
            _ => Vec::new(),
        }
    }

    fn parse_one(j: &Json) -> TemplateProcessor {
        let ty = json_opt_str(j, "processor_type")
            .or_else(|| json_opt_str(j, "type"))
            .unwrap_or("no_op");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "block_rot" => TemplateProcessor::BlockRot {
                integrity: json_opt_f32(j, "integrity", 1.0),
                rottable: j.get("rottable_blocks").map(BlockSet::parse),
            },
            "protected_blocks" => {
                TemplateProcessor::ProtectedBlocks(BlockSet::parse(j.get("value").expect("value")))
            }
            "rule" => {
                let mut rules = Vec::new();
                if let Some(arr) = j.get("rules").and_then(|v| v.as_array()) {
                    for r in arr {
                        rules.push(ProcessorRule {
                            input_predicate: RuleTest::parse(
                                r.get("input_predicate").expect("input_predicate"),
                            ),
                            location_predicate: RuleTest::parse(
                                r.get("location_predicate").expect("location_predicate"),
                            ),
                            output_state: match r.get("output_state").expect("output_state") {
                                Json::Str(s) => blocks::resolve_state_string(s),
                                other => blocks::resolve_state_json(other),
                            },
                        });
                    }
                }
                TemplateProcessor::Rule(rules)
            }
            _ => TemplateProcessor::NoOp,
        }
    }

    fn process<const N: usize>(
        &self,
        region: &FeatureRegion<N>,
        world_pos: Pos,
        state: u16,
        random: &mut dyn RandomSource,
    ) -> Option<u16> {
        match self {
            TemplateProcessor::NoOp => Some(state),
            TemplateProcessor::BlockRot {
                integrity,
                rottable,
            } => {
                if let Some(set) = rottable {
                    if !set.contains(state) {
                        return Some(state);
                    }
                }
                if random.next_float() > *integrity {
                    None
                } else {
                    Some(state)
                }
            }
            TemplateProcessor::ProtectedBlocks(set) => {
                let world_state = region.get_block(world_pos.x, world_pos.y, world_pos.z);
                if set.contains(world_state) {
                    None
                } else {
                    Some(state)
                }
            }
            TemplateProcessor::Rule(rules) => {
                let mut rule_random =
                    LegacyRandom::new(get_seed(world_pos.x, world_pos.y, world_pos.z));
                for rule in rules {
                    let world_state = region.get_block(world_pos.x, world_pos.y, world_pos.z);
                    if rule
                        .input_predicate
                        .test(state, world_pos, &mut rule_random)
                        && rule
                            .location_predicate
                            .test(world_state, world_pos, &mut rule_random)
                    {
                        return Some(rule.output_state);
                    }
                }
                Some(state)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct BoundingBox {
    pub(crate) min_x: i32,
    pub(crate) min_y: i32,
    pub(crate) min_z: i32,
    pub(crate) max_x: i32,
    pub(crate) max_y: i32,
    pub(crate) max_z: i32,
}

impl BoundingBox {
    fn from_corners(a: Pos, b: Pos) -> Self {
        Self {
            min_x: a.x.min(b.x),
            min_y: a.y.min(b.y),
            min_z: a.z.min(b.z),
            max_x: a.x.max(b.x),
            max_y: a.y.max(b.y),
            max_z: a.z.max(b.z),
        }
    }
    fn moved(self, x: i32, y: i32, z: i32) -> Self {
        Self {
            min_x: self.min_x + x,
            min_y: self.min_y + y,
            min_z: self.min_z + z,
            max_x: self.max_x + x,
            max_y: self.max_y + y,
            max_z: self.max_z + z,
        }
    }
    fn contains(&self, p: Pos) -> bool {
        p.x >= self.min_x
            && p.x <= self.max_x
            && p.y >= self.min_y
            && p.y <= self.max_y
            && p.z >= self.min_z
            && p.z <= self.max_z
    }
}

fn transform_pos(pos: Pos, mirror: Mirror, rotation: Rotation, pivot: Pos) -> Pos {
    let mut x = pos.x;
    let y = pos.y;
    let mut z = pos.z;
    match mirror {
        Mirror::LeftRight => z = -z,
        Mirror::FrontBack => x = -x,
        Mirror::None => {}
    }
    match rotation {
        Rotation::CounterClockwise90 => Pos::new(pivot.x - pivot.z + z, y, pivot.x + pivot.z - x),
        Rotation::Clockwise90 => Pos::new(pivot.x + pivot.z - z, y, pivot.z - pivot.x + x),
        Rotation::Clockwise180 => Pos::new(pivot.x + pivot.x - x, y, pivot.z + pivot.z - z),
        Rotation::None => Pos::new(x, y, z),
    }
}

pub(crate) fn get_zero_position_with_transform(
    zero: Pos,
    mirror: Mirror,
    rotation: Rotation,
    size_x: i32,
    size_z: i32,
) -> Pos {
    let size_x = size_x - 1;
    let size_z = size_z - 1;
    let mirror_delta_x = if mirror == Mirror::FrontBack {
        size_x
    } else {
        0
    };
    let mirror_delta_z = if mirror == Mirror::LeftRight {
        size_z
    } else {
        0
    };
    match rotation {
        Rotation::CounterClockwise90 => zero.offset(mirror_delta_z, 0, size_x - mirror_delta_x),
        Rotation::Clockwise90 => zero.offset(size_z - mirror_delta_z, 0, mirror_delta_x),
        Rotation::Clockwise180 => zero.offset(size_x - mirror_delta_x, 0, size_z - mirror_delta_z),
        Rotation::None => zero.offset(mirror_delta_x, 0, mirror_delta_z),
    }
}

pub(crate) struct PlaceSettings<'a> {
    mirror: Mirror,
    rotation: Rotation,
    pivot: Pos,
    pub(crate) bounding_box: Option<BoundingBox>,
    random: &'a mut dyn RandomSource,
    pub(crate) processors: Vec<TemplateProcessor>,
    apply_waterlogging: bool,
}

impl<'a> PlaceSettings<'a> {
    pub(crate) fn new(random: &'a mut dyn RandomSource, rotation: Rotation) -> Self {
        Self {
            mirror: Mirror::None,
            rotation,
            pivot: Pos::new(0, 0, 0),
            bounding_box: None,
            random,
            processors: Vec::new(),
            apply_waterlogging: true,
        }
    }
}

pub(crate) fn template_size_rotated(template: &TemplateDef, rotation: Rotation) -> [i32; 3] {
    let [sx, sy, sz] = template.size;
    match rotation {
        Rotation::Clockwise90 | Rotation::CounterClockwise90 => [sz, sy, sx],
        _ => [sx, sy, sz],
    }
}

pub(crate) fn template_bounding_box(
    template: &TemplateDef,
    position: Pos,
    rotation: Rotation,
    pivot: Pos,
    mirror: Mirror,
) -> BoundingBox {
    let delta = Pos::new(
        template.size[0] - 1,
        template.size[1] - 1,
        template.size[2] - 1,
    );
    let c1 = transform_pos(Pos::new(0, 0, 0), mirror, rotation, pivot);
    let c2 = transform_pos(delta, mirror, rotation, pivot);
    BoundingBox::from_corners(c1, c2).moved(position.x, position.y, position.z)
}

fn place_state<const N: usize>(
    region: &mut FeatureRegion<N>,
    pos: Pos,
    state: u16,
    apply_waterlogging: bool,
) {
    let previous_fluid = if apply_waterlogging {
        Some(region.get_fluid(pos.x, pos.y, pos.z))
    } else {
        None
    };
    let placed = region.set_block_pos_no_mark(pos, state);
    if !placed || !apply_waterlogging {
        return;
    }
    if blocks::fluid_state(state).is_source() {
        return;
    }
    if let Some(prev) = previous_fluid {
        if prev.is_water()
            && prev.is_source()
            && blocks::property(state, "waterlogged") == Some("false")
        {
            let new_state = blocks::with_property(state, "waterlogged", "true");
            region.set_block_pos_no_mark(pos, new_state);
        }
    }
}

pub(crate) fn lookup_template(entry: &TemplateEntry) -> Option<&'static TemplateDef> {
    template_by_name(&entry.template)
}

pub(crate) fn place_template_in_region<const N: usize>(
    template: &TemplateDef,
    position: Pos,
    region: &mut FeatureRegion<N>,
    settings: &mut PlaceSettings,
) -> bool {
    if template.blocks.is_empty() {
        return false;
    }
    // StructurePlaceSettings.getRandomPalette consumes nextInt(palette_count);
    // all feature templates have a single palette.
    let _palette = settings.random.next_int_bound(1);
    let mut processed_blocks: Vec<(Pos, u16)> = Vec::new();
    for b in template.blocks {
        let rel = Pos::new(b.x as i32, b.y as i32, b.z as i32);
        let world_pos = transform_pos(rel, settings.mirror, settings.rotation, settings.pivot)
            .offset(position.x, position.y, position.z);
        if let Some(bb) = settings.bounding_box {
            if !bb.contains(world_pos) {
                continue;
            }
        }
        let mut current = Some(b.state);
        for processor in &settings.processors {
            if let Some(st) = current {
                current = processor.process(region, world_pos, st, settings.random);
            }
        }
        if let Some(st) = current {
            processed_blocks.push((world_pos, st));
        }
    }
    for (world_pos, state) in processed_blocks {
        let state = blocks::transform_state(state, settings.mirror, settings.rotation);
        place_state(region, world_pos, state, settings.apply_waterlogging);
    }
    true
}
