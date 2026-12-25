//! Main application state: the cluster world, first-person player, HUD,
//! resource pack management and the Minecraft-style overlays.

use std::{
    collections::{HashSet, VecDeque},
    env,
    path::PathBuf,
    time::{Duration, Instant},
};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorGrab, Event, FontId, Key, Modifiers, PointerButton,
    Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, ViewportCommand, pos2, vec2,
};
use oxglt_blocks::piston::{
    HONEY, SLIME, is_moving_piston, is_piston_base, is_piston_head, piston_state,
};
use oxglt_blocks::redstone::{
    comparator::{ComparatorMode, comparator_mode, comparator_with_mode, is_comparator},
    observer::observer_state,
    repeater::{
        is_repeater, repeater_delay, repeater_facing, repeater_locked, repeater_powered,
        repeater_state,
    },
    torch::torch_state,
    wall_torch::wall_torch_state,
};
use oxglt_blocks::tnt::tnt_state;
use oxglt_core::{block::CanSurviveArgs, cluster::Cluster};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::{
    blocks::{
        BlockKind, DEFAULT_WIRE, FLOOR_HALF, SECTIONS, STONE, WORLD_HEIGHT, block_name,
        describe_state, is_full_cube, kind_for_state, palette, short_name,
    },
    player::{MoveInput, Player, REACH_DISTANCE, RayHit, component_facing, raycast},
    render::scene::{
        DrawStats, SceneTextures, draw_block_outline, draw_world, paint_held_item, paint_item_icon,
    },
    resource_pack::{PackCandidate, ResourcePack, discover_packs},
    wsl_cursor::WslCursorClip,
};

const LOG_CAPACITY: usize = 100;
const MIN_TPS: u32 = 1;
const MAX_TPS: u32 = 120;
const MAX_SETTLE_TICKS: u64 = 4096;
const LOOK_SENSITIVITY: f32 = 0.0022;
const REPEAT_DELAY: f32 = 0.22;

#[derive(Debug, Clone)]
pub struct Config {
    pub resource_pack: Option<PathBuf>,
    pub tps: u32,
    pub play: bool,
    pub floor: bool,
    pub auto_discover: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            resource_pack: None,
            tps: 10,
            play: false,
            floor: true,
            auto_discover: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiMode {
    Playing,
    Pause,
    Inventory,
    ResourcePacks,
    Help,
}

pub struct LogEntry {
    pub tick: u64,
    pub text: String,
}

pub struct PackStatus {
    pub name: String,
    pub description: String,
    pub format: String,
    pub origin: String,
    pub packed_textures: usize,
    pub fallback_textures: usize,
    pub missing_models: Vec<String>,
    pub errors: Vec<String>,
}

pub struct DemoApp {
    pub cluster: Cluster<'static, SECTIONS>,
    pub tracked: HashSet<BlockPos>,
    pub player: Player,
    pub selected_slot: usize,
    pub target: Option<RayHit>,
    pub playing: bool,
    pub tps: u32,
    pub mode: UiMode,
    pub show_debug: bool,
    pub show_tooltip: bool,
    pub quit: bool,
    pub log: VecDeque<LogEntry>,
    pub scene: SceneTextures,
    pub resource_pack: Option<ResourcePack>,
    pub pack_status: PackStatus,
    pub pack_path_input: String,
    pub discovered_packs: Vec<PackCandidate>,
    pub pack_error: Option<String>,
    pub floor_enabled: bool,
    pub fps: f32,
    pub name_timer: f32,
    pub attack_swing: f32,
    pub walk_time: f32,
    pub last_stats: DrawStats,

    cursor_grab_applied: CursorGrab,
    cursor_visible_applied: bool,
    wsl_cursor: Option<WslCursorClip>,
    wsl_capture_requested: bool,
    wsl_cursor_captured: bool,
    pointer_captured: bool,
    last_pointer_pos: Option<Pos2>,
    skip_look_frames: u8,
    pub(crate) pending_pack: Option<Option<PathBuf>>,
    next_tick: Instant,
    last_frame: Instant,
    left_hold: f32,
    right_hold: f32,
    last_space_press: Option<Instant>,
}

impl DemoApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config) -> Self {
        let ctx = cc.egui_ctx.clone();
        ctx.set_visuals(egui::Visuals::dark());

        let mut cluster = Cluster::new(palette());
        let mut tracked = HashSet::new();
        if config.floor {
            for x in -FLOOR_HALF..FLOOR_HALF {
                for z in -FLOOR_HALF..FLOOR_HALF {
                    let pos = BlockPos::new(x, 0, z);
                    cluster.set_block_state(pos, STONE);
                    tracked.insert(pos);
                }
            }
        }

        let discovered_packs = if config.auto_discover {
            discover_packs()
        } else {
            Vec::new()
        };
        let explicit = config
            .resource_pack
            .clone()
            .or_else(|| env::var_os("OXGLT_RESOURCE_PACK").map(PathBuf::from));

        let mut initial_pack: Option<ResourcePack> = None;
        let mut pack_error = None;
        if let Some(path) = explicit {
            match ResourcePack::open(&path) {
                Ok(pack) => initial_pack = Some(pack),
                Err(err) => pack_error = Some(err),
            }
        } else if config.auto_discover {
            // Auto-load the first discovered vanilla-compatible pack so block
            // textures work out of the box when the user has Minecraft assets.
            for cand in &discovered_packs {
                if let Ok(pack) = ResourcePack::open(&cand.path) {
                    initial_pack = Some(pack);
                    break;
                }
            }
        }

        let scene = SceneTextures::build(&ctx, initial_pack.as_ref());
        let pack_status = build_pack_status(initial_pack.as_ref(), &scene);
        let pack_path_input = initial_pack
            .as_ref()
            .map(|p| p.origin.display().to_string())
            .unwrap_or_default();

