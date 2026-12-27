//! Vanilla-compatible block model loading.
//!
//! Resource-pack model JSONs (`assets/minecraft/models/block/*.json`) are
//! parsed with parent inheritance and element faces. Blocks the pack does not
//! override fall back to built-in models mirroring the vanilla shapes and
//! texture names, so ordinary texture-only resource packs work out of the box.

use alloc::{
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

use oxglt_blocks::NoteBlockInstrument;
use oxglt_blocks::glass_pane::{GlassPaneState, glass_pane_state, is_glass_pane};
use oxglt_blocks::note_block::{
    NOTE_COUNT, is_note_block, note_block_instrument, note_block_note, note_block_powered,
    note_block_state,
};
use oxglt_blocks::piston::{
    HONEY, PistonType, SLIME, head_facing, head_short, head_type, is_moving_piston, is_piston_base,
    is_piston_head, is_sticky_piston, moving_facing, moving_type, piston_extended, piston_facing,
    piston_state,
};
use oxglt_blocks::redstone::{
    RedstoneSide,
    comparator::{
        ComparatorMode, comparator_facing, comparator_mode, comparator_powered, comparator_state,
        is_comparator,
    },
    observer::{is_observer, observer_facing, observer_powered, observer_state},
    redstone_block::{is_redstone_block, redstone_block_state},
    repeater::{
        is_repeater, repeater_delay, repeater_facing, repeater_locked, repeater_powered,
        repeater_state,
    },
    torch::{is_torch, torch_lit, torch_state},
    wall_torch::{is_wall_torch, wall_torch_facing, wall_torch_lit, wall_torch_state},
    wire::{WireState, is_wire},
};
use oxglt_blocks::tnt::{is_tnt, tnt_state, tnt_unstable};
use oxglt_util::{blockstate::BlockState, direction::Direction};
use serde_json::Value;

use crate::{
    blocks::{BRICKS, OAK_PLANKS, STONE, TINTED_GLASS, is_solid_state, solid_model_name},
    pack::ResourcePack,
};

use super::math::{ModelRotation, Vec3, direction_vec, rotate_x, rotate_y, rotate_z};

#[derive(Debug, Clone)]
pub struct RawElement {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub rotation: Option<ElementRotation>,
    pub shade: bool,
    pub faces: Vec<(Direction, RawFace)>,
}

#[derive(Debug, Clone)]
pub struct ElementRotation {
    pub origin: [f32; 3],
    pub axis: char,
    pub angle: f32,
}

#[derive(Debug, Clone)]
pub struct RawFace {
    pub uv: [f32; 4],
    pub texture: String,
    pub cullface: Option<Direction>,
    pub rotation: u16,
    pub tint_index: Option<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct RawModel {
    pub parent: Option<String>,
    pub textures: BTreeMap<String, String>,
    pub elements: Option<Vec<RawElement>>,
}

#[derive(Debug, Clone)]
pub struct LocalFace {
    /// Four corners in local block coordinates (0..1), ordered top-left,
    /// top-right, bottom-right, bottom-left as seen from the face normal.
    pub corners: [Vec3; 4],
    /// Texture coordinates in `0..1` texture space.
    pub uvs: [[f32; 2]; 4],
    pub normal: Vec3,
    pub texture: String,
    pub tint_index: Option<u8>,
    pub shade: bool,
    pub cullface: Option<Direction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateModel {
    pub model: String,
    pub rotation: ModelRotation,
}

// -- Blockstate files -------------------------------------------------------

const BLOCKSTATE_IDS: [&str; 20] = [
    "stone",
    "oak_planks",
    "bricks",
    "tinted_glass",
    "glass_pane",
    "redstone_torch",
    "redstone_wall_torch",
    "repeater",
    "comparator",
    "observer",
    "redstone_block",
    "redstone_wire",
    "piston",
    "sticky_piston",
    "piston_head",
    "moving_piston",
    "slime_block",
    "honey_block",
    "note_block",
    "tnt",
];

#[derive(Debug, Clone, Default)]
pub struct PackBlockstates {
    defs: BTreeMap<String, BlockstateDef>,
}

#[derive(Debug, Clone)]
enum BlockstateDef {
    Variants(BTreeMap<String, StateModel>),
    Multipart(Vec<MultipartPart>),
}

#[derive(Debug, Clone)]
struct MultipartPart {
    when: Option<Condition>,
    variants: Vec<StateModel>,
}

#[derive(Debug, Clone)]
enum Condition {
    Any(Vec<Condition>),
    All(Vec<(String, Vec<String>)>),
}

impl PackBlockstates {
    /// Loads blockstate JSONs for every block kind the demo renders.
    pub fn load(pack: &ResourcePack) -> Self {
        let mut defs = BTreeMap::new();
        for id in BLOCKSTATE_IDS {
            let path = format!("assets/minecraft/blockstates/{id}.json");
            let Some(text) = pack.read_text(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            if let Some(def) = parse_blockstate(&value) {
                defs.insert(id.to_string(), def);
            }
        }
        Self { defs }
    }

    fn resolve_variant(&self, state: BlockState) -> Option<StateModel> {
        let (block, props) = state_block_properties(state)?;
        let BlockstateDef::Variants(variants) = self.defs.get(block)? else {
            return None;
        };
        let key = canonical_variant_key(&props);
        variants.get(&key).cloned()
    }

    /// Resolves a state's model from the pack blockstate, falling back to the
    /// built-in vanilla-compatible mapping.
    pub fn resolve_state(&self, state: BlockState) -> Option<StateModel> {
        self.resolve_variant(state).or_else(|| state_model(state))
    }

    pub fn has_wire_multipart(&self) -> bool {
        matches!(
            self.defs.get("redstone_wire"),
            Some(BlockstateDef::Multipart(_))
        )
    }

    pub fn has_pane_multipart(&self) -> bool {
        matches!(
            self.defs.get("glass_pane"),
            Some(BlockstateDef::Multipart(_))
        )
    }

    /// All model names referenced by the pack's glass pane multipart.
    pub fn pane_model_names(&self) -> Vec<String> {
        let Some(BlockstateDef::Multipart(parts)) = self.defs.get("glass_pane") else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for part in parts {
            for variant in &part.variants {
                if !names.contains(&variant.model) {
                    names.push(variant.model.clone());
                }
            }
        }
        names
    }

    /// Resolves pack-defined glass pane models for a state: multipart parts
    /// when the pack uses `multipart`, or a single variant when it uses
    /// `variants`. Returns `None` when the pack has no pane blockstate.
    pub fn resolve_pane_models(&self, state: BlockState) -> Option<Vec<StateModel>> {
        match self.defs.get("glass_pane")? {
            BlockstateDef::Multipart(_) => {
                let pane = GlassPaneState::decode(state);
                Some(self.pane_shape_variants(
                    pane.north,
                    pane.east,
                    pane.south,
                    pane.west,
                    pane.waterlogged,
                ))
            }
            BlockstateDef::Variants(_) => self.resolve_variant(state).map(|model| vec![model]),
        }
    }

    /// Multipart variants selected for a glass pane state's connections.
    pub fn pane_shape_variants(
        &self,
        north: bool,
        east: bool,
        south: bool,
        west: bool,
        waterlogged: bool,
    ) -> Vec<StateModel> {
        let Some(BlockstateDef::Multipart(parts)) = self.defs.get("glass_pane") else {
            return Vec::new();
        };
        let props = BTreeMap::from([
            ("north", north.to_string()),
            ("east", east.to_string()),
            ("south", south.to_string()),
            ("west", west.to_string()),
            ("waterlogged", waterlogged.to_string()),
        ]);
        let mut out = Vec::new();
        for part in parts {
            let matches = part
                .when
                .as_ref()
                .is_none_or(|cond| condition_matches(cond, &props));
            if matches {
                out.extend(part.variants.iter().cloned());
            }
        }
        out
    }

    /// All model names referenced by the pack's redstone wire multipart.
    pub fn wire_model_names(&self) -> Vec<String> {
        let Some(BlockstateDef::Multipart(parts)) = self.defs.get("redstone_wire") else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for part in parts {
            for variant in &part.variants {
                if !names.contains(&variant.model) {
                    names.push(variant.model.clone());
                }
            }
        }
        names
    }

    /// Multipart variants selected for a wire side shape (no power overlay).
    pub fn wire_shape_variants(
        &self,
        north: &str,
        east: &str,
        south: &str,
        west: &str,
    ) -> Vec<StateModel> {
        let Some(BlockstateDef::Multipart(parts)) = self.defs.get("redstone_wire") else {
            return Vec::new();
        };
        let props = BTreeMap::from([
            ("north", north.to_string()),
            ("east", east.to_string()),
            ("south", south.to_string()),
            ("west", west.to_string()),
        ]);
        let mut out = Vec::new();
        for part in parts {
            if part.when.as_ref().is_some_and(condition_uses_only_power) {
                continue;
            }
            let matches = part
                .when
                .as_ref()
                .is_none_or(|cond| condition_matches(cond, &props));
            if matches {
                out.extend(part.variants.iter().cloned());
            }
        }
        out
    }

    /// Multipart variants selected for a wire power-level overlay.
    pub fn wire_power_variants(&self, power: u8) -> Vec<StateModel> {
        let Some(BlockstateDef::Multipart(parts)) = self.defs.get("redstone_wire") else {
            return Vec::new();
        };
        let props = BTreeMap::from([("power", power.to_string())]);
        let mut out = Vec::new();
        for part in parts {
            if !part.when.as_ref().is_some_and(condition_uses_only_power) {
                continue;
            }
            if part
                .when
                .as_ref()
                .is_some_and(|cond| condition_matches(cond, &props))
            {
                out.extend(part.variants.iter().cloned());
            }
        }
        out
    }
}

fn parse_blockstate(value: &Value) -> Option<BlockstateDef> {
    if let Some(variants) = value.get("variants").and_then(Value::as_object) {
        let mut map = BTreeMap::new();
        for (key, value) in variants {
            let Some(model) = parse_variant_value(value) else {
                continue;
            };
            map.insert(canonical_variant_key_str(key), model);
        }
        return Some(BlockstateDef::Variants(map));
    }
    if let Some(parts) = value.get("multipart").and_then(Value::as_array) {
        let mut out = Vec::new();
        for part in parts {
            let when = part.get("when").map(parse_condition);
            let Some(apply) = part.get("apply") else {
                continue;
            };
            let variants = parse_variants_value(apply);
            if variants.is_empty() {
                continue;
            }
            out.push(MultipartPart { when, variants });
        }
        return Some(BlockstateDef::Multipart(out));
    }
    None
}

fn parse_variant_value(value: &Value) -> Option<StateModel> {
    if let Some(array) = value.as_array() {
        return array.first().and_then(parse_variant_value);
    }
    let model = normalize_model_name(value.get("model")?.as_str()?);
    let x = value.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let y = value.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    // Minecraft blockstate X rotations use the opposite sign of our model
    // rotation convention (e.g. facing=up uses x=270 in vanilla JSON but is
    // represented as +90 here).
    let x = (360.0 - x) % 360.0;
    Some(StateModel {
        model,
        rotation: ModelRotation::new(x, y),
    })
}

fn parse_variants_value(value: &Value) -> Vec<StateModel> {
    if let Some(array) = value.as_array() {
        let mut out = Vec::new();
        for item in array {
            if let Some(model) = parse_variant_value(item) {
                out.push(model);
            }
        }
        out
    } else {
        parse_variant_value(value).into_iter().collect()
    }
}

fn parse_condition(value: &Value) -> Condition {
    let Some(map) = value.as_object() else {
        return Condition::All(Vec::new());
    };
    if let Some(alternatives) = map.get("OR").and_then(Value::as_array) {
        return Condition::Any(alternatives.iter().map(parse_condition).collect());
    }
    let mut props = Vec::new();
    for (key, value) in map {
        let allowed = match value {
            Value::String(s) => s.split('|').map(str::to_string).collect(),
            Value::Number(n) => vec![n.to_string()],
            Value::Bool(b) => vec![b.to_string()],
            _ => Vec::new(),
        };
        props.push((key.clone(), allowed));
    }
    Condition::All(props)
}

fn condition_matches(condition: &Condition, props: &BTreeMap<&str, String>) -> bool {
    match condition {
        Condition::Any(alts) => alts.iter().any(|alt| condition_matches(alt, props)),
        Condition::All(reqs) => reqs.iter().all(|(key, allowed)| {
            props
                .get(key.as_str())
                .is_some_and(|value| allowed.iter().any(|a| a == value))
        }),
    }
}

fn condition_uses_only_power(condition: &Condition) -> bool {
    match condition {
        Condition::Any(alts) => !alts.is_empty() && alts.iter().all(condition_uses_only_power),
        Condition::All(reqs) => !reqs.is_empty() && reqs.iter().all(|(key, _)| key == "power"),
    }
}

fn canonical_variant_key(pairs: &[(String, String)]) -> String {
    let mut pairs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    pairs.sort_by_key(|(k, _)| *k);
    pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn canonical_variant_key_str(key: &str) -> String {
    let mut pairs: Vec<(&str, &str)> = key
        .split(',')
        .filter_map(|part| part.trim().split_once('='))
        .collect();
    pairs.sort_by_key(|(k, _)| *k);
    pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn facing_name(direction: Direction) -> &'static str {
    match direction {
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
        Direction::Up => "up",
        Direction::Down => "down",
    }
}

fn wire_side_name(side: RedstoneSide) -> &'static str {
    match side {
        RedstoneSide::None => "none",
        RedstoneSide::Side => "side",
        RedstoneSide::Up => "up",
    }
}

fn piston_type_name(ty: PistonType) -> &'static str {
    match ty {
        PistonType::Default => "normal",
        PistonType::Sticky => "sticky",
    }
}

fn state_block_properties(state: BlockState) -> Option<(&'static str, Vec<(String, String)>)> {
    if is_solid_state(state) {
        return Some((solid_model_name(state), Vec::new()));
    }
    if is_redstone_block(state) {
        return Some(("redstone_block", Vec::new()));
    }
    if is_glass_pane(state) {
        let pane = GlassPaneState::decode(state);
        return Some((
            "glass_pane",
            vec![
                ("north".to_string(), pane.north.to_string()),
                ("east".to_string(), pane.east.to_string()),
                ("south".to_string(), pane.south.to_string()),
                ("west".to_string(), pane.west.to_string()),
                ("waterlogged".to_string(), pane.waterlogged.to_string()),
            ],
        ));
    }
    if is_torch(state) {
        return Some((
            "redstone_torch",
            vec![("lit".to_string(), torch_lit(state).to_string())],
        ));
    }
    if is_wall_torch(state) {
        return Some((
            "redstone_wall_torch",
            vec![
                (
                    "facing".to_string(),
                    facing_name(wall_torch_facing(state)).to_string(),
                ),
                ("lit".to_string(), wall_torch_lit(state).to_string()),
            ],
        ));
    }
    if is_repeater(state) {
        return Some((
            "repeater",
            vec![
                ("delay".to_string(), repeater_delay(state).to_string()),
                (
                    "facing".to_string(),
                    facing_name(repeater_facing(state)).to_string(),
                ),
                ("locked".to_string(), repeater_locked(state).to_string()),
                ("powered".to_string(), repeater_powered(state).to_string()),
            ],
        ));
    }
    if is_comparator(state) {
        let mode = match comparator_mode(state) {
            ComparatorMode::Compare => "compare",
            ComparatorMode::Subtract => "subtract",
        };
        return Some((
            "comparator",
            vec![
                (
                    "facing".to_string(),
                    facing_name(comparator_facing(state)).to_string(),
                ),
                ("mode".to_string(), mode.to_string()),
                ("powered".to_string(), comparator_powered(state).to_string()),
            ],
        ));
    }
    if is_observer(state) {
        return Some((
            "observer",
            vec![
                (
                    "facing".to_string(),
                    facing_name(observer_facing(state)).to_string(),
                ),
                ("powered".to_string(), observer_powered(state).to_string()),
            ],
        ));
    }
    if is_wire(state) {
        let wire = WireState::decode(state);
        return Some((
            "redstone_wire",
            vec![
                ("north".to_string(), wire_side_name(wire.north).to_string()),
                ("east".to_string(), wire_side_name(wire.east).to_string()),
                ("south".to_string(), wire_side_name(wire.south).to_string()),
                ("west".to_string(), wire_side_name(wire.west).to_string()),
                ("power".to_string(), wire.power.to_string()),
            ],
        ));
    }
    if is_piston_base(state) {
        return Some((
            if is_sticky_piston(state) {
                "sticky_piston"
            } else {
                "piston"
            },
            vec![
                (
                    "facing".to_string(),
                    facing_name(piston_facing(state)).to_string(),
                ),
                ("extended".to_string(), piston_extended(state).to_string()),
            ],
        ));
    }
    if is_piston_head(state) {
        return Some((
            "piston_head",
            vec![
                (
                    "facing".to_string(),
                    facing_name(head_facing(state)).to_string(),
                ),
                ("short".to_string(), head_short(state).to_string()),
                (
                    "type".to_string(),
                    piston_type_name(head_type(state)).to_string(),
                ),
            ],
        ));
    }
    if is_moving_piston(state) {
        return Some((
            "moving_piston",
            vec![
                (
                    "facing".to_string(),
                    facing_name(moving_facing(state)).to_string(),
                ),
                (
                    "type".to_string(),
                    piston_type_name(moving_type(state)).to_string(),
                ),
            ],
        ));
    }
    if state == SLIME {
        return Some(("slime_block", Vec::new()));
    }
    if state == HONEY {
        return Some(("honey_block", Vec::new()));
    }
    if is_note_block(state) {
        return Some((
            "note_block",
            vec![
                (
                    "instrument".to_string(),
                    note_block_instrument(state).serialized_name().to_string(),
                ),
                ("note".to_string(), note_block_note(state).to_string()),
                ("powered".to_string(), note_block_powered(state).to_string()),
            ],
        ));
    }
    if is_tnt(state) {
        return Some((
            "tnt",
            vec![("unstable".to_string(), tnt_unstable(state).to_string())],
        ));
    }
    None
}

/// Every non-wire block state the demo can render. Used to pre-bake each
/// resolved model (including pack blockstate models).
pub fn renderable_states() -> Vec<BlockState> {
    let mut states = vec![STONE, OAK_PLANKS, BRICKS, TINTED_GLASS];
    for waterlogged in [false, true] {
        for north in [false, true] {
            for east in [false, true] {
                for south in [false, true] {
                    for west in [false, true] {
                        states.push(glass_pane_state(north, east, south, west, waterlogged));
                    }
                }
            }
        }
    }
    for lit in [false, true] {
        states.push(torch_state(lit));
        for facing in Direction::HORIZONTAL {
            states.push(wall_torch_state(facing, lit));
        }
    }
    for facing in Direction::HORIZONTAL {
        for delay in 1..=4 {
            for locked in [false, true] {
                for powered in [false, true] {
                    states.push(repeater_state(facing, delay, locked, powered));
                }
            }
        }
        for mode in [ComparatorMode::Compare, ComparatorMode::Subtract] {
            for powered in [false, true] {
                states.push(comparator_state(facing, mode, powered, 0));
            }
        }
    }
    for facing in Direction::ALL {
        for powered in [false, true] {
            states.push(observer_state(facing, powered));
        }
        for sticky in [false, true] {
            for extended in [false, true] {
                states.push(piston_state(facing, extended, sticky));
            }
        }
        for ty in [PistonType::Default, PistonType::Sticky] {
            for short in [false, true] {
                states.push(oxglt_blocks::piston::head_state(facing, ty, short));
            }
            states.push(oxglt_blocks::piston::moving_state(facing, ty));
        }
    }
    states.push(SLIME);
    states.push(HONEY);
    for instrument in NoteBlockInstrument::ALL {
        for powered in [false, true] {
            for note in 0..NOTE_COUNT as u8 {
                states.push(note_block_state(instrument, powered, note));
            }
        }
    }
    states.push(tnt_state(false));
    states.push(tnt_state(true));
    states.push(redstone_block_state());
    states
}

// -- JSON model files -------------------------------------------------------

#[derive(Debug)]
struct JsonModel {
    parent: Option<String>,
    textures: BTreeMap<String, String>,
    elements: Option<Vec<JsonElement>>,
}

#[derive(Debug)]
struct JsonElement {
    from: [f32; 3],
    to: [f32; 3],
    rotation: Option<JsonRotation>,
    shade: bool,
    faces: BTreeMap<String, JsonFace>,
}

#[derive(Debug)]
struct JsonRotation {
    origin: [f32; 3],
    axis: String,
    angle: f32,
}

#[derive(Debug)]
struct JsonFace {
    uv: Option<[f32; 4]>,
    texture: String,
    cullface: Option<String>,
    rotation: Option<f32>,
    tintindex: Option<u8>,
}

fn direction_from_name(name: &str) -> Option<Direction> {
    match name {
        "down" => Some(Direction::Down),
        "up" => Some(Direction::Up),
        "north" => Some(Direction::North),
        "south" => Some(Direction::South),
        "west" => Some(Direction::West),
        "east" => Some(Direction::East),
        _ => None,
    }
}

fn value_f32(value: &Value, key: &str) -> Option<f32> {
    value.get(key)?.as_f64().map(|v| v as f32)
}

fn value_f32_array<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let arr = value.as_array()?;
    if arr.len() < N {
        return None;
    }
    let mut out = [0.0f32; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = arr[i].as_f64()? as f32;
    }
    Some(out)
}

fn value_string_map(value: Option<&Value>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(obj) = value.and_then(Value::as_object) {
        for (key, val) in obj {
            if let Some(text) = val.as_str() {
                out.insert(key.clone(), text.to_string());
            } else if let Some(text) = val.get("sprite").and_then(Value::as_str) {
                // 26.x sprite objects: {"sprite": "minecraft:block/...", "force_translucent": true}
                out.insert(key.clone(), text.to_string());
            }
        }
    }
    out
}

fn parse_json_model(value: &Value) -> Option<JsonModel> {
    let obj = value.as_object()?;
    let parent = obj
        .get("parent")
        .and_then(Value::as_str)
        .map(str::to_string);
    let textures = value_string_map(obj.get("textures"));
    let mut elements = Vec::new();
    if let Some(arr) = obj.get("elements").and_then(Value::as_array) {
        for elem in arr {
            let Some(from) = value_f32_array::<3>(elem.get("from")?) else {
                continue;
            };
            let Some(to) = value_f32_array::<3>(elem.get("to")?) else {
                continue;
            };
            let rotation = elem.get("rotation").and_then(|r| {
                Some(JsonRotation {
                    origin: value_f32_array::<3>(r.get("origin")?)?,
                    axis: r.get("axis")?.as_str()?.to_string(),
                    angle: value_f32(r, "angle").unwrap_or(0.0),
                })
            });
            let shade = elem.get("shade").and_then(Value::as_bool).unwrap_or(true);
            let mut faces = BTreeMap::new();
            if let Some(face_obj) = elem.get("faces").and_then(Value::as_object) {
                for (key, face) in face_obj {
                    let Some(texture) = face.get("texture").and_then(Value::as_str) else {
                        continue;
                    };
                    let uv = face
                        .get("uv")
                        .and_then(value_f32_array::<4>)
                        .unwrap_or([0.0, 0.0, 16.0, 16.0]);
                    faces.insert(
                        key.clone(),
                        JsonFace {
                            uv: Some(uv),
                            texture: texture.to_string(),
                            cullface: face
                                .get("cullface")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                            rotation: value_f32(face, "rotation"),
                            tintindex: face
                                .get("tintindex")
                                .and_then(Value::as_u64)
                                .map(|v| v as u8),
                        },
                    );
                }
            }
            elements.push(JsonElement {
                from,
                to,
                rotation,
                shade,
                faces,
            });
        }
    }
    Some(JsonModel {
        parent,
        textures,
        elements: if obj.contains_key("elements") {
            Some(elements)
        } else {
            None
        },
    })
}

fn json_to_raw(model: JsonModel) -> RawModel {
    let elements = model.elements.map(|elements| {
        elements
            .into_iter()
            .map(|e| {
                let mut faces: Vec<(Direction, RawFace)> = e
                    .faces
                    .into_iter()
                    .filter_map(|(key, face)| {
                        let dir = direction_from_name(&key)?;
                        Some((
                            dir,
                            RawFace {
                                uv: face.uv.unwrap_or([0.0, 0.0, 16.0, 16.0]),
                                texture: face.texture,
                                cullface: face.cullface.as_deref().and_then(direction_from_name),
                                rotation: ((((face.rotation.unwrap_or(0.0) as i32) % 360 + 360)
                                    % 360)
                                    / 90
                                    * 90) as u16,
                                tint_index: face.tintindex,
                            },
                        ))
                    })
                    .collect();
                faces.sort_by_key(|(d, _)| *d as u8);
                RawElement {
                    from: e.from,
                    to: e.to,
                    rotation: e.rotation.map(|r| ElementRotation {
                        origin: r.origin,
                        axis: r.axis.chars().next().unwrap_or('y'),
                        angle: r.angle,
                    }),
                    shade: e.shade,
                    faces,
                }
            })
            .collect()
    });
    RawModel {
        parent: model.parent,
        textures: model.textures,
        elements,
    }
}

// -- Built-in vanilla models ------------------------------------------------

fn rf(uv: [f32; 4], texture: &str, cullface: Option<Direction>) -> RawFace {
    RawFace {
        uv,
        texture: texture.to_string(),
        cullface,
        rotation: 0,
        tint_index: None,
    }
}

fn cube_all_elements() -> Vec<RawElement> {
    let mut faces = Vec::new();
    for dir in Direction::ALL {
        faces.push((dir, rf([0.0, 0.0, 16.0, 16.0], "#all", Some(dir))));
    }
    vec![RawElement {
        from: [0.0, 0.0, 0.0],
        to: [16.0, 16.0, 16.0],
        rotation: None,
        shade: true,
        faces,
    }]
}

fn cube_all_model(texture: &str) -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert("all".to_string(), texture.to_string());
    RawModel {
        parent: Some("block/cube_all".to_string()),
        textures,
        elements: None,
    }
}

fn observer_model(powered: bool) -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "top".to_string(),
        "minecraft:block/observer_top".to_string(),
    );
    textures.insert(
        "side".to_string(),
        "minecraft:block/observer_side".to_string(),
    );
    textures.insert(
        "front".to_string(),
        "minecraft:block/observer_front".to_string(),
    );
    textures.insert(
        "bottom".to_string(),
        if powered {
            "minecraft:block/observer_back_on".to_string()
        } else {
            "minecraft:block/observer_back".to_string()
        },
    );
    let mut faces = Vec::new();
    for dir in Direction::ALL {
        let (texture, uv) = match dir {
            Direction::Down => ("#top", [0.0, 0.0, 16.0, 16.0]),
            Direction::Up => ("#top", [0.0, 16.0, 16.0, 0.0]),
            Direction::North => ("#front", [0.0, 0.0, 16.0, 16.0]),
            Direction::South => ("#bottom", [0.0, 0.0, 16.0, 16.0]),
            Direction::West | Direction::East => ("#side", [0.0, 0.0, 16.0, 16.0]),
        };
        faces.push((dir, rf(uv, texture, Some(dir))));
    }
    faces.sort_by_key(|(d, _)| *d as u8);
    RawModel {
        parent: None,
        textures,
        elements: Some(vec![RawElement {
            from: [0.0, 0.0, 0.0],
            to: [16.0, 16.0, 16.0],
            rotation: None,
            shade: true,
            faces,
        }]),
    }
}

