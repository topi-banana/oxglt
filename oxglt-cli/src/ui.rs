//! Rendering: world grid, inspector, log, status bar and help overlay.

use oxglt_blocks::redstone::{
    RedstoneSide,
    comparator::{
        ComparatorMode, comparator_facing, comparator_mode, comparator_powered, is_comparator,
    },
    observer::{is_observer, observer_facing, observer_powered},
    repeater::{is_repeater, repeater_facing, repeater_powered},
    torch::{is_torch, torch_lit},
    wall_torch::{is_wall_torch, wall_torch_facing, wall_torch_lit},
    wire::{WireState, is_wire, wire_power},
};
use oxglt_util::{blockstate::BlockState, direction::Direction};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Widget},
};

use crate::app::{App, ViewMode, fmt_pos};
use crate::blocks::{
    BlockKind, SOLID, WORLD_HEIGHT, block_name, describe_state, direction_name, mode_name, yes_no,
};

/// Sidebar width in columns.
const SIDEBAR_WIDTH: u16 = 36;
/// Log panel height in rows (including borders).
const LOG_HEIGHT: u16 = 9;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [main, status, hints] = Layout::vertical([
        Constraint::Min(3),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let [world, side] =
        Layout::horizontal([Constraint::Min(10), Constraint::Length(SIDEBAR_WIDTH)]).areas(main);
    let [inspector, log] =
        Layout::vertical([Constraint::Min(4), Constraint::Length(LOG_HEIGHT)]).areas(side);

    let title = format!(
        " {} view · {}={} ",
        match app.view.mode {
            ViewMode::Top => "top (XZ)",
            ViewMode::Side => "side (XY)",
        },
        app.view.layer_axis(),
        app.view.layer
    );
    let world_block = Block::bordered().title(title);
    let inner = world_block.inner(world);
    app.world_inner = inner;
    app.scroll_to_cursor(inner.width as i32, inner.height as i32);
    frame.render_widget(world_block, world);
    frame.render_widget(WorldWidget { app }, inner);

    frame.render_widget(inspector_widget(app), inspector);
    frame.render_widget(log_widget(app, log), log);
    frame.render_widget(status_widget(app), status);
    frame.render_widget(hints_widget(), hints);

    if app.help {
        render_help(frame);
    }
}

// -- world grid -------------------------------------------------------------

struct WorldWidget<'a> {
    app: &'a App,
}

impl Widget for WorldWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let app = self.app;
        for row in 0..area.height as i32 {
            for col in 0..area.width as i32 {
                let pos = app.view.pos_at(col, row);
                let cell = &mut buf[(area.x + col as u16, area.y + row as u16)];
                if pos.y() < 0 || pos.y() >= WORLD_HEIGHT {
                    // Outside the vertical world range: void, not air.
                    cell.set_char('░')
                        .set_style(Style::new().fg(Color::Rgb(45, 45, 52)));
                    continue;
                }
                let state = app.cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
                let (glyph, color) = cell_glyph(state);
                let mut style = Style::new().fg(color);
                if state != BlockState::AIR && app.cluster.will_tick_this_tick(pos, state) {
                    style = style.add_modifier(Modifier::UNDERLINED);
                }
                if pos == app.cursor {
                    style = style
                        .bg(Color::Rgb(48, 56, 96))
                        .add_modifier(Modifier::BOLD);
                }
                cell.set_char(glyph).set_style(style);
            }
        }
    }
}

