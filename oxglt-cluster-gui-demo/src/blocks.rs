//! Block catalog for the GUI demo: the hotbar items, the engine palette and
//! helpers for describing block states shown in the HUD.

use oxglt_blocks::piston::{
    HONEY, PistonType, SLIME, head_facing, head_short, head_type, is_moving_piston, is_piston_base,
    is_piston_head, is_sticky_piston, moving_facing, moving_type, piston_extended, piston_facing,
    piston_state,
};
use oxglt_blocks::redstone::{
    RedstoneSide,
    comparator::{
        ComparatorMode, comparator_facing, comparator_mode, comparator_output, comparator_powered,
        comparator_state, is_comparator,
    },
    observer::{is_observer, observer_facing, observer_powered, observer_state},
    repeater::{
        is_repeater, repeater_delay, repeater_facing, repeater_locked, repeater_powered,
        repeater_state,
    },
    torch::{is_torch, torch_lit, torch_state},
    wall_torch::{is_wall_torch, wall_torch_facing, wall_torch_lit, wall_torch_state},
    wire::{WireState, is_wire, wire_power},
};
use oxglt_blocks::tnt::{is_tnt, tnt_state, tnt_unstable};
use oxglt_core::{
    block::{Block, ConductorArgs},
    palette::Palette,
};
use oxglt_util::{blockstate::BlockState, direction::Direction};

/// Number of chunk sections in the demo world: y ranges over `[0, 384)`.
pub const SECTIONS: usize = 24;
/// Exclusive upper bound of the world height.
pub const WORLD_HEIGHT: i32 = 16 * SECTIONS as i32;
/// Half-width of the generated floor: 32x32 solid blocks at y=0.
pub const FLOOR_HALF: i32 = 16;

/// A full solid cube: a redstone conductor used as support/power target.
pub struct SolidBlock;

pub static SOLID_BLOCK: SolidBlock = SolidBlock;

/// State ids of the solid conductor variants, outside the redstone ranges.
pub const STONE: BlockState = BlockState::new(2000);
pub const OAK_PLANKS: BlockState = BlockState::new(2001);
pub const BRICKS: BlockState = BlockState::new(2002);

/// Every state id registered as a full solid conductor.
pub const SOLID_STATES: [BlockState; 3] = [STONE, OAK_PLANKS, BRICKS];

/// Backwards-compatible alias for the default solid block.
#[allow(dead_code)]
pub const SOLID: BlockState = STONE;

/// The default wire state: unpowered, no connections.
pub const DEFAULT_WIRE: BlockState = WireState {
    power: 0,
    north: RedstoneSide::None,
    east: RedstoneSide::None,
    south: RedstoneSide::None,
    west: RedstoneSide::None,
}
.encode();

impl<const N: usize> Block<N> for SolidBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        true
    }
}

/// Builds the palette used by the demo: every engine block plus the solid
/// conductor variants.
pub fn palette() -> Palette<'static, SECTIONS> {
    let mut palette = Palette::new();
    oxglt_blocks::register(&mut palette);
    for state in SOLID_STATES {
        palette.register(state, &SOLID_BLOCK);
    }
    palette
}

/// Whether `state` is one of the full solid conductor cubes.
pub const fn is_solid_state(state: BlockState) -> bool {
    state.raw() == STONE.raw() || state.raw() == OAK_PLANKS.raw() || state.raw() == BRICKS.raw()
}

/// Whether `state` is a full opaque cube that hides adjacent block faces.
pub fn is_opaque_cube(state: BlockState) -> bool {
    is_solid_state(state) || is_observer(state) || is_piston_base(state) || is_tnt(state)
}

/// Whether `state` is a full cube that blocks player movement and placement.
/// Slime and honey are translucent for rendering but still collide like full
/// blocks.
pub fn is_full_cube(state: BlockState) -> bool {
    is_opaque_cube(state) || is_piston_head(state) || state == SLIME || state == HONEY
}

/// Resource-pack model name for a solid conductor state.
pub const fn solid_model_name(state: BlockState) -> &'static str {
    match state.raw() {
        raw if raw == STONE.raw() => "stone",
        raw if raw == OAK_PLANKS.raw() => "oak_planks",
        raw if raw == BRICKS.raw() => "bricks",
        _ => "stone",
    }
}

