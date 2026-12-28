//! Parsing and formatting of block states for the JavaScript API.
//!
//! States are written like Minecraft block-state arguments, for example
//! `stone`, `sticky_piston[facing=east]` or
//! `redstone_wire[north=side,power=15]`. Block names and property values are
//! case-insensitive; omitted properties keep their vanilla defaults.

use std::{collections::BTreeMap, fmt::Write as _};

use oxglt_blocks::{
    NoteBlockInstrument,
    glass_pane::{GlassPaneState, glass_pane_state, is_glass_pane},
    note_block::{
        is_note_block, note_block_instrument, note_block_note, note_block_powered, note_block_state,
    },
    piston::{
        HONEY, PistonType, SLIME, head_facing, head_short, head_state, head_type, is_moving_piston,
        is_piston_base, is_piston_head, is_sticky_piston, moving_facing, moving_state, moving_type,
        piston_extended, piston_facing, piston_state,
    },
    redstone::{
        RedstoneSide,
        comparator::{
            ComparatorMode, comparator_facing, comparator_mode, comparator_output,
            comparator_powered, comparator_state, is_comparator,
        },
        observer::{is_observer, observer_facing, observer_powered, observer_state},
        repeater::{
            is_repeater, repeater_delay, repeater_facing, repeater_locked, repeater_powered,
            repeater_state,
        },
        torch::{is_torch, torch_lit, torch_state},
        wall_torch::{is_wall_torch, wall_torch_facing, wall_torch_lit, wall_torch_state},
        wire::{WireState, is_wire},
    },
    tnt::{is_tnt, tnt_state, tnt_unstable},
};
use oxglt_render::blocks::{BRICKS, OAK_PLANKS, STONE, TINTED_GLASS};
use oxglt_util::{blockstate::BlockState, direction::Direction};

type Props = BTreeMap<String, String>;

const REDSTONE_BLOCK_STATE: BlockState = oxglt_blocks::redstone::REDSTONE_BLOCK_STATE;

