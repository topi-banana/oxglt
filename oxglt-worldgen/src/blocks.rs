//! Block-state registry helpers for vanilla 26.4.1 state ids.

use alloc::string::String;
use alloc::vec::Vec;

use crate::generated::block_flags::block_flags;
use crate::generated::block_schema::{block_def, block_def_for_state, block_def_index, BlockDef};

#[allow(dead_code)]
pub(crate) const FLAG_AIR: u8 = 1;
#[allow(dead_code)]
pub(crate) const FLAG_LIQUID: u8 = 2;
#[allow(dead_code)]
pub(crate) const FLAG_REPLACEABLE: u8 = 4;
#[allow(dead_code)]
pub(crate) const FLAG_FORCE_SOLID_ON: u8 = 8;
#[allow(dead_code)]
pub(crate) const FLAG_FORCE_SOLID_OFF: u8 = 16;
#[allow(dead_code)]
pub(crate) const FLAG_NO_COLLISION: u8 = 32;
#[allow(dead_code)]
pub(crate) const FLAG_NO_OCCLUSION: u8 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FluidKind {
    Empty,
    Water,
    Lava,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidState {
    pub(crate) kind: FluidKind,
    pub(crate) source: bool,
    pub(crate) amount: u8,
}

#[allow(dead_code)]
impl FluidState {
    pub(crate) const EMPTY: Self = Self {
        kind: FluidKind::Empty,
        source: false,
        amount: 0,
    };
    pub(crate) fn is_empty(&self) -> bool {
        self.kind == FluidKind::Empty
    }
    pub(crate) fn is_water(&self) -> bool {
        self.kind == FluidKind::Water
    }
    pub(crate) fn is_lava(&self) -> bool {
        self.kind == FluidKind::Lava
    }
    pub(crate) fn is_source(&self) -> bool {
        self.source
    }
    /// `FlowingFluid.isFalling`: non-source with full amount 8.
    pub(crate) fn is_falling(&self) -> bool {
        !self.is_empty() && !self.source && self.amount == 8
    }
    pub(crate) fn is_source_of_kind(&self, kind: FluidKind) -> bool {
        self.kind == kind && self.source
    }
}

/// Default state id of a block (`"minecraft:stone"` or `"stone"`).
pub(crate) fn default_state(name: &str) -> u16 {
    block_def(name).expect("known block").default_id
}

/// State id from a block name and property overrides.
#[allow(dead_code)]
pub(crate) fn state_id(name: &str, props: &[(&'static str, &'static str)]) -> u16 {
    block_def(name).expect("known block").state_id(props)
}

/// Resolves the 26.4.1 block-state JSON representation: either a plain block
/// id string (default state, per `BlockState.CODEC`'s constant-or-dispatch
/// encoding) or an object with `Name`/`id` and `Properties`/`properties`.
pub(crate) fn resolve_state_string(spec: &str) -> u16 {
    let spec = spec.trim();
    if let Some(open) = spec.find('[') {
        let name = &spec[..open];
        let inner = spec[open + 1..].strip_suffix(']').unwrap_or("");
        let mut props: Vec<(&'static str, &'static str)> = Vec::new();
        for part in inner.split(',') {
            if let Some((k, v)) = part.split_once('=') {
                props.push((intern_str(k.trim()), intern_str(v.trim())));
            }
        }
        let def = block_def(name).expect("known block in state string");
        def.state_id(&props)
    } else {
        default_state(spec)
    }
}

fn intern_str(s: &str) -> &'static str {
    // Property names/values come from the finite pool embedded in the schema.
    // Return a leaked boxed string only for unexpected values; normal values
    // are matched against schema literals at resolution time.
    for block in crate::generated::block_schema::BLOCK_DEFS {
        for prop in block.props {
            if prop.name == s {
                return prop.name;
            }
            for &v in prop.values {
                if v == s {
                    return v;
                }
            }
        }
    }
    alloc::boxed::Box::leak(s.into())
}

pub(crate) fn resolve_state_json(value: &crate::json::Json) -> u16 {
    match value {
        crate::json::Json::Str(s) => resolve_state_string(s),
        crate::json::Json::Number(n) => *n as u16,
        crate::json::Json::Object(map) => {
            let name = map
                .get("Name")
                .or_else(|| map.get("id"))
                .and_then(|v| v.as_str())
                .expect("block state name");
            let def = block_def(name).expect("known block");
            let mut props: Vec<(&'static str, &'static str)> = Vec::new();
            if let Some(p) = map.get("Properties").or_else(|| map.get("properties")) {
                if let Some(obj) = p.as_object() {
                    for (k, v) in obj {
                        if let Some(vs) = v.as_str() {
                            props.push((intern_str(k), intern_str(vs)));
                        }
                    }
                }
            }
            def.state_id(&props)
        }
        _ => 0,
    }
}

