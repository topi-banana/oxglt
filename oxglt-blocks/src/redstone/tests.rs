use super::*;
use comparator::{ComparatorMode, comparator_output, comparator_powered, comparator_state};
use observer::{observer_powered, observer_state};
use oxglt_core::{
    block::{Block, ConductorArgs, FaceSturdyArgs},
    cluster::Cluster,
};
use oxglt_util::{direction::Direction, pos::BlockPos};
use repeater::{is_repeater, repeater_locked, repeater_powered, repeater_state};
use torch::{torch_lit, torch_state};
use wall_torch::wall_torch_state;
use wire::{WireState, wire_power};

/// A full solid cube: a redstone conductor used as support/power target.
struct SolidBlock;
impl<const N: usize> Block<N> for SolidBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        true
    }
}
const SOLID: BlockState = BlockState::new(2000);
const DEFAULT_WIRE: BlockState = WireState {
    power: 0,
    north: RedstoneSide::None,
    east: RedstoneSide::None,
    south: RedstoneSide::None,
    west: RedstoneSide::None,
}
.encode();

fn cluster() -> Cluster<'static, 24> {
    let mut palette = Palette::new();
    register(&mut palette);
    palette.register(SOLID, &SolidBlock);
    Cluster::new(palette)
}

fn pos(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn power_at(cluster: &Cluster<'static, 24>, x: i32) -> u8 {
    wire_power(cluster.get_block_state(pos(x, 1, 0)).unwrap())
}

#[test]
fn wire_power_decays_along_a_line() {
    let mut c = cluster();
    for x in 0..6 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    for x in 1..6 {
        c.set_block(pos(x, 1, 0), DEFAULT_WIRE, 3);
    }
    // A lit torch feeds the first wire with 15; each subsequent wire loses 1.
    c.set_block(pos(0, 1, 0), torch_state(true), 3);

    for (x, expected) in (1..6).zip([15, 14, 13, 12, 11]) {
        assert_eq!(power_at(&c, x), expected, "wire at x={x}");
    }
}

#[test]
fn wire_breaks_when_support_removed() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
    assert!(wire::is_wire(c.get_block_state(pos(0, 1, 0)).unwrap()));

    c.set_block(pos(0, 0, 0), BlockState::AIR, 3);
    assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
}

#[test]
fn wire_connects_to_signal_source_and_climbs_to_wire_above_step() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(-1, 0, 0), SOLID, 3);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    // A wire on top of the step is what makes the main wire climb up it.
    c.set_block(pos(1, 2, 0), DEFAULT_WIRE, 3);
    c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
    // Torch to the west -> SIDE connection.
    c.set_block(pos(-1, 1, 0), torch_state(true), 3);

    let wire = WireState::decode(c.get_block_state(pos(0, 1, 0)).unwrap());
    assert_eq!(wire.west, RedstoneSide::Side);
    assert_eq!(wire.east, RedstoneSide::Up);
}

#[test]
fn torch_powers_above_but_not_its_attachment() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(pos(0, 2, 0), SOLID, 3);

    // The block above the torch is powered...
    assert_eq!(c.get_signal(pos(0, 2, 0), Direction::Down), 15);
    // ...but the attachment below is not.
    assert_eq!(c.get_signal(pos(0, 0, 0), Direction::Up), 0);
}

#[test]
fn torch_turns_off_when_attachment_powered() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    assert!(torch_lit(c.get_block_state(pos(0, 1, 0)).unwrap()));

    // Power the attachment from the side with another torch.
    c.set_block(pos(1, -1, 0), SOLID, 3);
    c.set_block(pos(1, 0, 0), torch_state(true), 3);
    // Notify the torch so it re-evaluates (vanilla reaches it via updates).
    c.set_block(pos(1, 1, 0), SOLID, 3);

    c.tick();
    c.tick();
    assert!(!torch_lit(c.get_block_state(pos(0, 1, 0)).unwrap()));
}