fn template_torch() -> RawModel {
    let faces1 = vec![
        (Direction::Down, rf([7.0, 13.0, 9.0, 15.0], "#torch", None)),
        (Direction::Up, rf([7.0, 6.0, 9.0, 8.0], "#torch", None)),
    ];
    let faces2 = vec![
        (Direction::West, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
        (Direction::East, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
    ];
    let faces3 = vec![
        (Direction::North, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
        (Direction::South, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
    ];
    RawModel {
        parent: None,
        textures: BTreeMap::new(),
        elements: Some(vec![
            RawElement {
                from: [7.0, 0.0, 7.0],
                to: [9.0, 10.0, 9.0],
                rotation: None,
                shade: false,
                faces: faces1,
            },
            RawElement {
                from: [7.0, 0.0, 0.0],
                to: [9.0, 16.0, 16.0],
                rotation: None,
                shade: false,
                faces: faces2,
            },
            RawElement {
                from: [0.0, 0.0, 7.0],
                to: [16.0, 16.0, 9.0],
                rotation: None,
                shade: false,
                faces: faces3,
            },
        ]),
    }
}

fn template_torch_wall() -> RawModel {
    let rot = Some(ElementRotation {
        origin: [0.0, 3.5, 8.0],
        axis: 'z',
        angle: -22.5,
    });
    let e1 = RawElement {
        from: [-1.0, 3.5, 7.0],
        to: [1.0, 13.5, 9.0],
        rotation: rot.clone(),
        shade: false,
        faces: vec![
            (Direction::Down, rf([7.0, 13.0, 9.0, 15.0], "#torch", None)),
            (Direction::Up, rf([7.0, 6.0, 9.0, 8.0], "#torch", None)),
        ],
    };
    let e2 = RawElement {
        from: [-1.0, 3.5, 0.0],
        to: [1.0, 19.5, 16.0],
        rotation: rot.clone(),
        shade: false,
        faces: vec![
            (Direction::West, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
            (Direction::East, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
        ],
    };
    let e3 = RawElement {
        from: [-8.0, 3.5, 7.0],
        to: [8.0, 19.5, 9.0],
        rotation: rot,
        shade: false,
        faces: vec![
            (Direction::North, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
            (Direction::South, rf([0.0, 0.0, 16.0, 16.0], "#torch", None)),
        ],
    };
    RawModel {
        parent: None,
        textures: BTreeMap::new(),
        elements: Some(vec![e1, e2, e3]),
    }
}

fn cube_element_faces(
    faces: &[Direction],
    texture: &str,
    uv_full: [f32; 4],
) -> Vec<(Direction, RawFace)> {
    faces
        .iter()
        .map(|&d| (d, rf(uv_full, texture, None)))
        .collect()
}

fn slab_element(top: &str) -> RawElement {
    let slab_faces = [
        (
            Direction::Down,
            rf([0.0, 0.0, 16.0, 16.0], "#slab", Some(Direction::Down)),
        ),
        (Direction::Up, rf([0.0, 0.0, 16.0, 16.0], top, None)),
        (
            Direction::North,
            rf([0.0, 14.0, 16.0, 16.0], "#slab", Some(Direction::North)),
        ),
        (
            Direction::South,
            rf([0.0, 14.0, 16.0, 16.0], "#slab", Some(Direction::South)),
        ),
        (
            Direction::West,
            rf([0.0, 14.0, 16.0, 16.0], "#slab", Some(Direction::West)),
        ),
        (
            Direction::East,
            rf([0.0, 14.0, 16.0, 16.0], "#slab", Some(Direction::East)),
        ),
    ];
    RawElement {
        from: [0.0, 0.0, 0.0],
        to: [16.0, 2.0, 16.0],
        rotation: None,
        shade: true,
        faces: slab_faces.to_vec(),
    }
}

fn torch_uv_faces(texture: &str, width: f32) -> Vec<(Direction, RawFace)> {
    let _ = width;
    vec![
        (Direction::Down, rf([7.0, 13.0, 9.0, 15.0], texture, None)),
        (Direction::Up, rf([7.0, 6.0, 9.0, 8.0], texture, None)),
        (Direction::North, rf([7.0, 6.0, 9.0, 11.0], texture, None)),
        (Direction::South, rf([7.0, 6.0, 9.0, 11.0], texture, None)),
        (Direction::West, rf([7.0, 6.0, 9.0, 11.0], texture, None)),
        (Direction::East, rf([7.0, 6.0, 9.0, 11.0], texture, None)),
    ]
}

fn repeater_model(delay: u8, powered: bool, locked: bool) -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "slab".to_string(),
        "minecraft:block/smooth_stone".to_string(),
    );
    textures.insert(
        "top".to_string(),
        if powered {
            "minecraft:block/repeater_on".to_string()
        } else {
            "minecraft:block/repeater".to_string()
        },
    );
    textures.insert(
        "unlit".to_string(),
        "minecraft:block/redstone_torch_off".to_string(),
    );
    textures.insert(
        "lit".to_string(),
        "minecraft:block/redstone_torch".to_string(),
    );
    textures.insert("lock".to_string(), "minecraft:block/bedrock".to_string());

    let mut elements = vec![slab_element("#top")];
    let d = delay.clamp(1, 4) as f32;
    let rear_z = 2.0 + (d - 1.0) * 2.0;
    let front_z = 6.0 + (d - 1.0) * 2.0;
    if locked {
        let lock = RawElement {
            from: [2.0, 2.0, 6.0],
            to: [14.0, 4.0, 8.0],
            rotation: None,
            shade: true,
            faces: cube_element_faces(
                &[
                    Direction::Down,
                    Direction::Up,
                    Direction::North,
                    Direction::South,
                    Direction::West,
                    Direction::East,
                ],
                "#lock",
                [2.0, 7.0, 14.0, 9.0],
            ),
        };
        elements.push(lock);
        let tex = if powered { "#lit" } else { "#unlit" };
        elements.push(RawElement {
            from: [7.0, 2.0, rear_z],
            to: [9.0, 7.0, rear_z + 2.0],
            rotation: None,
            shade: true,
            faces: torch_uv_faces(tex, 2.0),
        });
    } else {
        let tex = if powered { "#lit" } else { "#unlit" };
        let height = if powered { 8.0 } else { 7.0 };
        elements.push(RawElement {
            from: [7.0, 2.0, rear_z],
            to: [9.0, height, rear_z + 2.0],
            rotation: None,
            shade: true,
            faces: torch_uv_faces(tex, 2.0),
        });
        elements.push(RawElement {
            from: [7.0, 2.0, front_z],
            to: [9.0, height, front_z + 2.0],
            rotation: None,
            shade: true,
            faces: torch_uv_faces(tex, 2.0),
        });
    }
    RawModel {
        parent: None,
        textures,
        elements: Some(elements),
    }
}

fn comparator_model(subtract: bool, powered: bool) -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "slab".to_string(),
        "minecraft:block/smooth_stone".to_string(),
    );
    textures.insert(
        "top".to_string(),
        if powered {
            "minecraft:block/comparator_on".to_string()
        } else {
            "minecraft:block/comparator".to_string()
        },
    );
    textures.insert(
        "unlit".to_string(),
        "minecraft:block/redstone_torch_off".to_string(),
    );
    textures.insert(
        "lit".to_string(),
        "minecraft:block/redstone_torch".to_string(),
    );
    let mut elements = vec![slab_element("#top")];
    let side_tex = if powered { "#lit" } else { "#unlit" };
    elements.push(RawElement {
        from: [4.0, 2.0, 10.0],
        to: [6.0, 7.0, 13.0],
        rotation: None,
        shade: true,
        faces: torch_uv_faces(side_tex, 2.0),
    });
    elements.push(RawElement {
        from: [10.0, 2.0, 10.0],
        to: [12.0, 7.0, 13.0],
        rotation: None,
        shade: true,
        faces: torch_uv_faces(side_tex, 2.0),
    });
    if subtract {
        elements.push(RawElement {
            from: [7.0, 2.0, 1.0],
            to: [9.0, 6.0, 5.0],
            rotation: None,
            shade: true,
            faces: torch_uv_faces("#lit", 2.0),
        });
    } else {
        elements.push(RawElement {
            from: [7.0, 2.0, 2.0],
            to: [9.0, 4.0, 4.0],
            rotation: None,
            shade: true,
            faces: torch_uv_faces("#unlit", 2.0),
        });
    }
    RawModel {
        parent: None,
        textures,
        elements: Some(elements),
    }
}

/// Vanilla rotates the piston side texture so it stays upright on each face
/// of the cube (see `template_piston` and `template_piston_head`).
fn piston_side_rotation(dir: Direction) -> u16 {
    match dir {
        Direction::Down => 180,
        Direction::East => 90,
        Direction::West => 270,
        Direction::Up | Direction::North | Direction::South => 0,
    }
}

fn piston_base_model(sticky: bool, extended: bool) -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "platform".to_string(),
        if sticky {
            "minecraft:block/piston_top_sticky".to_string()
        } else {
            "minecraft:block/piston_top".to_string()
        },
    );
    textures.insert(
        "side".to_string(),
        "minecraft:block/piston_side".to_string(),
    );
    textures.insert(
        "bottom".to_string(),
        "minecraft:block/piston_bottom".to_string(),
    );
    textures.insert(
        "inner".to_string(),
        "minecraft:block/piston_inner".to_string(),
    );

    let mut elements = Vec::new();
    if extended {
        // The base body retracts 4 px to make room for the extended arm.
        let mut body_faces = Vec::new();
        for dir in Direction::ALL {
            let (texture, uv, cullface) = match dir {
                Direction::North => ("#inner", [0.0, 0.0, 16.0, 16.0], None),
                Direction::South => ("#bottom", [0.0, 0.0, 16.0, 16.0], Some(dir)),
                _ => ("#side", [0.0, 4.0, 16.0, 16.0], Some(dir)),
            };
            let mut face = rf(uv, texture, cullface);
            face.rotation = piston_side_rotation(dir);
            body_faces.push((dir, face));
        }
        body_faces.sort_by_key(|(d, _)| *d as u8);
        elements.push(RawElement {
            from: [0.0, 0.0, 4.0],
            to: [16.0, 16.0, 16.0],
            rotation: None,
            shade: true,
            faces: body_faces,
        });
    } else {
        let mut faces = Vec::new();
        for dir in Direction::ALL {
            let (texture, cullface) = match dir {
                Direction::North => ("#platform", Some(dir)),
                Direction::South => ("#bottom", Some(dir)),
                _ => ("#side", Some(dir)),
            };
            let mut face = rf([0.0, 0.0, 16.0, 16.0], texture, cullface);
            face.rotation = piston_side_rotation(dir);
            faces.push((dir, face));
        }
        faces.sort_by_key(|(d, _)| *d as u8);
        elements.push(RawElement {
            from: [0.0, 0.0, 0.0],
            to: [16.0, 16.0, 16.0],
            rotation: None,
            shade: true,
            faces,
        });
    }
    RawModel {
        parent: None,
        textures,
        elements: Some(elements),
    }
}

fn piston_head_model(sticky: bool, short: bool) -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "platform".to_string(),
        if sticky {
            "minecraft:block/piston_top_sticky".to_string()
        } else {
            "minecraft:block/piston_top".to_string()
        },
    );
    textures.insert(
        "side".to_string(),
        "minecraft:block/piston_side".to_string(),
    );
    textures.insert(
        "unsticky".to_string(),
        "minecraft:block/piston_top".to_string(),
    );

    let mut plate_faces = Vec::new();
    for dir in Direction::ALL {
        let (texture, uv, cullface) = match dir {
            Direction::North => ("#platform", [0.0, 0.0, 16.0, 16.0], Some(dir)),
            Direction::South => ("#unsticky", [0.0, 0.0, 16.0, 16.0], None),
            _ => ("#side", [0.0, 0.0, 16.0, 4.0], Some(dir)),
        };
        let mut face = rf(uv, texture, cullface);
        face.rotation = piston_side_rotation(dir);
        plate_faces.push((dir, face));
    }
    plate_faces.sort_by_key(|(d, _)| *d as u8);
    let plate = RawElement {
        from: [0.0, 0.0, 0.0],
        to: [16.0, 16.0, 4.0],
        rotation: None,
        shade: true,
        faces: plate_faces,
    };

    let (rod_u1, rod_west_u1) = if short { (4.0, 4.0) } else { (0.0, 0.0) };
    let mut rod_faces = vec![
        (Direction::Up, {
            let mut face = rf([rod_u1, 0.0, 16.0, 4.0], "#side", None);
            face.rotation = 270;
            face
        }),
        (Direction::Down, {
            let mut face = rf([rod_u1, 0.0, 16.0, 4.0], "#side", None);
            face.rotation = 90;
            face
        }),
        (
            Direction::West,
            rf([16.0, 4.0, rod_west_u1, 0.0], "#side", None),
        ),
        (Direction::East, rf([rod_u1, 0.0, 16.0, 4.0], "#side", None)),
    ];
    rod_faces.sort_by_key(|(d, _)| *d as u8);
    let rod_end = if short { 16.0 } else { 20.0 };
    let rod = RawElement {
        from: [6.0, 6.0, 4.0],
        to: [10.0, 10.0, rod_end],
        rotation: None,
        shade: true,
        faces: rod_faces,
    };
    RawModel {
        parent: None,
        textures,
        elements: Some(vec![plate, rod]),
    }
}