/// Parses a block-state string into a [`BlockState`].
pub(crate) fn parse_block_state(input: &str) -> Result<BlockState, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("block state must not be empty".to_string());
    }
    let lowered = trimmed.to_ascii_lowercase();
    let (name, mut props) = match lowered.find('[') {
        Some(open) => {
            if !lowered.ends_with(']') {
                return Err(format!(
                    "invalid block state '{trimmed}': missing closing ']'"
                ));
            }
            let inside = &lowered[open + 1..lowered.len() - 1];
            if inside.contains('[') || inside.contains(']') {
                return Err(format!(
                    "invalid block state '{trimmed}': unexpected bracket in properties"
                ));
            }
            (lowered[..open].trim(), parse_properties(inside, trimmed)?)
        }
        None => {
            if lowered.contains(']') {
                return Err(format!("invalid block state '{trimmed}': unexpected ']'"));
            }
            (lowered.trim(), Props::new())
        }
    };
    if name.is_empty() {
        return Err(format!(
            "invalid block state '{trimmed}': missing block name"
        ));
    }

    let state = match name {
        "air" => {
            finish(name, props)?;
            BlockState::AIR
        }
        "stone" => {
            finish(name, props)?;
            STONE
        }
        "oak_planks" | "oak_plank" => {
            finish(name, props)?;
            OAK_PLANKS
        }
        "bricks" | "brick" => {
            finish(name, props)?;
            BRICKS
        }
        "tinted_glass" => {
            finish(name, props)?;
            TINTED_GLASS
        }
        "slime_block" | "slime" => {
            finish(name, props)?;
            SLIME
        }
        "honey_block" | "honey" => {
            finish(name, props)?;
            HONEY
        }
        "redstone_block" | "block_of_redstone" => {
            finish(name, props)?;
            REDSTONE_BLOCK_STATE
        }
        "glass_pane" | "pane" => {
            let north = take_bool(&mut props, name, "north", false)?;
            let east = take_bool(&mut props, name, "east", false)?;
            let south = take_bool(&mut props, name, "south", false)?;
            let west = take_bool(&mut props, name, "west", false)?;
            let waterlogged = take_bool(&mut props, name, "waterlogged", false)?;
            finish(name, props)?;
            glass_pane_state(north, east, south, west, waterlogged)
        }
        "redstone_wire" | "wire" | "redstone_dust" => {
            let north = take_side(&mut props, name, "north", RedstoneSide::None)?;
            let east = take_side(&mut props, name, "east", RedstoneSide::None)?;
            let south = take_side(&mut props, name, "south", RedstoneSide::None)?;
            let west = take_side(&mut props, name, "west", RedstoneSide::None)?;
            let power = take_u8(&mut props, name, "power", 0, 0, 15)?;
            finish(name, props)?;
            WireState {
                power,
                north,
                east,
                south,
                west,
            }
            .encode()
        }
        "redstone_torch" | "torch" => {
            let lit = take_bool(&mut props, name, "lit", true)?;
            finish(name, props)?;
            torch_state(lit)
        }
        "redstone_wall_torch" | "wall_torch" => {
            let facing = take_direction(&mut props, name, "facing", Direction::North, true)?;
            let lit = take_bool(&mut props, name, "lit", true)?;
            finish(name, props)?;
            wall_torch_state(facing, lit)
        }
        "repeater" | "redstone_repeater" => {
            let facing = take_direction(&mut props, name, "facing", Direction::North, true)?;
            let delay = take_u8(&mut props, name, "delay", 1, 1, 4)?;
            let locked = take_bool(&mut props, name, "locked", false)?;
            let powered = take_bool(&mut props, name, "powered", false)?;
            finish(name, props)?;
            repeater_state(facing, delay, locked, powered)
        }
        "comparator" | "redstone_comparator" => {
            let facing = take_direction(&mut props, name, "facing", Direction::North, true)?;
            let mode = match props.remove("mode") {
                None => ComparatorMode::Compare,
                Some(value) => match value.as_str() {
                    "compare" => ComparatorMode::Compare,
                    "subtract" => ComparatorMode::Subtract,
                    other => {
                        return Err(format!(
                            "invalid value '{other}' for 'mode' on '{name}': expected compare or subtract"
                        ));
                    }
                },
            };
            let powered = take_bool(&mut props, name, "powered", false)?;
            let output = take_u8(&mut props, name, "output", 0, 0, 15)?;
            finish(name, props)?;
            comparator_state(facing, mode, powered, output)
        }
        "observer" => {
            let facing = take_direction(&mut props, name, "facing", Direction::North, false)?;
            let powered = take_bool(&mut props, name, "powered", false)?;
            finish(name, props)?;
            observer_state(facing, powered)
        }
        "piston" | "sticky_piston" => {
            let facing = take_direction(&mut props, name, "facing", Direction::North, false)?;
            let extended = take_bool(&mut props, name, "extended", false)?;
            finish(name, props)?;
            piston_state(facing, extended, name == "sticky_piston")
        }
        "piston_head" => {
            let facing = take_direction(&mut props, name, "facing", Direction::North, false)?;
            let ty = take_piston_type(&mut props, name)?;
            let short = take_bool(&mut props, name, "short", false)?;
            finish(name, props)?;
            head_state(facing, ty, short)
        }
        "moving_piston" => {
            let facing = take_direction(&mut props, name, "facing", Direction::North, false)?;
            let ty = take_piston_type(&mut props, name)?;
            finish(name, props)?;
            moving_state(facing, ty)
        }
        "note_block" => {
            let instrument = take_instrument(&mut props, name)?;
            let powered = take_bool(&mut props, name, "powered", false)?;
            let note = take_u8(&mut props, name, "note", 0, 0, 24)?;
            finish(name, props)?;
            note_block_state(instrument, powered, note)
        }
        "tnt" => {
            let unstable = take_bool(&mut props, name, "unstable", false)?;
            finish(name, props)?;
            tnt_state(unstable)
        }
        other => {
            return Err(format!(
                "unknown block '{other}' (expected stone, oak_planks, bricks, tinted_glass, slime_block, honey_block, redstone_block, glass_pane, redstone_wire, redstone_torch, redstone_wall_torch, repeater, comparator, observer, piston, sticky_piston, piston_head, moving_piston, note_block, tnt or air)"
            ));
        }
    };
    Ok(state)
}