        let wsl_cursor = if cfg!(test) {
            None
        } else {
            WslCursorClip::spawn_if_wsl()
        };
        let mut app = Self {
            cluster,
            tracked,
            player: Player::new(),
            selected_slot: 3,
            target: None,
            playing: config.play,
            tps: config.tps.clamp(MIN_TPS, MAX_TPS),
            mode: UiMode::Playing,
            show_debug: false,
            show_tooltip: true,
            quit: false,
            log: VecDeque::new(),
            scene,
            resource_pack: initial_pack,
            pack_status,
            pack_path_input,
            discovered_packs,
            pack_error: pack_error.clone(),
            floor_enabled: config.floor,
            fps: 60.0,
            name_timer: 2.5,
            attack_swing: 0.0,
            walk_time: 0.0,
            last_stats: DrawStats::default(),
            cursor_grab_applied: CursorGrab::None,
            cursor_visible_applied: true,
            wsl_cursor,
            wsl_capture_requested: false,
            wsl_cursor_captured: false,
            pointer_captured: false,
            last_pointer_pos: None,
            skip_look_frames: 3,
            pending_pack: None,
            next_tick: Instant::now(),
            last_frame: Instant::now(),
            left_hold: 0.0,
            right_hold: 0.0,
            last_space_press: None,
        };
        if app.resource_pack.is_some() {
            app.log(format!(
                "resource pack: {} ({} pack textures, {} fallback)",
                app.pack_status.name,
                app.pack_status.packed_textures,
                app.pack_status.fallback_textures
            ));
            if !app.pack_status.description.is_empty() {
                app.log(format!("pack description: {}", app.pack_status.description));
            }
        } else {
            app.log("no resource pack found — using built-in fallback textures");
            app.log("pass --resource-pack <dir|zip|jar> or press O in-game to load one");
        }
        if let Some(err) = &pack_error {
            app.log(format!("resource pack error: {err}"));
        }
        if config.floor {
            app.log(format!(
                "generated {}x{} stone floor at y=0",
                FLOOR_HALF * 2,
                FLOOR_HALF * 2
            ));
        }
        app.pointer_captured = app.wsl_cursor.is_none();
        if app.wsl_cursor.is_some() {
            app.log("WSLg detected: clipping cursor to the game window");
        } else if crate::wsl_cursor::running_under_wsl() {
            app.log("WSLg cursor helper unavailable — mouse may leave the window");
        }
        app.log("mouse captured — WASD move, double-space fly, Esc menu");
        if app.playing {
            app.log(format!("playing at {} tps", app.tps));
            app.next_tick = Instant::now() + app.tick_period();
        }
        app
    }

    pub fn selected_kind(&self) -> BlockKind {
        BlockKind::ALL[self.selected_slot.min(BlockKind::ALL.len() - 1)]
    }

    pub fn tick_period(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.tps.max(1) as f64)
    }

    pub fn log(&mut self, text: impl Into<String>) {
        self.log.push_back(LogEntry {
            tick: self.cluster.game_time(),
            text: text.into(),
        });
        while self.log.len() > LOG_CAPACITY {
            self.log.pop_front();
        }
    }

    // -- frame --------------------------------------------------------------

    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.0, 0.1);
        self.last_frame = now;
        if dt > 0.0 {
            let instant_fps = 1.0 / dt;
            self.fps += (instant_fps - self.fps) * 0.1;
        }
        self.name_timer = (self.name_timer - dt).max(0.0);
        self.attack_swing = (self.attack_swing - dt * 4.0).max(0.0);

        let events = ctx.input(|i| i.events.clone());
        let raw_motion = ctx.input(|i| i.pointer.motion());
        let pointer_delta = ctx.input(|i| i.pointer.delta());
        let focused = ctx.input(|i| i.focused);

        // Handle files dropped onto the window as resource packs.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped.last() {
            self.pending_pack = Some(Some(path.clone()));
            self.mode = UiMode::ResourcePacks;
            self.log(format!("loading dropped resource pack: {}", path.display()));
        }

        if events
            .iter()
            .any(|e| matches!(e, Event::WindowFocused(false)))
            && self.mode == UiMode::Playing
        {
            self.mode = UiMode::Pause;
            self.left_hold = 0.0;
            self.right_hold = 0.0;
        }
        let _ = focused;

        if self.mode == UiMode::Playing && self.pointer_captured {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }

        match self.mode {
            UiMode::Playing => {
                self.handle_playing_input(ctx, &events, raw_motion, pointer_delta, dt)
            }
            UiMode::Pause => self.handle_overlay_keys(&events, UiMode::Playing),
            UiMode::Inventory => self.handle_overlay_keys(&events, UiMode::Playing),
            UiMode::ResourcePacks => self.handle_overlay_keys(&events, UiMode::Playing),
            UiMode::Help => self.handle_overlay_keys(&events, UiMode::Playing),
        }

        if self.mode == UiMode::Playing {
            self.update_physics(ctx, dt);
            self.update_target();
            self.advance_autoplay(Instant::now());
        }
        self.sync_capture(ctx);

        if let Some(choice) = self.pending_pack.take() {
            self.apply_pack_choice(ctx, choice);
        }
    }

    fn handle_overlay_keys(&mut self, events: &[Event], back_to: UiMode) {
        for event in events {
            if let Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            {
                match key {
                    Key::Escape => {
                        self.mode = back_to;
                        self.left_hold = 0.0;
                        self.right_hold = 0.0;
                    }
                    Key::F3 => self.show_debug = !self.show_debug,
                    Key::E if self.mode == UiMode::Inventory => self.mode = UiMode::Playing,
                    Key::O if self.mode == UiMode::ResourcePacks => self.mode = UiMode::Playing,
                    Key::R if modifiers.ctrl && self.mode == UiMode::Pause => self.reset_world(),
                    _ => {}
                }
            }
        }
    }

    fn handle_playing_input(
        &mut self,
        ctx: &egui::Context,
        events: &[Event],
        raw_motion: Option<Vec2>,
        pointer_delta: Vec2,
        dt: f32,
    ) {
        let modifiers = ctx.input(|i| i.modifiers);
        let mut pressed_left = false;
        let mut pressed_right = false;
        let mut pressed_middle = false;
        let mut scroll = 0.0f32;

        for event in events {
            match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    if *repeat && !matches!(key, Key::Minus | Key::Equals | Key::Plus) {
                        continue;
                    }
                    self.handle_playing_key(*key, *modifiers);
                    if self.mode != UiMode::Playing {
                        return;
                    }
                }
                Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => match button {
                    PointerButton::Primary => pressed_left = true,
                    PointerButton::Secondary => pressed_right = true,
                    PointerButton::Middle => pressed_middle = true,
                    _ => {}
                },
                Event::MouseWheel { delta, .. } => {
                    scroll += delta.y;
                }
                _ => {}
            }
        }

        if self.mode != UiMode::Playing {
            return;
        }

        // Mouse look while captured. A few frames after (re)capturing are
        // ignored so the pointer grab/recenter cannot yank the camera.
        if self.skip_look_frames > 0 {
            self.skip_look_frames -= 1;
            self.last_pointer_pos = None;
        } else if self.pointer_captured {
            let motion = if self.wsl_cursor.is_some() {
                self.wsl_look_delta(events, ctx.content_rect().center())
            } else {
                raw_motion.unwrap_or(pointer_delta)
            };
            if motion.x != 0.0 || motion.y != 0.0 {
                let clamped =
                    Vec2::new(motion.x.clamp(-400.0, 400.0), motion.y.clamp(-400.0, 400.0));
                self.player.add_look(clamped.x, clamped.y, LOOK_SENSITIVITY);
            }
        }
        if scroll != 0.0 {
            let step = if scroll > 0.0 { -1 } else { 1 };
            self.select_slot_wrapping(step as isize);
        }
        if pressed_middle {
            self.pick_block();
        }
        if pressed_left {
            self.break_target();
            self.left_hold = REPEAT_DELAY;
            self.attack_swing = 1.0;
        }
        if pressed_right && self.use_target(modifiers.shift) {
            self.right_hold = REPEAT_DELAY;
        }
        let _ = dt;
    }

    fn handle_playing_key(&mut self, key: Key, modifiers: Modifiers) {
        match key {
            Key::Escape => {
                self.mode = UiMode::Pause;
                self.left_hold = 0.0;
                self.right_hold = 0.0;
            }
            Key::E => {
                self.mode = UiMode::Inventory;
                self.left_hold = 0.0;
                self.right_hold = 0.0;
            }
            Key::O => {
                self.mode = UiMode::ResourcePacks;
                self.rescan_packs();
                self.left_hold = 0.0;
                self.right_hold = 0.0;
            }
            Key::F1 | Key::Questionmark => {
                self.mode = UiMode::Help;
                self.left_hold = 0.0;
                self.right_hold = 0.0;
            }
            Key::F3 => self.show_debug = !self.show_debug,
            Key::H => self.show_tooltip = !self.show_tooltip,
            Key::P => self.toggle_play(),
            Key::T => {
                if modifiers.shift {
                    self.tick(20);
                    self.log("advanced 20 ticks");
                } else {
                    self.tick(1);
                }
            }
            Key::Period => self.tick(1),
            Key::F => self.settle(),
            Key::Plus | Key::Equals => self.adjust_speed(1),
            Key::Minus => self.adjust_speed(-1),
            Key::R if modifiers.ctrl => self.reset_world(),
            Key::Num1 => self.select_slot(0),
            Key::Num2 => self.select_slot(1),
            Key::Num3 => self.select_slot(2),
            Key::Num4 => self.select_slot(3),
            Key::Num5 => self.select_slot(4),
            Key::Num6 => self.select_slot(5),
            Key::Num7 => self.select_slot(6),
            Key::Num8 => self.select_slot(7),
            Key::Num9 => self.select_slot(8),
            Key::Num0 => self.select_slot(9),
            Key::Y => self.select_slot(10),
            Key::U => self.select_slot(11),
            Key::I => self.select_slot(12),
            Key::J => self.select_slot(13),
            Key::Space => {
                let now = Instant::now();
                if let Some(last) = self.last_space_press
                    && now.duration_since(last) < Duration::from_millis(300)
                {
                    self.player.flying = !self.player.flying;
                    self.player.vel.y = 0.0;
                    self.log(if self.player.flying {
                        "flying enabled"
                    } else {
                        "flying disabled"
                    });
                    self.last_space_press = None;
                } else {
                    self.last_space_press = Some(now);
                }
            }
            _ => {}
        }
    }

    pub fn select_slot(&mut self, slot: usize) {
        if slot < BlockKind::ALL.len() && slot != self.selected_slot {
            self.selected_slot = slot;
            self.name_timer = 2.0;
        }
    }

    fn select_slot_wrapping(&mut self, delta: isize) {
        let len = BlockKind::ALL.len() as isize;
        let next = (self.selected_slot as isize + delta).rem_euclid(len) as usize;
        if next != self.selected_slot {
            self.selected_slot = next;
            self.name_timer = 2.0;
        }
    }

    fn update_physics(&mut self, ctx: &egui::Context, dt: f32) {
        let (w, a, s, d, space, shift, ctrl) = ctx.input(|i| {
            (
                i.key_down(Key::W) || i.key_down(Key::ArrowUp),
                i.key_down(Key::A) || i.key_down(Key::ArrowLeft),
                i.key_down(Key::S) || i.key_down(Key::ArrowDown),
                i.key_down(Key::D) || i.key_down(Key::ArrowRight),
                i.key_down(Key::Space),
                i.modifiers.shift,
                i.modifiers.ctrl,
            )
        });
        let input = MoveInput {
            forward: (w as i32 - s as i32) as f32,
            strafe: (d as i32 - a as i32) as f32,
            jump: space,
            sneak: shift,
            sprint: ctrl,
        };
        let before = self.player.pos;
        self.player.update(dt, &input, &self.cluster);
        let moved = (self.player.pos - before).length();
        if moved > 0.0001 && (self.player.on_ground || self.player.flying) {
            self.walk_time += dt * if self.player.sprinting { 11.0 } else { 7.5 };
        }
        // Held mouse buttons repeat.
        let (left_down, right_down) = ctx.input(|i| {
            (
                i.pointer.button_down(PointerButton::Primary),
                i.pointer.button_down(PointerButton::Secondary),
            )
        });
        let shift_down = input.sneak;
        if left_down {
            self.left_hold -= dt;
            if self.left_hold <= 0.0 && self.pointer_captured {
                self.break_target();
                self.left_hold = REPEAT_DELAY;
                self.attack_swing = 1.0;
            }
        } else {
            self.left_hold = 0.0;
        }
        if right_down {
            self.right_hold -= dt;
            if self.right_hold <= 0.0 && self.pointer_captured {
                if self.use_target(shift_down) {
                    self.right_hold = REPEAT_DELAY;
                } else {
                    self.right_hold = 0.1;
                }
            }
        } else {
            self.right_hold = 0.0;
        }
    }

    pub fn update_target(&mut self) {
        let origin = self.player.eye();
        let dir = self.player.look_dir();
        self.target = raycast(&self.cluster, origin, dir, REACH_DISTANCE);
    }

    fn sync_capture(&mut self, ctx: &egui::Context) {
        let want_capture = self.mode == UiMode::Playing;

        if self.wsl_cursor.is_some() {
            let events = self.wsl_cursor.as_mut().unwrap().poll_events();
            for event in events {
                match event.as_str() {
                    "clipped" => {
                        self.wsl_cursor_captured = true;
                        self.pointer_captured = true;
                        self.last_pointer_pos = None;
                        self.skip_look_frames = 3;
                        if self.cursor_visible_applied {
                            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(false));
                            self.cursor_visible_applied = false;
                        }
                    }
                    "released" => {
                        self.wsl_cursor_captured = false;
                        self.pointer_captured = false;
                    }
                    _ => {}
                }
            }

            if want_capture && !self.wsl_capture_requested {
                if let Some(helper) = &mut self.wsl_cursor {
                    helper.request_capture();
                }
                self.wsl_capture_requested = true;
                self.wsl_cursor_captured = false;
                self.pointer_captured = false;
                self.last_pointer_pos = None;
            } else if !want_capture && self.wsl_capture_requested {
                if let Some(helper) = &mut self.wsl_cursor {
                    helper.release();
                }
                self.wsl_capture_requested = false;
                self.wsl_cursor_captured = false;
                self.pointer_captured = false;
                self.last_pointer_pos = None;
                if !self.cursor_visible_applied {
                    ctx.send_viewport_cmd(ViewportCommand::CursorVisible(true));
                    self.cursor_visible_applied = true;
                }
            }

            if self.wsl_cursor.as_mut().is_some_and(|h| !h.is_alive()) {
                self.wsl_cursor = None;
                self.wsl_capture_requested = false;
                self.wsl_cursor_captured = false;
                self.pointer_captured = false;
                if !self.cursor_visible_applied {
                    ctx.send_viewport_cmd(ViewportCommand::CursorVisible(true));
                    self.cursor_visible_applied = true;
                }
                self.log("WSLg cursor helper exited");
            }
            return;
        }

        let want_grab = if want_capture {
            preferred_cursor_grab()
        } else {
            CursorGrab::None
        };
        let want_visible = !want_capture;

        if want_visible != self.cursor_visible_applied {
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(want_visible));
            self.cursor_visible_applied = want_visible;
            if !want_visible {
                self.skip_look_frames = 3;
            }
        }
        if want_grab != self.cursor_grab_applied {
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(want_grab));
            self.cursor_grab_applied = want_grab;
            if want_grab != CursorGrab::None {
                self.skip_look_frames = 3;
            }
        }
        self.pointer_captured = want_capture;
    }

    /// Accumulates pointer deltas from raw pointer-move events, skipping the
    /// jump produced when the WSLg helper recenters the clipped host cursor.
    fn wsl_look_delta(&mut self, events: &[Event], center: Pos2) -> Vec2 {
        let mut delta = Vec2::ZERO;
        for event in events {
            if let Event::PointerMoved(pos) = event {
                if let Some(prev) = self.last_pointer_pos {
                    let jump = *pos - prev;
                    let prev_dist = prev.distance(center);
                    let pos_dist = pos.distance(center);
                    // The helper recenters the clipped Windows cursor by
                    // jumping it back near the window center. Wayland/RDP can
                    // coalesce that jump with real movement, so detect it by
                    // the large inward jump and keep only the movement after
                    // the recenter.
                    let recentered = jump.length() > 150.0 && pos_dist + 60.0 < prev_dist;
                    if recentered {
                        delta += *pos - center;
                    } else {
                        delta += jump;
                    }
                }
                self.last_pointer_pos = Some(*pos);
            }
        }
        delta
    }

    // -- world operations ---------------------------------------------------

    pub fn reset_world(&mut self) {
        self.cluster = Cluster::new(palette());
        self.tracked.clear();
        self.player.respawn();
        self.target = None;
        if self.floor_enabled {
            for x in -FLOOR_HALF..FLOOR_HALF {
                for z in -FLOOR_HALF..FLOOR_HALF {
                    let pos = BlockPos::new(x, 0, z);
                    self.cluster.set_block_state(pos, STONE);
                    self.tracked.insert(pos);
                }
            }
        }
        self.log("world reset");
    }

    fn break_target(&mut self) {
        let Some(hit) = self.target else {
            return;
        };
        let old = self
            .cluster
            .get_block_state(hit.pos)
            .unwrap_or(BlockState::AIR);
        if old == BlockState::AIR {
            return;
        }
        if self.cluster.remove_block(hit.pos, false) {
            self.tracked.remove(&hit.pos);
            self.sync_tracked();
            self.log(format!(
                "removed {} at {}",
                short_name(old),
                fmt_pos(hit.pos)
            ));
            self.update_target();
        }
    }

    fn pick_block(&mut self) {
        let Some(hit) = self.target else {
            return;
        };
        let state = self
            .cluster
            .get_block_state(hit.pos)
            .unwrap_or(BlockState::AIR);
        if let Some(kind) = kind_for_state(state)
            && let Some(idx) = BlockKind::ALL.iter().position(|&k| k == kind)
        {
            self.select_slot(idx);
            self.log(format!("picked {}", kind.name()));
        }
    }

    /// Right-click: interact with repeaters/comparators or place the held item.
    fn use_target(&mut self, sneaking: bool) -> bool {
        let Some(hit) = self.target else {
            return false;
        };
        let hit_state = self
            .cluster
            .get_block_state(hit.pos)
            .unwrap_or(BlockState::AIR);
        if !sneaking && is_repeater(hit_state) {
            let delay = repeater_delay(hit_state) % 4 + 1;
            let new_state = repeater_state(
                repeater_facing(hit_state),
                delay,
                repeater_locked(hit_state),
                repeater_powered(hit_state),
            );
            if self.cluster.set_block(hit.pos, new_state, 3) {
                self.animate_use();
                self.log(format!(
                    "repeater delay -> {} at {}",
                    delay,
                    fmt_pos(hit.pos)
                ));
            }
            self.update_target();
            return true;
        }
        if !sneaking && is_comparator(hit_state) {
            let mode = match comparator_mode(hit_state) {
                ComparatorMode::Compare => ComparatorMode::Subtract,
                ComparatorMode::Subtract => ComparatorMode::Compare,
            };
            let new_state = comparator_with_mode(hit_state, mode);
            if self.cluster.set_block(hit.pos, new_state, 3) {
                self.animate_use();
                self.log(format!(
                    "comparator mode -> {} at {}",
                    match mode {
                        ComparatorMode::Compare => "compare",
                        ComparatorMode::Subtract => "subtract",
                    },
                    fmt_pos(hit.pos)
                ));
            }
            self.update_target();
            return true;
        }
        self.place_selected(hit, sneaking)
    }

    fn animate_use(&mut self) {
        self.attack_swing = 0.8;
    }

    fn place_selected(&mut self, hit: RayHit, _sneaking: bool) -> bool {
        let target_pos = hit.pos.relative(hit.face);
        if target_pos.y() < 0 || target_pos.y() >= WORLD_HEIGHT {
            self.log("cannot place outside the world");
            return false;
        }
        let existing = self
            .cluster
            .get_block_state(target_pos)
            .unwrap_or(BlockState::AIR);
        if existing != BlockState::AIR {
            return false;
        }

        let kind = self.selected_kind();
        let horizontal_facing = component_facing(self.player.yaw);
        let (state, placed_kind) = match kind {
            BlockKind::Stone => (STONE, BlockKind::Stone),
            BlockKind::OakPlanks => (crate::blocks::OAK_PLANKS, BlockKind::OakPlanks),
            BlockKind::Bricks => (crate::blocks::BRICKS, BlockKind::Bricks),
            BlockKind::Wire => (DEFAULT_WIRE, BlockKind::Wire),
            BlockKind::Torch => {
                if hit.face.is_horizontal() {
                    (wall_torch_state(hit.face, true), BlockKind::WallTorch)
                } else {
                    (torch_state(true), BlockKind::Torch)
                }
            }
            BlockKind::WallTorch => {
                if !hit.face.is_horizontal() {
                    self.log("wall torch must be placed on a side face");
                    return false;
                }
                (wall_torch_state(hit.face, true), BlockKind::WallTorch)
            }
            BlockKind::Repeater => (
                repeater_state(horizontal_facing, 1, false, false),
                BlockKind::Repeater,
            ),
            BlockKind::Comparator => (
                oxglt_blocks::redstone::comparator::comparator_state(
                    horizontal_facing,
                    ComparatorMode::Compare,
                    false,
                    0,
                ),
                BlockKind::Comparator,
            ),
            BlockKind::Observer => {
                let facing = self.player.camera().forward_direction().opposite();
                (observer_state(facing, false), BlockKind::Observer)
            }
            BlockKind::Piston => (piston_state(hit.face, false, false), BlockKind::Piston),
            BlockKind::StickyPiston => {
                (piston_state(hit.face, false, true), BlockKind::StickyPiston)
            }
            BlockKind::Slime => (SLIME, BlockKind::Slime),
            BlockKind::Honey => (HONEY, BlockKind::Honey),
            BlockKind::Tnt => (tnt_state(false), BlockKind::Tnt),
        };

        // Vanilla placement context checks orientation and support before the
        // block is placed.
        let cannot_survive = match self.cluster.palette().get(state) {
            Some(block) => !block.can_survive(CanSurviveArgs {
                cluster: &self.cluster,
                state: &state,
                position: &target_pos,
            }),
            None => false,
        };
        if cannot_survive {
            self.log(format!(
                "{} cannot survive at {}",
                short_name(state),
                fmt_pos(target_pos)
            ));
            return false;
        }

        // Torches need a sturdy supporting face (the engine does not model
        // this yet; vanilla drops torches without support).
        if kind == BlockKind::Torch || kind == BlockKind::WallTorch {
            if placed_kind == BlockKind::Torch {
                let below = target_pos.below();
                let below_state = self
                    .cluster
                    .get_block_state(below)
                    .unwrap_or(BlockState::AIR);
                if !self
                    .cluster
                    .is_face_sturdy(below, below_state, Direction::Up)
                {
                    self.log("torch needs a solid block below");
                    return false;
                }
            } else {
                let support_state = self
                    .cluster
                    .get_block_state(hit.pos)
                    .unwrap_or(BlockState::AIR);
                if !self
                    .cluster
                    .is_face_sturdy(hit.pos, support_state, hit.face)
                {
                    self.log("wall torch needs a solid supporting wall");
                    return false;
                }
            }
        }

        if is_full_cube(state) && block_intersects_player(self, target_pos) {
            self.log("block would intersect the player");
            return false;
        }

        if self.cluster.set_block(target_pos, state, 3) {
            self.tracked.insert(target_pos);
            self.animate_use();
            let actual = self.cluster.get_block_state(target_pos).unwrap_or(state);
            let _ = placed_kind;
            self.log(format!(
                "placed {} at {}",
                short_name(actual),
                fmt_pos(target_pos)
            ));
            self.sync_tracked();
            self.update_target();
            true
        } else {
            false
        }
    }

    // -- simulation ---------------------------------------------------------

    fn step_tick(&mut self) {
        self.cluster.tick();
        self.sync_tracked();
    }

    /// Keeps the render set in sync with blocks moved or broken by simulation
    /// (pistons, redstone updates, block entities). All new blocks appear
    /// adjacent to a block that existed before the tick, so one neighborhood
    /// expansion around the tracked set is enough.
    fn sync_tracked(&mut self) {
        let mut snapshot: Vec<(BlockPos, bool)> = Vec::with_capacity(self.tracked.len());
        for &pos in &self.tracked {
            let state = self.cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
            let piston = is_piston_base(state) || is_piston_head(state) || is_moving_piston(state);
            snapshot.push((pos, piston));
        }
        let expand = snapshot.iter().any(|(_, piston)| *piston);
        for (pos, _) in snapshot {
            let state = self.cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
            if state == BlockState::AIR {
                self.tracked.remove(&pos);
            } else if expand {
                for dir in Direction::ALL {
                    let neighbor = pos.relative(dir);
                    if self
                        .cluster
                        .get_block_state(neighbor)
                        .is_some_and(|state| state != BlockState::AIR)
                    {
                        self.tracked.insert(neighbor);
                    }
                }
            }
        }
    }

    pub fn tick(&mut self, count: u64) {
        for _ in 0..count {
            self.step_tick();
        }
    }

    pub fn settle(&mut self) {
        let mut count = 0;
        while (self.cluster.pending_block_ticks() > 0
            || self.cluster.pending_block_events() > 0
            || self.cluster.entity_count() > 0
            || self.cluster.block_entity_count() > 0)
            && count < MAX_SETTLE_TICKS
        {
            self.step_tick();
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
            self.log("paused simulation");
        }
    }

    pub fn adjust_speed(&mut self, delta: i32) {
        self.tps = (self.tps as i32 + delta).clamp(MIN_TPS as i32, MAX_TPS as i32) as u32;
        self.next_tick = Instant::now() + self.tick_period();
        self.log(format!("speed: {} tps", self.tps));
    }

    pub fn advance_autoplay(&mut self, now: Instant) {
        if !self.playing || now < self.next_tick {
            return;
        }
        let mut ticks = 0;
        while now >= self.next_tick && ticks < 64 {
            self.step_tick();
            self.next_tick += self.tick_period();
            ticks += 1;
        }
        if self.next_tick <= now {
            self.next_tick = now + self.tick_period();
        }
    }

    // -- resource pack ------------------------------------------------------

    pub fn rescan_packs(&mut self) {
        self.discovered_packs = discover_packs();
    }

    fn apply_pack_choice(&mut self, ctx: &egui::Context, choice: Option<PathBuf>) {
        match choice {
            None => {
                let scene = SceneTextures::build(ctx, None);
                self.pack_status = build_pack_status(None, &scene);
                self.scene = scene;
                self.resource_pack = None;
                self.pack_error = None;
                self.pack_path_input.clear();
                self.log("using built-in fallback textures");
            }
            Some(path) => match ResourcePack::open(&path) {
                Ok(pack) => {
                    let scene = SceneTextures::build(ctx, Some(&pack));
                    self.pack_status = build_pack_status(Some(&pack), &scene);
                    self.scene = scene;
                    self.resource_pack = Some(pack);
                    self.pack_error = None;
                    self.pack_path_input = path.display().to_string();
                    self.log(format!(
                        "resource pack: {} ({} pack textures, {} fallback, {} missing models)",
                        self.pack_status.name,
                        self.pack_status.packed_textures,
                        self.pack_status.fallback_textures,
                        self.pack_status.missing_models.len()
                    ));
                }
                Err(err) => {
                    self.pack_error = Some(err.clone());
                    self.log(format!("resource pack failed: {err}"));
                }
            },
        }
    }

    // -- painting -----------------------------------------------------------

    pub fn paint_scene(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let painter = ui.painter_at(rect);
        let camera = self.player.camera();
        self.last_stats = draw_world(
            &painter,
            rect,
            &self.scene,
            &self.cluster,
            &self.tracked,
            camera,
        );
        if let Some(hit) = self.target {
            let target_state = self
                .cluster
                .get_block_state(hit.pos)
                .unwrap_or(BlockState::AIR);
            if target_state != BlockState::AIR {
                draw_block_outline(
                    &painter,
                    rect,
                    camera,
                    &self.cluster,
                    hit.pos,
                    target_state,
                    Color32::from_black_alpha(220),
                    2.0,
                );
            }
        }

        // First-person held item.
        let swing = self.attack_swing;
        let bob = if self.player.on_ground || self.player.flying {
            self.walk_time.sin() * 0.5
        } else {
            0.0
        };
        let held_rect = Rect::from_min_size(
            pos2(
                rect.right() - rect.width() * 0.31 + swing * 24.0,
                rect.bottom() - rect.height() * 0.40 + bob * 8.0 + swing * 18.0,
            ),
            vec2(rect.width() * 0.28, rect.height() * 0.40),
        );
        paint_held_item(
            &painter,
            held_rect,
            &self.scene,
            self.selected_kind(),
            bob + swing * 0.5,
        );

        if self.mode != UiMode::Playing {
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(130));
        }

        self.paint_hud(&painter, rect);
    }

    fn paint_hud(&self, painter: &egui::Painter, rect: Rect) {
        // Crosshair.
        if self.mode == UiMode::Playing {
            let c = rect.center();
            let shadow = Color32::from_black_alpha(140);
            let white = Color32::from_white_alpha(235);
            painter.line_segment(
                [c + vec2(-8.0, 0.0), c + vec2(8.0, 0.0)],
                Stroke::new(3.0, shadow),
            );
            painter.line_segment(
                [c + vec2(0.0, -8.0), c + vec2(0.0, 8.0)],
                Stroke::new(3.0, shadow),
            );
            painter.line_segment(
                [c + vec2(-7.0, 0.0), c + vec2(7.0, 0.0)],
                Stroke::new(1.6, white),
            );
            painter.line_segment(
                [c + vec2(0.0, -7.0), c + vec2(0.0, 7.0)],
                Stroke::new(1.6, white),
            );
        }

        // Block tooltip (Jade/WTHIT style).
        if self.show_tooltip
            && self.mode == UiMode::Playing
            && let Some(hit) = self.target
        {
            let state = self
                .cluster
                .get_block_state(hit.pos)
                .unwrap_or(BlockState::AIR);
            if state != BlockState::AIR {
                let mut lines: Vec<(String, Color32)> = Vec::new();
                lines.push((
                    format!("{}  {}", block_name(state), fmt_pos(hit.pos)),
                    Color32::from_rgb(255, 255, 255),
                ));
                let mut props = describe_state(state);
                props.push(format!(
                    "signal: {} (direct {})",
                    self.cluster.get_best_neighbor_signal(hit.pos),
                    self.cluster.get_direct_signal_to(hit.pos)
                ));
                if self.cluster.has_scheduled_block_tick(hit.pos, state) {
                    let due = if self.cluster.will_tick_this_tick(hit.pos, state) {
                        "due now"
                    } else {
                        "pending"
                    };
                    props.push(format!("tick: {due}"));
                }
                for prop in props {
                    lines.push((prop, Color32::from_rgb(190, 205, 225)));
                }
                paint_text_panel(
                    painter,
                    pos2(rect.center().x - 0.0, rect.top() + 18.0),
                    Align2::CENTER_TOP,
                    &lines,
                    13.0,
                );
            }
        }

        // Item name toast above the hotbar.
        if self.name_timer > 0.0 && self.mode == UiMode::Playing {
            let name = self.selected_kind().name();
            let alpha = (self.name_timer / 0.5).clamp(0.0, 1.0);
            let color = Color32::from_rgba_unmultiplied(255, 255, 255, (alpha * 255.0) as u8);
            let shadow = Color32::from_rgba_unmultiplied(0, 0, 0, (alpha * 180.0) as u8);
            let y = rect.bottom() - 104.0;
            painter.text(
                pos2(rect.center().x + 1.5, y + 1.5),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(15.0),
                shadow,
            );
            painter.text(
                pos2(rect.center().x, y),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(15.0),
                color,
            );
        }

        // Hotbar.
        self.paint_hotbar(painter, rect);

        // Chat/log lines above the hotbar on the left.
        self.paint_log(painter, rect);

        // Compact resource pack badge top-right.
        let pack_text = if self.resource_pack.is_some() {
            format!(
                "Pack: {} ({} pack / {} fallback)",
                self.pack_status.name,
                self.pack_status.packed_textures,
                self.pack_status.fallback_textures
            )
        } else {
            "Textures: built-in fallback (press O for resource pack)".to_string()
        };
        let badge_color = if self.resource_pack.is_some() {
            Color32::from_white_alpha(170)
        } else {
            Color32::from_rgb(255, 196, 110)
        };
        painter.text(
            pos2(rect.right() - 12.0, rect.top() + 8.0),
            Align2::RIGHT_TOP,
            pack_text,
            FontId::proportional(12.0),
            badge_color,
        );

        if self.show_debug {
            self.paint_debug(painter, rect);
        }
    }

    fn paint_hotbar(&self, painter: &egui::Painter, rect: Rect) {
        let slots = BlockKind::ALL.len();
        let slot_size = 46.0f32.min((rect.width() - 40.0) / slots as f32).max(24.0);
        let bar_w = slot_size * slots as f32;
        let bar_h = slot_size;
        let left = rect.center().x - bar_w * 0.5;
        let top = rect.bottom() - bar_h - 16.0;
        let bar_rect = Rect::from_min_size(pos2(left, top), vec2(bar_w, bar_h));
        painter.rect_filled(
            bar_rect.expand(3.0),
            CornerRadius::same(4),
            Color32::from_black_alpha(170),
        );
        painter.rect_stroke(
            bar_rect.expand(3.0),
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_white_alpha(60)),
            StrokeKind::Inside,
        );
        for (i, kind) in BlockKind::ALL.iter().enumerate() {
            let slot_rect = Rect::from_min_size(
                pos2(left + i as f32 * slot_size, top),
                Vec2::splat(slot_size),
            );
            let inner = slot_rect.shrink(3.0);
            let selected = i == self.selected_slot;
            painter.rect_filled(
                inner,
                CornerRadius::same(2),
                if selected {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 46)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 12)
                },
            );
            paint_item_icon(painter, inner.shrink(2.0), &self.scene, *kind);
            painter.text(
                pos2(inner.left() + 3.0, inner.top() + 1.0),
                Align2::LEFT_TOP,
                kind.key().to_string(),
                FontId::monospace(9.0),
                Color32::from_white_alpha(130),
            );
            if selected {
                painter.rect_stroke(
                    inner.expand(1.5),
                    CornerRadius::same(3),
                    Stroke::new(2.5, Color32::from_rgb(255, 255, 255)),
                    StrokeKind::Inside,
                );
            } else {
                painter.rect_stroke(
                    inner,
                    CornerRadius::same(2),
                    Stroke::new(1.0, Color32::from_white_alpha(45)),
                    StrokeKind::Inside,
                );
            }
        }
    }

    fn paint_log(&self, painter: &egui::Painter, rect: Rect) {
        if self.log.is_empty() || self.mode != UiMode::Playing {
            return;
        }
        let max_lines = 6usize;
        let entries: Vec<&LogEntry> = self.log.iter().rev().take(max_lines).rev().collect();
        let font = FontId::monospace(11.0);
        let line_h = 14.0;
        let mut y = rect.bottom() - 16.0 - 46.0 - 12.0 - entries.len() as f32 * line_h;
        let max_width = (rect.width() * 0.42).max(200.0);
        for entry in entries {
            let text = format!("[{}] {}", entry.tick, entry.text);
            let galley = painter.layout_no_wrap(text, font.clone(), Color32::from_white_alpha(215));
            let width = galley.size().x.min(max_width) + 10.0;
            let bg = Rect::from_min_size(pos2(10.0, y), vec2(width, line_h + 1.0));
            painter.rect_filled(bg, CornerRadius::ZERO, Color32::from_black_alpha(90));
            painter.galley(pos2(15.0, y + 1.0), galley, Color32::WHITE);
            y += line_h + 1.0;
        }
    }

    fn paint_debug(&self, painter: &egui::Painter, rect: Rect) {
        let target = match self.target {
            Some(hit) => {
                let state = self
                    .cluster
                    .get_block_state(hit.pos)
                    .unwrap_or(BlockState::AIR);
                format!(
                    "{} {} [face {}]",
                    block_name(state),
                    fmt_pos(hit.pos),
                    crate::blocks::direction_name(hit.face)
                )
            }
            None => "none".to_string(),
        };
        let pack = if self.resource_pack.is_some() {
            format!(
                "{} ({}) — {} pack, {} fallback",
                self.pack_status.name,
                self.pack_status.format,
                self.pack_status.packed_textures,
                self.pack_status.fallback_textures
            )
        } else {
            format!(
                "built-in fallback — {} textures",
                self.pack_status.fallback_textures
            )
        };
        let lines = vec![
            format!("oxglt-cluster-gui-demo  {} fps", self.fps.round() as i32),
            format!(
                "XYZ: {:.3} / {:.3} / {:.3}",
                self.player.pos.x, self.player.pos.y, self.player.pos.z
            ),
            format!(
                "Block: {}  Chunk: ({}, {})",
                fmt_pos(BlockPos::new(
                    self.player.pos.x.floor() as i32,
                    self.player.pos.y.floor() as i32,
                    self.player.pos.z.floor() as i32
                )),
                self.player.pos.x.floor() as i32 >> 4,
                self.player.pos.z.floor() as i32 >> 4
            ),
            format!(
                "Facing: {} (yaw {:.1}° pitch {:.1}°)  flying={} on_ground={}",
                crate::blocks::direction_name(
                    crate::player::component_facing(self.player.yaw).opposite()
                ),
                self.player.yaw.to_degrees(),
                self.player.pitch.to_degrees(),
                self.player.flying,
                self.player.on_ground
            ),
            format!("Target: {target}"),
            format!(
                "Held: {} (slot {})",
                self.selected_kind().name(),
                self.selected_slot + 1
            ),
            format!(
                "Game time: {}  Pending ticks: {}  Chunks: {}  Faces: {}",
                self.cluster.game_time(),
                self.cluster.pending_block_ticks(),
                self.cluster.chunk_count(),
                self.last_stats.drawn_faces
            ),
            format!(
                "Simulation: {} ({} tps)",
                if self.playing { "playing" } else { "paused" },
                self.tps
            ),
            format!("Resource pack: {pack}"),
            format!(
                "Textures in atlas: {}  missing models: {}",
                self.scene.atlas.sources.len(),
                self.scene.missing_models.len()
            ),
        ];
        let font = FontId::monospace(12.0);
        let mut y = 8.0f32;
        let _ = rect;
        for line in lines {
            let galley =
                painter.layout_no_wrap(line.clone(), font.clone(), Color32::from_white_alpha(240));
            let bounds = Rect::from_min_size(
                pos2(8.0, y),
                vec2(galley.size().x + 8.0, galley.size().y + 2.0),
            );
            painter.rect_filled(bounds, CornerRadius::ZERO, Color32::from_black_alpha(110));
            painter.galley(pos2(12.0, y + 1.0), galley, Color32::WHITE);
            y += 16.0;
        }
        let _ = rect.left();
    }
}

