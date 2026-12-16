use super::*;

#[test]
fn palette_registers_all_blocks_and_solid_variants() {
    let palette = palette();
    for state in SOLID_STATES {
        assert!(palette.get(state).is_some());
    }
    assert!(palette.get(DEFAULT_WIRE).is_some());
    assert!(palette.get(torch_state(true)).is_some());
    assert!(
        palette
            .get(wall_torch_state(Direction::North, true))
            .is_some()
    );
    assert!(
        palette
            .get(repeater_state(Direction::East, 3, false, true))
            .is_some()
    );
    assert!(
        palette
            .get(comparator_state(
                Direction::South,
                ComparatorMode::Subtract,
                true,
                7
            ))
            .is_some()
    );
    assert!(palette.get(observer_state(Direction::Up, true)).is_some());
    assert!(palette.get(BlockState::AIR).is_none());
}

#[test]
fn hotbar_slots_and_keys_cover_nine_items() {
    assert_eq!(BlockKind::ALL.len(), 9);
    for (i, kind) in BlockKind::ALL.iter().enumerate() {
        assert_eq!(kind.key(), char::from(b'1' + i as u8));
        assert_eq!(BlockKind::from_key(kind.key()), Some(*kind));
    }
    assert_eq!(BlockKind::from_key('0'), None);
    assert!(is_opaque_cube(STONE));
    assert!(is_opaque_cube(OAK_PLANKS));
    assert!(is_opaque_cube(BRICKS));
    assert!(is_opaque_cube(observer_state(Direction::North, false)));
    assert!(!is_opaque_cube(DEFAULT_WIRE));
}

#[test]
fn solid_variants_map_to_models_and_names() {
    assert_eq!(solid_model_name(STONE), "stone");
    assert_eq!(solid_model_name(OAK_PLANKS), "oak_planks");
    assert_eq!(solid_model_name(BRICKS), "bricks");
    assert_eq!(block_name(OAK_PLANKS), "Oak Planks");
    assert_eq!(short_name(BRICKS), "bricks");
}

#[test]
fn kind_for_state_round_trips_every_item() {
    let facing = Direction::North;
    for kind in BlockKind::ALL {
        let state = kind.state(facing, 2, ComparatorMode::Subtract);
        assert_eq!(kind_for_state(state), Some(kind), "{kind:?}");
    }
    assert_eq!(kind_for_state(BlockState::AIR), None);
}

#[test]
fn describes_states_like_the_tui() {
    let wire = WireState {
        power: 12,
        north: RedstoneSide::Side,
        east: RedstoneSide::None,
        south: RedstoneSide::Up,
        west: RedstoneSide::Side,
    }
    .encode();
    assert_eq!(
        describe_state(wire),
        vec!["power: 12", "N:side E:none S:up W:side"]
    );
    let repeater = repeater_state(Direction::East, 3, true, true);
    assert_eq!(
        describe_state(repeater),
        vec!["facing: east", "delay: 3", "locked: yes", "powered: yes"]
    );
    let comparator = comparator_state(Direction::South, ComparatorMode::Subtract, true, 7);
    assert_eq!(
        describe_state(comparator),
        vec![
            "facing: south",
            "mode: subtract",
            "powered: yes",
            "output: 7"
        ]
    );
    let observer = observer_state(Direction::Down, true);
    assert_eq!(
        describe_state(observer),
        vec!["facing: down", "powered: yes"]
    );
    assert_eq!(describe_state(STONE), vec!["redstone conductor"]);
}