pub(crate) fn state_def(state: u16) -> &'static BlockDef {
    block_def_for_state(state)
}

pub(crate) fn property(state: u16, name: &str) -> Option<&'static str> {
    state_def(state).get_property(state, name)
}

pub(crate) fn with_property(state: u16, name: &str, value: &str) -> u16 {
    let def = state_def(state);
    let value = intern_str(value);
    let name = intern_str(name);
    def.with_property(state, name, value)
}

#[allow(dead_code)]
pub(crate) fn has_property(state: u16, name: &str, value: &str) -> bool {
    property(state, name) == Some(value)
}

pub(crate) fn set_property_opt(state: u16, name: &str, value: &str) -> u16 {
    if property(state, name).is_some() {
        with_property(state, name, value)
    } else {
        state
    }
}

#[allow(dead_code)]
pub(crate) fn is_block_name(state: u16, name: &str) -> bool {
    state_def(state).name == name.strip_prefix("minecraft:").unwrap_or(name)
}

pub(crate) fn is_in_tag(state: u16, tag: &str) -> bool {
    let idx = crate::generated::block_schema::block_index_for_state(state);
    crate::generated::block_tags::block_index_in_tag(tag, idx)
}

pub(crate) fn block_name_index(name: &str) -> Option<usize> {
    block_def_index(name)
}

pub(crate) fn block_name_index_for_state(state: u16) -> u16 {
    crate::generated::block_schema::block_index_for_state(state)
}

/// Block id index (used for tags) of the block owning `state`.
#[allow(dead_code)]
pub(crate) fn block_tag_of_name(name: &str) -> Option<u16> {
    block_def_index(name).map(|i| i as u16)
}

#[allow(dead_code)]
fn _string_scratch() -> String {
    String::new()
}

#[allow(dead_code)]
pub(crate) fn block_flags_of_state(state: u16) -> u8 {
    block_flags(block_name_index_for_state(state))
}

const STATE_EXTRA: &[u8] = include_bytes!("../data/state_extra.bin");

#[inline]
fn state_extra(state: u16) -> u8 {
    STATE_EXTRA.get(state as usize).copied().unwrap_or(0)
}

/// Exact `BlockStateBase.isAir()` table.
pub(crate) fn is_air(state: u16) -> bool {
    state_extra(state) & 8 != 0
}

/// Exact `BlockStateBase.liquid()` (`Block.Properties.liquid`) table.
pub(crate) fn is_liquid(state: u16) -> bool {
    state_extra(state) & 2 != 0
}

/// Exact `BlockStateBase.canBeReplaced()` table.
pub(crate) fn can_be_replaced(state: u16) -> bool {
    state_extra(state) & 4 != 0
}

/// Exact `BlockStateBase.isSolid()` (`legacySolid`) table.
pub(crate) fn is_solid_exact(state: u16) -> bool {
    state_extra(state) & 1 != 0
}

pub(crate) fn fluid_state(state: u16) -> FluidState {
    let def = state_def(state);
    match def.name {
        "water" | "lava" => {
            let level = property(state, "level")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(0);
            let kind = if def.name == "water" {
                FluidKind::Water
            } else {
                FluidKind::Lava
            };
            let capped = level.min(8);
            if capped == 0 {
                FluidState {
                    kind,
                    source: true,
                    amount: 8,
                }
            } else if capped == 8 {
                FluidState {
                    kind,
                    source: false,
                    amount: 8,
                }
            } else {
                FluidState {
                    kind,
                    source: false,
                    amount: 8 - capped,
                }
            }
        }
        "bubble_column" | "kelp" | "kelp_plant" | "seagrass" | "tall_seagrass" => FluidState {
            kind: FluidKind::Water,
            source: true,
            amount: 8,
        },
        _ => {
            if property(state, "waterlogged") == Some("true") {
                FluidState {
                    kind: FluidKind::Water,
                    source: true,
                    amount: 8,
                }
            } else {
                FluidState::EMPTY
            }
        }
    }
}

#[allow(dead_code)]
pub(crate) fn is_water_at(state: u16) -> bool {
    fluid_state(state).is_water()
}

