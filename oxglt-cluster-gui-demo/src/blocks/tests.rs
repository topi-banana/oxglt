use super::*;
use oxglt_blocks::tnt::{TNT_STATE, TNT_UNSTABLE_STATE};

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
    assert!(
        palette
            .get(piston_state(Direction::East, false, false))
            .is_some()
    );
    assert!(
        palette
            .get(piston_state(Direction::Down, true, true))
            .is_some()
    );
    assert!(
        palette
            .get(oxglt_blocks::piston::head_state(
                Direction::North,
                PistonType::Sticky,
                false
            ))
            .is_some()
    );
    assert!(
        palette
            .get(oxglt_blocks::piston::moving_state(
                Direction::West,
                PistonType::Default
            ))
            .is_some()
    );
    assert!(palette.get(SLIME).is_some());
    assert!(palette.get(HONEY).is_some());
    assert!(palette.get(tnt_state(false)).is_some());
    assert!(palette.get(tnt_state(true)).is_some());
    assert!(palette.get(BlockState::AIR).is_none());
}

#[test]
fn hotbar_slots_and_keys_cover_all_items() {
    assert_eq!(BlockKind::ALL.len(), 14);
    let keys = [
        '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', 'y', 'u', 'i', 'j',
    ];
    for (kind, key) in BlockKind::ALL.iter().zip(keys) {
        assert_eq!(kind.key(), key);
        assert_eq!(BlockKind::from_key(kind.key()), Some(*kind));
    }
    assert_eq!(BlockKind::from_key('q'), None);
    assert!(is_opaque_cube(STONE));
    assert!(is_opaque_cube(OAK_PLANKS));
    assert!(is_opaque_cube(BRICKS));
    assert!(is_opaque_cube(observer_state(Direction::North, false)));
    assert!(is_opaque_cube(piston_state(Direction::North, false, false)));
    assert!(!is_opaque_cube(DEFAULT_WIRE));
    // Slime/honey collide like full blocks but stay translucent for rendering.
    assert!(!is_opaque_cube(SLIME));
    assert!(!is_opaque_cube(HONEY));
    assert!(is_opaque_cube(tnt_state(false)));
    assert!(is_full_cube(SLIME));
    assert!(is_full_cube(HONEY));
    assert!(is_full_cube(tnt_state(false)));
    assert!(is_full_cube(piston_state(Direction::Up, false, true)));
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
    assert_eq!(
        kind_for_state(piston_state(Direction::South, true, false)),
        Some(BlockKind::Piston)
    );
    assert_eq!(
        kind_for_state(piston_state(Direction::South, true, true)),
        Some(BlockKind::StickyPiston)
    );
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
    let piston = piston_state(Direction::Up, true, true);
    assert_eq!(describe_state(piston), vec!["facing: up", "extended: yes"]);
    assert_eq!(block_name(piston), "Sticky Piston");
    assert_eq!(short_name(piston), "sticky piston");
    assert_eq!(block_name(SLIME), "Slime Block");
    assert_eq!(short_name(HONEY), "honey");
    assert_eq!(describe_state(SLIME), vec!["sticky (piston)"]);
    assert_eq!(block_name(TNT_UNSTABLE_STATE), "TNT");
    assert_eq!(short_name(TNT_UNSTABLE_STATE), "tnt");
    assert_eq!(describe_state(TNT_STATE), vec!["unstable: no"]);
    assert_eq!(describe_state(TNT_UNSTABLE_STATE), vec!["unstable: yes"]);
    let head = oxglt_blocks::piston::head_state(Direction::West, PistonType::Sticky, true);
    assert_eq!(block_name(head), "Piston Head");
    assert_eq!(
        describe_state(head),
        vec!["facing: west", "type: sticky", "short: yes"]
    );
}