/// A placeable item shown in the hotbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Stone,
    OakPlanks,
    Bricks,
    Wire,
    Torch,
    WallTorch,
    Repeater,
    Comparator,
    Observer,
    Piston,
    StickyPiston,
    Slime,
    Honey,
    Tnt,
}

impl BlockKind {
    /// Hotbar order. Slots 1-9 use the digit keys; the remaining items use
    /// `0`, `y`, `u`, `i` and `j`.
    pub const ALL: [BlockKind; 14] = [
        BlockKind::Stone,
        BlockKind::OakPlanks,
        BlockKind::Bricks,
        BlockKind::Wire,
        BlockKind::Torch,
        BlockKind::WallTorch,
        BlockKind::Repeater,
        BlockKind::Comparator,
        BlockKind::Observer,
        BlockKind::Piston,
        BlockKind::StickyPiston,
        BlockKind::Slime,
        BlockKind::Honey,
        BlockKind::Tnt,
    ];

    /// The key label that selects this hotbar slot.
    pub const fn key(self) -> char {
        match self {
            BlockKind::Stone => '1',
            BlockKind::OakPlanks => '2',
            BlockKind::Bricks => '3',
            BlockKind::Wire => '4',
            BlockKind::Torch => '5',
            BlockKind::WallTorch => '6',
            BlockKind::Repeater => '7',
            BlockKind::Comparator => '8',
            BlockKind::Observer => '9',
            BlockKind::Piston => '0',
            BlockKind::StickyPiston => 'y',
            BlockKind::Slime => 'u',
            BlockKind::Honey => 'i',
            BlockKind::Tnt => 'j',
        }
    }

    #[allow(dead_code)]
    pub const fn from_key(key: char) -> Option<BlockKind> {
        match key {
            '1' => Some(BlockKind::Stone),
            '2' => Some(BlockKind::OakPlanks),
            '3' => Some(BlockKind::Bricks),
            '4' => Some(BlockKind::Wire),
            '5' => Some(BlockKind::Torch),
            '6' => Some(BlockKind::WallTorch),
            '7' => Some(BlockKind::Repeater),
            '8' => Some(BlockKind::Comparator),
            '9' => Some(BlockKind::Observer),
            '0' => Some(BlockKind::Piston),
            'y' | 'Y' => Some(BlockKind::StickyPiston),
            'u' | 'U' => Some(BlockKind::Slime),
            'i' | 'I' => Some(BlockKind::Honey),
            'j' | 'J' => Some(BlockKind::Tnt),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            BlockKind::Stone => "Stone",
            BlockKind::OakPlanks => "Oak Planks",
            BlockKind::Bricks => "Bricks",
            BlockKind::Wire => "Redstone Dust",
            BlockKind::Torch => "Redstone Torch",
            BlockKind::WallTorch => "Wall Redstone Torch",
            BlockKind::Repeater => "Redstone Repeater",
            BlockKind::Comparator => "Redstone Comparator",
            BlockKind::Observer => "Observer",
            BlockKind::Piston => "Piston",
            BlockKind::StickyPiston => "Sticky Piston",
            BlockKind::Slime => "Slime Block",
            BlockKind::Honey => "Honey Block",
            BlockKind::Tnt => "TNT",
        }
    }