#[test]
fn torch_burns_out_when_toggled_too_frequently() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(pos(1, -1, 0), SOLID, 3);

    // Drive a fast clock: power/unpower the attachment and notify the torch.
    for _ in 0..10 {
        c.set_block(pos(1, 0, 0), torch_state(true), 3);
        c.set_block(pos(1, 1, 0), SOLID, 3);
        c.tick();
        c.tick();
        c.set_block(pos(1, 0, 0), BlockState::AIR, 3);
        c.set_block(pos(1, 1, 0), BlockState::AIR, 3);
        c.tick();
        c.tick();
    }

    // After 8+ toggles within 60 ticks the torch burns out and stays off
    // even though the attachment is no longer powered.
    assert!(!torch_lit(c.get_block_state(pos(0, 1, 0)).unwrap()));
    assert!(c.is_torch_toggled_too_frequently(pos(0, 1, 0), false));
}

#[test]
fn repeater_delays_then_outputs_full_strength() {
    let mut c = cluster();
    for x in 0..3 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    // Torch feeds the repeater input (west); the output wire sits east.
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(
        pos(1, 1, 0),
        repeater_state(Direction::West, 1, false, false),
        3,
    );
    c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3);

    assert!(!repeater_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
    assert_eq!(power_at(&c, 2), 0);

    c.tick();
    c.tick();
    assert!(repeater_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
    assert_eq!(power_at(&c, 2), 15);
}

#[test]
fn repeater_turns_off_when_input_removed() {
    let mut c = cluster();
    for x in 0..3 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(
        pos(1, 1, 0),
        repeater_state(Direction::West, 1, false, false),
        3,
    );
    c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3);
    c.tick();
    c.tick();
    assert!(repeater_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));

    c.set_block(pos(0, 1, 0), BlockState::AIR, 3);
    c.tick();
    c.tick();
    c.tick();
    assert!(!repeater_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
    assert_eq!(power_at(&c, 2), 0);
}

#[test]
fn repeater_locks_and_holds_state_against_side_repeater() {
    let mut c = cluster();
    for p in [pos(0, 0, 0), pos(1, 0, 0), pos(1, 0, 1), pos(1, 0, 2)] {
        c.set_block(p, SOLID, 3);
    }
    // B faces south so its output points north into A's side; power it first.
    c.set_block(pos(1, 1, 2), torch_state(true), 3);
    c.set_block(
        pos(1, 1, 1),
        repeater_state(Direction::South, 1, false, false),
        3,
    );
    for _ in 0..4 {
        c.tick();
    }
    assert!(repeater_powered(c.get_block_state(pos(1, 1, 1)).unwrap()));

    // A has a live input but is locked by B, so it must stay off.
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(
        pos(1, 1, 0),
        repeater_state(Direction::West, 1, false, false),
        3,
    );
    for _ in 0..4 {
        c.tick();
    }
    assert!(repeater_locked(c.get_block_state(pos(1, 1, 0)).unwrap()));
    assert!(!repeater_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
}

#[test]
fn repeater_breaks_when_support_removed() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(
        pos(0, 1, 0),
        repeater_state(Direction::North, 1, false, false),
        3,
    );
    assert!(is_repeater(c.get_block_state(pos(0, 1, 0)).unwrap()));

    c.set_block(pos(0, 0, 0), BlockState::AIR, 3);
    assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
}

#[test]
fn comparator_compare_mode_passes_input_strength() {
    let mut c = cluster();
    for x in 0..5 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    // Torch -> wire(15) -> wire(14) feeds the comparator input; output east.
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(pos(1, 1, 0), DEFAULT_WIRE, 3);
    c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3);
    c.set_block(
        pos(3, 1, 0),
        comparator_state(Direction::West, ComparatorMode::Compare, false, 0),
        3,
    );
    c.set_block(pos(4, 1, 0), DEFAULT_WIRE, 3);
    for _ in 0..4 {
        c.tick();
    }
    assert!(comparator_powered(c.get_block_state(pos(3, 1, 0)).unwrap()));
    // Unlike a repeater, the comparator emits the input strength (14), not 15.
    assert_eq!(power_at(&c, 4), 14);
    assert_eq!(
        comparator_output(c.get_block_state(pos(3, 1, 0)).unwrap()),
        14
    );
}