fn moving_piston_model() -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "inner".to_string(),
        "minecraft:block/piston_inner".to_string(),
    );
    let mut faces = Vec::new();
    for dir in Direction::ALL {
        faces.push((dir, rf([0.0, 0.0, 16.0, 16.0], "#inner", None)));
    }
    faces.sort_by_key(|(d, _)| *d as u8);
    RawModel {
        parent: None,
        textures,
        elements: Some(vec![RawElement {
            from: [6.0, 6.0, 6.0],
            to: [10.0, 10.0, 10.0],
            rotation: None,
            shade: true,
            faces,
        }]),
    }
}

fn tnt_model() -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert("top".to_string(), "minecraft:block/tnt_top".to_string());
    textures.insert(
        "bottom".to_string(),
        "minecraft:block/tnt_bottom".to_string(),
    );
    textures.insert("side".to_string(), "minecraft:block/tnt_side".to_string());
    let mut faces = Vec::new();
    for dir in Direction::ALL {
        let texture = match dir {
            Direction::Up => "#top",
            Direction::Down => "#bottom",
            _ => "#side",
        };
        faces.push((dir, rf([0.0, 0.0, 16.0, 16.0], texture, Some(dir))));
    }
    faces.sort_by_key(|(d, _)| *d as u8);
    RawModel {
        parent: None,
        textures,
        elements: Some(vec![RawElement {
            from: [0.0, 0.0, 0.0],
            to: [16.0, 16.0, 16.0],
            rotation: None,
            shade: true,
            faces,
        }]),
    }
}