/// Glyph and color of a block state in the grid.
fn cell_glyph(state: BlockState) -> (char, Color) {
    if state == BlockState::AIR {
        return ('·', Color::Rgb(70, 70, 78));
    }
    if state == SOLID {
        return ('█', Color::Rgb(168, 168, 176));
    }
    if is_wire(state) {
        let power = wire_power(state);
        let color = Color::Rgb(90 + 11 * power, 16 + 2 * power, 16 + 2 * power);
        return (wire_glyph(WireState::decode(state)), color);
    }
    if is_torch(state) {
        return ('†', torch_color(torch_lit(state)));
    }
    if is_wall_torch(state) {
        return (
            facing_arrow(wall_torch_facing(state)),
            torch_color(wall_torch_lit(state)),
        );
    }
    if is_repeater(state) {
        return (
            output_arrow(repeater_facing(state)),
            repeater_color(repeater_powered(state)),
        );
    }
    if is_comparator(state) {
        return (
            outline_arrow(comparator_facing(state).opposite()),
            comparator_color(comparator_powered(state), comparator_mode(state)),
        );
    }
    if is_observer(state) {
        let powered = observer_powered(state);
        return (
            observer_glyph(observer_facing(state), powered),
            observer_color(powered),
        );
    }
    ('?', Color::Magenta)
}

fn torch_color(lit: bool) -> Color {
    if lit {
        Color::Rgb(255, 208, 80)
    } else {
        Color::Rgb(112, 82, 52)
    }
}

fn repeater_color(powered: bool) -> Color {
    if powered {
        Color::Rgb(255, 80, 70)
    } else {
        Color::Rgb(122, 56, 48)
    }
}

/// Compare mode glows amber like the repeater family; subtract mode is tinted
/// violet so the two modes read apart at a glance.
fn comparator_color(powered: bool, mode: ComparatorMode) -> Color {
    match (powered, mode) {
        (true, ComparatorMode::Compare) => Color::Rgb(255, 150, 60),
        (true, ComparatorMode::Subtract) => Color::Rgb(196, 120, 255),
        (false, ComparatorMode::Compare) => Color::Rgb(122, 86, 48),
        (false, ComparatorMode::Subtract) => Color::Rgb(88, 62, 122),
    }
}

fn observer_color(powered: bool) -> Color {
    if powered {
        Color::Rgb(96, 235, 150)
    } else {
        Color::Rgb(58, 112, 82)
    }
}

/// Box-drawing glyph matching the wire's connection properties, with north up.
fn wire_glyph(wire: WireState) -> char {
    let n = wire.north != RedstoneSide::None;
    let e = wire.east != RedstoneSide::None;
    let s = wire.south != RedstoneSide::None;
    let w = wire.west != RedstoneSide::None;
    match (n, e, s, w) {
        (false, false, false, false) => '•',
        (true, false, false, false) => '╵',
        (false, true, false, false) => '╶',
        (false, false, true, false) => '╷',
        (false, false, false, true) => '╴',
        (true, false, true, false) => '│',
        (false, true, false, true) => '─',
        (true, true, false, false) => '└',
        (true, false, false, true) => '┘',
        (false, true, true, false) => '┌',
        (false, false, true, true) => '┐',
        (true, true, true, false) => '├',
        (true, false, true, true) => '┤',
        (false, true, true, true) => '┬',
        (true, true, false, true) => '┴',
        (true, true, true, true) => '┼',
    }
}

const fn facing_arrow(facing: Direction) -> char {
    match facing {
        Direction::North => '▲',
        Direction::South => '▼',
        Direction::West => '◄',
        Direction::East => '►',
        _ => '†',
    }
}

/// Arrow along a diode's or observer's signal flow: the output sits opposite
/// FACING, so the glyph points away from the input/watched side.
const fn output_arrow(facing: Direction) -> char {
    facing_arrow(facing.opposite())
}

/// Hollow arrows distinguish the comparator from the solid-arrow repeater.
const fn outline_arrow(direction: Direction) -> char {
    match direction {
        Direction::North => '△',
        Direction::South => '▽',
        Direction::West => '◁',
        Direction::East => '▷',
        _ => '◇',
    }
}

/// Double arrows distinguish the observer from the solid-arrow repeater and the
/// hollow-arrow comparator. Signal flows opposite FACING; a vertical facing
/// (which the plane cannot draw as an arrow) shows a circle instead.
const fn observer_glyph(facing: Direction, powered: bool) -> char {
    match facing.opposite() {
        Direction::North => '⇑',
        Direction::South => '⇓',
        Direction::West => '⇐',
        Direction::East => '⇒',
        _ => {
            if powered {
                '◉'
            } else {
                '○'
            }
        }
    }
}