#[test]
fn comparator_turns_off_when_input_removed() {
    let mut c = cluster();
    for x in 0..3 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(
        pos(1, 1, 0),
        comparator_state(Direction::West, ComparatorMode::Compare, false, 0),
        3,
    );
    c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3);
    for _ in 0..3 {
        c.tick();
    }
    assert!(comparator_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));

    c.set_block(pos(0, 1, 0), BlockState::AIR, 3);
    for _ in 0..4 {
        c.tick();
    }
    assert!(!comparator_powered(
        c.get_block_state(pos(1, 1, 0)).unwrap()
    ));
    assert_eq!(power_at(&c, 2), 0);
}

#[test]
fn comparator_mode_changes_equal_input_output() {
    let setup = |mode| {
        let mut c = cluster();
        for p in [pos(0, 0, 0), pos(1, 0, 0), pos(1, 0, 1), pos(2, 0, 0)] {
            c.set_block(p, SOLID, 3);
        }
        c.set_block(pos(0, 1, 0), torch_state(true), 3); // input (west) = 15
        c.set_block(pos(1, 1, 1), torch_state(true), 3); // side (south) = 15
        c.set_block(
            pos(1, 1, 0),
            comparator_state(Direction::West, mode, false, 0),
            3,
        );
        c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3); // output (east)
        for _ in 0..4 {
            c.tick();
        }
        c
    };
    // Equal input and side: COMPARE passes the input through, SUBTRACT is off.
    let compare = setup(ComparatorMode::Compare);
    assert!(comparator_powered(
        compare.get_block_state(pos(1, 1, 0)).unwrap()
    ));
    assert_eq!(power_at(&compare, 2), 15);
    let subtract = setup(ComparatorMode::Subtract);
    assert!(!comparator_powered(
        subtract.get_block_state(pos(1, 1, 0)).unwrap()
    ));
    assert_eq!(power_at(&subtract, 2), 0);
}

#[test]
fn comparator_subtract_mode_subtracts_side_signal() {
    let mut c = cluster();
    for p in [
        pos(0, 0, 0),
        pos(1, 0, 0),
        pos(1, 0, 1),
        pos(1, 0, 2),
        pos(1, 0, 3),
        pos(2, 0, 0),
    ] {
        c.set_block(p, SOLID, 3);
    }
    c.set_block(pos(0, 1, 0), torch_state(true), 3); // input (west) = 15
    // Side chain south of the comparator: torch -> wire(15) -> wire(14).
    c.set_block(pos(1, 1, 3), torch_state(true), 3);
    c.set_block(pos(1, 1, 2), DEFAULT_WIRE, 3);
    c.set_block(pos(1, 1, 1), DEFAULT_WIRE, 3);
    c.set_block(
        pos(1, 1, 0),
        comparator_state(Direction::West, ComparatorMode::Subtract, false, 0),
        3,
    );
    c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3); // output (east)
    for _ in 0..6 {
        c.tick();
    }
    assert!(comparator_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
    assert_eq!(power_at(&c, 2), 1); // 15 - 14
}

#[test]
fn comparator_breaks_when_support_removed() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(
        pos(0, 1, 0),
        comparator_state(Direction::North, ComparatorMode::Compare, false, 0),
        3,
    );
    assert!(comparator::is_comparator(
        c.get_block_state(pos(0, 1, 0)).unwrap()
    ));

    c.set_block(pos(0, 0, 0), BlockState::AIR, 3);
    assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
}

