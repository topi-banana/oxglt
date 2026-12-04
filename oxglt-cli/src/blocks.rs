//! Block catalog for the TUI: the palette shown to the user and helpers for
//! describing block states.
//!
//! The engine crate only ships redstone components, so the CLI registers its
//! own solid conductor block (the same stand-in the engine tests use) to build
//! supports and power targets.

use oxglt_blocks::piston::{
    HONEY, SLIME, head_facing, head_short, head_type, is_moving_piston, is_piston_base,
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
use oxglt_core::{
    block::{Block, ConductorArgs},
    palette::Palette,
};
use oxglt_util::{blockstate::BlockState, direction::Direction};

/// Number of chunk sections in the TUI world: y ranges over `[0, 384)`.
pub const SECTIONS: usize = 24;
/// Highest placeable y (exclusive upper bound of the world).
pub const WORLD_HEIGHT: i32 = 16 * SECTIONS as i32;

/// A full solid cube: a redstone conductor used as support/power target.
/// Mirrors the `SolidBlock` stand-in in the engine tests.
pub struct SolidBlock;

pub static SOLID_BLOCK: SolidBlock = SolidBlock;

/// State id of the solid block, outside the redstone ranges.
pub const SOLID: BlockState = BlockState::new(2000);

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

/// Builds the palette used by the TUI: every engine block plus the solid cube.
pub fn palette() -> Palette<'static, SECTIONS> {
    let mut palette = Palette::new();
    oxglt_blocks::register(&mut palette);
    palette.register(SOLID, &SOLID_BLOCK);
    palette
}

/// A placeable block offered by the selection bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Solid,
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
}

impl BlockKind {
    pub const ALL: [BlockKind; 11] = [
        BlockKind::Solid,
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
    ];

    /// The digit key that selects this block.
    pub const fn key(self) -> char {
        match self {
            BlockKind::Solid => '1',
            BlockKind::Wire => '2',
            BlockKind::Torch => '3',
            BlockKind::WallTorch => '4',
            BlockKind::Repeater => '5',
            BlockKind::Comparator => '6',
            BlockKind::Observer => '7',
            BlockKind::Piston => '8',
            BlockKind::StickyPiston => '9',
            BlockKind::Slime => '0',
            BlockKind::Honey => 'y',
        }
    }

    pub const fn from_key(key: char) -> Option<BlockKind> {
        match key {
            '1' => Some(BlockKind::Solid),
            '2' => Some(BlockKind::Wire),
            '3' => Some(BlockKind::Torch),
            '4' => Some(BlockKind::WallTorch),
            '5' => Some(BlockKind::Repeater),
            '6' => Some(BlockKind::Comparator),
            '7' => Some(BlockKind::Observer),
            '8' => Some(BlockKind::Piston),
            '9' => Some(BlockKind::StickyPiston),
            '0' => Some(BlockKind::Slime),
            'y' => Some(BlockKind::Honey),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            BlockKind::Solid => "Solid",
            BlockKind::Wire => "Wire",
            BlockKind::Torch => "Torch",
            BlockKind::WallTorch => "Wall Torch",
            BlockKind::Repeater => "Repeater",
            BlockKind::Comparator => "Comparator",
            BlockKind::Observer => "Observer",
            BlockKind::Piston => "Piston",
            BlockKind::StickyPiston => "Sticky Piston",
            BlockKind::Slime => "Slime",
            BlockKind::Honey => "Honey",
        }
    }

    /// Whether this block carries a FACING property.
    pub const fn is_directional(self) -> bool {
        matches!(
            self,
            BlockKind::WallTorch
                | BlockKind::Repeater
                | BlockKind::Comparator
                | BlockKind::Observer
                | BlockKind::Piston
                | BlockKind::StickyPiston
        )
    }

    /// Whether FACING is restricted to the horizontal plane. The observer and
    /// the pistons are the directional blocks that can also face up or down.
    pub const fn horizontal_only(self) -> bool {
        matches!(
            self,
            BlockKind::WallTorch | BlockKind::Repeater | BlockKind::Comparator
        )
    }

    /// The state placed for this selection. Directional blocks use `facing`;
    /// the repeater uses `delay` and the comparator `mode`. Torches are placed
    /// lit, like vanilla. Horizontal-only encoders map a vertical facing to
    /// north, but the app normalizes `facing` on selection so the inspector and
    /// the placed state always agree.
    pub const fn state(self, facing: Direction, delay: u8, mode: ComparatorMode) -> BlockState {
        match self {
            BlockKind::Solid => SOLID,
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
        }
    }
}

/// Human-readable name of the block a state belongs to.
pub fn block_name(state: BlockState) -> &'static str {
    if state == BlockState::AIR {
        "Air"
    } else if state == SOLID {
        "Solid Block"
    } else if is_wire(state) {
        "Redstone Wire"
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
    } else {
        "Unknown Block"
    }
}

/// Compact name for log lines, which are clipped to the panel width.
pub fn short_name(state: BlockState) -> &'static str {
    if state == BlockState::AIR {
        "air"
    } else if state == SOLID {
        "solid"
    } else if is_wire(state) {
        "wire"
    } else if is_torch(state) {
        "torch"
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

/// Decoded property lines for the inspector, e.g. `power: 12` for a wire.
pub fn describe_state(state: BlockState) -> Vec<String> {
    if state == BlockState::AIR {
        return vec!["(empty)".to_string()];
    }
    if state == SOLID {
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
            format!(
                "type: {}",
                match head_type(state) {
                    oxglt_blocks::piston::PistonType::Default => "default",
                    oxglt_blocks::piston::PistonType::Sticky => "sticky",
                }
            ),
            format!("short: {}", yes_no(head_short(state))),
        ];
    }
    if is_moving_piston(state) {
        return vec![
            format!("facing: {}", direction_name(moving_facing(state))),
            format!(
                "type: {}",
                match moving_type(state) {
                    oxglt_blocks::piston::PistonType::Default => "default",
                    oxglt_blocks::piston::PistonType::Sticky => "sticky",
                }
            ),
        ];
    }
    if state == SLIME || state == HONEY {
        return vec!["sticky (piston)".to_string()];
    }
    vec!["(no properties)".to_string()]
}

pub const fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

/// Rotates a horizontal facing clockwise seen from above (N -> E -> S -> W).
/// Vertical directions map to north.
pub const fn rotate_horizontal(facing: Direction) -> Direction {
    match facing {
        Direction::North => Direction::East,
        Direction::East => Direction::South,
        Direction::South => Direction::West,
        _ => Direction::North,
    }
}

/// Cycles through all six directions in `Direction::ALL` order
/// (down -> up -> north -> south -> west -> east), for the observer.
pub const fn rotate_all(facing: Direction) -> Direction {
    match facing {
        Direction::Down => Direction::Up,
        Direction::Up => Direction::North,
        Direction::North => Direction::South,
        Direction::South => Direction::West,
        Direction::West => Direction::East,
        Direction::East => Direction::Down,
    }
}

#[cfg(test)]
mod tests;