fn preferred_cursor_grab() -> CursorGrab {
    #[cfg(target_os = "linux")]
    {
        // winit's X11 backend does not implement CursorGrabMode::Locked, while
        // Confined keeps the pointer inside the window. Raw mouse motion still
        // provides unbounded look deltas.
        if env::var_os("WAYLAND_DISPLAY").is_none() {
            return CursorGrab::Confined;
        }
    }
    CursorGrab::Locked
}

fn block_intersects_player(app: &DemoApp, pos: BlockPos) -> bool {
    let min_x = (app.player.pos.x - crate::player::PLAYER_HALF_WIDTH).floor() as i32;
    let max_x = (app.player.pos.x + crate::player::PLAYER_HALF_WIDTH).floor() as i32;
    let min_y = app.player.pos.y.floor() as i32;
    let max_y = (app.player.pos.y + crate::player::PLAYER_HEIGHT).floor() as i32;
    let min_z = (app.player.pos.z - crate::player::PLAYER_HALF_WIDTH).floor() as i32;
    let max_z = (app.player.pos.z + crate::player::PLAYER_HALF_WIDTH).floor() as i32;
    pos.x() >= min_x
        && pos.x() <= max_x
        && pos.y() >= min_y
        && pos.y() <= max_y
        && pos.z() >= min_z
        && pos.z() <= max_z
}