pub(crate) fn is_lava_at(state: u16) -> bool {
    fluid_state(state).is_lava()
}

pub(crate) fn is_solid(state: u16) -> bool {
    is_solid_exact(state)
}

pub(crate) fn block_name(state: u16) -> &'static str {
    state_def(state).name
}

const SUPPORT_TABLE: &[u8] = include_bytes!("../data/state_support.bin");

/// Exact `BlockStateBase.isFaceSturdy(..., SupportType.FULL)` table from
/// Minecraft 26.4.1 (evaluated with empty neighbours for dynamic shapes).
pub(crate) fn is_face_sturdy(state: u16, dir: crate::math::Direction) -> bool {
    let base = state as usize * 2;
    SUPPORT_TABLE
        .get(base)
        .map(|mask| mask & (1 << dir.index()) != 0)
        .unwrap_or(false)
}

/// `MultifaceBlock.canAttachTo`: full block-support face or full collision
/// face on the opposite side.
pub(crate) fn can_attach_to(state: u16, dir: crate::math::Direction) -> bool {
    is_face_sturdy(state, dir) || has_full_collision_face(state, dir)
}

/// Exact `BlockStateBase.isFaceSturdy(..., SupportType.CENTER)` table.
pub(crate) fn can_support_center(state: u16, dir: crate::math::Direction) -> bool {
    let base = state as usize * 2;
    SUPPORT_TABLE
        .get(base + 1)
        .map(|mask| mask & (1 << dir.index()) != 0)
        .unwrap_or(false)
}

const COLLISION_TABLE: &[u8] = include_bytes!("../data/state_collision.bin");

/// Exact `Block.isFaceFull(state.getCollisionShape(...), dir)` table.
pub(crate) fn has_full_collision_face(state: u16, dir: crate::math::Direction) -> bool {
    COLLISION_TABLE
        .get(state as usize)
        .map(|mask| mask & (1 << dir.index()) != 0)
        .unwrap_or(false)
}

const STATE_FLAGS: &[u8] = include_bytes!("../data/block_state_flags.bin");

pub(crate) fn is_solid_render(state: u16) -> bool {
    STATE_FLAGS
        .get(state as usize)
        .map(|f| f & 1 != 0)
        .unwrap_or(false)
}

const STATE_SHAPE_CLASS: &[u8] = include_bytes!("../data/state_shape_class.bin");

/// `state.getCollisionShape(...) == Shapes.block()`
pub(crate) fn collision_shape_is_full_block(state: u16) -> bool {
    STATE_SHAPE_CLASS
        .get(state as usize)
        .map(|f| f & 1 != 0)
        .unwrap_or(false)
}

/// `state.getCollisionShape(...).isEmpty()`
pub(crate) fn collision_shape_is_empty(state: u16) -> bool {
    STATE_SHAPE_CLASS
        .get(state as usize)
        .map(|f| f & 2 != 0)
        .unwrap_or(true)
}

const BLOCK_LBC: &[u8] = include_bytes!("../data/block_lbc.bin");

/// `block instanceof LiquidBlockContainer`
pub(crate) fn is_liquid_block_container(state: u16) -> bool {
    let idx = block_name_index_for_state(state) as usize;
    BLOCK_LBC.get(idx).copied().unwrap_or(0) != 0
}

// ---------------------------------------------------------------------------
// Block-state rotation and mirroring (extracted from vanilla 26.4.1)
// ---------------------------------------------------------------------------

const ROTATION_TABLE: &[u8] = include_bytes!("../data/block_rotation.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotation {
    None,
    Clockwise90,
    Clockwise180,
    CounterClockwise90,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    None,
    LeftRight,
    FrontBack,
}

#[allow(dead_code)]
impl Rotation {
    pub(crate) const VALUES: [Rotation; 4] = [
        Rotation::None,
        Rotation::Clockwise90,
        Rotation::Clockwise180,
        Rotation::CounterClockwise90,
    ];

    pub(crate) fn from_name(name: &str) -> Rotation {
        match name.strip_prefix("minecraft:").unwrap_or(name) {
            "clockwise_90" => Rotation::Clockwise90,
            "180" | "clockwise_180" => Rotation::Clockwise180,
            "counterclockwise_90" => Rotation::CounterClockwise90,
            _ => Rotation::None,
        }
    }

