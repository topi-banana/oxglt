//! Structure template loading, processors and placement.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks::{self, Mirror, Rotation};
use crate::feature::config::{BlockSet, BlockSetEntry};
use crate::feature::placement::IntProvider;
use crate::feature::placement::{json_opt_f32, json_opt_i32, json_opt_str, RuleTest};
use crate::feature::region::{FeatureRegion, HeightmapType, Pos};
use crate::json::Json;
use crate::math::{
    clamped_lerp_f32, get_seed, inverse_lerp_f32, Axis, Direction, LegacyRandom, RandomSource,
};

use super::bbox::BBox;

const TEMPLATE_BYTES: &[u8] = include_bytes!("../../data/structure_templates.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointType {
    Aligned,
    Rollable,
}

#[derive(Clone, Debug)]
pub enum TemplateInfo {
    Jigsaw {
        name: String,
        target: String,
        pool: String,
        final_state: u16,
        joint: JointType,
        placement_priority: i32,
        selection_priority: i32,
    },
    DataMarker {
        metadata: String,
    },
    NbtOnly,
}

#[derive(Clone, Copy, Debug)]
pub struct TemplateBlock {
    pos: Pos,
    state: u16,
    /// 0 = no NBT, otherwise 1-based index into `TemplateDef::infos`.
    info: u16,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct TemplatePalette {
    states: Vec<u16>,
    blocks: Vec<TemplateBlock>,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct TemplateDef {
    name: String,
    pub(crate) size: [i32; 3],
    palettes: Vec<TemplatePalette>,
    pub(crate) infos: Vec<TemplateInfo>,
}

#[allow(dead_code)]
impl TemplateDef {
    fn palette_blocks(&self, palette: usize) -> &[TemplateBlock] {
        &self.palettes[palette].blocks
    }

    pub(crate) fn jigsaws(&self, position: Pos, rotation: Rotation) -> Vec<JigsawBlockInfo> {
        if self.palettes.is_empty() {
            return Vec::new();
        }
        let settings = TemplatePlaceSettings::new(rotation);
        let palette = settings.random_palette(self, position);
        let blocks = self.palette_blocks(palette);
        let mut out = Vec::new();
        for b in blocks {
            if blocks::block_name(b.state) != "jigsaw" {
                continue;
            }
            let info = if b.info != 0 {
                self.infos.get((b.info - 1) as usize)
            } else {
                None
            };
            let TemplateInfo::Jigsaw {
                name,
                target,
                pool,
                joint,
                placement_priority,
                selection_priority,
                ..
            } = info.unwrap()
            else {
                continue;
            };
            let rel = transform_pos(b.pos, Mirror::None, rotation, Pos::new(0, 0, 0))
                .offset(position.x, position.y, position.z);
            let state = blocks::rotate_state(b.state, rotation);
            out.push(JigsawBlockInfo {
                pos: rel,
                state,
                joint: *joint,
                name: if name.is_empty() {
                    None
                } else {
                    Some(name.clone())
                },
                pool: pool.clone(),
                target: target.clone(),
                placement_priority: *placement_priority,
                selection_priority: *selection_priority,
            });
        }
        out
    }

    pub(crate) fn get_bounding_box(
        &self,
        position: Pos,
        rotation: Rotation,
        pivot: Pos,
        mirror: Mirror,
    ) -> BBox {
        let delta = Pos::new(self.size[0] - 1, self.size[1] - 1, self.size[2] - 1);
        let c1 = transform_pos(Pos::new(0, 0, 0), mirror, rotation, pivot);
        let c2 = transform_pos(delta, mirror, rotation, pivot);
        BBox::from_corners(c1, c2).moved(position.x, position.y, position.z)
    }

    pub(crate) fn filter_blocks(
        &self,
        settings: &TemplatePlaceSettings,
        position: Pos,
        block_name: &str,
    ) -> Vec<FilteredBlock> {
        if self.palettes.is_empty() {
            return Vec::new();
        }
        let pal = settings.random_palette(self, position);
        let mut out = Vec::new();
        for b in &self.palettes[pal].blocks {
            if blocks::block_name(b.state) != block_name {
                continue;
            }
            let rel = transform_pos(b.pos, settings.mirror, settings.rotation, settings.pivot);
            let wp = rel.offset(position.x, position.y, position.z);
            if settings
                .bounding_box
                .map(|bb| bb.is_inside_pos(wp))
                .unwrap_or(true)
            {
                out.push(FilteredBlock {
                    pos: wp,
                    state: blocks::rotate_state(b.state, settings.rotation),
                    info: b.info,
                });
            }
        }
        out
    }

    pub(crate) fn size_rotated(&self, rotation: Rotation) -> [i32; 3] {
        match rotation {
            Rotation::Clockwise90 | Rotation::CounterClockwise90 => {
                [self.size[2], self.size[1], self.size[0]]
            }
            _ => self.size,
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct FilteredBlock {
    pub(crate) pos: Pos,
    state: u16,
    pub(crate) info: u16,
}

#[derive(Clone, Debug)]
pub struct JigsawBlockInfo {
    pub(crate) pos: Pos,
    pub(crate) state: u16,
    pub(crate) joint: JointType,
    pub(crate) name: Option<String>,
    pub(crate) pool: String,
    pub(crate) target: String,
    pub(crate) placement_priority: i32,
    pub(crate) selection_priority: i32,
}

// ---------------------------------------------------------------------------
// Binary template store
// ---------------------------------------------------------------------------

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn take(&mut self, n: usize) -> &'a [u8] {
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        s
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        let b = self.take(2);
        u16::from_le_bytes([b[0], b[1]])
    }
    fn u32(&mut self) -> u32 {
        let b = self.take(4);
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }
    fn i16(&mut self) -> i16 {
        let b = self.take(2);
        i16::from_le_bytes([b[0], b[1]])
    }
    fn i32(&mut self) -> i32 {
        let b = self.take(4);
        i32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }
    fn string(&mut self) -> String {
        let len = self.u16() as usize;
        let s = self.take(len);
        core::str::from_utf8(s).unwrap_or("").to_string()
    }
    fn skip_string(&mut self) {
        let len = self.u16() as usize;
        self.pos += len;
    }
}

#[derive(Clone, Copy)]
struct TemplateOffset {
    offset: usize,
}

pub struct TemplateStore {
    index: BTreeMap<String, TemplateOffset>,
    cache: RefCell<BTreeMap<String, Rc<TemplateDef>>>,
}

impl TemplateStore {
    pub(crate) fn new() -> Self {
        let data = TEMPLATE_BYTES;
        let mut r = Reader::new(&data[8..]);
        let count = r.u32() as usize;
        let base = 8;
        let mut index = BTreeMap::new();
        for _ in 0..count {
            let start = base + r.pos;
            let name = r.string();
            let _ = (r.i32(), r.i32(), r.i32());
            let info_count = r.u16() as usize;
            for _ in 0..info_count {
                match r.u8() {
                    1 => {
                        r.skip_string();
                        r.skip_string();
                        r.skip_string();
                        let _ = (r.u16(), r.u8(), r.i32(), r.i32());
                    }
                    2 => r.skip_string(),
                    _ => {}
                }
            }
            let palettes = r.u16() as usize;
            for _ in 0..palettes {
                let state_count = r.u16() as usize;
                r.pos += state_count * 2;
                let block_count = r.u32() as usize;
                r.pos += block_count * 10;
            }
            index.insert(name, TemplateOffset { offset: start });
        }
        Self {
            index,
            cache: RefCell::new(BTreeMap::new()),
        }
    }

    fn get(&self, name: &str) -> Option<Rc<TemplateDef>> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if let Some(t) = self.cache.borrow().get(name) {
            return Some(t.clone());
        }
        let off = self.index.get(name)?;
        let def = Rc::new(parse_template(name, off.offset));
        self.cache
            .borrow_mut()
            .insert(name.to_string(), def.clone());
        Some(def)
    }

    pub(crate) fn get_or_empty(&self, name: &str) -> Rc<TemplateDef> {
        self.get(name).unwrap_or_else(|| {
            Rc::new(TemplateDef {
                name: name.to_string(),
                size: [0, 0, 0],
                palettes: Vec::new(),
                infos: Vec::new(),
            })
        })
    }
}

impl Default for TemplateStore {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_template(name: &str, offset: usize) -> TemplateDef {
    let mut r = Reader::new(&TEMPLATE_BYTES[offset..]);
    let _nm = r.string();
    let sx = r.i32();
    let sy = r.i32();
    let sz = r.i32();
    let info_count = r.u16() as usize;
    let mut infos = Vec::with_capacity(info_count);
    for _ in 0..info_count {
        match r.u8() {
            1 => {
                let jname = r.string();
                let target = r.string();
                let pool = r.string();
                let final_state = r.u16();
                let joint = if r.u8() == 1 {
                    JointType::Rollable
                } else {
                    JointType::Aligned
                };
                let placement_priority = r.i32();
                let selection_priority = r.i32();
                infos.push(TemplateInfo::Jigsaw {
                    name: jname,
                    target,
                    pool,
                    final_state,
                    joint,
                    placement_priority,
                    selection_priority,
                });
            }
            2 => infos.push(TemplateInfo::DataMarker {
                metadata: r.string(),
            }),
            _ => infos.push(TemplateInfo::NbtOnly),
        }
    }
    let palette_count = r.u16() as usize;
    let mut palettes = Vec::with_capacity(palette_count);
    for _ in 0..palette_count {
        let state_count = r.u16() as usize;
        let mut states = Vec::with_capacity(state_count);
        for _ in 0..state_count {
            states.push(r.u16());
        }
        let block_count = r.u32() as usize;
        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            let x = r.i16() as i32;
            let y = r.i16() as i32;
            let z = r.i16() as i32;
            let state = r.u16();
            let info = r.u16();
            blocks.push(TemplateBlock {
                pos: Pos::new(x, y, z),
                state,
                info,
            });
        }
        palettes.push(TemplatePalette { states, blocks });
    }
    TemplateDef {
        name: name.to_string(),
        size: [sx, sy, sz],
        palettes,
        infos,
    }
}

// ---------------------------------------------------------------------------
// Position transforms
// ---------------------------------------------------------------------------

pub(crate) fn transform_pos(pos: Pos, mirror: Mirror, rotation: Rotation, pivot: Pos) -> Pos {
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

// ---------------------------------------------------------------------------
// Structure processors
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum PosRuleTest {
    AlwaysTrue,
    AxisAlignedLinear {
        min_chance: f32,
        max_chance: f32,
        min_dist: i32,
        max_dist: i32,
        axis: Axis,
    },
    Linear {
        min_chance: f32,
        max_chance: f32,
        min_dist: i32,
        max_dist: i32,
    },
}

impl PosRuleTest {
    fn parse(j: &Json) -> Self {
        let ty = json_opt_str(j, "predicate_type")
            .or_else(|| json_opt_str(j, "type"))
            .unwrap_or("always_true");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "axis_aligned_linear_pos" => PosRuleTest::AxisAlignedLinear {
                min_chance: json_opt_f32(j, "min_chance", 0.0),
                max_chance: json_opt_f32(j, "max_chance", 0.0),
                min_dist: json_opt_i32(j, "min_dist").unwrap_or(0),
                max_dist: json_opt_i32(j, "max_dist").unwrap_or(0),
                axis: Axis::from_name(json_opt_str(j, "axis").unwrap_or("y")),
            },
            "linear_pos" => PosRuleTest::Linear {
                min_chance: json_opt_f32(j, "min_chance", 0.0),
                max_chance: json_opt_f32(j, "max_chance", 0.0),
                min_dist: json_opt_i32(j, "min_dist").unwrap_or(0),
                max_dist: json_opt_i32(j, "max_dist").unwrap_or(0),
            },
            _ => PosRuleTest::AlwaysTrue,
        }
    }

    fn test(
        &self,
        _in_template_pos: Pos,
        world_pos: Pos,
        world_reference: Pos,
        random: &mut dyn RandomSource,
    ) -> bool {
        match self {
            PosRuleTest::AlwaysTrue => true,
            PosRuleTest::AxisAlignedLinear {
                min_chance,
                max_chance,
                min_dist,
                max_dist,
                axis,
            } => {
                let direction = Direction::from_axis_and_sign(*axis, true);
                let xd = ((world_pos.x - world_reference.x) * direction.step_x()).abs() as f32;
                let yd = ((world_pos.y - world_reference.y) * direction.step_y()).abs() as f32;
                let zd = ((world_pos.z - world_reference.z) * direction.step_z()).abs() as f32;
                let dist = (xd + yd + zd) as i32;
                let rnd = random.next_float();
                rnd <= clamped_lerp_f32(
                    inverse_lerp_f32(dist as f32, *min_dist as f32, *max_dist as f32),
                    *min_chance,
                    *max_chance,
                )
            }
            PosRuleTest::Linear {
                min_chance,
                max_chance,
                min_dist,
                max_dist,
            } => {
                let dist = (world_pos.x - world_reference.x).abs()
                    + (world_pos.y - world_reference.y).abs()
                    + (world_pos.z - world_reference.z).abs();
                let rnd = random.next_float();
                rnd <= clamped_lerp_f32(
                    inverse_lerp_f32(dist as f32, *min_dist as f32, *max_dist as f32),
                    *min_chance,
                    *max_chance,
                )
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProcessorRule {
    pub(crate) input_predicate: RuleTest,
    pub(crate) location_predicate: RuleTest,
    pub(crate) position_predicate: PosRuleTest,
    pub(crate) output_state: u16,
}

#[derive(Clone, Debug)]
pub enum StructureProcessor {
    NoOp,
    BlockRot {
        integrity: f32,
        rottable: Option<BlockSet>,
    },
    ProtectedBlocks(BlockSet),
    Rule(Vec<ProcessorRule>),
    BlockIgnore(BlockSet),
    JigsawReplacement,
    Capped {
        delegate: Box<StructureProcessor>,
        limit: IntProvider,
    },
    Gravity {
        heightmap: HeightmapType,
        offset: i32,
    },
    LavaSubmerged,
    BlackstoneReplace,
    BlockAge {
        mossiness: f32,
    },
}

fn single_block_set(name: &str) -> BlockSet {
    let mut entries = Vec::new();
    if let Some(idx) = blocks::block_name_index(name) {
        entries.push(BlockSetEntry::Block(idx as u16));
    }
    BlockSet::Selectors(entries)
}

pub(crate) fn block_ignore_structure() -> StructureProcessor {
    StructureProcessor::BlockIgnore(single_block_set("structure_block"))
}

#[allow(dead_code)]
pub(crate) fn block_ignore_air() -> StructureProcessor {
    StructureProcessor::BlockIgnore(single_block_set("air"))
}

pub(crate) fn block_ignore_structure_and_air() -> StructureProcessor {
    let mut entries = Vec::new();
    if let Some(idx) = blocks::block_name_index("air") {
        entries.push(BlockSetEntry::Block(idx as u16));
    }
    if let Some(idx) = blocks::block_name_index("structure_block") {
        entries.push(BlockSetEntry::Block(idx as u16));
    }
    StructureProcessor::BlockIgnore(BlockSet::Selectors(entries))
}

#[allow(dead_code)]
impl StructureProcessor {
    pub(crate) fn parse_named(name: &str) -> Vec<StructureProcessor> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        let json = crate::generated::processor_data::processor_list_json(name)
            .unwrap_or_else(|| panic!("unknown processor list {name}"));
        let parsed = Json::parse(json).expect("processor list json");
        Self::parse_list(&parsed)
    }

    pub(crate) fn parse_holder(j: &Json) -> Vec<StructureProcessor> {
        match j {
            Json::Str(s) => Self::parse_named(s),
            Json::Object(_) => Self::parse_list(j),
            _ => Vec::new(),
        }
    }

    pub(crate) fn parse_list(j: &Json) -> Vec<StructureProcessor> {
        let mut out = Vec::new();
        if let Some(arr) = j
            .get("processors")
            .and_then(|v| v.as_array())
            .or_else(|| j.as_array())
        {
            for p in arr {
                out.push(Self::parse_one(p));
            }
        }
        out
    }

    fn parse_one(j: &Json) -> StructureProcessor {
        let ty = json_opt_str(j, "processor_type")
            .or_else(|| json_opt_str(j, "type"))
            .unwrap_or("no_op");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "no_op" => StructureProcessor::NoOp,
            "block_rot" => StructureProcessor::BlockRot {
                integrity: json_opt_f32(j, "integrity", 1.0),
                rottable: j.get("rottable_blocks").map(BlockSet::parse),
            },
            "protected_blocks" => {
                StructureProcessor::ProtectedBlocks(BlockSet::parse(j.get("value").expect("value")))
            }
            "block_ignore" => {
                StructureProcessor::BlockIgnore(BlockSet::parse(j.get("blocks").expect("blocks")))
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
                            position_predicate: r
                                .get("position_predicate")
                                .map(PosRuleTest::parse)
                                .unwrap_or(PosRuleTest::AlwaysTrue),
                            output_state: blocks::resolve_state_json(
                                r.get("output_state").expect("output_state"),
                            ),
                        });
                    }
                }
                StructureProcessor::Rule(rules)
            }
            "capped" => StructureProcessor::Capped {
                delegate: Box::new(Self::parse_one(j.get("delegate").expect("delegate"))),
                limit: IntProvider::parse(j.get("limit").expect("limit")),
            },
            "gravity" => StructureProcessor::Gravity {
                heightmap: HeightmapType::from_name(
                    json_opt_str(j, "heightmap").unwrap_or("WORLD_SURFACE_WG"),
                ),
                offset: json_opt_i32(j, "offset").unwrap_or(0),
            },
            "jigsaw_replacement" => StructureProcessor::JigsawReplacement,
            "lava_submerged_block" => StructureProcessor::LavaSubmerged,
            "blackstone_replace" => StructureProcessor::BlackstoneReplace,
            "block_age" => StructureProcessor::BlockAge {
                mossiness: json_opt_f32(j, "mossiness", 0.0),
            },
            _ => StructureProcessor::NoOp,
        }
    }