fn honey_block_model() -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "top".to_string(),
        "minecraft:block/honey_block_top".to_string(),
    );
    textures.insert(
        "bottom".to_string(),
        "minecraft:block/honey_block_bottom".to_string(),
    );
    textures.insert(
        "side".to_string(),
        "minecraft:block/honey_block_side".to_string(),
    );
    let mut faces = Vec::new();
    for dir in Direction::ALL {
        let texture = match dir {
            Direction::Up => "#top",
            Direction::Down => "#bottom",
            _ => "#side",
        };
        faces.push((dir, rf([0.0, 0.0, 16.0, 16.0], texture, Some(dir))));
    }
    faces.sort_by_key(|(d, _)| *d as u8);
    RawModel {
        parent: None,
        textures,
        elements: Some(vec![RawElement {
            from: [0.0, 0.0, 0.0],
            to: [16.0, 16.0, 16.0],
            rotation: None,
            shade: true,
            faces,
        }]),
    }
}

fn glass_pane_template_post() -> RawModel {
    let mut faces = vec![
        (Direction::Down, rf([7.0, 7.0, 9.0, 9.0], "#edge", None)),
        (Direction::Up, rf([7.0, 7.0, 9.0, 9.0], "#edge", None)),
    ];
    faces.sort_by_key(|(d, _)| *d as u8);
    RawModel {
        parent: None,
        textures: BTreeMap::new(),
        elements: Some(vec![RawElement {
            from: [7.0, 0.0, 7.0],
            to: [9.0, 16.0, 9.0],
            rotation: None,
            shade: true,
            faces,
        }]),
    }
}

