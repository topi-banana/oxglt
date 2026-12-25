use super::*;
use crossterm::event::KeyModifiers;
use oxglt_blocks::redstone::{torch::torch_lit, wire::is_wire};

fn app() -> App {
    App::new(Config::default())
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn state_at(app: &App, x: i32, y: i32, z: i32) -> BlockState {
    app.cluster
        .get_block_state(BlockPos::new(x, y, z))
        .unwrap_or(BlockState::AIR)
}

#[test]
fn floor_is_solid_and_supports_wire() {
    let mut app = app();
    assert_eq!(state_at(&app, 0, 0, 0), SOLID);
    assert_eq!(state_at(&app, 15, 0, -16), SOLID);
    assert_eq!(state_at(&app, 16, 0, 0), BlockState::AIR);

    app.cursor = BlockPos::new(3, 1, 2);
    app.selected = BlockKind::Wire;
    app.place();
    assert!(is_wire(state_at(&app, 3, 1, 2)));

    app.remove();
    assert_eq!(state_at(&app, 3, 1, 2), BlockState::AIR);
}

#[test]
fn wire_without_support_is_rejected() {
    let mut app = app();
    app.cursor = BlockPos::new(0, 5, 0);
    app.selected = BlockKind::Wire;
    app.place();
    assert_eq!(state_at(&app, 0, 5, 0), BlockState::AIR);
}

#[test]
fn torch_inverter_settles_off() {
    let mut app = app();
    // Raised solid with a torch on top...
    app.cursor = BlockPos::new(0, 1, 0);
    app.selected = BlockKind::Solid;
    app.place();
    app.cursor = BlockPos::new(0, 2, 0);
    app.selected = BlockKind::Torch;
    app.place();
    assert!(torch_lit(state_at(&app, 0, 2, 0)));

    // ...powered by a ground torch next to the raised solid.
    app.cursor = BlockPos::new(1, 1, 0);
    app.place();
    app.settle();
    assert!(!torch_lit(state_at(&app, 0, 2, 0)));
    assert_eq!(app.cluster.pending_block_ticks(), 0);
}

#[test]
fn tnt_entity_settles_and_explodes() {
    let mut app = app();
    let tnt_pos = BlockPos::new(0, 1, 0);
    app.cluster
        .set_block(tnt_pos, oxglt_blocks::tnt::TNT_STATE, 3);
    app.cluster.set_block(
        BlockPos::new(1, 1, 0),
        oxglt_blocks::redstone::redstone_block::REDSTONE_BLOCK_STATE,
        3,
    );
    assert_eq!(state_at(&app, 0, 1, 0), BlockState::AIR);
    assert_eq!(app.cluster.entity_count(), 1);

    app.settle();
    assert_eq!(app.cluster.entity_count(), 0);
    assert_eq!(state_at(&app, 0, 1, 0), BlockState::AIR);
}

#[test]
fn wire_line_decays_from_torch() {
    let mut app = app();
    app.selected = BlockKind::Torch;
    app.cursor = BlockPos::new(0, 1, 0);
    app.place();
    app.selected = BlockKind::Wire;
    for x in 1..6 {
        app.cursor = BlockPos::new(x, 1, 0);
        app.place();
    }
    for (x, expected) in (1..6).zip([15, 14, 13, 12, 11]) {
        let state = state_at(&app, x, 1, 0);
        assert!(is_wire(state));
        assert_eq!(
            oxglt_blocks::redstone::wire::wire_power(state),
            expected,
            "wire at x={x}"
        );
    }
}

#[test]
fn layer_change_carries_cursor_and_clamps() {
    let mut app = app();
    app.change_layer(3);
    assert_eq!(app.view.layer, 4);
    assert_eq!(app.cursor.y(), 4);
    app.change_layer(-100);
    assert_eq!(app.view.layer, 0);
    assert_eq!(app.cursor.y(), 0);
    app.change_layer(10_000);
    assert_eq!(app.view.layer, WORLD_HEIGHT - 1);
}

#[test]
fn initial_layer_puts_cursor_on_the_plane() {
    let app = App::new(Config {
        layer: 5,
        ..Config::default()
    });
    assert_eq!(app.view.layer, 5);
    assert_eq!(app.cursor, BlockPos::new(0, 5, 0));
}

#[test]
fn view_toggle_keeps_cursor_on_screen() {
    let mut app = app();
    app.cursor = BlockPos::new(2, 3, 4);
    app.scroll_to_cursor(10, 8);
    app.toggle_view();
    assert_eq!(app.view.mode, ViewMode::Side);
    assert_eq!(app.view.layer, 4);
    app.scroll_to_cursor(10, 8);
    let (col, row) = app.view.col_row_of(app.cursor);
    assert!((0..10).contains(&col) && (0..8).contains(&row));
    app.toggle_view();
    assert_eq!(app.view.mode, ViewMode::Top);
    assert_eq!(app.view.layer, 3);
}

#[test]
fn scroll_follows_cursor() {
    let mut app = app();
    app.scroll_to_cursor(10, 8);
    app.move_cursor(50, 0, -30);
    app.scroll_to_cursor(10, 8);
    let (col, row) = app.view.col_row_of(app.cursor);
    assert!((0..10).contains(&col) && (0..8).contains(&row));
}

#[test]
fn keys_place_remove_and_tick() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('1')));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(state_at(&app, 0, 1, 0), SOLID);
    app.handle_key(key(KeyCode::Char('x')));
    assert_eq!(state_at(&app, 0, 1, 0), BlockState::AIR);

    let before = app.cluster.game_time();
    app.handle_key(key(KeyCode::Char('t')));
    assert_eq!(app.cluster.game_time(), before + 1);
    app.handle_key(key(KeyCode::Char('T')));
    assert_eq!(app.cluster.game_time(), before + 21);
}