fn parse_properties(inside: &str, original: &str) -> Result<Props, String> {
    let mut props = Props::new();
    if inside.trim().is_empty() {
        return Ok(props);
    }
    for part in inside.split(',') {
        let Some((key, value)) = part.split_once('=') else {
            return Err(format!(
                "invalid property '{}' in block state '{original}': expected key=value",
                part.trim()
            ));
        };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() || value.is_empty() {
            return Err(format!(
                "invalid property '{}' in block state '{original}': expected key=value",
                part.trim()
            ));
        }
        if props.insert(key.to_string(), value.to_string()).is_some() {
            return Err(format!(
                "duplicate property '{key}' in block state '{original}'"
            ));
        }
    }
    Ok(props)
}

fn finish(name: &str, props: Props) -> Result<(), String> {
    if let Some((key, _)) = props.into_iter().next() {
        Err(format!("unknown property '{key}' for block '{name}'"))
    } else {
        Ok(())
    }
}

fn take_bool(props: &mut Props, name: &str, key: &str, default: bool) -> Result<bool, String> {
    match props.remove(key) {
        None => Ok(default),
        Some(value) => match value.as_str() {
            "true" | "1" | "yes" => Ok(true),
            "false" | "0" | "no" => Ok(false),
            _ => Err(format!(
                "invalid value '{value}' for '{key}' on '{name}': expected true or false"
            )),
        },
    }
}

fn take_u8(
    props: &mut Props,
    name: &str,
    key: &str,
    default: u8,
    min: u8,
    max: u8,
) -> Result<u8, String> {
    match props.remove(key) {
        None => Ok(default),
        Some(value) => {
            let parsed = value.parse::<u8>().map_err(|_| {
                format!(
                    "invalid value '{value}' for '{key}' on '{name}': expected an integer in {min}..={max}"
                )
            })?;
            if parsed < min || parsed > max {
                return Err(format!(
                    "invalid value '{value}' for '{key}' on '{name}': expected an integer in {min}..={max}"
                ));
            }
            Ok(parsed)
        }
    }
}

fn take_direction(
    props: &mut Props,
    name: &str,
    key: &str,
    default: Direction,
    horizontal_only: bool,
) -> Result<Direction, String> {
    match props.remove(key) {
        None => Ok(default),
        Some(value) => {
            let direction = parse_direction(&value).ok_or_else(|| {
                format!(
                    "invalid direction '{value}' for '{key}' on '{name}': expected down, up, north, south, west or east"
                )
            })?;
            if horizontal_only && !direction.is_horizontal() {
                return Err(format!(
                    "'{key}' on '{name}' must be horizontal (north, south, west or east)"
                ));
            }
            Ok(direction)
        }
    }
}

fn parse_direction(value: &str) -> Option<Direction> {
    match value {
        "down" => Some(Direction::Down),
        "up" => Some(Direction::Up),
        "north" => Some(Direction::North),
        "south" => Some(Direction::South),
        "west" => Some(Direction::West),
        "east" => Some(Direction::East),
        _ => None,
    }
}

const fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn take_side(
    props: &mut Props,
    name: &str,
    key: &str,
    default: RedstoneSide,
) -> Result<RedstoneSide, String> {
    match props.remove(key) {
        None => Ok(default),
        Some(value) => match value.as_str() {
            "none" => Ok(RedstoneSide::None),
            "side" => Ok(RedstoneSide::Side),
            "up" => Ok(RedstoneSide::Up),
            _ => Err(format!(
                "invalid value '{value}' for '{key}' on '{name}': expected none, side or up"
            )),
        },
    }
}

const fn side_name(side: RedstoneSide) -> &'static str {
    match side {
        RedstoneSide::None => "none",
        RedstoneSide::Side => "side",
        RedstoneSide::Up => "up",
    }
}