    fn evaluates_entire_piece_state(&self) -> bool {
        matches!(self, StructureProcessor::Capped { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiquidSettings {
    IgnoreWaterlogging,
    ApplyWaterlogging,
}

#[derive(Clone, Debug)]
pub struct TemplatePlaceSettings {
    pub(crate) mirror: Mirror,
    rotation: Rotation,
    pub(crate) pivot: Pos,
    pub(crate) bounding_box: Option<BBox>,
    pub(crate) processors: Vec<StructureProcessor>,
    pub(crate) liquid_settings: LiquidSettings,
    pub(crate) known_shape: bool,
}

impl TemplatePlaceSettings {
    pub(crate) fn new(rotation: Rotation) -> Self {
        Self {
            mirror: Mirror::None,
            rotation,
            pivot: Pos::new(0, 0, 0),
            bounding_box: None,
            processors: Vec::new(),
            liquid_settings: LiquidSettings::ApplyWaterlogging,
            known_shape: false,
        }
    }

    fn get_random(&self, pos: Pos) -> LegacyRandom {
        LegacyRandom::new(get_seed(pos.x, pos.y, pos.z))
    }

    fn random_palette(&self, template: &TemplateDef, pos: Pos) -> usize {
        let n = template.palettes.len() as i32;
        if n == 0 {
            return 0;
        }
        let mut r = self.get_random(pos);
        r.next_int_bound(n) as usize
    }

    fn should_apply_waterlogging(&self) -> bool {
        self.liquid_settings == LiquidSettings::ApplyWaterlogging
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct ProcessedBlock {
    pos: Pos,
    state: u16,
    info: u16,
    original_pos: Pos,
}

fn apply_single_processor<const N: usize>(
    template: &TemplateDef,
    processor: &StructureProcessor,
    region: &FeatureRegion<N>,
    position: Pos,
    reference_pos: Pos,
    original_pos: Pos,
    block: &mut ProcessedBlock,
) -> bool {
    match processor {
        StructureProcessor::NoOp | StructureProcessor::Capped { .. } => true,
        StructureProcessor::BlockRot {
            integrity,
            rottable,
        } => {
            let applies = rottable
                .as_ref()
                .map(|s| s.contains(block.state))
                .unwrap_or(true);
            if applies {
                let mut random = LegacyRandom::new(get_seed(block.pos.x, block.pos.y, block.pos.z));
                if !matches!(
                    random.next_float().partial_cmp(integrity),
                    Some(core::cmp::Ordering::Less | core::cmp::Ordering::Equal)
                ) {
                    return false;
                }
            }
            true
        }
        StructureProcessor::ProtectedBlocks(set) => {
            let ws = region.get_block(block.pos.x, block.pos.y, block.pos.z);
            !set.contains(ws)
        }
        StructureProcessor::Rule(rules) => {
            let mut random = LegacyRandom::new(get_seed(block.pos.x, block.pos.y, block.pos.z));
            let ws = region.get_block(block.pos.x, block.pos.y, block.pos.z);
            for rule in rules {
                if rule
                    .input_predicate
                    .test(block.state, block.pos, &mut random)
                    && rule.location_predicate.test(ws, block.pos, &mut random)
                    && rule.position_predicate.test(
                        original_pos,
                        block.pos,
                        reference_pos,
                        &mut random,
                    )
                {
                    block.state = rule.output_state;
                    break;
                }
            }
            let _ = (template, position);
            true
        }
        StructureProcessor::BlockIgnore(set) => !set.contains(block.state),
        StructureProcessor::JigsawReplacement => {
            if blocks::block_name(block.state) == "jigsaw" && block.info != 0 {
                if let Some(TemplateInfo::Jigsaw { final_state, .. }) =
                    template.infos.get((block.info - 1) as usize)
                {
                    if blocks::block_name(*final_state) == "structure_void" {
                        return false;
                    }
                    block.state = *final_state;
                    block.info = 0;
                }
            }
            true
        }
        StructureProcessor::Gravity { heightmap, offset } => {
            let height = region.get_height(*heightmap, block.pos.x, block.pos.z) + *offset;
            block.pos.y = height + original_pos.y;
            true
        }
        StructureProcessor::LavaSubmerged => {
            let ws = region.get_block(block.pos.x, block.pos.y, block.pos.z);
            if blocks::is_lava_at(ws) && !blocks::collision_shape_is_full_block(block.state) {
                block.state = blocks::default_state("lava");
            }
            true
        }
        StructureProcessor::BlockAge { mossiness } => {
            let name = blocks::block_name(block.state);
            let mut new_state: Option<u16> = None;
            if matches!(name, "stone_bricks" | "stone" | "chiseled_stone_bricks") {
                let mut r = LegacyRandom::new(get_seed(block.pos.x, block.pos.y, block.pos.z));
                if r.next_float() < 0.5 {
                    // Java eagerly creates both replacement arrays before picking one.
                    let make_stairs = |r: &mut LegacyRandom, stair_name: &str| -> u16 {
                        let dir = Direction::HORIZONTAL[r.next_int_bound(4) as usize];
                        let half = if r.next_int_bound(2) == 0 {
                            "top"
                        } else {
                            "bottom"
                        };
                        let st = blocks::default_state(stair_name);
                        let st = blocks::with_property(st, "facing", dir_name(dir));
                        blocks::with_property(st, "half", half)
                    };
                    let non_mossy_stairs = make_stairs(&mut r, "stone_brick_stairs");
                    let mossy_stairs = make_stairs(&mut r, "mossy_stone_brick_stairs");
                    let mossy = r.next_float() < *mossiness;
                    let pick = r.next_int_bound(2);
                    new_state = Some(if pick == 0 {
                        blocks::default_state(if mossy {
                            "mossy_stone_bricks"
                        } else {
                            "cracked_stone_bricks"
                        })
                    } else if mossy {
                        mossy_stairs
                    } else {
                        non_mossy_stairs
                    });
                }
            } else if blocks::is_in_tag(block.state, "stairs") {
                let mut r = LegacyRandom::new(get_seed(block.pos.x, block.pos.y, block.pos.z));
                if r.next_float() < 0.5 {
                    let mossy = r.next_float() < *mossiness;
                    let pick = r.next_int_bound(2);
                    if mossy {
                        new_state = Some(if pick == 0 {
                            copy_props(
                                block.state,
                                blocks::default_state("mossy_stone_brick_stairs"),
                            )
                        } else {
                            blocks::default_state("mossy_stone_brick_slab")
                        });
                    } else {
                        new_state = Some(if pick == 0 {
                            blocks::default_state("stone_slab")
                        } else {
                            blocks::default_state("stone_brick_slab")
                        });
                    }
                }
            } else if blocks::is_in_tag(block.state, "slabs") {
                let mut r = LegacyRandom::new(get_seed(block.pos.x, block.pos.y, block.pos.z));
                if r.next_float() < *mossiness {
                    new_state = Some(copy_props(
                        block.state,
                        blocks::default_state("mossy_stone_brick_slab"),
                    ));
                }
            } else if blocks::is_in_tag(block.state, "walls") {
                let mut r = LegacyRandom::new(get_seed(block.pos.x, block.pos.y, block.pos.z));
                if r.next_float() < *mossiness {
                    new_state = Some(copy_props(
                        block.state,
                        blocks::default_state("mossy_stone_brick_wall"),
                    ));
                }
            } else if name == "obsidian" {
                let mut r = LegacyRandom::new(get_seed(block.pos.x, block.pos.y, block.pos.z));
                if r.next_float() < 0.15 {
                    new_state = Some(blocks::default_state("crying_obsidian"));
                }
            }
            if let Some(st) = new_state {
                block.state = st;
            }
            true
        }
        StructureProcessor::BlackstoneReplace => {
            let name = blocks::block_name(block.state);
            let replacement = match name {
                "cobblestone" | "mossy_cobblestone" => Some(("blackstone", None)),
                "stone" => Some(("polished_blackstone", None)),
                "stone_bricks" | "mossy_stone_bricks" => Some(("polished_blackstone_bricks", None)),
                "cobblestone_stairs" | "mossy_cobblestone_stairs" => {
                    Some(("blackstone_stairs", Some("stairs")))
                }
                "stone_stairs" => Some(("polished_blackstone_stairs", Some("stairs"))),
                "stone_brick_stairs" | "mossy_stone_brick_stairs" => {
                    Some(("polished_blackstone_brick_stairs", Some("stairs")))
                }
                "cobblestone_slab" | "mossy_cobblestone_slab" => {
                    Some(("blackstone_slab", Some("slab")))
                }
                "smooth_stone_slab" | "stone_slab" => {
                    Some(("polished_blackstone_slab", Some("slab")))
                }
                "stone_brick_slab" | "mossy_stone_brick_slab" => {
                    Some(("polished_blackstone_brick_slab", Some("slab")))
                }
                "stone_brick_wall" | "mossy_stone_brick_wall" => {
                    Some(("polished_blackstone_brick_wall", None))
                }
                "cobblestone_wall" | "mossy_cobblestone_wall" => Some(("blackstone_wall", None)),
                "chiseled_stone_bricks" => Some(("chiseled_polished_blackstone", None)),
                "cracked_stone_bricks" => Some(("cracked_polished_blackstone_bricks", None)),
                "iron_bars" => Some(("iron_chain", None)),
                _ => None,
            };
            if let Some((new_name, kind)) = replacement {
                let mut st = blocks::default_state(new_name);
                if kind == Some("stairs") {
                    for prop in ["facing", "half"] {
                        if let Some(v) = blocks::property(block.state, prop) {
                            st = blocks::set_property_opt(st, prop, v);
                        }
                    }
                } else if kind == Some("slab") {
                    if let Some(v) = blocks::property(block.state, "type") {
                        st = blocks::set_property_opt(st, "type", v);
                    }
                }
                block.state = st;
            }
            true
        }
    }
}

fn shuffle_indices(indices: &mut [usize], random: &mut dyn RandomSource) {
    let mut i = indices.len();
    while i > 1 {
        let swap_to = random.next_int_bound(i as i32) as usize;
        indices.swap(i - 1, swap_to);
        i -= 1;
    }
}

fn process_block_infos<const N: usize>(
    template: &TemplateDef,
    region: &FeatureRegion<N>,
    position: Pos,
    reference_pos: Pos,
    settings: &TemplatePlaceSettings,
    palette_blocks: &[TemplateBlock],
    world_seed: i64,
) -> Vec<ProcessedBlock> {
    let mut process_only_in_chunk = true;
    for p in &settings.processors {
        if p.evaluates_entire_piece_state() {
            process_only_in_chunk = false;
            break;
        }
    }
    let mut original: Vec<ProcessedBlock> = Vec::new();
    let mut processed: Vec<ProcessedBlock> = Vec::new();
    for b in palette_blocks {
        let tp = transform_pos(b.pos, settings.mirror, settings.rotation, settings.pivot);
        let world_pos = tp.offset(position.x, position.y, position.z);
        if process_only_in_chunk
            && settings
                .bounding_box
                .map(|bb| !bb.is_inside_pos(world_pos))
                .unwrap_or(false)
        {
            continue;
        }
        let mut block = ProcessedBlock {
            pos: world_pos,
            state: b.state,
            info: b.info,
            original_pos: b.pos,
        };
        let mut alive = true;
        for processor in &settings.processors {
            if !apply_single_processor(
                template,
                processor,
                region,
                position,
                reference_pos,
                b.pos,
                &mut block,
            ) {
                alive = false;
                break;
            }
        }
        if alive {
            original.push(ProcessedBlock {
                pos: b.pos,
                state: b.state,
                info: b.info,
                original_pos: b.pos,
            });
            processed.push(block);
        }
    }
    for processor in &settings.processors {
        if let StructureProcessor::Capped { delegate, limit } = processor {
            if limit.max_inclusive() == 0 || processed.is_empty() {
                continue;
            }
            if original.len() != processed.len() {
                continue;
            }
            let mut factory_src = LegacyRandom::new(world_seed);
            let factory = factory_src.fork_positional();
            let mut random = factory.at(position.x, position.y, position.z);
            let max_to_replace = limit.sample(&mut random).min(processed.len() as i32);
            if max_to_replace < 1 {
                continue;
            }
            let mut indices: Vec<usize> = (0..processed.len()).collect();
            shuffle_indices(&mut indices, &mut random);
            let mut replaced = 0;
            for idx in indices {
                if replaced >= max_to_replace {
                    break;
                }
                let original_block = &original[idx];
                let mut current = processed[idx].clone();
                let before = current.clone();
                if apply_single_processor(
                    template,
                    delegate,
                    region,
                    position,
                    reference_pos,
                    original_block.pos,
                    &mut current,
                ) && !(current.pos == before.pos
                    && current.state == before.state
                    && current.info == before.info)
                {
                    replaced += 1;
                    processed[idx] = current;
                }
            }
        }
    }
    processed
}

fn apply_waterlogging<const N: usize>(
    region: &mut FeatureRegion<N>,
    pos: Pos,
    state: u16,
    previous_fluid: blocks::FluidState,
    locked: &mut Vec<Pos>,
    to_fill: &mut Vec<Pos>,
) -> u16 {
    if blocks::fluid_state(state).is_source() {
        locked.push(pos);
        return state;
    }
    if blocks::is_liquid_block_container(state) {
        let can = previous_fluid.kind == blocks::FluidKind::Water
            && previous_fluid.source
            && blocks::property(state, "waterlogged") == Some("false");
        let mut new_state = state;
        if can {
            new_state = blocks::with_property(state, "waterlogged", "true");
            region.set_block_with_flags(pos.x, pos.y, pos.z, new_state, 3);
        }
        if !previous_fluid.source {
            to_fill.push(pos);
        }
        return new_state;
    }
    state
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_in_world<const N: usize>(
    template: &TemplateDef,
    region: &mut FeatureRegion<N>,
    position: Pos,
    reference_pos: Pos,
    settings: &TemplatePlaceSettings,
    random: &mut dyn RandomSource,
    update_mode: u32,
    world_seed: i64,
) -> bool {
    if template.palettes.is_empty()
        || template.size[0] < 1
        || template.size[1] < 1
        || template.size[2] < 1
    {
        return false;
    }
    let palette_idx = settings.random_palette(template, position);
    let palette_blocks = template.palette_blocks(palette_idx);
    if palette_blocks.is_empty() {
        return false;
    }
    let processed = process_block_infos(
        template,
        region,
        position,
        reference_pos,
        settings,
        palette_blocks,
        world_seed,
    );
    let bbox = settings.bounding_box;
    let mut to_fill: Vec<Pos> = Vec::new();
    let mut locked: Vec<Pos> = Vec::new();
    let mut placed: Vec<Pos> = Vec::new();
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut min_z = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    let mut max_z = i32::MIN;
    for block in processed {
        if bbox.map(|bb| !bb.is_inside_pos(block.pos)).unwrap_or(false) {
            continue;
        }
        let previous_fluid = if settings.should_apply_waterlogging() {
            Some(region.get_fluid(block.pos.x, block.pos.y, block.pos.z))
        } else {
            None
        };
        let mut state = blocks::transform_state(block.state, settings.mirror, settings.rotation);
        if block.info != 0 {
            let barrier = blocks::default_state("barrier");
            region.set_block_with_flags(block.pos.x, block.pos.y, block.pos.z, barrier, 820);
        }
        if region.set_block_with_flags(block.pos.x, block.pos.y, block.pos.z, state, update_mode) {
            min_x = min_x.min(block.pos.x);
            min_y = min_y.min(block.pos.y);
            min_z = min_z.min(block.pos.z);
            max_x = max_x.max(block.pos.x);
            max_y = max_y.max(block.pos.y);
            max_z = max_z.max(block.pos.z);
            placed.push(block.pos);
            // Randomizable container loot table seed consumption.
            if block.info != 0 && is_randomizable_container_state(state) {
                random.next_long();
            }
            if let Some(prev) = previous_fluid {
                state =
                    apply_waterlogging(region, block.pos, state, prev, &mut locked, &mut to_fill);
            }
        }
    }
    // Iterative fluid placement into LiquidBlockContainer positions.
    let mut filled = true;
    while filled && !to_fill.is_empty() {
        filled = false;
        let mut i = 0;
        while i < to_fill.len() {
            let pos = to_fill[i];
            let mut to_place = region.get_fluid(pos.x, pos.y, pos.z);
            for dir in [
                Direction::Up,
                Direction::North,
                Direction::East,
                Direction::South,
                Direction::West,
            ] {
                if to_place.is_source() {
                    break;
                }
                let np = pos.relative(dir);
                let neighbor = region.get_fluid(np.x, np.y, np.z);
                if neighbor.is_source() && !locked.contains(&np) {
                    to_place = neighbor;
                }
            }
            if to_place.is_source() {
                let state = region.get_block(pos.x, pos.y, pos.z);
                if blocks::is_liquid_block_container(state) {
                    let can = to_place.kind == blocks::FluidKind::Water
                        && to_place.source
                        && blocks::property(state, "waterlogged") == Some("false");
                    if can {
                        region.set_block_with_flags(
                            pos.x,
                            pos.y,
                            pos.z,
                            blocks::with_property(state, "waterlogged", "true"),
                            3,
                        );
                        filled = true;
                        to_fill.remove(i);
                        continue;
                    }
                }
            }
            i += 1;
        }
    }
    if min_x <= max_x && !settings.known_shape {
        let sx = (max_x - min_x + 1) as usize;
        let sy = (max_y - min_y + 1) as usize;
        let sz = (max_z - min_z + 1) as usize;
        let mut shape = vec![false; sx * sy * sz];
        for p in &placed {
            let x = (p.x - min_x) as usize;
            let y = (p.y - min_y) as usize;
            let z = (p.z - min_z) as usize;
            shape[x + sx * (y + sy * z)] = true;
        }
        crate::postprocess::update_tree_shape_at_edge(
            region, &shape, min_x, min_y, min_z, sx, sy, sz,
        );
        for p in &placed {
            let state = region.get_block(p.x, p.y, p.z);
            let new_state =
                crate::postprocess::update_from_neighbour_shapes(region, state, p.x, p.y, p.z);
            if state != new_state {
                let flags = (update_mode & !1) | 16;
                region.set_block_with_flags(p.x, p.y, p.z, new_state, flags);
            }
        }
    }
    true
}

fn dir_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn copy_props(from: u16, mut to: u16) -> u16 {
    let from_def = blocks::state_def(from);
    let to_def = blocks::state_def(to);
    for prop in from_def.props {
        if let Some(v) = blocks::property(from, prop.name) {
            if blocks::property(to, prop.name).is_some() {
                to = blocks::set_property_opt(to, prop.name, v);
            }
        }
    }
    let _ = to_def;
    to
}

fn is_randomizable_container_state(state: u16) -> bool {
    matches!(
        blocks::block_name(state),
        "chest"
            | "trapped_chest"
            | "barrel"
            | "furnace"
            | "blast_furnace"
            | "smoker"
            | "dispenser"
            | "dropper"
            | "hopper"
            | "brewing_stand"
            | "shulker_box"
            | "white_shulker_box"
            | "orange_shulker_box"
            | "magenta_shulker_box"
            | "light_blue_shulker_box"
            | "yellow_shulker_box"
            | "lime_shulker_box"
            | "pink_shulker_box"
            | "gray_shulker_box"
            | "light_gray_shulker_box"
            | "cyan_shulker_box"
            | "purple_shulker_box"
            | "blue_shulker_box"
            | "brown_shulker_box"
            | "green_shulker_box"
            | "red_shulker_box"
            | "black_shulker_box"
            | "decorated_pot"
            | "chiseled_bookshelf"
            | "crafter"
            | "trial_spawner"
            | "vault"
    )
}