fn glass_pane_template_side(alt: bool) -> RawModel {
    let (from, to, faces) = if alt {
        let mut faces = vec![
            (Direction::Down, rf([7.0, 0.0, 9.0, 7.0], "#edge", None)),
            (Direction::Up, rf([7.0, 0.0, 9.0, 7.0], "#edge", None)),
            (
                Direction::South,
                rf([7.0, 0.0, 9.0, 16.0], "#edge", Some(Direction::South)),
            ),
            (Direction::West, rf([7.0, 0.0, 0.0, 16.0], "#pane", None)),
            (Direction::East, rf([0.0, 0.0, 7.0, 16.0], "#pane", None)),
        ];
        faces.sort_by_key(|(d, _)| *d as u8);
        ([7.0, 0.0, 9.0], [9.0, 16.0, 16.0], faces)
    } else {
        let mut faces = vec![
            (Direction::Down, rf([7.0, 0.0, 9.0, 7.0], "#edge", None)),
            (Direction::Up, rf([7.0, 0.0, 9.0, 7.0], "#edge", None)),
            (
                Direction::North,
                rf([7.0, 0.0, 9.0, 16.0], "#edge", Some(Direction::North)),
            ),
            (Direction::West, rf([16.0, 0.0, 9.0, 16.0], "#pane", None)),
            (Direction::East, rf([9.0, 0.0, 16.0, 16.0], "#pane", None)),
        ];
        faces.sort_by_key(|(d, _)| *d as u8);
        ([7.0, 0.0, 0.0], [9.0, 16.0, 7.0], faces)
    };
    RawModel {
        parent: None,
        textures: BTreeMap::new(),
        elements: Some(vec![RawElement {
            from,
            to,
            rotation: None,
            shade: true,
            faces,
        }]),
    }
}

fn glass_pane_template_noside(alt: bool) -> RawModel {
    let face = if alt {
        (Direction::East, rf([7.0, 0.0, 9.0, 16.0], "#pane", None))
    } else {
        (Direction::North, rf([9.0, 0.0, 7.0, 16.0], "#pane", None))
    };
    RawModel {
        parent: None,
        textures: BTreeMap::new(),
        elements: Some(vec![RawElement {
            from: [7.0, 0.0, 7.0],
            to: [9.0, 16.0, 9.0],
            rotation: None,
            shade: true,
            faces: vec![face],
        }]),
    }
}