fn take_instrument(props: &mut Props, name: &str) -> Result<NoteBlockInstrument, String> {
    match props.remove("instrument") {
        None => Ok(NoteBlockInstrument::Harp),
        Some(value) => NoteBlockInstrument::from_serialized_name(&value).ok_or_else(|| {
            format!("invalid value '{value}' for 'instrument' on '{name}': expected a note block instrument")
        }),
    }
}

fn take_piston_type(props: &mut Props, name: &str) -> Result<PistonType, String> {
    match props.remove("type") {
        None => Ok(PistonType::Default),
        Some(value) => match value.as_str() {
            "normal" | "default" => Ok(PistonType::Default),
            "sticky" => Ok(PistonType::Sticky),
            other => Err(format!(
                "invalid value '{other}' for 'type' on '{name}': expected normal or sticky"
            )),
        },
    }
}

const fn piston_type_name(ty: PistonType) -> &'static str {
    match ty {
        PistonType::Default => "normal",
        PistonType::Sticky => "sticky",
    }
}

/// Formats a [`BlockState`] back into the canonical block-state string.
pub(crate) fn format_block_state(state: BlockState) -> String {
    let mut out = String::new();
    if state == BlockState::AIR {
        return "air".to_string();
    }
    if state == STONE {
        return "stone".to_string();
    }
    if state == OAK_PLANKS {
        return "oak_planks".to_string();
    }
    if state == BRICKS {
        return "bricks".to_string();
    }
    if state == TINTED_GLASS {
        return "tinted_glass".to_string();
    }
    if state == SLIME {
        return "slime_block".to_string();
    }
    if state == HONEY {
        return "honey_block".to_string();
    }
    if state == REDSTONE_BLOCK_STATE {
        return "redstone_block".to_string();
    }
    if is_glass_pane(state) {
        let pane = GlassPaneState::decode(state);
        let _ = write!(
            out,
            "glass_pane[north={},east={},south={},west={},waterlogged={}]",
            pane.north, pane.east, pane.south, pane.west, pane.waterlogged
        );
        return out;
    }
    if is_wire(state) {
        let wire = WireState::decode(state);
        let _ = write!(
            out,
            "redstone_wire[north={},east={},south={},west={},power={}]",
            side_name(wire.north),
            side_name(wire.east),
            side_name(wire.south),
            side_name(wire.west),
            wire.power
        );
        return out;
    }
    if is_torch(state) {
        let _ = write!(out, "redstone_torch[lit={}]", torch_lit(state));
        return out;
    }
    if is_wall_torch(state) {
        let _ = write!(
            out,
            "redstone_wall_torch[facing={},lit={}]",
            direction_name(wall_torch_facing(state)),
            wall_torch_lit(state)
        );
        return out;
    }
    if is_repeater(state) {
        let _ = write!(
            out,
            "repeater[facing={},delay={},locked={},powered={}]",
            direction_name(repeater_facing(state)),
            repeater_delay(state),
            repeater_locked(state),
            repeater_powered(state)
        );
        return out;
    }
    if is_comparator(state) {
        let mode = match comparator_mode(state) {
            ComparatorMode::Compare => "compare",
            ComparatorMode::Subtract => "subtract",
        };
        let _ = write!(
            out,
            "comparator[facing={},mode={},powered={},output={}]",
            direction_name(comparator_facing(state)),
            mode,
            comparator_powered(state),
            comparator_output(state)
        );
        return out;
    }
    if is_observer(state) {
        let _ = write!(
            out,
            "observer[facing={},powered={}]",
            direction_name(observer_facing(state)),
            observer_powered(state)
        );
        return out;
    }
    if is_piston_base(state) {
        let _ = write!(
            out,
            "{}[facing={},extended={}]",
            if is_sticky_piston(state) {
                "sticky_piston"
            } else {
                "piston"
            },
            direction_name(piston_facing(state)),
            piston_extended(state)
        );
        return out;
    }
    if is_piston_head(state) {
        let _ = write!(
            out,
            "piston_head[facing={},type={},short={}]",
            direction_name(head_facing(state)),
            piston_type_name(head_type(state)),
            head_short(state)
        );
        return out;
    }
    if is_moving_piston(state) {
        let _ = write!(
            out,
            "moving_piston[facing={},type={}]",
            direction_name(moving_facing(state)),
            piston_type_name(moving_type(state))
        );
        return out;
    }
    if is_note_block(state) {
        let _ = write!(
            out,
            "note_block[instrument={},powered={},note={}]",
            note_block_instrument(state).serialized_name(),
            note_block_powered(state),
            note_block_note(state)
        );
        return out;
    }
    if is_tnt(state) {
        let _ = write!(out, "tnt[unstable={}]", tnt_unstable(state));
        return out;
    }
    let _ = write!(out, "unknown#{}", state.raw());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_defaults_and_round_trips() {
        let samples = [
            "air",
            "stone",
            "oak_planks",
            "bricks",
            "tinted_glass",
            "slime_block",
            "honey_block",
            "redstone_block",
            "glass_pane",
            "glass_pane[north=true,east=false,south=true,west=true,waterlogged=true]",
            "pane",
            "sticky_piston[facing=east]",
            "piston[facing=down,extended=true]",
            "observer[facing=up]",
            "repeater[facing=west,delay=3,powered=true]",
            "comparator[facing=south,mode=subtract,powered=true,output=7]",
            "redstone_wire[north=side,east=up,power=15]",
            "redstone_torch[lit=false]",
            "redstone_wall_torch[facing=east,lit=true]",
            "piston_head[facing=north,type=sticky,short=true]",
            "moving_piston[facing=west,type=normal]",
            "note_block",
            "note_block[instrument=basedrum,powered=true,note=12]",
            "note_block[instrument=custom_head,powered=false,note=24]",
            "tnt",
            "tnt[unstable=true]",
        ];
        for sample in samples {
            let parsed = parse_block_state(sample).unwrap_or_else(|e| panic!("{sample}: {e}"));
            let formatted = format_block_state(parsed);
            let reparsed =
                parse_block_state(&formatted).unwrap_or_else(|e| panic!("{formatted}: {e}"));
            assert_eq!(parsed, reparsed, "round trip failed for {sample}");
        }
    }

    #[test]
    fn defaults_match_vanilla() {
        let piston = parse_block_state("sticky_piston").unwrap();
        assert_eq!(
            format_block_state(piston),
            "sticky_piston[facing=north,extended=false]"
        );
        let repeater = parse_block_state("repeater").unwrap();
        assert_eq!(
            format_block_state(repeater),
            "repeater[facing=north,delay=1,locked=false,powered=false]"
        );
        let wire = parse_block_state("wire").unwrap();
        assert_eq!(
            format_block_state(wire),
            "redstone_wire[north=none,east=none,south=none,west=none,power=0]"
        );
        let torch = parse_block_state("redstone_torch").unwrap();
        assert_eq!(format_block_state(torch), "redstone_torch[lit=true]");
        let note_block = parse_block_state("note_block").unwrap();
        assert_eq!(
            format_block_state(note_block),
            "note_block[instrument=harp,powered=false,note=0]"
        );
        let tnt = parse_block_state("tnt").unwrap();
        assert_eq!(format_block_state(tnt), "tnt[unstable=false]");
        let pane = parse_block_state("glass_pane").unwrap();
        assert_eq!(
            format_block_state(pane),
            "glass_pane[north=false,east=false,south=false,west=false,waterlogged=false]"
        );
    }

    #[test]
    fn rejects_invalid_states() {
        for bad in [
            "",
            "dirt",
            "stone[facing=up]",
            "piston[facing=sideways]",
            "repeater[facing=up]",
            "repeater[delay=5]",
            "redstone_wire[power=16]",
            "redstone_wire[north=up,power=0",
            "stone[]extra",
            "piston[facing=up,facing=down]",
            "observer[face=up]",
            "note_block[instrument=kazoo]",
            "note_block[note=25]",
            "tnt[unstable=maybe]",
            "glass_pane[north=maybe]",
            "glass_pane[waterlogged=maybe]",
            "glass_pane[facing=north]",
        ] {
            assert!(parse_block_state(bad).is_err(), "should reject {bad:?}");
        }
    }
}