    /// Model path (without the `block/` prefix) used for the isometric item
    /// icon. Wire uses a procedural multipart model and is handled separately.
    pub const fn icon_model(self) -> &'static str {
        match self {
            BlockKind::Stone => "stone",
            BlockKind::OakPlanks => "oak_planks",
            BlockKind::Bricks => "bricks",
            BlockKind::Wire => "redstone_dust_dot",
            BlockKind::Torch => "redstone_torch",
            BlockKind::WallTorch => "redstone_torch",
            BlockKind::Repeater => "repeater_1tick",
            BlockKind::Comparator => "comparator",
            BlockKind::Observer => "observer",
            BlockKind::Piston => "piston",
            BlockKind::StickyPiston => "sticky_piston",
            BlockKind::Slime => "slime_block",
            BlockKind::Honey => "honey_block",
            BlockKind::Tnt => "tnt",
        }
    }

    /// The state placed for this selection. Directional blocks use `facing`;
    /// the repeater uses `delay` and the comparator `mode`.
    #[allow(dead_code)]
    pub const fn state(self, facing: Direction, delay: u8, mode: ComparatorMode) -> BlockState {
        match self {
            BlockKind::Stone => STONE,
            BlockKind::OakPlanks => OAK_PLANKS,
            BlockKind::Bricks => BRICKS,
            BlockKind::Wire => DEFAULT_WIRE,
            BlockKind::Torch => torch_state(true),
            BlockKind::WallTorch => wall_torch_state(facing, true),
            BlockKind::Repeater => repeater_state(facing, delay, false, false),
            BlockKind::Comparator => comparator_state(facing, mode, false, 0),
            BlockKind::Observer => observer_state(facing, false),
            BlockKind::Piston => piston_state(facing, false, false),
            BlockKind::StickyPiston => piston_state(facing, false, true),
            BlockKind::Slime => SLIME,
            BlockKind::Honey => HONEY,
            BlockKind::Tnt => tnt_state(false),
        }
    }
}

/// The hotbar slot that best represents a world block state (middle-click
/// pick block).
pub fn kind_for_state(state: BlockState) -> Option<BlockKind> {
    if is_solid_state(state) {
        Some(match state.raw() {
            raw if raw == STONE.raw() => BlockKind::Stone,
            raw if raw == OAK_PLANKS.raw() => BlockKind::OakPlanks,
            _ => BlockKind::Bricks,
        })
    } else if is_wire(state) {
        Some(BlockKind::Wire)
    } else if is_torch(state) {
        Some(BlockKind::Torch)
    } else if is_wall_torch(state) {
        Some(BlockKind::WallTorch)
    } else if is_repeater(state) {
        Some(BlockKind::Repeater)
    } else if is_comparator(state) {
        Some(BlockKind::Comparator)
    } else if is_observer(state) {
        Some(BlockKind::Observer)
    } else if is_piston_base(state) {
        Some(if is_sticky_piston(state) {
            BlockKind::StickyPiston
        } else {
            BlockKind::Piston
        })
    } else if is_piston_head(state) {
        Some(match head_type(state) {
            PistonType::Default => BlockKind::Piston,
            PistonType::Sticky => BlockKind::StickyPiston,
        })
    } else if is_moving_piston(state) {
        Some(match moving_type(state) {
            PistonType::Default => BlockKind::Piston,
            PistonType::Sticky => BlockKind::StickyPiston,
        })
    } else if state == SLIME {
        Some(BlockKind::Slime)
    } else if state == HONEY {
        Some(BlockKind::Honey)
    } else if is_tnt(state) {
        Some(BlockKind::Tnt)
    } else {
        None
    }
}

/// Human-readable name of the block a state belongs to.
pub fn block_name(state: BlockState) -> &'static str {
    if state == BlockState::AIR {
        "Air"
    } else if is_solid_state(state) {
        match state.raw() {
            raw if raw == OAK_PLANKS.raw() => "Oak Planks",
            raw if raw == BRICKS.raw() => "Bricks",
            _ => "Stone",
        }
    } else if is_wire(state) {
        "Redstone Dust"
    } else if is_torch(state) {
        "Redstone Torch"
    } else if is_wall_torch(state) {
        "Wall Redstone Torch"
    } else if is_repeater(state) {
        "Redstone Repeater"
    } else if is_comparator(state) {
        "Redstone Comparator"
    } else if is_observer(state) {
        "Observer"
    } else if is_piston_base(state) {
        if is_sticky_piston(state) {
            "Sticky Piston"
        } else {
            "Piston"
        }
    } else if is_piston_head(state) {
        "Piston Head"
    } else if is_moving_piston(state) {
        "Moving Piston"
    } else if state == SLIME {
        "Slime Block"
    } else if state == HONEY {
        "Honey Block"
    } else if is_tnt(state) {
        "TNT"
    } else {
        "Unknown Block"
    }
}