fn glass_pane_model(parent: &str, with_edge: bool) -> RawModel {
    let mut textures = BTreeMap::new();
    if with_edge {
        textures.insert(
            "edge".to_string(),
            "minecraft:block/glass_pane_top".to_string(),
        );
    }
    textures.insert("pane".to_string(), "minecraft:block/glass".to_string());
    RawModel {
        parent: Some(parent.to_string()),
        textures,
        elements: None,
    }
}

fn wire_flat_element(
    from: [f32; 3],
    to: [f32; 3],
    line: &str,
    up_uv: [f32; 4],
    down_uv: [f32; 4],
) -> Vec<RawElement> {
    let mut line_faces = vec![
        (Direction::Up, {
            let mut f = rf(up_uv, "#line", None);
            f.tint_index = Some(0);
            f
        }),
        (Direction::Down, {
            let mut f = rf(down_uv, "#line", None);
            f.tint_index = Some(0);
            f
        }),
    ];
    line_faces.sort_by_key(|(d, _)| *d as u8);
    let mut overlay_faces = vec![
        (Direction::Up, rf(up_uv, "#overlay", None)),
        (Direction::Down, rf(down_uv, "#overlay", None)),
    ];
    overlay_faces.sort_by_key(|(d, _)| *d as u8);
    let _ = line;
    vec![
        RawElement {
            from,
            to,
            rotation: None,
            shade: false,
            faces: line_faces,
        },
        RawElement {
            from,
            to,
            rotation: None,
            shade: false,
            faces: overlay_faces,
        },
    ]
}

fn wire_dot_model() -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "line".to_string(),
        "minecraft:block/redstone_dust_dot".to_string(),
    );
    textures.insert(
        "overlay".to_string(),
        "minecraft:block/redstone_dust_overlay".to_string(),
    );
    RawModel {
        parent: None,
        textures,
        elements: Some(wire_flat_element(
            [0.0, 0.25, 0.0],
            [16.0, 0.25, 16.0],
            "",
            [0.0, 0.0, 16.0, 16.0],
            [0.0, 16.0, 16.0, 0.0],
        )),
    }
}

fn wire_side_model(alt: bool) -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "overlay".to_string(),
        "minecraft:block/redstone_dust_overlay".to_string(),
    );
    let (from, to, up_uv, down_uv) = if alt {
        (
            [0.0, 0.25, 8.0],
            [16.0, 0.25, 16.0],
            [0.0, 8.0, 16.0, 16.0],
            [0.0, 16.0, 16.0, 8.0],
        )
    } else {
        (
            [0.0, 0.25, 0.0],
            [16.0, 0.25, 8.0],
            [0.0, 0.0, 16.0, 8.0],
            [0.0, 8.0, 16.0, 0.0],
        )
    };
    RawModel {
        parent: None,
        textures,
        elements: Some(wire_flat_element(from, to, "", up_uv, down_uv)),
    }
}

fn wire_up_model() -> RawModel {
    let mut textures = BTreeMap::new();
    textures.insert(
        "line".to_string(),
        "minecraft:block/redstone_dust_line0".to_string(),
    );
    textures.insert(
        "overlay".to_string(),
        "minecraft:block/redstone_dust_overlay".to_string(),
    );
    let mut line_faces = vec![
        (Direction::South, {
            let mut f = rf([0.0, 0.0, 16.0, 16.0], "#line", None);
            f.tint_index = Some(0);
            f
        }),
        (Direction::North, {
            let mut f = rf([16.0, 0.0, 0.0, 16.0], "#line", None);
            f.tint_index = Some(0);
            f
        }),
    ];
    line_faces.sort_by_key(|(d, _)| *d as u8);
    let mut overlay_faces = vec![
        (
            Direction::South,
            rf([0.0, 0.0, 16.0, 16.0], "#overlay", None),
        ),
        (
            Direction::North,
            rf([16.0, 0.0, 0.0, 16.0], "#overlay", None),
        ),
    ];
    overlay_faces.sort_by_key(|(d, _)| *d as u8);
    let from = [0.0, 0.0, 0.25];
    let to = [16.0, 16.0, 0.25];
    RawModel {
        parent: None,
        textures,
        elements: Some(vec![
            RawElement {
                from,
                to,
                rotation: None,
                shade: false,
                faces: line_faces,
            },
            RawElement {
                from,
                to,
                rotation: None,
                shade: false,
                faces: overlay_faces,
            },
        ]),
    }
}

fn builtin_raw_model(name: &str) -> Option<RawModel> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    match name {
        "block/block" => Some(RawModel::default()),
        "block/cube_all" => Some(RawModel {
            parent: None,
            textures: BTreeMap::new(),
            elements: Some(cube_all_elements()),
        }),
        "block/stone" => Some(cube_all_model("minecraft:block/stone")),
        "block/oak_planks" => Some(cube_all_model("minecraft:block/oak_planks")),
        "block/bricks" => Some(cube_all_model("minecraft:block/bricks")),
        "block/tinted_glass" => Some(cube_all_model("minecraft:block/tinted_glass")),
        "block/observer" => Some(observer_model(false)),
        "block/observer_on" => Some(observer_model(true)),
        "block/template_torch" => Some(template_torch()),
        "block/template_torch_wall" => Some(template_torch_wall()),
        "block/redstone_torch" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "torch".to_string(),
                "minecraft:block/redstone_torch".to_string(),
            );
            Some(RawModel {
                parent: Some("block/template_torch".to_string()),
                textures,
                elements: None,
            })
        }
        "block/redstone_torch_off" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "torch".to_string(),
                "minecraft:block/redstone_torch_off".to_string(),
            );
            Some(RawModel {
                parent: Some("block/template_torch".to_string()),
                textures,
                elements: None,
            })
        }
        "block/redstone_wall_torch" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "torch".to_string(),
                "minecraft:block/redstone_torch".to_string(),
            );
            Some(RawModel {
                parent: Some("block/template_torch_wall".to_string()),
                textures,
                elements: None,
            })
        }
        "block/redstone_wall_torch_off" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "torch".to_string(),
                "minecraft:block/redstone_torch_off".to_string(),
            );
            Some(RawModel {
                parent: Some("block/template_torch_wall".to_string()),
                textures,
                elements: None,
            })
        }
        "block/repeater_1tick" => Some(repeater_model(1, false, false)),
        "block/repeater_1tick_on" => Some(repeater_model(1, true, false)),
        "block/repeater_1tick_locked" => Some(repeater_model(1, false, true)),
        "block/repeater_1tick_on_locked" => Some(repeater_model(1, true, true)),
        "block/repeater_2tick" => Some(repeater_model(2, false, false)),
        "block/repeater_2tick_on" => Some(repeater_model(2, true, false)),
        "block/repeater_2tick_locked" => Some(repeater_model(2, false, true)),
        "block/repeater_2tick_on_locked" => Some(repeater_model(2, true, true)),
        "block/repeater_3tick" => Some(repeater_model(3, false, false)),
        "block/repeater_3tick_on" => Some(repeater_model(3, true, false)),
        "block/repeater_3tick_locked" => Some(repeater_model(3, false, true)),
        "block/repeater_3tick_on_locked" => Some(repeater_model(3, true, true)),
        "block/repeater_4tick" => Some(repeater_model(4, false, false)),
        "block/repeater_4tick_on" => Some(repeater_model(4, true, false)),
        "block/repeater_4tick_locked" => Some(repeater_model(4, false, true)),
        "block/repeater_4tick_on_locked" => Some(repeater_model(4, true, true)),
        "block/comparator" => Some(comparator_model(false, false)),
        "block/comparator_on" => Some(comparator_model(false, true)),
        "block/comparator_subtract" => Some(comparator_model(true, false)),
        "block/comparator_on_subtract" => Some(comparator_model(true, true)),
        "block/piston" => Some(piston_base_model(false, false)),
        "block/piston_extended" => Some(piston_base_model(false, true)),
        "block/sticky_piston" => Some(piston_base_model(true, false)),
        "block/sticky_piston_extended" => Some(piston_base_model(true, true)),
        "block/piston_head" => Some(piston_head_model(false, false)),
        "block/piston_head_sticky" => Some(piston_head_model(true, false)),
        "block/piston_head_short" => Some(piston_head_model(false, true)),
        "block/piston_head_short_sticky" => Some(piston_head_model(true, true)),
        "block/moving_piston" => Some(moving_piston_model()),
        "block/slime_block" => Some(cube_all_model("minecraft:block/slime_block")),
        "block/honey_block" => Some(honey_block_model()),
        "block/note_block" => Some(cube_all_model("minecraft:block/note_block")),
        "block/redstone_block" => Some(cube_all_model("minecraft:block/redstone_block")),
        "block/tnt" => Some(tnt_model()),
        "block/template_glass_pane_post" => Some(glass_pane_template_post()),
        "block/template_glass_pane_side" => Some(glass_pane_template_side(false)),
        "block/template_glass_pane_side_alt" => Some(glass_pane_template_side(true)),
        "block/template_glass_pane_noside" => Some(glass_pane_template_noside(false)),
        "block/template_glass_pane_noside_alt" => Some(glass_pane_template_noside(true)),
        "block/glass_pane_post" => Some(glass_pane_model("block/template_glass_pane_post", true)),
        "block/glass_pane_side" => Some(glass_pane_model("block/template_glass_pane_side", true)),
        "block/glass_pane_side_alt" => {
            Some(glass_pane_model("block/template_glass_pane_side_alt", true))
        }
        "block/glass_pane_noside" => {
            Some(glass_pane_model("block/template_glass_pane_noside", false))
        }
        "block/glass_pane_noside_alt" => Some(glass_pane_model(
            "block/template_glass_pane_noside_alt",
            false,
        )),
        "block/redstone_dust_dot" => Some(wire_dot_model()),
        "block/redstone_dust_side" => Some(wire_side_model(false)),
        "block/redstone_dust_side_alt" => Some(wire_side_model(true)),
        "block/redstone_dust_side0" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "line".to_string(),
                "minecraft:block/redstone_dust_line0".to_string(),
            );
            Some(RawModel {
                parent: Some("block/redstone_dust_side".to_string()),
                textures,
                elements: None,
            })
        }
        "block/redstone_dust_side_alt0" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "line".to_string(),
                "minecraft:block/redstone_dust_line0".to_string(),
            );
            Some(RawModel {
                parent: Some("block/redstone_dust_side_alt".to_string()),
                textures,
                elements: None,
            })
        }
        "block/redstone_dust_side1" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "line".to_string(),
                "minecraft:block/redstone_dust_line1".to_string(),
            );
            Some(RawModel {
                parent: Some("block/redstone_dust_side".to_string()),
                textures,
                elements: None,
            })
        }
        "block/redstone_dust_side_alt1" => {
            let mut textures = BTreeMap::new();
            textures.insert(
                "line".to_string(),
                "minecraft:block/redstone_dust_line1".to_string(),
            );
            Some(RawModel {
                parent: Some("block/redstone_dust_side_alt".to_string()),
                textures,
                elements: None,
            })
        }
        "block/redstone_dust_up" => Some(wire_up_model()),
        _ => None,
    }
}

