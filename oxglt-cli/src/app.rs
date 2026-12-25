//! Application state: the world, cursor, view, block selection and simulation
//! controls, plus the key/mouse handlers that drive them.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use oxglt_blocks::redstone::comparator::ComparatorMode;
use oxglt_core::{block::CanSurviveArgs, cluster::Cluster};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};
use ratatui::layout::Rect;

use crate::blocks::{
    BlockKind, SECTIONS, SOLID, WORLD_HEIGHT, palette, rotate_all, rotate_horizontal, short_name,
};

/// Half-width of the generated floor: 32x32 solid blocks at y=0.
const FLOOR_HALF: i32 = 16;
/// Cap for `settle` so redstone clocks cannot run forever.
const MAX_SETTLE_TICKS: u64 = 4096;
/// Number of log entries kept.
const LOG_CAPACITY: usize = 100;
/// Auto-tick speed bounds, in ticks per second.
const MIN_TPS: u32 = 1;
const MAX_TPS: u32 = 120;

/// Startup options, filled from the command line.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub tps: u32,
    pub play: bool,
    pub floor: bool,
    pub layer: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tps: 10,
            play: false,
            floor: true,
            layer: 1,
        }
    }
}

/// Which plane the world view shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// XZ plane at a fixed y, north up (redstone's eye view).
    Top,
    /// XY plane at a fixed z, up is up (shows supports and wall torches).
    Side,
}

/// The displayed plane plus the world position of the viewport's top-left cell.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub mode: ViewMode,
    /// Fixed axis of the plane: y for `Top`, z for `Side`.
    pub layer: i32,
    /// World x of the leftmost column.
    pub origin_x: i32,
    /// World coordinate of the topmost row: z for `Top`, y for `Side`.
    pub origin_row: i32,
}

impl View {
    /// World position of the cell at viewport column/row.
    pub fn pos_at(&self, col: i32, row: i32) -> BlockPos {
        match self.mode {
            ViewMode::Top => BlockPos::new(
                self.origin_x.saturating_add(col),
                self.layer,
                self.origin_row.saturating_add(row),
            ),
            ViewMode::Side => BlockPos::new(
                self.origin_x.saturating_add(col),
                self.origin_row.saturating_sub(row),
                self.layer,
            ),
        }
    }

    /// Inverse of [`View::pos_at`]: viewport column/row of a world position.
    pub fn col_row_of(&self, pos: BlockPos) -> (i32, i32) {
        match self.mode {
            ViewMode::Top => (
                pos.x().saturating_sub(self.origin_x),
                pos.z().saturating_sub(self.origin_row),
            ),
            ViewMode::Side => (
                pos.x().saturating_sub(self.origin_x),
                self.origin_row.saturating_sub(pos.y()),
            ),
        }
    }

    /// Name of the fixed axis, for titles and the status bar.
    pub const fn layer_axis(&self) -> &'static str {
        match self.mode {
            ViewMode::Top => "y",
            ViewMode::Side => "z",
        }
    }
}

pub struct LogEntry {
    pub tick: u64,
    pub text: String,
}

pub struct App {
    pub cluster: Cluster<'static, SECTIONS>,
    pub cursor: BlockPos,
    pub view: View,
    pub selected: BlockKind,
    /// FACING used for the next directional placement (wall torch, repeater,
    /// comparator, observer).
    pub facing: Direction,
    /// DELAY (1..=4) used for the next repeater placement.
    pub repeater_delay: u8,
    /// MODE used for the next comparator placement.
    pub comparator_mode: ComparatorMode,
    pub playing: bool,
    pub tps: u32,
    pub help: bool,
    pub quit: bool,
    pub log: VecDeque<LogEntry>,
    /// Inner world rectangle from the last draw, for mouse hit-testing.
    pub world_inner: Rect,
    /// Whether the view still needs to be centered on the cursor.
    centered: bool,
    next_tick: Instant,
}

impl App {
    pub fn new(config: Config) -> Self {
        let layer = config.layer.clamp(0, WORLD_HEIGHT - 1);
        let mut app = Self {
            cluster: Cluster::new(palette()),
            cursor: BlockPos::new(0, layer, 0),
            view: View {
                mode: ViewMode::Top,
                layer,
                origin_x: 0,
                origin_row: 0,
            },
            selected: BlockKind::Wire,
            facing: Direction::North,
            repeater_delay: 1,
            comparator_mode: ComparatorMode::Compare,
            playing: config.play,
            tps: config.tps.clamp(MIN_TPS, MAX_TPS),
            help: false,
            quit: false,
            log: VecDeque::new(),
            world_inner: Rect::ZERO,
            centered: false,
            next_tick: Instant::now(),
        };
        if config.floor {
            app.generate_floor();
        }
        app.log("ready — press ? for help");
        app
    }