fn build_pack_status(pack: Option<&ResourcePack>, scene: &SceneTextures) -> PackStatus {
    match pack {
        Some(pack) => PackStatus {
            name: pack.name.clone(),
            description: pack.description.clone(),
            format: match (pack.pack_format, &pack.supported_formats) {
                (Some(f), Some(range)) => format!("format {f} ({range})"),
                (Some(f), None) => format!("format {f}"),
                (None, _) if pack.is_jar => "client jar assets".to_string(),
                _ => "no pack_format".to_string(),
            },
            origin: pack.origin.display().to_string(),
            packed_textures: scene.atlas.packed_textures.len(),
            fallback_textures: scene.atlas.fallback_textures.len(),
            missing_models: scene.missing_models.clone(),
            errors: scene.atlas.errors.clone(),
        },
        None => PackStatus {
            name: "Built-in fallback".to_string(),
            description: "Procedural textures — not a resource pack".to_string(),
            format: "n/a".to_string(),
            origin: "(none)".to_string(),
            packed_textures: scene.atlas.packed_textures.len(),
            fallback_textures: scene.atlas.fallback_textures.len(),
            missing_models: scene.missing_models.clone(),
            errors: scene.atlas.errors.clone(),
        },
    }
}

fn fmt_pos(pos: BlockPos) -> String {
    format!("({}, {}, {})", pos.x(), pos.y(), pos.z())
}