// -- Resolution -------------------------------------------------------------

fn normalize_model_name(name: &str) -> String {
    let name = name
        .strip_prefix("minecraft:")
        .or_else(|| name.split_once(':').map(|(_, p)| p))
        .unwrap_or(name);
    let name = name.trim_start_matches('/');
    if name.starts_with("block/") || name.starts_with("item/") || name.starts_with("builtin/") {
        name.to_string()
    } else {
        format!("block/{name}")
    }
}

fn load_pack_model(pack: &ResourcePack, name: &str) -> Option<RawModel> {
    let text = pack.read_text(&format!("assets/minecraft/models/{name}.json"))?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let json = parse_json_model(&value)?;
    Some(json_to_raw(json))
}

fn resolve_raw_inner(
    pack: Option<&ResourcePack>,
    name: &str,
    visiting: &mut Vec<String>,
) -> Option<RawModel> {
    let name = normalize_model_name(name);
    if visiting.iter().any(|n| n == &name) {
        return None;
    }
    visiting.push(name.clone());
    let raw = pack
        .and_then(|p| load_pack_model(p, &name))
        .or_else(|| builtin_raw_model(&name));
    let result = match raw {
        None => None,
        Some(mut child) => {
            if let Some(parent_name) = child.parent.clone() {
                match resolve_raw_inner(pack, &parent_name, visiting) {
                    Some(parent) => {
                        let mut textures = parent.textures;
                        textures.extend(child.textures);
                        child.textures = textures;
                        if child.elements.is_none() {
                            child.elements = parent.elements;
                        }
                        child.parent = None;
                        if child.elements.is_some() {
                            Some(child)
                        } else {
                            None
                        }
                    }
                    None => {
                        if child.elements.is_some() {
                            child.parent = None;
                            Some(child)
                        } else {
                            None
                        }
                    }
                }
            } else if child.elements.is_some() {
                Some(child)
            } else {
                None
            }
        }
    };
    visiting.pop();
    result
}

/// Resolves a model name (e.g. `block/stone`) from the pack, falling back to
/// built-in vanilla-compatible models. Returns `None` if the model is unknown
/// or malformed.
pub fn resolve_model(pack: Option<&ResourcePack>, name: &str) -> Option<RawModel> {
    resolve_raw_inner(pack, name, &mut Vec::new())
        .or_else(|| resolve_raw_inner(None, name, &mut Vec::new()))
}

pub const WIRE_COMPONENT_MODELS: [&str; 6] = [
    "block/redstone_dust_dot",
    "block/redstone_dust_side0",
    "block/redstone_dust_side_alt0",
    "block/redstone_dust_side1",
    "block/redstone_dust_side_alt1",
    "block/redstone_dust_up",
];

pub const PANE_COMPONENT_MODELS: [&str; 5] = [
    "block/glass_pane_post",
    "block/glass_pane_side",
    "block/glass_pane_side_alt",
    "block/glass_pane_noside",
    "block/glass_pane_noside_alt",
];

/// Built-in multipart model selection for a glass pane state, mirroring
/// vanilla's `glass_pane.json` blockstate.
pub(crate) fn builtin_glass_pane_variants(state: BlockState) -> Vec<StateModel> {
    if !is_glass_pane(state) {
        return Vec::new();
    }
    let pane = GlassPaneState::decode(state);
    let variant = |model: &str, y: f32| StateModel {
        model: model.to_string(),
        rotation: ModelRotation::new(0.0, y),
    };
    let mut out = vec![variant("block/glass_pane_post", 0.0)];
    if pane.north {
        out.push(variant("block/glass_pane_side", 0.0));
    }
    if pane.east {
        out.push(variant("block/glass_pane_side", 90.0));
    }
    if pane.south {
        out.push(variant("block/glass_pane_side_alt", 0.0));
    }
    if pane.west {
        out.push(variant("block/glass_pane_side_alt", 90.0));
    }
    if !pane.north {
        out.push(variant("block/glass_pane_noside", 0.0));
    }
    if !pane.east {
        out.push(variant("block/glass_pane_noside_alt", 0.0));
    }
    if !pane.south {
        out.push(variant("block/glass_pane_noside_alt", 90.0));
    }
    if !pane.west {
        out.push(variant("block/glass_pane_noside", 270.0));
    }
    out
}

/// All built-in vanilla-compatible base models (excluding the wire multipart
/// combination, which is assembled from [`WIRE_COMPONENT_MODELS`]).
#[cfg(test)]
pub fn required_model_names() -> Vec<String> {
    let mut names = vec![
        "block/stone".to_string(),
        "block/oak_planks".to_string(),
        "block/bricks".to_string(),
        "block/observer".to_string(),
        "block/observer_on".to_string(),
        "block/redstone_torch".to_string(),
        "block/redstone_torch_off".to_string(),
        "block/redstone_wall_torch".to_string(),
        "block/redstone_wall_torch_off".to_string(),
        "block/comparator".to_string(),
        "block/comparator_on".to_string(),
        "block/comparator_subtract".to_string(),
        "block/comparator_on_subtract".to_string(),
        "block/piston".to_string(),
        "block/piston_extended".to_string(),
        "block/sticky_piston".to_string(),
        "block/sticky_piston_extended".to_string(),
        "block/piston_head".to_string(),
        "block/piston_head_sticky".to_string(),
        "block/piston_head_short".to_string(),
        "block/piston_head_short_sticky".to_string(),
        "block/moving_piston".to_string(),
        "block/slime_block".to_string(),
        "block/honey_block".to_string(),
        "block/note_block".to_string(),
        "block/redstone_block".to_string(),
        "block/tnt".to_string(),
        "block/glass_pane_post".to_string(),
        "block/glass_pane_side".to_string(),
        "block/glass_pane_side_alt".to_string(),
        "block/glass_pane_noside".to_string(),
        "block/glass_pane_noside_alt".to_string(),
    ];
    for delay in 1..=4 {
        names.push(format!("block/repeater_{delay}tick"));
        names.push(format!("block/repeater_{delay}tick_on"));
        names.push(format!("block/repeater_{delay}tick_locked"));
        names.push(format!("block/repeater_{delay}tick_on_locked"));
    }
    for model in WIRE_COMPONENT_MODELS {
        names.push(model.to_string());
    }
    names
}

/// Whether a block state belongs to a block kind this renderer can resolve.
/// This performs only cheap tag/range checks and allocates nothing.
pub(crate) fn is_known_state(state: BlockState) -> bool {
    state != oxglt_util::blockstate::BlockState::AIR
        && (is_solid_state(state)
            || is_torch(state)
            || is_wall_torch(state)
            || is_repeater(state)
            || is_comparator(state)
            || is_observer(state)
            || is_wire(state)
            || is_piston_base(state)
            || is_piston_head(state)
            || is_moving_piston(state)
            || state == SLIME
            || state == HONEY
            || is_note_block(state)
            || is_tnt(state)
            || is_redstone_block(state)
            || is_glass_pane(state))
}