#[test]
fn observer_pulses_when_watched_block_changes() {
    let mut c = cluster();
    for p in [pos(0, 0, 0), pos(2, 0, 0)] {
        c.set_block(p, SOLID, 3);
    }
    // Observer watches west (0,1,0); its output wire sits east (2,1,0).
    c.set_block(pos(1, 1, 0), observer_state(Direction::West, false), 3);
    c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3);
    // Placing a torch on the watched block triggers the pulse.
    c.set_block(pos(0, 1, 0), torch_state(true), 3);

    c.tick();
    c.tick();
    assert!(observer_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
    assert_eq!(power_at(&c, 2), 15);

    // The pulse ends two ticks later.
    c.tick();
    c.tick();
    assert!(!observer_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
    assert_eq!(power_at(&c, 2), 0);
}

#[test]
fn observer_ignores_changes_on_other_sides() {
    let mut c = cluster();
    c.set_block(pos(1, 1, 0), observer_state(Direction::West, false), 3);
    // A change on the output (east) side is not the watched (west) block.
    c.set_block(pos(2, 1, 0), SOLID, 3);
    for _ in 0..3 {
        c.tick();
    }
    assert!(!observer_powered(c.get_block_state(pos(1, 1, 0)).unwrap()));
}

#[test]
fn observer_pulses_when_watched_repeater_turns_on() {
    let mut c = cluster();
    for x in 0..4 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(
        pos(1, 1, 0),
        repeater_state(Direction::West, 1, false, false),
        3,
    );
    // Observer watches the repeater to its west; output wire further east.
    c.set_block(pos(2, 1, 0), observer_state(Direction::West, false), 3);
    c.set_block(pos(3, 1, 0), DEFAULT_WIRE, 3);

    // Repeater turns on after its delay, then the observer pulse follows.
    for _ in 0..3 {
        c.tick();
    }
    assert!(observer_powered(c.get_block_state(pos(2, 1, 0)).unwrap()));
    assert_eq!(power_at(&c, 3), 15);
}

#[test]
fn observer_watches_vertical_directions() {
    let mut c = cluster();
    // Facing down, the observer watches the block directly below it.
    c.set_block(pos(0, 2, 0), observer_state(Direction::Down, false), 3);
    c.set_block(pos(0, 1, 0), SOLID, 3);
    c.tick();
    c.tick();
    assert!(observer_powered(c.get_block_state(pos(0, 2, 0)).unwrap()));
}

#[test]
fn wire_powers_support_but_not_block_above() {
    let mut c = cluster();
    // A torch feeds the wire at (0,1,0) to 15.
    c.set_block(pos(-1, 0, 0), SOLID, 3);
    c.set_block(pos(-1, 1, 0), torch_state(true), 3);
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
    // A solid block directly above the wire.
    c.set_block(pos(0, 2, 0), SOLID, 3);
    c.tick();
    c.tick();

    assert_eq!(wire_power(c.get_block_state(pos(0, 1, 0)).unwrap()), 15);
    // Vanilla weakly powers the support the dust sits on...
    assert_eq!(c.get_signal(pos(0, 0, 0), Direction::Up), 15);
    // ...but never the block directly above the dust.
    assert_eq!(c.get_signal(pos(0, 2, 0), Direction::Down), 0);
}

#[test]
fn components_survive_on_sturdy_non_conductor() {
    // Glowstone/glass-like: a sturdy top face that does not conduct redstone.
    struct SturdyNonConductor;
    impl<const N: usize> Block<N> for SturdyNonConductor {
        fn is_redstone_conductor(&self, _: ConductorArgs<'_, N>) -> bool {
            false
        }
        fn is_face_sturdy(&self, args: FaceSturdyArgs<'_, N>) -> bool {
            args.direction == Direction::Up
        }
    }
    const STURDY: BlockState = BlockState::new(2001);

    let mut palette = Palette::new();
    register(&mut palette);
    palette.register(SOLID, &SolidBlock);
    palette.register(STURDY, &SturdyNonConductor);
    let mut c: Cluster<'static, 24> = Cluster::new(palette);

    c.set_block(pos(0, 0, 0), STURDY, 3);
    c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
    c.set_block(pos(2, 0, 0), STURDY, 3);
    c.set_block(
        pos(2, 1, 0),
        repeater_state(Direction::North, 1, false, false),
        3,
    );
    c.set_block(pos(4, 0, 0), STURDY, 3);
    c.set_block(
        pos(4, 1, 0),
        comparator_state(Direction::North, ComparatorMode::Compare, false, 0),
        3,
    );

    // Placing neighbors forces each component to re-check canSurvive.
    c.set_block(pos(1, 1, 0), SOLID, 3);
    c.set_block(pos(3, 1, 0), SOLID, 3);
    c.set_block(pos(5, 1, 0), SOLID, 3);

    assert!(wire::is_wire(c.get_block_state(pos(0, 1, 0)).unwrap()));
    assert!(is_repeater(c.get_block_state(pos(2, 1, 0)).unwrap()));
    assert!(comparator::is_comparator(
        c.get_block_state(pos(4, 1, 0)).unwrap()
    ));
}

#[test]
fn redstone_block_is_weak_power_source_and_non_conductor() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), REDSTONE_BLOCK_STATE, 3);

    let state = c.get_block_state(pos(0, 0, 0)).unwrap();
    assert!(is_redstone_block(state));
    assert_eq!(state, redstone_block_state());
    assert!(c.palette().get(state).unwrap().is_signal_source(state));
    for direction in Direction::ALL {
        assert_eq!(c.get_signal(pos(0, 0, 0), direction), 15);
        assert_eq!(c.get_direct_signal(pos(0, 0, 0), direction), 0);
        assert!(c.is_face_sturdy(pos(0, 0, 0), state, direction));
    }
    assert!(!c.is_redstone_conductor(pos(0, 0, 0), state));
    assert_eq!(
        c.palette().get(state).unwrap().piston_push_reaction(state),
        oxglt_core::block::PushReaction::Normal
    );
}