/// Paints a small auto-sized translucent panel with multiple text lines.
pub fn paint_text_panel(
    painter: &egui::Painter,
    anchor: Pos2,
    align: Align2,
    lines: &[(String, Color32)],
    font_size: f32,
) {
    if lines.is_empty() {
        return;
    }
    let font = FontId::proportional(font_size);
    let line_height = font_size + 4.0;
    let galleys: Vec<_> = lines
        .iter()
        .map(|(text, color)| painter.layout_no_wrap(text.clone(), font.clone(), *color))
        .collect();
    let width = galleys.iter().map(|g| g.size().x).fold(0.0f32, f32::max) + 14.0;
    let height = lines.len() as f32 * line_height + 8.0;
    let rect = align.anchor_size(anchor, vec2(width, height));
    painter.rect_filled(
        rect,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(16, 16, 20, 190),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, Color32::from_white_alpha(55)),
        StrokeKind::Inside,
    );
    for (i, galley) in galleys.into_iter().enumerate() {
        painter.galley(
            pos2(rect.left() + 7.0, rect.top() + 4.0 + i as f32 * line_height),
            galley,
            Color32::WHITE,
        );
    }
}

impl eframe::App for DemoApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.begin_frame(&ctx);
        egui::CentralPanel::no_frame().show(ui, |ui| {
            self.paint_scene(ui);
        });
        self.show_overlays(&ctx);
        ctx.request_repaint();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.05, 0.06, 0.09, 1.0]
    }
}

#[cfg(test)]
mod tests;