    pub(crate) fn rotate_direction(
        self,
        direction: crate::math::Direction,
    ) -> crate::math::Direction {
        use crate::math::Axis;
        if direction.axis() == Axis::Y {
            direction
        } else {
            match self {
                Rotation::Clockwise90 => direction.clockwise(),
                Rotation::Clockwise180 => direction.opposite(),
                Rotation::CounterClockwise90 => direction.counter_clockwise(),
                Rotation::None => direction,
            }
        }
    }

    pub(crate) fn get_rotated(self, other: Rotation) -> Rotation {
        let a = match self {
            Rotation::None => 0,
            Rotation::Clockwise90 => 1,
            Rotation::Clockwise180 => 2,
            Rotation::CounterClockwise90 => 3,
        };
        let b = match other {
            Rotation::None => 0,
            Rotation::Clockwise90 => 1,
            Rotation::Clockwise180 => 2,
            Rotation::CounterClockwise90 => 3,
        };
        Rotation::VALUES[((a + b) % 4) as usize]
    }

    pub(crate) fn rotate_index(self, rotation: i32, steps: i32) -> i32 {
        match self {
            Rotation::Clockwise90 => (rotation + steps / 4) % steps,
            Rotation::Clockwise180 => (rotation + steps / 2) % steps,
            Rotation::CounterClockwise90 => (rotation + steps * 3 / 4) % steps,
            Rotation::None => rotation,
        }
    }
}

#[allow(dead_code)]
impl Mirror {
    pub(crate) fn from_name(name: &str) -> Mirror {
        match name.strip_prefix("minecraft:").unwrap_or(name) {
            "left_right" => Mirror::LeftRight,
            "front_back" => Mirror::FrontBack,
            _ => Mirror::None,
        }
    }

    pub(crate) fn mirror_index(self, rotation: i32, steps: i32) -> i32 {
        let half_steps = steps / 2;
        let corrected = if rotation > half_steps {
            rotation - steps
        } else {
            rotation
        };
        match self {
            Mirror::LeftRight => (half_steps - corrected + steps) % steps,
            Mirror::FrontBack => (steps - corrected) % steps,
            Mirror::None => rotation,
        }
    }

    pub(crate) fn mirror_direction(
        self,
        direction: crate::math::Direction,
    ) -> crate::math::Direction {
        use crate::math::Axis;
        match self {
            Mirror::LeftRight if direction.axis() == Axis::Z => direction.opposite(),
            Mirror::FrontBack if direction.axis() == Axis::X => direction.opposite(),
            _ => direction,
        }
    }
}

#[inline]
fn rotation_entry(state: u16, slot: usize) -> u16 {
    let idx = (state as usize * 5 + slot) * 2;
    u16::from_le_bytes([ROTATION_TABLE[idx], ROTATION_TABLE[idx + 1]])
}

pub(crate) fn rotate_state(state: u16, rotation: Rotation) -> u16 {
    match rotation {
        Rotation::None => state,
        Rotation::Clockwise90 => rotation_entry(state, 0),
        Rotation::Clockwise180 => rotation_entry(state, 1),
        Rotation::CounterClockwise90 => rotation_entry(state, 2),
    }
}

fn mirror_state(state: u16, mirror: Mirror) -> u16 {
    match mirror {
        Mirror::None => state,
        Mirror::LeftRight => rotation_entry(state, 3),
        Mirror::FrontBack => rotation_entry(state, 4),
    }
}

pub(crate) fn transform_state(state: u16, mirror: Mirror, rotation: Rotation) -> u16 {
    rotate_state(mirror_state(state, mirror), rotation)
}

#[allow(dead_code)]
pub(crate) fn state_rotate_direction(state: u16, rotation: Rotation) -> u16 {
    rotate_state(state, rotation)
}

const STATE_WALL_MASK: &[u8] = include_bytes!("../data/state_wall.bin");

/// Down-face coverage bits extracted from vanilla WallBlock update logic:
/// bits 2..=5 correspond to horizontal direction ordinals, bit 6 to the post.
pub(crate) fn wall_down_covers_side(state: u16, dir: crate::math::Direction) -> bool {
    STATE_WALL_MASK
        .get(state as usize)
        .map(|m| m & (1u8 << dir.index()) != 0)
        .unwrap_or(false)
}

pub(crate) fn wall_down_covers_post(state: u16) -> bool {
    STATE_WALL_MASK
        .get(state as usize)
        .map(|m| m & (1 << 6) != 0)
        .unwrap_or(false)
}

pub(crate) fn is_iron_bars_block(state: u16) -> bool {
    let name = block_name(state);
    name.ends_with("_pane") || name.ends_with("_bars")
}