#[test]
fn movement_keys_respect_view_mode() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('j')));
    assert_eq!(app.cursor, BlockPos::new(0, 1, 1));
    app.handle_key(key(KeyCode::Char('v')));
    app.handle_key(key(KeyCode::Char('j')));
    assert_eq!(app.cursor, BlockPos::new(0, 0, 1));
    app.handle_key(key(KeyCode::Char('k')));
    assert_eq!(app.cursor, BlockPos::new(0, 1, 1));
}

#[test]
fn mouse_click_moves_cursor_inside_world_only() {
    let mut app = app();
    app.world_inner = Rect::new(1, 1, 10, 8);
    app.scroll_to_cursor(10, 8);
    let (col, row) = app.view.col_row_of(app.cursor);
    let column = app.world_inner.x + col as u16 + 2;
    let screen_row = app.world_inner.y + row as u16 + 1;
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row: screen_row,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(app.cursor, app.view.pos_at(col + 2, row + 1));

    let outside = app.cursor;
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(app.cursor, outside);
}

#[test]
fn help_swallows_world_keys() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('?')));
    assert!(app.help);
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(state_at(&app, 0, 1, 0), BlockState::AIR);
    app.handle_key(key(KeyCode::Esc));
    assert!(!app.help);
    assert!(!app.quit);
}

#[test]
fn wall_torch_rotation_cycles_clockwise() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('r')));
    assert_eq!(app.selected, BlockKind::WallTorch);
    assert_eq!(app.facing, Direction::East);
    app.handle_key(key(KeyCode::Char('r')));
    app.handle_key(key(KeyCode::Char('r')));
    app.handle_key(key(KeyCode::Char('r')));
    assert_eq!(app.facing, Direction::North);
}

#[test]
fn repeater_selection_delay_and_placement() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('5')));
    assert_eq!(app.selected, BlockKind::Repeater);
    assert_eq!(app.repeater_delay, 1);
    app.handle_key(key(KeyCode::Char('d')));
    app.handle_key(key(KeyCode::Char('d')));
    assert_eq!(app.repeater_delay, 3);
    // Facing west: input from the west, output to the east.
    app.facing = Direction::West;
    app.cursor = BlockPos::new(1, 1, 0);
    app.place();
    let state = state_at(&app, 1, 1, 0);
    assert!(oxglt_blocks::redstone::repeater::is_repeater(state));
    assert_eq!(oxglt_blocks::redstone::repeater::repeater_delay(state), 3);
    assert_eq!(
        oxglt_blocks::redstone::repeater::repeater_facing(state),
        Direction::West
    );
}

#[test]
fn repeater_delay_wraps_at_four() {
    let mut app = app();
    app.select(BlockKind::Repeater);
    for expected in [2, 3, 4, 1, 2] {
        app.handle_key(key(KeyCode::Char('d')));
        assert_eq!(app.repeater_delay, expected);
    }
}

