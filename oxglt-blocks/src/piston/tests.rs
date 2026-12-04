use super::*;
use crate::redstone::{RedstoneSide, torch::torch_state, wire::WireState};
use moving::{entity_at, final_tick};
use oxglt_core::{
    block::{Block, ConductorArgs},
    cluster::Cluster,
    palette::Palette,
};
use structure::PistonStructureResolver;

/// A full solid cube: a redstone conductor used as support/power target.
struct SolidBlock;
impl<const N: usize> Block<N> for SolidBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        true
    }
}
const SOLID: BlockState = BlockState::new(2000);

fn cluster() -> Cluster<'static, 24> {
    let mut palette = Palette::new();
    crate::register(&mut palette);
    palette.register(SOLID, &SolidBlock);
    Cluster::new(palette)
}

fn pos(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn at<const N: usize>(cluster: &Cluster<'_, N>, p: BlockPos) -> BlockState {
    cluster.get_block_state(p).unwrap_or(BlockState::AIR)
}

/// A piston at (0,1,0) facing east, with floor under it and the torch spot.
fn setup(sticky: bool) -> Cluster<'static, 24> {
    let mut c = cluster();
    for x in -2..=0 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    c.set_block(
        pos(0, 1, 0),
        piston_state(Direction::East, false, sticky),
        3,
    );
    c
}

/// A lit torch west of the piston powers it directly.
fn power_on(c: &mut Cluster<'static, 24>) {
    c.set_block(pos(-1, 1, 0), torch_state(true), 3);
}

fn power_off(c: &mut Cluster<'static, 24>) {
    c.set_block(pos(-1, 1, 0), BlockState::AIR, 3);
}

#[test]
fn state_layout_round_trips() {
    for facing in Direction::ALL {
        for extended in [false, true] {
            for sticky in [false, true] {
                let state = piston_state(facing, extended, sticky);
                assert!(is_piston_base(state));
                assert_eq!(piston_facing(state), facing);
                assert_eq!(piston_extended(state), extended);
                assert_eq!(is_sticky_piston(state), sticky);
                assert_eq!(
                    piston_with_extended(state, !extended),
                    piston_state(facing, !extended, sticky)
                );
            }
        }
        for ty in [PistonType::Default, PistonType::Sticky] {
            for short in [false, true] {
                let state = head_state(facing, ty, short);
                assert!(is_piston_head(state));
                assert_eq!(head_facing(state), facing);
                assert_eq!(head_type(state), ty);
                assert_eq!(head_short(state), short);
            }
            let state = moving_state(facing, ty);
            assert!(is_moving_piston(state));
            assert_eq!(moving_facing(state), facing);
            assert_eq!(moving_type(state), ty);
        }
    }
}

#[test]
fn extension_moves_block_over_three_ticks() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    power_on(&mut c);
    assert_eq!(c.pending_block_events(), 1);
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));

    // Tick 1: the block event fires and both moves start.
    c.tick();
    assert!(piston_extended(at(&c, pos(0, 1, 0))));
    assert!(is_moving_piston(at(&c, pos(1, 1, 0))));
    assert!(is_moving_piston(at(&c, pos(2, 1, 0))));
    let head = entity_at(&c, pos(1, 1, 0)).unwrap();
    assert!(head.source && head.extending);
    assert!(is_piston_head(head.moved_state));
    let pushed = entity_at(&c, pos(2, 1, 0)).unwrap();
    assert!(!pushed.source && pushed.extending);
    assert_eq!(pushed.moved_state, SOLID);

    // Tick 2: progress reaches 1.0 but the move is not finalized yet.
    c.tick();
    assert!(is_moving_piston(at(&c, pos(2, 1, 0))));

    // Tick 3: the entities finalize.
    c.tick();
    let head_state = at(&c, pos(1, 1, 0));
    assert!(is_piston_head(head_state));
    assert_eq!(head_facing(head_state), Direction::East);
    assert_eq!(head_type(head_state), PistonType::Default);
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
    assert!(entity_at(&c, pos(1, 1, 0)).is_none());
    assert!(entity_at(&c, pos(2, 1, 0)).is_none());
}

#[test]
fn normal_piston_retract_leaves_block() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    power_off(&mut c);
    assert_eq!(c.pending_block_events(), 1);
    for _ in 0..3 {
        c.tick();
    }
    let base = at(&c, pos(0, 1, 0));
    assert!(is_piston_base(base) && !piston_extended(base));
    assert_eq!(at(&c, pos(1, 1, 0)), BlockState::AIR);
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
}