/// Model name and block-state rotation for a block state. Returns `None` for
/// air, redstone dust and glass panes (which use multipart renderers).
pub fn state_model(state: BlockState) -> Option<StateModel> {
    if is_solid_state(state) {
        return Some(StateModel {
            model: format!("block/{}", solid_model_name(state)),
            rotation: ModelRotation::NONE,
        });
    }
    if is_redstone_block(state) {
        return Some(StateModel {
            model: "block/redstone_block".to_string(),
            rotation: ModelRotation::NONE,
        });
    }
    if is_torch(state) {
        return Some(StateModel {
            model: if torch_lit(state) {
                "block/redstone_torch".to_string()
            } else {
                "block/redstone_torch_off".to_string()
            },
            rotation: ModelRotation::NONE,
        });
    }
    if is_wall_torch(state) {
        let y = match wall_torch_facing(state) {
            oxglt_util::direction::Direction::East => 0.0,
            oxglt_util::direction::Direction::South => 90.0,
            oxglt_util::direction::Direction::West => 180.0,
            _ => 270.0,
        };
        return Some(StateModel {
            model: if wall_torch_lit(state) {
                "block/redstone_wall_torch".to_string()
            } else {
                "block/redstone_wall_torch_off".to_string()
            },
            rotation: ModelRotation::new(0.0, y),
        });
    }
    if is_repeater(state) {
        let delay = repeater_delay(state);
        let locked = repeater_locked(state);
        let powered = repeater_powered(state);
        let suffix = match (powered, locked) {
            (false, false) => "",
            (true, false) => "_on",
            (false, true) => "_locked",
            (true, true) => "_on_locked",
        };
        let y = match repeater_facing(state) {
            oxglt_util::direction::Direction::South => 0.0,
            oxglt_util::direction::Direction::West => 90.0,
            oxglt_util::direction::Direction::North => 180.0,
            _ => 270.0,
        };
        return Some(StateModel {
            model: format!("block/repeater_{delay}tick{suffix}"),
            rotation: ModelRotation::new(0.0, y),
        });
    }
    if is_comparator(state) {
        let subtract =
            comparator_mode(state) == oxglt_blocks::redstone::comparator::ComparatorMode::Subtract;
        let powered = comparator_powered(state);
        let model = match (subtract, powered) {
            (false, false) => "block/comparator",
            (false, true) => "block/comparator_on",
            (true, false) => "block/comparator_subtract",
            (true, true) => "block/comparator_on_subtract",
        };
        let y = match comparator_facing(state) {
            oxglt_util::direction::Direction::South => 0.0,
            oxglt_util::direction::Direction::West => 90.0,
            oxglt_util::direction::Direction::North => 180.0,
            _ => 270.0,
        };
        return Some(StateModel {
            model: model.to_string(),
            rotation: ModelRotation::new(0.0, y),
        });
    }
    if is_observer(state) {
        let model = if observer_powered(state) {
            "block/observer_on"
        } else {
            "block/observer"
        };
        return Some(StateModel {
            model: model.to_string(),
            rotation: facing_rotation(observer_facing(state)),
        });
    }
    if is_piston_base(state) {
        let model = match (is_sticky_piston(state), piston_extended(state)) {
            (false, false) => "block/piston",
            (false, true) => "block/piston_extended",
            (true, false) => "block/sticky_piston",
            (true, true) => "block/sticky_piston_extended",
        };
        return Some(StateModel {
            model: model.to_string(),
            rotation: facing_rotation(piston_facing(state)),
        });
    }
    if is_piston_head(state) {
        let sticky = head_type(state) == PistonType::Sticky;
        let short = head_short(state);
        let model = match (sticky, short) {
            (false, false) => "block/piston_head",
            (false, true) => "block/piston_head_short",
            (true, false) => "block/piston_head_sticky",
            (true, true) => "block/piston_head_short_sticky",
        };
        return Some(StateModel {
            model: model.to_string(),
            rotation: facing_rotation(head_facing(state)),
        });
    }
    if is_moving_piston(state) {
        return Some(StateModel {
            model: "block/moving_piston".to_string(),
            rotation: facing_rotation(moving_facing(state)),
        });
    }
    if state == SLIME {
        return Some(StateModel {
            model: "block/slime_block".to_string(),
            rotation: ModelRotation::NONE,
        });
    }
    if state == HONEY {
        return Some(StateModel {
            model: "block/honey_block".to_string(),
            rotation: ModelRotation::NONE,
        });
    }
    if is_note_block(state) {
        return Some(StateModel {
            model: "block/note_block".to_string(),
            rotation: ModelRotation::NONE,
        });
    }
    if is_tnt(state) {
        return Some(StateModel {
            model: "block/tnt".to_string(),
            rotation: ModelRotation::NONE,
        });
    }
    None
}

fn facing_rotation(facing: Direction) -> ModelRotation {
    match facing {
        Direction::North => ModelRotation::new(0.0, 0.0),
        Direction::East => ModelRotation::new(0.0, 90.0),
        Direction::South => ModelRotation::new(0.0, 180.0),
        Direction::West => ModelRotation::new(0.0, 270.0),
        Direction::Up => ModelRotation::new(90.0, 0.0),
        Direction::Down => ModelRotation::new(270.0, 0.0),
    }
}

// -- Baking -----------------------------------------------------------------

fn resolve_texture_variable(textures: &BTreeMap<String, String>, texture_ref: &str) -> String {
    let mut current = texture_ref.to_string();
    for _ in 0..16 {
        if let Some(var) = current.strip_prefix('#') {
            match textures.get(var) {
                Some(next) => current = next.clone(),
                None => return "minecraft:block/missingno".to_string(),
            }
        } else {
            break;
        }
    }
    if current.contains(':') {
        current
    } else {
        format!("minecraft:{current}")
    }
}

fn build_corners(from: [f32; 3], to: [f32; 3], dir: Direction) -> [Vec3; 4] {
    let x1 = from[0] / 16.0;
    let y1 = from[1] / 16.0;
    let z1 = from[2] / 16.0;
    let x2 = to[0] / 16.0;
    let y2 = to[1] / 16.0;
    let z2 = to[2] / 16.0;
    match dir {
        Direction::North => [
            Vec3::new(x2, y2, z1),
            Vec3::new(x1, y2, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x2, y1, z1),
        ],
        Direction::South => [
            Vec3::new(x1, y2, z2),
            Vec3::new(x2, y2, z2),
            Vec3::new(x2, y1, z2),
            Vec3::new(x1, y1, z2),
        ],
        Direction::East => [
            Vec3::new(x2, y2, z2),
            Vec3::new(x2, y2, z1),
            Vec3::new(x2, y1, z1),
            Vec3::new(x2, y1, z2),
        ],
        Direction::West => [
            Vec3::new(x1, y2, z1),
            Vec3::new(x1, y2, z2),
            Vec3::new(x1, y1, z2),
            Vec3::new(x1, y1, z1),
        ],
        Direction::Up => [
            Vec3::new(x1, y2, z1),
            Vec3::new(x2, y2, z1),
            Vec3::new(x2, y2, z2),
            Vec3::new(x1, y2, z2),
        ],
        Direction::Down => [
            Vec3::new(x1, y1, z2),
            Vec3::new(x2, y1, z2),
            Vec3::new(x2, y1, z1),
            Vec3::new(x1, y1, z1),
        ],
    }
}

fn rotate_uvs_cw(mut uvs: [[f32; 2]; 4], rotation: u16) -> [[f32; 2]; 4] {
    let steps = ((rotation / 90) % 4) as usize;
    for _ in 0..steps {
        uvs = [uvs[3], uvs[0], uvs[1], uvs[2]];
    }
    uvs
}

fn rotate_point_around(p: Vec3, origin: Vec3, axis: char, angle: f32) -> Vec3 {
    let rel = p - origin;
    let rotated = match axis {
        'x' | 'X' => rotate_x(rel, angle),
        'z' | 'Z' => rotate_z(rel, angle),
        _ => rotate_y(rel, angle),
    };
    rotated + origin
}

fn rotate_vec_axis(v: Vec3, axis: char, angle: f32) -> Vec3 {
    match axis {
        'x' | 'X' => rotate_x(v, angle),
        'z' | 'Z' => rotate_z(v, angle),
        _ => rotate_y(v, angle),
    }
}

/// Converts a raw model into baked local faces with normalized 0..1 texture
/// coordinates (remapped to atlas coordinates later).
pub fn bake_model(raw: &RawModel) -> Vec<LocalFace> {
    let mut out = Vec::new();
    let Some(elements) = &raw.elements else {
        return out;
    };
    for element in elements {
        for (dir, face) in &element.faces {
            let mut corners = build_corners(element.from, element.to, *dir);
            let mut normal = direction_vec(*dir);
            if let Some(rot) = &element.rotation {
                let origin = Vec3::new(
                    rot.origin[0] / 16.0,
                    rot.origin[1] / 16.0,
                    rot.origin[2] / 16.0,
                );
                for corner in &mut corners {
                    *corner = rotate_point_around(*corner, origin, rot.axis, rot.angle);
                }
                normal = rotate_vec_axis(normal, rot.axis, rot.angle).normalized();
            }
            let [u1, v1, u2, v2] = face.uv;
            let uvs = [
                [u1 / 16.0, v1 / 16.0],
                [u2 / 16.0, v1 / 16.0],
                [u2 / 16.0, v2 / 16.0],
                [u1 / 16.0, v2 / 16.0],
            ];
            let uvs = rotate_uvs_cw(uvs, face.rotation);
            let texture = resolve_texture_variable(&raw.textures, &face.texture);
            out.push(LocalFace {
                corners,
                uvs,
                normal,
                texture,
                tint_index: face.tint_index,
                shade: element.shade,
                cullface: face.cullface,
            });
        }
    }
    out
}
