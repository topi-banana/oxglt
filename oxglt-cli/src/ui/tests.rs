use super::*;
use crate::app::Config;
use oxglt_util::pos::BlockPos;
use ratatui::{Terminal, backend::TestBackend};

fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            text.push_str(buffer[(x, y)].symbol());
        }
        text.push('\n');
    }
    text
}

#[test]
fn draws_inspector_and_world() {
    let mut app = App::new(Config::default());
    app.cursor = BlockPos::new(2, 1, 0);
    app.selected = BlockKind::Wire;
    app.place();

    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    let text = buffer_text(&terminal);
    assert!(text.contains("Inspector"));
    assert!(text.contains("Redstone Wire"));
    assert!(text.contains("power: 0"));
    assert!(text.contains("(2, 1, 0)"));
    assert!(text.contains("Log"));
    assert!(text.contains("top (XZ)"));
    // An isolated placed wire gets vanilla's cross placement state.
    assert!(text.contains('┼'));
    assert!(text.contains('·'));

    // The floor below is visible one layer down.
    app.change_layer(-1);
    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    assert!(buffer_text(&terminal).contains('█'));
}

#[test]
fn help_overlay_lists_keymap() {
    let mut app = App::new(Config::default());
    app.help = true;
    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    let text = buffer_text(&terminal);
    assert!(text.contains("Simulation"));
    assert!(text.contains("run until settled"));
}

#[test]
fn wire_glyphs_match_connections() {
    let mut wire = WireState {
        power: 0,
        north: RedstoneSide::None,
        east: RedstoneSide::None,
        south: RedstoneSide::None,
        west: RedstoneSide::None,
    };
    assert_eq!(wire_glyph(wire), '•');
    wire.north = RedstoneSide::Side;
    wire.south = RedstoneSide::Side;
    assert_eq!(wire_glyph(wire), '│');
    wire.east = RedstoneSide::Up;
    wire.west = RedstoneSide::Side;
    assert_eq!(wire_glyph(wire), '┼');
}

#[test]
fn directional_glyphs_match_facing() {
    // Diode and observer arrows point along signal flow (opposite FACING).
    assert_eq!(output_arrow(Direction::West), '►');
    assert_eq!(output_arrow(Direction::North), '▼');
    assert_eq!(outline_arrow(Direction::East), '▷');
    assert_eq!(outline_arrow(Direction::North), '△');
    // The observer uses double arrows; vertical facings show a circle.
    assert_eq!(observer_glyph(Direction::West, false), '⇒');
    assert_eq!(observer_glyph(Direction::East, true), '⇐');
    assert_eq!(observer_glyph(Direction::Down, false), '○');
    assert_eq!(observer_glyph(Direction::Up, true), '◉');
}

#[test]
fn tiny_terminal_does_not_panic() {
    let mut app = App::new(Config::default());
    for (width, height) in [(10, 4), (30, 8), (60, 12)] {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    }
}

#[test]
fn draws_repeater_comparator_observer() {
    let mut app = App::new(Config::default());
    // Repeater facing west -> solid output arrow pointing east.
    app.selected = BlockKind::Repeater;
    app.facing = Direction::West;
    app.cursor = BlockPos::new(1, 1, 0);
    app.place();
    // Comparator facing west -> hollow output arrow pointing east.
    app.selected = BlockKind::Comparator;
    app.facing = Direction::West;
    app.cursor = BlockPos::new(2, 1, 0);
    app.place();
    // Observer facing down -> circle glyph (vertical facing).
    app.selected = BlockKind::Observer;
    app.facing = Direction::Down;
    app.cursor = BlockPos::new(3, 1, 0);
    app.place();

    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    let text = buffer_text(&terminal);
    assert!(text.contains('►'), "repeater output arrow");
    assert!(text.contains('▷'), "comparator hollow arrow");
    assert!(text.contains('○'), "observer vertical glyph");
    // The cursor rests on the observer; the inspector describes it.
    assert!(text.contains("Observer"));
    assert!(text.contains("facing: down"));
}

#[test]
fn inspector_selection_shows_delay_and_mode() {
    let mut app = App::new(Config::default());
    app.selected = BlockKind::Repeater;
    app.repeater_delay = 3;
    let backend = TestBackend::new(100, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    assert!(buffer_text(&terminal).contains("delay: 3"));

    app.selected = BlockKind::Comparator;
    app.comparator_mode = ComparatorMode::Subtract;
    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    assert!(buffer_text(&terminal).contains("mode: subtract"));
}

#[test]
fn help_lists_new_blocks() {
    let mut app = App::new(Config::default());
    app.help = true;
    let backend = TestBackend::new(100, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
    let text = buffer_text(&terminal);
    assert!(text.contains("5 repeater"));
    assert!(text.contains("6 comparator"));
    assert!(text.contains("7 observer"));
    assert!(text.contains("repeater delay"));
    assert!(text.contains("comparator mode"));
}