#[test]
fn redstone_block_powers_adjacent_wire_and_connects_sideways() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), REDSTONE_BLOCK_STATE, 3);
    c.set_block(pos(1, 0, 0), SOLID, 3);
    c.set_block(pos(1, 1, 0), DEFAULT_WIRE, 3);

    let wire = WireState::decode(c.get_block_state(pos(1, 1, 0)).unwrap());
    assert_eq!(wire.west, RedstoneSide::Side);
    assert_eq!(wire.power, 15);
    assert!(!c.is_redstone_conductor(pos(0, 1, 0), REDSTONE_BLOCK_STATE));
}

#[test]
fn redstone_block_does_not_power_through_a_conductor() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), REDSTONE_BLOCK_STATE, 3);
    c.set_block(pos(1, 0, 0), SOLID, 3);
    c.set_block(pos(1, 1, 0), DEFAULT_WIRE, 3);

    // The solid block beside the redstone block is not strongly powered, so
    // dust on top of it stays unpowered.
    assert_eq!(c.get_signal(pos(1, 0, 0), Direction::Up), 0);
    assert_eq!(power_at(&c, 1), 0);
}

#[test]
fn comparator_reads_redstone_block_as_side_input() {
    let mut c = cluster();
    for p in [pos(0, 0, 0), pos(1, 0, 0), pos(1, 0, 1), pos(2, 0, 0)] {
        c.set_block(p, SOLID, 3);
    }
    c.set_block(pos(0, 1, 0), torch_state(true), 3); // input (west) = 15
    c.set_block(pos(1, 1, 1), REDSTONE_BLOCK_STATE, 3); // side (south) = 15
    c.set_block(
        pos(1, 1, 0),
        comparator_state(Direction::West, ComparatorMode::Subtract, false, 0),
        3,
    );
    c.set_block(pos(2, 1, 0), DEFAULT_WIRE, 3);
    for _ in 0..4 {
        c.tick();
    }
    assert!(!comparator_powered(
        c.get_block_state(pos(1, 1, 0)).unwrap()
    ));
    assert_eq!(power_at(&c, 2), 0);
}