#[test]
fn sticky_piston_pulls_block_back() {
    let mut c = setup(true);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
    power_off(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    let base = at(&c, pos(0, 1, 0));
    assert!(is_sticky_piston(base) && !piston_extended(base));
    assert_eq!(at(&c, pos(1, 1, 0)), SOLID);
    assert_eq!(at(&c, pos(2, 1, 0)), BlockState::AIR);
}

#[test]
fn sticky_piston_retracts_cleanly_without_a_block() {
    let mut c = setup(true);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert!(is_piston_head(at(&c, pos(1, 1, 0))));
    power_off(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));
    assert_eq!(at(&c, pos(1, 1, 0)), BlockState::AIR);
}

#[test]
fn push_limit_is_twelve() {
    let mut c = setup(false);
    for x in 1..=12 {
        c.set_block(pos(x, 1, 0), SOLID, 3);
    }
    power_on(&mut c);
    assert_eq!(c.pending_block_events(), 1);
    for _ in 0..3 {
        c.tick();
    }
    assert!(piston_extended(at(&c, pos(0, 1, 0))));
    assert!(is_piston_head(at(&c, pos(1, 1, 0))));
    assert_eq!(at(&c, pos(13, 1, 0)), SOLID);
}

#[test]
fn thirteen_blocks_block_extension() {
    let mut c = setup(false);
    for x in 1..=13 {
        c.set_block(pos(x, 1, 0), SOLID, 3);
    }
    power_on(&mut c);
    assert_eq!(c.pending_block_events(), 0);
    c.tick();
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));
    assert_eq!(at(&c, pos(1, 1, 0)), SOLID);
}

#[test]
fn slime_drags_branching_blocks() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SLIME, 3);
    c.set_block(pos(1, 1, 1), SOLID, 3);
    c.set_block(pos(1, 2, 0), SOLID, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), SLIME);
    assert_eq!(at(&c, pos(2, 1, 1)), SOLID);
    assert_eq!(at(&c, pos(2, 2, 0)), SOLID);
    assert_eq!(at(&c, pos(1, 1, 1)), BlockState::AIR);
    assert_eq!(at(&c, pos(1, 2, 0)), BlockState::AIR);
}

#[test]
fn slime_and_honey_do_not_stick_to_each_other() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SLIME, 3);
    c.set_block(pos(1, 1, 1), HONEY, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), SLIME);
    assert_eq!(at(&c, pos(1, 1, 1)), HONEY);

    // And the reverse: pushing the honey leaves the slime behind.
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), HONEY, 3);
    c.set_block(pos(1, 1, 1), SLIME, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), HONEY);
    assert_eq!(at(&c, pos(1, 1, 1)), SLIME);
}

#[test]
fn honey_drags_branching_blocks() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), HONEY, 3);
    c.set_block(pos(1, 1, 1), SOLID, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), HONEY);
    assert_eq!(at(&c, pos(2, 1, 1)), SOLID);
}

#[test]
fn sticky_pulls_slime_chain() {
    let mut c = setup(true);
    c.set_block(pos(1, 1, 0), SLIME, 3);
    c.set_block(pos(1, 1, 1), SOLID, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), SLIME);
    assert_eq!(at(&c, pos(2, 1, 1)), SOLID);
    power_off(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(1, 1, 0)), SLIME);
    assert_eq!(at(&c, pos(1, 1, 1)), SOLID);
    assert_eq!(at(&c, pos(2, 1, 0)), BlockState::AIR);
    assert_eq!(at(&c, pos(2, 1, 1)), BlockState::AIR);
}

#[test]
fn push_breaks_destroyable_torch_in_front() {
    let mut c = setup(false);
    c.set_block(pos(1, 0, 0), SOLID, 3);
    c.set_block(pos(1, 1, 0), torch_state(true), 3);
    power_on(&mut c);
    assert_eq!(c.pending_block_events(), 1);
    for _ in 0..3 {
        c.tick();
    }
    assert!(piston_extended(at(&c, pos(0, 1, 0))));
    assert!(is_piston_head(at(&c, pos(1, 1, 0))));
}

#[test]
fn push_breaks_destroyable_wire_behind_a_block() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    c.set_block(pos(2, 0, 0), SOLID, 3);
    let wire = WireState {
        power: 0,
        north: RedstoneSide::None,
        east: RedstoneSide::None,
        south: RedstoneSide::None,
        west: RedstoneSide::None,
    }
    .encode();
    c.set_block(pos(2, 1, 0), wire, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
    assert!(is_piston_head(at(&c, pos(1, 1, 0))));
}