const fn mode_char(mode: ComparatorMode) -> char {
    match mode {
        ComparatorMode::Compare => 'c',
        ComparatorMode::Subtract => 's',
    }
}

// -- inspector --------------------------------------------------------------

fn header(text: &'static str) -> Line<'static> {
    Line::styled(
        text,
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
    )
}

fn kv(label: &str, value: String) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label:>12}: "), Style::new().dim()),
        Span::raw(value),
    ])
}

fn inspector_widget(app: &App) -> Paragraph<'static> {
    let pos = app.cursor;
    let state = app.cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
    let chunk = pos.chunk_pos();

    let mut lines = vec![
        header("Cursor"),
        kv("pos", fmt_pos(pos)),
        kv("chunk", format!("({}, {})", chunk.x, chunk.z)),
        header("Block"),
        kv("type", block_name(state).to_string()),
        kv("id", format!("#{}", state.raw())),
    ];
    for property in describe_state(state) {
        lines.push(Line::raw(format!("  {property}")).dim());
    }
    lines.extend([
        header("Signal"),
        kv(
            "neighbor",
            app.cluster.get_best_neighbor_signal(pos).to_string(),
        ),
        kv("direct", app.cluster.get_direct_signal_to(pos).to_string()),
        kv(
            "conductor",
            yes_no(app.cluster.is_redstone_conductor(pos, state)).to_string(),
        ),
        header("Ticks"),
        kv(
            "pending here",
            yes_no(app.cluster.has_scheduled_block_tick(pos, state)).to_string(),
        ),
        kv(
            "due now",
            yes_no(app.cluster.will_tick_this_tick(pos, state)).to_string(),
        ),
        kv("pending all", app.cluster.pending_block_ticks().to_string()),
        header("World"),
        kv("game time", app.cluster.game_time().to_string()),
        kv("chunks", app.cluster.chunk_count().to_string()),
        header("Selection"),
        kv("block", app.selected.name().to_string()),
    ]);
    if app.selected.is_directional() {
        lines.push(kv("facing", direction_name(app.facing).to_string()));
    }
    if app.selected == BlockKind::Repeater {
        lines.push(kv("delay", app.repeater_delay.to_string()));
    }
    if app.selected == BlockKind::Comparator {
        lines.push(kv("mode", mode_name(app.comparator_mode).to_string()));
    }
    Paragraph::new(lines).block(Block::bordered().title(" Inspector "))
}

// -- log, status, hints -----------------------------------------------------

fn log_widget(app: &App, area: Rect) -> Paragraph<'static> {
    let rows = area.height.saturating_sub(2) as usize;
    let lines: Vec<Line> = app
        .log
        .iter()
        .rev()
        .take(rows)
        .rev()
        .map(|entry| Line::raw(format!("[{}] {}", entry.tick, entry.text)).dim())
        .collect();
    Paragraph::new(lines).block(Block::bordered().title(" Log "))
}

