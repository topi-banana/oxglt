use super::*;

#[test]
fn palette_registers_engine_blocks_and_solid() {
    let palette = palette();
    assert!(palette.get(SOLID).is_some());
    assert!(palette.get(DEFAULT_WIRE).is_some());
    assert!(palette.get(torch_state(true)).is_some());
    assert!(
        palette
            .get(wall_torch_state(Direction::North, true))
            .is_some()
    );
    assert!(
        palette
            .get(repeater_state(Direction::North, 1, false, false))
            .is_some()
    );
    assert!(
        palette
            .get(comparator_state(
                Direction::North,
                ComparatorMode::Compare,
                false,
                0
            ))
            .is_some()
    );
    assert!(
        palette
            .get(observer_state(Direction::North, false))
            .is_some()
    );
    assert!(palette.get(BlockState::AIR).is_none());
}

#[test]
fn describes_wire_properties() {
    let state = WireState {
        power: 12,
        north: RedstoneSide::Side,
        east: RedstoneSide::None,
        south: RedstoneSide::Up,
        west: RedstoneSide::Side,
    }
    .encode();
    assert_eq!(
        describe_state(state),
        vec!["power: 12", "N:side E:none S:up W:side"]
    );
}

#[test]
fn describes_repeater_properties() {
    let state = repeater_state(Direction::East, 3, true, true);
    assert_eq!(
        describe_state(state),
        vec!["facing: east", "delay: 3", "locked: yes", "powered: yes"]
    );
}

#[test]
fn describes_comparator_properties() {
    let state = comparator_state(Direction::South, ComparatorMode::Subtract, true, 7);
    assert_eq!(
        describe_state(state),
        vec![
            "facing: south",
            "mode: subtract",
            "powered: yes",
            "output: 7"
        ]
    );
}

#[test]
fn describes_observer_properties() {
    let state = observer_state(Direction::Down, true);
    assert_eq!(describe_state(state), vec!["facing: down", "powered: yes"]);
}

#[test]
fn selection_round_trips_through_keys() {
    for kind in BlockKind::ALL {
        assert_eq!(BlockKind::from_key(kind.key()), Some(kind));
    }
    assert_eq!(BlockKind::from_key('8'), None);
    assert_eq!(BlockKind::from_key('9'), None);
}

#[test]
fn placement_state_matches_selection() {
    assert_eq!(
        BlockKind::Repeater.state(Direction::West, 2, ComparatorMode::Compare),
        repeater_state(Direction::West, 2, false, false)
    );
    assert_eq!(
        BlockKind::Comparator.state(Direction::West, 1, ComparatorMode::Subtract),
        comparator_state(Direction::West, ComparatorMode::Subtract, false, 0)
    );
    assert_eq!(
        BlockKind::Observer.state(Direction::Up, 1, ComparatorMode::Compare),
        observer_state(Direction::Up, false)
    );
}

#[test]
fn rotation_helpers_cycle() {
    assert_eq!(rotate_horizontal(Direction::North), Direction::East);
    assert_eq!(rotate_horizontal(Direction::West), Direction::North);
    assert_eq!(rotate_horizontal(Direction::Up), Direction::North);
    assert_eq!(rotate_all(Direction::East), Direction::Down);
    assert_eq!(rotate_all(Direction::Down), Direction::Up);
}