#[test]
fn extended_piston_blocks_push() {
    let mut c = setup(false);
    // Raw write: an extended piston with no pending retract event.
    c.set_block_state(pos(1, 1, 0), piston_state(Direction::East, true, false));
    // Keep it powered so it does not retract on the first updates.
    c.set_block(pos(1, 0, 1), SOLID, 3);
    c.set_block(pos(1, 1, 1), torch_state(true), 3);
    power_on(&mut c);
    assert_eq!(c.pending_block_events(), 0);
    c.tick();
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));
    assert!(piston_extended(at(&c, pos(1, 1, 0))));
}

#[test]
fn moving_piston_blocks_push() {
    let mut c = setup(false);
    c.set_block_state(
        pos(1, 1, 0),
        moving_state(Direction::East, PistonType::Default),
    );
    power_on(&mut c);
    assert_eq!(c.pending_block_events(), 0);
    c.tick();
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));
}

#[test]
fn piston_pushes_retracted_piston_preserving_facing() {
    let mut c = setup(false);
    let moved = piston_state(Direction::North, false, false);
    c.set_block(pos(1, 1, 0), moved, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), moved);
    assert_eq!(
        at(&c, pos(1, 1, 0)),
        head_state(Direction::East, PistonType::Default, false)
    );
}

#[test]
fn torch_beside_block_above_extends_piston() {
    // Quasi-connectivity through the neighbors of the block above survives
    // the 26.3 rework: a torch beside the block above still powers the piston.
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    c.set_block(pos(0, 2, 0), SOLID, 3);
    c.set_block(pos(-1, 1, 0), SOLID, 3);
    c.set_block(pos(-1, 2, 0), torch_state(true), 3);
    assert_eq!(c.pending_block_events(), 1);
    for _ in 0..3 {
        c.tick();
    }
    assert!(piston_extended(at(&c, pos(0, 1, 0))));
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
}

#[test]
fn torch_directly_above_no_longer_extends_piston() {
    // 26.3 dropped the `hasSignal(pos.above(), DOWN)` probe: a torch sitting
    // on the piston itself no longer extends it.
    let mut c = setup(false);
    c.set_block(pos(0, 2, 0), torch_state(true), 3);
    c.tick();
    c.tick();
    assert_eq!(c.pending_block_events(), 0);
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));
    // The torch survives on the piston's sturdy top face.
    assert!(crate::redstone::torch::is_torch(at(&c, pos(0, 2, 0))));
}

#[test]
fn zero_tick_pulse_does_not_extend() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    power_on(&mut c);
    power_off(&mut c);
    // The extend event stays queued but re-checks power when it fires.
    assert_eq!(c.pending_block_events(), 1);
    c.tick();
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));
    assert_eq!(at(&c, pos(1, 1, 0)), SOLID);
}

#[test]
fn sticky_retract_during_extension_leaves_block() {
    let mut c = setup(true);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    power_on(&mut c);
    c.tick();
    // The pushed block is still a moving piston: the retract check queues
    // TRIGGER_DROP, which never pulls.
    power_off(&mut c);
    assert_eq!(c.pending_block_events(), 1);
    for _ in 0..4 {
        c.tick();
    }
    assert!(!piston_extended(at(&c, pos(0, 1, 0))));
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
    assert_eq!(at(&c, pos(1, 1, 0)), BlockState::AIR);
}

#[test]
fn removing_base_breaks_head() {
    let mut c = setup(false);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert!(is_piston_head(at(&c, pos(1, 1, 0))));
    c.set_block(pos(0, 1, 0), BlockState::AIR, 3);
    assert_eq!(at(&c, pos(1, 1, 0)), BlockState::AIR);
}

#[test]
fn removing_head_breaks_base() {
    let mut c = setup(false);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    c.set_block(pos(1, 1, 0), BlockState::AIR, 3);
    assert_eq!(at(&c, pos(0, 1, 0)), BlockState::AIR);
}

#[test]
fn head_forwards_neighbor_updates_to_base() {
    let mut c = setup(false);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    // Remove the power source silently, then notify only the head: the
    // forwarding reaches the base, which queues the retract.
    c.set_block_state(pos(-1, 1, 0), BlockState::AIR);
    assert_eq!(c.pending_block_events(), 0);
    c.neighbor_changed_at(pos(1, 1, 0), BlockState::AIR, pos(-1, 1, 0));
    assert_eq!(c.pending_block_events(), 1);
}