fn status_widget(app: &App) -> Paragraph<'static> {
    let mut palette = vec![Span::raw(" ")];
    for kind in BlockKind::ALL {
        let selected = kind == app.selected;
        let mut label = format!(" {} {} ", kind.key(), kind.name());
        if selected {
            // The active directional block shows its facing arrow, plus the
            // repeater delay digit or the comparator mode letter.
            let suffix = match kind {
                BlockKind::WallTorch => facing_arrow(app.facing).to_string(),
                BlockKind::Repeater => {
                    format!("{}{}", output_arrow(app.facing), app.repeater_delay)
                }
                BlockKind::Comparator => {
                    format!(
                        "{}{}",
                        output_arrow(app.facing),
                        mode_char(app.comparator_mode)
                    )
                }
                BlockKind::Observer => observer_glyph(app.facing, false).to_string(),
                _ => String::new(),
            };
            label = format!(" {} {}{} ", kind.key(), kind.name(), suffix);
        }
        let style = if selected {
            Style::new()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(Color::Gray)
        };
        palette.push(Span::styled(label, style));
        palette.push(Span::raw(" "));
    }

    let play = if app.playing {
        Span::styled(format!("▶ {} tps", app.tps), Style::new().fg(Color::Green))
    } else {
        Span::styled("paused", Style::new().dim())
    };
    let view = format!(
        "{} {}={}",
        match app.view.mode {
            ViewMode::Top => "TOP",
            ViewMode::Side => "SIDE",
        },
        app.view.layer_axis(),
        app.view.layer
    );
    let status = Line::from(vec![
        Span::raw(format!(
            " t={}  pending={}  chunks={}  │  ",
            app.cluster.game_time(),
            app.cluster.pending_block_ticks(),
            app.cluster.chunk_count()
        )),
        play,
        Span::raw(format!("  │  {view}  │  {}", fmt_pos(app.cursor))).dim(),
    ]);
    Paragraph::new(vec![Line::from(palette), status])
}

fn hints_widget() -> Paragraph<'static> {
    Paragraph::new(
        Line::raw(
            " enter place · x remove · r rotate · d delay · m mode · t tick · f settle · p play · ? help · q quit",
        )
        .dim(),
    )
}

// -- help overlay -----------------------------------------------------------

fn render_help(frame: &mut Frame) {
    let area = frame.area();
    let width = 58.min(area.width);
    let height = 34.min(area.height);
    let popup = area.centered(Constraint::Length(width), Constraint::Length(height));
    frame.render_widget(Clear, popup);

    let lines = vec![
        header("Movement"),
        Line::raw("  arrows / hjkl     move cursor (shift = x4)"),
        Line::raw("  [ / ] / PgDn PgUp layer down / up"),
        Line::raw("  v                 toggle top / side view"),
        Line::raw("  Home              jump to x=0, z=0"),
        Line::raw("  mouse             click moves cursor, wheel changes layer"),
        header("Blocks"),
        Line::raw("  1-7 / Tab         select block"),
        Line::raw("  1 solid · 2 wire · 3 torch · 4 wall torch"),
        Line::raw("  5 repeater · 6 comparator · 7 observer"),
        Line::raw("  r                 rotate facing (observer: all 6)"),
        Line::raw("  d                 repeater delay (1-4)"),
        Line::raw("  m                 comparator mode (compare/subtract)"),
        Line::raw("  enter / space     place selected block"),
        Line::raw("  x / del           remove block (right-click works too)"),
        header("Simulation"),
        Line::raw("  t / .             step 1 tick"),
        Line::raw("  T                 step 20 ticks"),
        Line::raw("  f                 run until settled (cap 4096 ticks)"),
        Line::raw("  p                 play / pause auto-tick"),
        Line::raw("  + / -             auto-tick speed (1-120 tps)"),
        Line::raw("  R                 reset world (regenerates the floor)"),
        header("Other"),
        Line::raw("  ? / F1            toggle this help"),
        Line::raw("  q / esc           quit"),
        Line::raw(""),
        Line::raw("  Underlined cells tick this game tick. Wire color and"),
        Line::raw("  box glyphs show power and connections; † torch, ▲▼◄►"),
        Line::raw("  wall torch (arrow = facing), █ solid, · air, ░ void."),
        Line::raw("  Repeater ▲▼◄►, comparator △▽◁▷, observer ⇑⇓⇐⇒ point"),
        Line::raw("  along signal flow (opposite FACING); bright = powered."),
        Line::raw("  Comparator violet = subtract. Observer up/down: ◉ / ○."),
    ];
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Help — ? or Esc to close ")),
        popup,
    );
}

#[cfg(test)]
mod tests {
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
        // The placed wire is drawn in the y=1 plane, surrounded by air.
        assert!(text.contains('•'));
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
}