    /// Rebuilds the world from scratch, keeping the UI settings.
    pub fn reset(&mut self) {
        self.cluster = Cluster::new(palette());
        self.cursor = BlockPos::new(0, 1, 0);
        self.view = View {
            mode: ViewMode::Top,
            layer: 1,
            origin_x: 0,
            origin_row: 0,
        };
        self.centered = false;
        self.generate_floor();
        self.log("world reset");
    }

    fn generate_floor(&mut self) {
        for x in -FLOOR_HALF..FLOOR_HALF {
            for z in -FLOOR_HALF..FLOOR_HALF {
                self.cluster.set_block_state(BlockPos::new(x, 0, z), SOLID);
            }
        }
        self.log(format!(
            "generated {}x{} floor at y=0",
            FLOOR_HALF * 2,
            FLOOR_HALF * 2
        ));
    }

    fn log(&mut self, text: impl Into<String>) {
        self.log.push_back(LogEntry {
            tick: self.cluster.game_time(),
            text: text.into(),
        });
        while self.log.len() > LOG_CAPACITY {
            self.log.pop_front();
        }
    }

    // -- cursor and view ----------------------------------------------------

    pub fn move_cursor(&mut self, dx: i32, dy: i32, dz: i32) {
        let pos = self.cursor;
        self.cursor = BlockPos::new(
            pos.x().saturating_add(dx),
            pos.y().saturating_add(dy).clamp(0, WORLD_HEIGHT - 1),
            pos.z().saturating_add(dz),
        );
    }

    /// Moves the cursor by a screen-space delta (right/down positive).
    fn move_screen(&mut self, dcol: i32, drow: i32, steps: i32) {
        let (dx, dy, dz) = match self.view.mode {
            ViewMode::Top => (dcol * steps, 0, drow * steps),
            ViewMode::Side => (dcol * steps, -drow * steps, 0),
        };
        self.move_cursor(dx, dy, dz);
    }

    /// Moves the displayed plane (and the cursor with it) by `delta`.
    pub fn change_layer(&mut self, delta: i32) {
        match self.view.mode {
            ViewMode::Top => {
                let layer = self
                    .view
                    .layer
                    .saturating_add(delta)
                    .clamp(0, WORLD_HEIGHT - 1);
                self.view.layer = layer;
                self.cursor = BlockPos::new(self.cursor.x(), layer, self.cursor.z());
            }
            ViewMode::Side => {
                self.view.layer = self.view.layer.saturating_add(delta);
                self.cursor = BlockPos::new(self.cursor.x(), self.cursor.y(), self.view.layer);
            }
        }
    }

    pub fn toggle_view(&mut self) {
        self.view = match self.view.mode {
            ViewMode::Top => View {
                mode: ViewMode::Side,
                layer: self.cursor.z(),
                origin_x: self.view.origin_x,
                origin_row: self.cursor.y(),
            },
            ViewMode::Side => View {
                mode: ViewMode::Top,
                layer: self.cursor.y(),
                origin_x: self.view.origin_x,
                origin_row: self.cursor.z(),
            },
        };
        self.centered = false;
        self.log(match self.view.mode {
            ViewMode::Top => "view: top (XZ)".to_string(),
            ViewMode::Side => "view: side (XY)".to_string(),
        });
    }