#[test]
fn comparator_mode_toggles_and_places() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('6')));
    assert_eq!(app.selected, BlockKind::Comparator);
    assert_eq!(app.comparator_mode, ComparatorMode::Compare);
    app.handle_key(key(KeyCode::Char('m')));
    assert_eq!(app.comparator_mode, ComparatorMode::Subtract);
    app.facing = Direction::West;
    app.cursor = BlockPos::new(1, 1, 0);
    app.place();
    let state = state_at(&app, 1, 1, 0);
    assert!(oxglt_blocks::redstone::comparator::is_comparator(state));
    assert_eq!(
        oxglt_blocks::redstone::comparator::comparator_mode(state),
        ComparatorMode::Subtract
    );
}

#[test]
fn observer_faces_all_six_directions() {
    let mut app = app();
    app.handle_key(key(KeyCode::Char('7')));
    assert_eq!(app.selected, BlockKind::Observer);
    // Starting north, cycle through all six directions and back to north.
    let mut seen = vec![app.facing];
    for _ in 0..6 {
        app.handle_key(key(KeyCode::Char('r')));
        seen.push(app.facing);
    }
    assert_eq!(seen.first(), seen.last());
    for direction in Direction::ALL {
        assert!(seen.contains(&direction), "missing {direction:?}");
    }
}

#[test]
fn observer_places_facing_down() {
    let mut app = app();
    app.select(BlockKind::Observer);
    app.facing = Direction::Down;
    app.cursor = BlockPos::new(0, 2, 0);
    app.place();
    let state = state_at(&app, 0, 2, 0);
    assert!(oxglt_blocks::redstone::observer::is_observer(state));
    assert_eq!(
        oxglt_blocks::redstone::observer::observer_facing(state),
        Direction::Down
    );
}

#[test]
fn horizontal_only_selection_normalizes_vertical_facing() {
    let mut app = app();
    app.select(BlockKind::Observer);
    app.facing = Direction::Down;
    app.select(BlockKind::Repeater);
    assert_eq!(app.facing, Direction::North);
    // The observer keeps a vertical facing.
    app.facing = Direction::Up;
    app.select(BlockKind::Observer);
    assert_eq!(app.facing, Direction::Up);
}

#[test]
fn repeater_delays_signal_end_to_end() {
    let mut app = app();
    // Torch feeds a delay-2 repeater; the output wire sits to the east.
    app.selected = BlockKind::Torch;
    app.cursor = BlockPos::new(0, 1, 0);
    app.place();
    app.select(BlockKind::Repeater);
    app.repeater_delay = 2;
    app.facing = Direction::West;
    app.cursor = BlockPos::new(1, 1, 0);
    app.place();
    app.selected = BlockKind::Wire;
    app.cursor = BlockPos::new(2, 1, 0);
    app.place();

    // Not yet powered before the delay elapses.
    assert_eq!(
        oxglt_blocks::redstone::wire::wire_power(state_at(&app, 2, 1, 0)),
        0
    );
    app.settle();
    assert_eq!(
        oxglt_blocks::redstone::wire::wire_power(state_at(&app, 2, 1, 0)),
        15
    );
}

#[test]
fn observer_pulses_on_watched_change_end_to_end() {
    let mut app = app();
    // Observer at (1,1,0) watches west; output wire to the east.
    app.select(BlockKind::Observer);
    app.facing = Direction::West;
    app.cursor = BlockPos::new(1, 1, 0);
    app.place();
    app.selected = BlockKind::Wire;
    app.cursor = BlockPos::new(2, 1, 0);
    app.place();
    // Changing the watched block triggers a pulse.
    app.selected = BlockKind::Torch;
    app.cursor = BlockPos::new(0, 1, 0);
    app.place();
    app.tick(2);
    assert_eq!(
        oxglt_blocks::redstone::wire::wire_power(state_at(&app, 2, 1, 0)),
        15
    );
    app.tick(2);
    assert_eq!(
        oxglt_blocks::redstone::wire::wire_power(state_at(&app, 2, 1, 0)),
        0
    );
}

#[test]
fn autoplay_advances_game_time() {
    let mut app = app();
    app.tps = 1000;
    app.handle_key(key(KeyCode::Char('p')));
    assert!(app.playing);
    let start = Instant::now();
    app.next_tick = start;
    app.advance_autoplay(start);
    assert_eq!(app.cluster.game_time(), 1);
    app.advance_autoplay(start);
    assert_eq!(app.cluster.game_time(), 1);
}