#[test]
fn redstone_block_powers_and_turns_off_attached_torch() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), REDSTONE_BLOCK_STATE, 3);
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.tick();
    c.tick();
    assert!(!torch_lit(c.get_block_state(pos(0, 1, 0)).unwrap()));
}

#[test]
fn wire_updates_shape_without_neighbor_flag() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
    c.set_block(pos(-1, 0, 0), SOLID, 3);

    // An isolated placed wire gets the cross state from placement's
    // `getStateForPlacement` (`crossState` input); vanilla connects both axes.
    let before = WireState::decode(c.get_block_state(pos(0, 1, 0)).unwrap());
    assert!(before.west.is_connected());
    assert!(before.north.is_connected());

    // Internal state changes use flag 2 only; vanilla still sends shape
    // updates to neighbors.
    c.set_block(pos(-1, 1, 0), torch_state(true), 2);
    let connected = WireState::decode(c.get_block_state(pos(0, 1, 0)).unwrap());
    assert_eq!(connected.west, RedstoneSide::Side);
    assert_eq!(connected.north, RedstoneSide::None);
    assert_eq!(connected.south, RedstoneSide::None);

    c.set_block(pos(-1, 1, 0), BlockState::AIR, 2);
    let disconnected = WireState::decode(c.get_block_state(pos(0, 1, 0)).unwrap());
    assert_eq!(disconnected.west, RedstoneSide::Side);
    assert_eq!(disconnected.north, RedstoneSide::Side);
    assert_eq!(disconnected.south, RedstoneSide::Side);
}

#[test]
fn wire_breaks_when_support_removed_without_neighbor_flag() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
    c.set_block(pos(0, 0, 0), BlockState::AIR, 2);
    assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
}

#[test]
fn repeater_lock_shape_update_runs_without_neighbor_flag() {
    let mut c = cluster();
    for x in 0..=1 {
        for z in 0..=1 {
            c.set_block(pos(x, 0, z), SOLID, 3);
        }
    }
    // B is south of A, facing south, so its output feeds A's side input.
    c.set_block(
        pos(0, 1, 1),
        repeater_state(Direction::South, 1, false, false),
        3,
    );
    c.set_block(
        pos(0, 1, 0),
        repeater_state(Direction::West, 1, false, false),
        3,
    );
    assert!(!repeater_locked(c.get_block_state(pos(0, 1, 0)).unwrap()));

    // Toggling B's POWERED with flag 2 still shape-updates A's LOCKED state.
    c.set_block(
        pos(0, 1, 1),
        repeater_state(Direction::South, 1, false, true),
        2,
    );
    assert!(repeater_locked(c.get_block_state(pos(0, 1, 0)).unwrap()));

    c.set_block(
        pos(0, 1, 1),
        repeater_state(Direction::South, 1, false, false),
        2,
    );
    assert!(!repeater_locked(c.get_block_state(pos(0, 1, 0)).unwrap()));
}

#[test]
fn repeater_and_comparator_break_without_neighbor_flag() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 0, 1), SOLID, 3);
    c.set_block(
        pos(0, 1, 0),
        repeater_state(Direction::North, 1, false, false),
        3,
    );
    c.set_block(
        pos(0, 1, 1),
        comparator_state(Direction::North, ComparatorMode::Compare, false, 0),
        3,
    );
    c.set_block(pos(0, 0, 1), BlockState::AIR, 2);
    assert_eq!(c.get_block_state(pos(0, 1, 1)), Some(BlockState::AIR));
    c.set_block(pos(0, 0, 0), BlockState::AIR, 2);
    assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
}

#[test]
fn torch_breaks_when_support_removed_without_neighbor_flag() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), torch_state(true), 3);
    c.set_block(pos(0, 0, 0), BlockState::AIR, 2);
    assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
}

#[test]
fn wall_torch_breaks_when_attachment_removed_without_neighbor_flag() {
    let mut c = cluster();
    c.set_block(pos(-1, 1, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), wall_torch_state(Direction::East, true), 3);
    c.set_block(pos(-1, 1, 0), BlockState::AIR, 2);
    assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
}