    /// Scrolls the view so the cursor stays inside a `width` x `height`
    /// viewport, centering on the cursor when the view was just (re)set.
    pub fn scroll_to_cursor(&mut self, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            return;
        }
        if !self.centered {
            self.view.origin_x = self.cursor.x().saturating_sub(width / 2);
            self.view.origin_row = match self.view.mode {
                ViewMode::Top => self.cursor.z().saturating_sub(height / 2),
                ViewMode::Side => self.cursor.y().saturating_add(height / 2),
            };
            self.centered = true;
        }
        let (col, row) = self.view.col_row_of(self.cursor);
        if col < 0 {
            self.shift_origin(col, 0);
        } else if col >= width {
            self.shift_origin(col - width + 1, 0);
        }
        if row < 0 {
            self.shift_origin(0, row);
        } else if row >= height {
            self.shift_origin(0, row - height + 1);
        }
    }

    fn shift_origin(&mut self, dcol: i32, drow: i32) {
        self.view.origin_x = self.view.origin_x.saturating_add(dcol);
        self.view.origin_row = match self.view.mode {
            ViewMode::Top => self.view.origin_row.saturating_add(drow),
            ViewMode::Side => self.view.origin_row.saturating_sub(drow),
        };
    }

    // -- world operations ---------------------------------------------------

    /// Places the selected block at the cursor with `Level#setBlock` semantics.
    pub fn place(&mut self) {
        let pos = self.cursor;
        let state = self
            .selected
            .state(self.facing, self.repeater_delay, self.comparator_mode);
        if pos.y() < 0 || pos.y() >= WORLD_HEIGHT {
            self.log("cannot place outside the world");
            return;
        }
        // Vanilla's placement context rejects positions the block cannot
        // survive at (e.g. wire without a supporting top face).
        if let Some(block) = self.cluster.palette().get(state)
            && !block.can_survive(CanSurviveArgs {
                cluster: &self.cluster,
                state: &state,
                position: &pos,
            })
        {
            self.log(format!("{} cannot survive here", fmt_pos(pos)));
            return;
        }
        if self.cluster.set_block(pos, state, 3) {
            self.log(format!("{} placed {}", fmt_pos(pos), short_name(state)));
        }
    }

    /// Removes the block at the cursor (`Level#removeBlock`).
    pub fn remove(&mut self) {
        let pos = self.cursor;
        let old = self.cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
        if self.cluster.remove_block(pos, false) {
            self.log(format!("{} removed {}", fmt_pos(pos), short_name(old)));
        }
    }

    // -- simulation ---------------------------------------------------------

    /// Advances the world by `count` game ticks.
    pub fn tick(&mut self, count: u64) {
        for _ in 0..count {
            self.cluster.tick();
        }
    }

    /// Ticks until no block ticks, block events, entities or block entities
    /// remain pending, capped so clocks terminate.
    pub fn settle(&mut self) {
        let mut count = 0;
        while (self.cluster.pending_block_ticks() > 0
            || self.cluster.pending_block_events() > 0
            || self.cluster.entity_count() > 0
            || self.cluster.block_entity_count() > 0)
            && count < MAX_SETTLE_TICKS
        {
            self.cluster.tick();
            count += 1;
        }
        let pending = self.cluster.pending_block_ticks();
        if pending == 0
            && self.cluster.pending_block_events() == 0
            && self.cluster.entity_count() == 0
            && self.cluster.block_entity_count() == 0
        {
            self.log(format!("settled after {count} ticks"));
        } else {
            self.log(format!("cap reached: {count} ticks, {pending} left"));
        }
    }

    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        self.next_tick = Instant::now() + self.tick_period();
        if self.playing {
            self.log(format!("playing at {} tps", self.tps));
        } else {
            self.log("paused");
        }
    }

    pub fn adjust_speed(&mut self, delta: i32) {
        self.tps = (self.tps as i32 + delta).clamp(MIN_TPS as i32, MAX_TPS as i32) as u32;
        self.next_tick = Instant::now() + self.tick_period();
        self.log(format!("speed: {} tps", self.tps));
    }

    fn tick_period(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.tps as f64)
    }

    /// Runs one auto-tick when due; called every event-loop iteration.
    pub fn advance_autoplay(&mut self, now: Instant) {
        if !self.playing || now < self.next_tick {
            return;
        }
        self.cluster.tick();
        let period = self.tick_period();
        self.next_tick += period;
        if self.next_tick <= now {
            self.next_tick = now + period;
        }
    }

    /// How long the event loop may block before the next redraw/tick.
    pub fn poll_timeout(&self, now: Instant) -> Duration {
        if self.playing {
            self.next_tick
                .saturating_duration_since(now)
                .min(Duration::from_millis(50))
        } else {
            Duration::from_millis(100)
        }
    }

    // -- selection ----------------------------------------------------------

    /// Selects a block, normalizing a vertical facing to north when the block
    /// can only face horizontally so the inspector matches the placed state.
    fn select(&mut self, kind: BlockKind) {
        self.selected = kind;
        if kind.horizontal_only() && self.facing.is_vertical() {
            self.facing = Direction::North;
        }
    }

    fn cycle_selection(&mut self, forward: bool) {
        let index = BlockKind::ALL
            .iter()
            .position(|&kind| kind == self.selected)
            .unwrap_or(0);
        let next = if forward {
            (index + 1) % BlockKind::ALL.len()
        } else {
            (index + BlockKind::ALL.len() - 1) % BlockKind::ALL.len()
        };
        self.select(BlockKind::ALL[next]);
    }

    /// Rotates the placement facing. The observer and pistons cycle all six
    /// directions; the other directional blocks rotate clockwise in the
    /// horizontal plane. With a non-directional block selected, `r` picks the
    /// wall torch first, preserving the original behavior.
    fn rotate_facing(&mut self) {
        if matches!(
            self.selected,
            BlockKind::Observer | BlockKind::Piston | BlockKind::StickyPiston
        ) {
            self.facing = rotate_all(self.facing);
        } else {
            if !self.selected.is_directional() {
                self.select(BlockKind::WallTorch);
            }
            self.facing = rotate_horizontal(self.facing);
        }
    }

    /// Cycles the repeater placement delay 1 -> 2 -> 3 -> 4 -> 1.
    fn cycle_repeater_delay(&mut self) {
        self.repeater_delay = self.repeater_delay % 4 + 1;
        self.select(BlockKind::Repeater);
    }

    /// Toggles the comparator placement mode between compare and subtract.
    fn toggle_comparator_mode(&mut self) {
        self.comparator_mode = match self.comparator_mode {
            ComparatorMode::Compare => ComparatorMode::Subtract,
            ComparatorMode::Subtract => ComparatorMode::Compare,
        };
        self.select(BlockKind::Comparator);
    }

    // -- input --------------------------------------------------------------

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('c') {
                self.quit = true;
            }
            return;
        }
        if self.help {
            match key.code {
                KeyCode::Char('?') | KeyCode::F(1) | KeyCode::Esc => self.help = false,
                KeyCode::Char('q') => self.quit = true,
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc => self.quit = true,
            KeyCode::Char('?') | KeyCode::F(1) => self.help = true,
            KeyCode::Char('h') | KeyCode::Left => self.move_screen(-1, 0, 1),
            KeyCode::Char('j') | KeyCode::Down => self.move_screen(0, 1, 1),
            KeyCode::Char('k') | KeyCode::Up => self.move_screen(0, -1, 1),
            KeyCode::Char('l') | KeyCode::Right => self.move_screen(1, 0, 1),
            KeyCode::Char('H') => self.move_screen(-1, 0, 4),
            KeyCode::Char('J') => self.move_screen(0, 1, 4),
            KeyCode::Char('K') => self.move_screen(0, -1, 4),
            KeyCode::Char('L') => self.move_screen(1, 0, 4),
            KeyCode::Home => {
                self.cursor = BlockPos::new(0, self.cursor.y(), 0);
                self.centered = false;
            }
            KeyCode::Char('[') | KeyCode::PageDown => self.change_layer(-1),
            KeyCode::Char(']') | KeyCode::PageUp => self.change_layer(1),
            KeyCode::Char('v') => self.toggle_view(),
            KeyCode::Enter | KeyCode::Char(' ') => self.place(),
            KeyCode::Char('x') | KeyCode::Delete | KeyCode::Backspace => self.remove(),
            KeyCode::Char('t') | KeyCode::Char('.') => self.tick(1),
            KeyCode::Char('T') => {
                self.tick(20);
                self.log("advanced 20 ticks");
            }
            KeyCode::Char('f') => self.settle(),
            KeyCode::Char('p') => self.toggle_play(),
            KeyCode::Char('+') | KeyCode::Char('=') => self.adjust_speed(1),
            KeyCode::Char('-') | KeyCode::Char('_') => self.adjust_speed(-1),
            KeyCode::Char('r') => self.rotate_facing(),
            KeyCode::Char('d') => self.cycle_repeater_delay(),
            KeyCode::Char('m') => self.toggle_comparator_mode(),
            KeyCode::Char('R') => self.reset(),
            KeyCode::Tab => self.cycle_selection(true),
            KeyCode::BackTab => self.cycle_selection(false),
            KeyCode::Char(c @ ('1'..='9' | '0' | 'y')) => {
                self.select(BlockKind::from_key(c).expect("key in range"));
            }
            _ => {}
        }
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.help {
            return;
        }
        match mouse.kind {
            MouseEventKind::ScrollUp => self.change_layer(1),
            MouseEventKind::ScrollDown => self.change_layer(-1),
            MouseEventKind::Down(MouseButton::Left) | MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(pos) = self.pos_at_screen(mouse.column, mouse.row) {
                    self.cursor = pos;
                }
            }
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(pos) = self.pos_at_screen(mouse.column, mouse.row) {
                    self.cursor = pos;
                    self.remove();
                }
            }
            _ => {}
        }
    }

    /// Maps a terminal cell to a world position inside the drawn world view.
    fn pos_at_screen(&self, column: u16, row: u16) -> Option<BlockPos> {
        let inner = self.world_inner;
        if column < inner.x || row < inner.y || column >= inner.right() || row >= inner.bottom() {
            return None;
        }
        let pos = self
            .view
            .pos_at((column - inner.x) as i32, (row - inner.y) as i32);
        Some(BlockPos::new(
            pos.x(),
            pos.y().clamp(0, WORLD_HEIGHT - 1),
            pos.z(),
        ))
    }
}

/// `(x, y, z)` for log lines and the inspector.
pub fn fmt_pos(pos: BlockPos) -> String {
    format!("({}, {}, {})", pos.x(), pos.y(), pos.z())
}

#[cfg(test)]
mod tests;