#[test]
fn cannot_push_below_the_world() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), piston_state(Direction::Down, false, false), 3);
    c.set_block_state(pos(1, 0, 0), torch_state(true));
    c.neighbor_changed_at(pos(0, 0, 0), torch_state(true), pos(1, 0, 0));
    assert_eq!(c.pending_block_events(), 0);
}

#[test]
fn final_tick_completes_a_move_immediately() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    power_on(&mut c);
    c.tick();
    assert!(is_moving_piston(at(&c, pos(2, 1, 0))));
    final_tick(&mut c, pos(2, 1, 0));
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
    assert!(entity_at(&c, pos(2, 1, 0)).is_none());
    // The head entity is a source: its finalTick clears the position.
    final_tick(&mut c, pos(1, 1, 0));
    assert_eq!(at(&c, pos(1, 1, 0)), BlockState::AIR);
}

#[test]
fn resolver_collects_sticky_chain_behind_a_branch() {
    let mut c = cluster();
    // Piston at (0,1,0) facing east. The slime branch at (1,1,1) collects the
    // solid block trailing west of it, farthest-first.
    c.set_block(pos(1, 1, 0), SLIME, 3);
    c.set_block(pos(1, 1, 1), SLIME, 3);
    c.set_block(pos(0, 1, 1), SOLID, 3);
    let mut resolver = PistonStructureResolver::new(pos(0, 1, 0), Direction::East, true);
    assert!(resolver.resolve(&c));
    assert_eq!(
        resolver.to_push(),
        &[pos(1, 1, 0), pos(0, 1, 1), pos(1, 1, 1)]
    );
    assert!(resolver.to_destroy().is_empty());
}

#[test]
fn slime_conducts_redstone_but_honey_does_not() {
    let c = cluster();
    assert!(c.is_redstone_conductor(pos(0, 0, 0), SLIME));
    assert!(!c.is_redstone_conductor(pos(0, 0, 0), HONEY));
}

#[test]
fn placing_piston_into_power_extends_it() {
    let mut c = cluster();
    for x in -2..=0 {
        c.set_block(pos(x, 0, 0), SOLID, 3);
    }
    c.set_block(pos(-1, 1, 0), torch_state(true), 3);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), piston_state(Direction::East, false, false), 3);
    assert_eq!(c.pending_block_events(), 1);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), SOLID);
}

#[test]
fn vertical_piston_pushes_up() {
    let mut c = cluster();
    c.set_block(pos(0, 0, 0), SOLID, 3);
    c.set_block(pos(0, 1, 0), piston_state(Direction::Up, false, false), 3);
    c.set_block(pos(0, 2, 0), SOLID, 3);
    c.set_block(pos(1, 0, 0), SOLID, 3);
    c.set_block(pos(1, 1, 0), torch_state(true), 3);
    assert_eq!(c.pending_block_events(), 1);
    for _ in 0..3 {
        c.tick();
    }
    assert!(piston_extended(at(&c, pos(0, 1, 0))));
    let head = at(&c, pos(0, 2, 0));
    assert!(is_piston_head(head));
    assert_eq!(head_facing(head), Direction::Up);
    assert_eq!(at(&c, pos(0, 3, 0)), SOLID);
}

#[test]
fn sticky_pulls_retracted_piston() {
    let mut c = setup(true);
    let moved = piston_state(Direction::North, false, false);
    c.set_block(pos(1, 1, 0), moved, 3);
    power_on(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    assert_eq!(at(&c, pos(2, 1, 0)), moved);
    power_off(&mut c);
    for _ in 0..3 {
        c.tick();
    }
    // Retracted pistons are pullable despite their BLOCK push reaction.
    assert_eq!(at(&c, pos(1, 1, 0)), moved);
    assert_eq!(at(&c, pos(2, 1, 0)), BlockState::AIR);
}

#[test]
fn moving_entities_drain_after_landing() {
    let mut c = setup(false);
    c.set_block(pos(1, 1, 0), SOLID, 3);
    power_on(&mut c);
    c.tick();
    assert_eq!(c.block_entity_count(), 2);
    c.tick();
    c.tick();
    assert_eq!(c.block_entity_count(), 0);
    assert_eq!(c.pending_block_events(), 0);
}