/// Compact name for log lines.
pub fn short_name(state: BlockState) -> &'static str {
    if state == BlockState::AIR {
        "air"
    } else if is_solid_state(state) {
        match state.raw() {
            raw if raw == OAK_PLANKS.raw() => "oak planks",
            raw if raw == BRICKS.raw() => "bricks",
            _ => "stone",
        }
    } else if is_wire(state) {
        "redstone dust"
    } else if is_torch(state) {
        "redstone torch"
    } else if is_wall_torch(state) {
        "wall torch"
    } else if is_repeater(state) {
        "repeater"
    } else if is_comparator(state) {
        "comparator"
    } else if is_observer(state) {
        "observer"
    } else if is_piston_base(state) {
        if is_sticky_piston(state) {
            "sticky piston"
        } else {
            "piston"
        }
    } else if is_piston_head(state) {
        "piston head"
    } else if is_moving_piston(state) {
        "moving"
    } else if state == SLIME {
        "slime"
    } else if state == HONEY {
        "honey"
    } else if is_tnt(state) {
        "tnt"
    } else {
        "block"
    }
}

pub const fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

pub const fn mode_name(mode: ComparatorMode) -> &'static str {
    match mode {
        ComparatorMode::Compare => "compare",
        ComparatorMode::Subtract => "subtract",
    }
}

const fn side_name(side: RedstoneSide) -> &'static str {
    match side {
        RedstoneSide::None => "none",
        RedstoneSide::Side => "side",
        RedstoneSide::Up => "up",
    }
}

/// Decoded property lines shown in the block tooltip / inspector.
pub fn describe_state(state: BlockState) -> Vec<String> {
    if state == BlockState::AIR {
        return vec!["(empty)".to_string()];
    }
    if is_solid_state(state) {
        return vec!["redstone conductor".to_string()];
    }
    if is_wire(state) {
        let wire = WireState::decode(state);
        return vec![
            format!("power: {}", wire_power(state)),
            format!(
                "N:{} E:{} S:{} W:{}",
                side_name(wire.north),
                side_name(wire.east),
                side_name(wire.south),
                side_name(wire.west)
            ),
        ];
    }
    if is_torch(state) {
        return vec![format!("lit: {}", yes_no(torch_lit(state)))];
    }
    if is_wall_torch(state) {
        return vec![
            format!("facing: {}", direction_name(wall_torch_facing(state))),
            format!("lit: {}", yes_no(wall_torch_lit(state))),
        ];
    }
    if is_repeater(state) {
        return vec![
            format!("facing: {}", direction_name(repeater_facing(state))),
            format!("delay: {}", repeater_delay(state)),
            format!("locked: {}", yes_no(repeater_locked(state))),
            format!("powered: {}", yes_no(repeater_powered(state))),
        ];
    }
    if is_comparator(state) {
        return vec![
            format!("facing: {}", direction_name(comparator_facing(state))),
            format!("mode: {}", mode_name(comparator_mode(state))),
            format!("powered: {}", yes_no(comparator_powered(state))),
            format!("output: {}", comparator_output(state)),
        ];
    }
    if is_observer(state) {
        return vec![
            format!("facing: {}", direction_name(observer_facing(state))),
            format!("powered: {}", yes_no(observer_powered(state))),
        ];
    }
    if is_piston_base(state) {
        return vec![
            format!("facing: {}", direction_name(piston_facing(state))),
            format!("extended: {}", yes_no(piston_extended(state))),
        ];
    }
    if is_piston_head(state) {
        return vec![
            format!("facing: {}", direction_name(head_facing(state))),
            format!("type: {}", piston_type_name(head_type(state))),
            format!("short: {}", yes_no(head_short(state))),
        ];
    }
    if is_moving_piston(state) {
        return vec![
            format!("facing: {}", direction_name(moving_facing(state))),
            format!("type: {}", piston_type_name(moving_type(state))),
        ];
    }
    if state == SLIME || state == HONEY {
        return vec!["sticky (piston)".to_string()];
    }
    if is_tnt(state) {
        return vec![format!("unstable: {}", yes_no(tnt_unstable(state)))];
    }
    vec!["(no properties)".to_string()]
}

const fn piston_type_name(ty: PistonType) -> &'static str {
    match ty {
        PistonType::Default => "normal",
        PistonType::Sticky => "sticky",
    }
}

pub const fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

#[cfg(test)]
mod tests;
