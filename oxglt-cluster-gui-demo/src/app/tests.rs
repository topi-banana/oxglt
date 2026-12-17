use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use super::*;
use crate::{
    blocks::{BRICKS, OAK_PLANKS},
    player::RayHit,
};
use oxglt_blocks::redstone::wire::is_wire;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn test_ctx() -> egui::Context {
    egui::Context::default()
}

fn test_app_with_ctx(ctx: &egui::Context, config: Config) -> DemoApp {
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    DemoApp::new(&cc, config)
}

fn test_app() -> (egui::Context, DemoApp) {
    let ctx = test_ctx();
    let app = test_app_with_ctx(
        &ctx,
        Config {
            resource_pack: None,
            tps: 10,
            play: false,
            floor: true,
            auto_discover: false,
        },
    );
    (ctx, app)
}

fn floor_hit(app: &DemoApp, x: i32, z: i32) -> RayHit {
    assert_eq!(
        app.cluster.get_block_state(BlockPos::new(x, 0, z)),
        Some(STONE),
        "expected floor at {x},{z}"
    );
    RayHit {
        pos: BlockPos::new(x, 0, z),
        face: Direction::Up,
        distance: 1.0,
    }
}

fn state_at(app: &DemoApp, x: i32, y: i32, z: i32) -> BlockState {
    app.cluster
        .get_block_state(BlockPos::new(x, y, z))
        .unwrap_or(BlockState::AIR)
}

#[test]
fn new_world_has_floor_and_fallback_scene() {
    let (_ctx, app) = test_app();
    assert_eq!(app.tracked.len(), 1024);
    assert_eq!(state_at(&app, 0, 0, 0), STONE);
    assert_eq!(app.selected_kind(), BlockKind::Wire);
    assert!(!app.playing);
    assert_eq!(app.mode, UiMode::Playing);
    assert!(app.resource_pack.is_none());
    assert!(!app.log.is_empty());
    assert_eq!(app.pack_status.packed_textures, 0);
    assert!(app.pack_status.fallback_textures > 0);
}

#[test]
fn no_floor_config_starts_empty() {
    let ctx = test_ctx();
    let app = test_app_with_ctx(
        &ctx,
        Config {
            floor: false,
            auto_discover: false,
            ..Default::default()
        },
    );
    assert!(app.tracked.is_empty());
    assert_eq!(state_at(&app, 0, 0, 0), BlockState::AIR);
}

#[test]
fn placing_and_breaking_solid_blocks_updates_world_and_tracking() {
    let (_ctx, mut app) = test_app();
    app.select_slot(0); // stone
    app.target = Some(floor_hit(&app, 5, 5));
    assert!(app.use_target(false));
    assert_eq!(state_at(&app, 5, 1, 5), STONE);
    assert!(app.tracked.contains(&BlockPos::new(5, 1, 5)));

    app.select_slot(1); // oak planks
    app.target = Some(floor_hit(&app, 6, 5));
    assert!(app.use_target(false));
    assert_eq!(state_at(&app, 6, 1, 5), OAK_PLANKS);

    app.select_slot(2); // bricks
    app.target = Some(floor_hit(&app, 7, 5));
    assert!(app.use_target(false));
    assert_eq!(state_at(&app, 7, 1, 5), BRICKS);

    // Break the stone block.
    app.target = Some(RayHit {
        pos: BlockPos::new(5, 1, 5),
        face: Direction::Up,
        distance: 1.0,
    });
    app.break_target();
    assert_eq!(state_at(&app, 5, 1, 5), BlockState::AIR);
    assert!(!app.tracked.contains(&BlockPos::new(5, 1, 5)));
    assert!(app.target.is_none() || app.target.unwrap().pos != BlockPos::new(5, 1, 5));
}

#[test]
fn placing_inside_the_player_is_rejected() {
    let (_ctx, mut app) = test_app();
    app.select_slot(0);
    // Player spawns at (0.5, 1.0, 0.5): placing at (0,1,0) would intersect.
    app.target = Some(floor_hit(&app, 0, 0));
    assert!(!app.use_target(false));
    assert_eq!(state_at(&app, 0, 1, 0), BlockState::AIR);
    assert!(app.log.back().unwrap().text.contains("intersect"));
}

#[test]
fn wire_requires_sturdy_support_and_connects() {
    let (_ctx, mut app) = test_app();
    app.select_slot(3); // wire
    // Floating target in mid-air has no sturdy block below.
    app.target = Some(RayHit {
        pos: BlockPos::new(5, 5, 5),
        face: Direction::Up,
        distance: 1.0,
    });
    assert!(!app.use_target(false));
    assert_eq!(state_at(&app, 5, 6, 5), BlockState::AIR);

    // On the floor it survives and gets connections from neighbors.
    app.target = Some(floor_hit(&app, 5, 5));
    assert!(app.use_target(false));
    assert!(is_wire(state_at(&app, 5, 1, 5)));
    app.target = Some(floor_hit(&app, 6, 5));
    assert!(app.use_target(false));
    let left = oxglt_blocks::redstone::wire::WireState::decode(state_at(&app, 5, 1, 5));
    let right = oxglt_blocks::redstone::wire::WireState::decode(state_at(&app, 6, 1, 5));
    assert_eq!(left.east, oxglt_blocks::redstone::RedstoneSide::Side);
    assert_eq!(right.west, oxglt_blocks::redstone::RedstoneSide::Side);
}

#[test]
fn torch_auto_places_wall_torch_on_side_faces() {
    let (_ctx, mut app) = test_app();
    let block = BlockPos::new(5, 1, 5);
    app.cluster.set_block_state(block, STONE);
    app.tracked.insert(block);
    app.select_slot(4); // redstone torch
    app.target = Some(RayHit {
        pos: block,
        face: Direction::North,
        distance: 1.0,
    });
    assert!(app.use_target(false));
    let placed = state_at(&app, 5, 1, 4);
    assert!(oxglt_blocks::redstone::wall_torch::is_wall_torch(placed));
    assert_eq!(
        oxglt_blocks::redstone::wall_torch::wall_torch_facing(placed),
        Direction::North
    );

    // Top face places a standing torch instead.
    app.target = Some(RayHit {
        pos: block,
        face: Direction::Up,
        distance: 1.0,
    });
    assert!(app.use_target(false));
    assert!(oxglt_blocks::redstone::torch::is_torch(state_at(
        &app, 5, 2, 5
    )));

    // The dedicated wall torch slot rejects top faces.
    app.select_slot(5);
    app.target = Some(floor_hit(&app, 8, 8));
    assert!(!app.use_target(false));
    assert_eq!(state_at(&app, 8, 1, 8), BlockState::AIR);
    assert!(app.log.back().unwrap().text.contains("side face"));
}

#[test]
fn repeater_facing_and_right_click_delay_cycle() {
    let (_ctx, mut app) = test_app();
    app.player.yaw = 0.0; // looking north -> FACING south
    app.select_slot(6);
    app.target = Some(floor_hit(&app, 5, 5));
    assert!(app.use_target(false));
    let placed = state_at(&app, 5, 1, 5);
    assert!(oxglt_blocks::redstone::repeater::is_repeater(placed));
    assert_eq!(
        oxglt_blocks::redstone::repeater::repeater_facing(placed),
        Direction::South
    );
    assert_eq!(oxglt_blocks::redstone::repeater::repeater_delay(placed), 1);

    for expected in [2u8, 3, 4, 1] {
        app.target = Some(RayHit {
            pos: BlockPos::new(5, 1, 5),
            face: Direction::Up,
            distance: 1.0,
        });
        assert!(app.use_target(false));
        let state = state_at(&app, 5, 1, 5);
        assert_eq!(
            oxglt_blocks::redstone::repeater::repeater_delay(state),
            expected
        );
        assert_eq!(
            oxglt_blocks::redstone::repeater::repeater_facing(state),
            Direction::South
        );
    }
}

#[test]
fn comparator_right_click_toggles_mode() {
    let (_ctx, mut app) = test_app();
    app.player.yaw = std::f32::consts::FRAC_PI_2; // looking east -> FACING west
    app.select_slot(7);
    app.target = Some(floor_hit(&app, 5, 5));
    assert!(app.use_target(false));
    let placed = state_at(&app, 5, 1, 5);
    use oxglt_blocks::redstone::comparator::*;
    assert!(is_comparator(placed));
    assert_eq!(comparator_facing(placed), Direction::West);
    assert_eq!(comparator_mode(placed), ComparatorMode::Compare);
    let comparator_hit = RayHit {
        pos: BlockPos::new(5, 1, 5),
        face: Direction::Up,
        distance: 1.0,
    };
    app.target = Some(comparator_hit);
    assert!(app.use_target(false));
    assert_eq!(
        comparator_mode(state_at(&app, 5, 1, 5)),
        ComparatorMode::Subtract
    );
    app.target = Some(comparator_hit);
    assert!(app.use_target(false));
    assert_eq!(
        comparator_mode(state_at(&app, 5, 1, 5)),
        ComparatorMode::Compare
    );
}

#[test]
fn observer_faces_player_and_pick_block_selects_slot() {
    let (_ctx, mut app) = test_app();
    app.player.yaw = 0.0;
    app.player.pitch = 0.0; // looking north -> observer faces south
    app.select_slot(8);
    app.target = Some(floor_hit(&app, 5, 5));
    assert!(app.use_target(false));
    use oxglt_blocks::redstone::observer::*;
    let placed = state_at(&app, 5, 1, 5);
    assert!(is_observer(placed));
    assert_eq!(observer_facing(placed), Direction::South);

    // Looking down makes the observer face up.
    app.player.pitch = -89.0_f32.to_radians();
    app.target = Some(floor_hit(&app, 6, 5));
    assert!(app.use_target(false));
    assert_eq!(observer_facing(state_at(&app, 6, 1, 5)), Direction::Up);

    app.select_slot(0);
    app.target = Some(RayHit {
        pos: BlockPos::new(5, 1, 5),
        face: Direction::Up,
        distance: 1.0,
    });
    app.pick_block();
    assert_eq!(app.selected_kind(), BlockKind::Observer);
}

#[test]
fn simulation_controls_tick_settle_and_reset() {
    let (_ctx, mut app) = test_app();
    app.tick(20);
    assert_eq!(app.cluster.game_time(), 20);
    app.toggle_play();
    assert!(app.playing);
    app.adjust_speed(500);
    assert_eq!(app.tps, MAX_TPS);
    app.adjust_speed(-500);
    assert_eq!(app.tps, MIN_TPS);
    app.toggle_play();
    assert!(!app.playing);

    // Autoplay advances when due.
    app.playing = true;
    app.next_tick = Instant::now() - Duration::from_millis(1);
    let before = app.cluster.game_time();
    app.advance_autoplay(Instant::now());
    assert!(app.cluster.game_time() > before);
    app.playing = false;

    app.select_slot(0);
    app.target = Some(floor_hit(&app, 5, 5));
    assert!(app.use_target(false));
    assert_eq!(state_at(&app, 5, 1, 5), STONE);
    app.reset_world();
    assert_eq!(app.cluster.game_time(), 0);
    assert_eq!(state_at(&app, 5, 1, 5), BlockState::AIR);
    assert_eq!(state_at(&app, 0, 0, 0), STONE);
    assert_eq!(app.tracked.len(), 1024);
}

#[test]
fn resource_pack_switch_and_fallback_work_through_app() {
    let ctx = test_ctx();
    let mut app = test_app_with_ctx(
        &ctx,
        Config {
            auto_discover: false,
            ..Default::default()
        },
    );

    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf =
        std::env::temp_dir().join(format!("oxglt-app-pack-test-{}-{}", std::process::id(), n));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets/minecraft/textures/block")).unwrap();
    fs::write(
        dir.join("pack.mcmeta"),
        r#"{"pack":{"pack_format":15,"description":"App Test Pack"}}"#,
    )
    .unwrap();
    let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([120, 130, 140, 255]));
    img.save(dir.join("assets/minecraft/textures/block/stone.png"))
        .unwrap();

    app.apply_pack_choice(&ctx, Some(dir.clone()));
    assert_eq!(
        app.pack_status.name,
        dir.file_name().unwrap().to_string_lossy()
    );
    assert_eq!(app.pack_status.description, "App Test Pack");
    assert_eq!(app.pack_status.format, "format 15");
    assert!(app.pack_status.packed_textures >= 1);
    assert_eq!(
        app.scene.atlas.sources.get("minecraft:block/stone"),
        Some(&crate::render::atlas::TextureSource::Pack)
    );
    assert!(app.resource_pack.is_some());

    // Loading a nonexistent path keeps the current pack and records an error.
    let bad = dir.join("does-not-exist");
    app.apply_pack_choice(&ctx, Some(bad));
    assert!(app.pack_error.is_some());
    assert!(app.resource_pack.is_some());

    app.apply_pack_choice(&ctx, None);
    assert!(app.resource_pack.is_none());
    assert_eq!(
        app.scene.atlas.sources.get("minecraft:block/stone"),
        Some(&crate::render::atlas::TextureSource::Fallback)
    );
    assert_eq!(app.pack_status.packed_textures, 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_frame_paints_world_and_every_overlay() {
    let ctx = test_ctx();
    let mut app = test_app_with_ctx(
        &ctx,
        Config {
            auto_discover: false,
            ..Default::default()
        },
    );
    app.show_debug = true;
    app.show_tooltip = true;

    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
    let mut time = 0.0f64;
    for mode in [
        UiMode::Playing,
        UiMode::Pause,
        UiMode::Inventory,
        UiMode::ResourcePacks,
        UiMode::Help,
    ] {
        app.mode = mode;
        time += 0.016;
        let input = egui::RawInput {
            screen_rect: Some(rect),
            focused: true,
            time: Some(time),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.begin_frame(&ctx);
            egui::CentralPanel::no_frame().show(ui, |ui| {
                app.paint_scene(ui);
            });
            app.show_overlays(&ctx);
        });
        assert!(
            !output.shapes.is_empty(),
            "no shapes painted in mode {mode:?}"
        );
        output.textures_delta.clear();
    }
    // Tooltip fields on the initial look direction should target the floor.
    assert!(app.target.is_some());
}

#[test]
fn wsl_look_delta_accumulates_moves_and_skips_helper_recenter() {
    let (_ctx, mut app) = test_app();
    let center = pos2(640.0, 400.0);

    app.last_pointer_pos = Some(center);
    let events = vec![
        Event::PointerMoved(pos2(650.0, 405.0)),
        Event::PointerMoved(pos2(670.0, 415.0)),
    ];
    assert_eq!(app.wsl_look_delta(&events, center), vec2(30.0, 15.0));
    assert_eq!(app.last_pointer_pos, Some(pos2(670.0, 415.0)));

    // Helper recenters from near the edge back to the window center; that
    // jump must not turn the camera, but movement after it still should.
    app.last_pointer_pos = Some(pos2(1200.0, 780.0));
    let events = vec![
        Event::PointerMoved(center),
        Event::PointerMoved(pos2(655.0, 408.0)),
    ];
    assert_eq!(app.wsl_look_delta(&events, center), vec2(15.0, 8.0));

    // The event compositor may coalesce the recenter jump with subsequent
    // real movement, reporting center + movement directly.
    app.last_pointer_pos = Some(pos2(1200.0, 780.0));
    let events = vec![Event::PointerMoved(center + vec2(7.0, 4.0))];
    assert_eq!(app.wsl_look_delta(&events, center), vec2(7.0, 4.0));
}

#[test]
fn wsl_look_delta_ignores_non_pointer_events() {
    let (_ctx, mut app) = test_app();
    app.last_pointer_pos = Some(pos2(100.0, 100.0));
    let events = vec![Event::PointerGone];
    assert_eq!(app.wsl_look_delta(&events, pos2(640.0, 400.0)), Vec2::ZERO);
    assert_eq!(app.last_pointer_pos, Some(pos2(100.0, 100.0)));
}

#[test]
fn select_slot_wraps_with_scroll_direction() {
    let (_ctx, mut app) = test_app();
    app.select_slot(0);
    app.select_slot_wrapping(-1);
    assert_eq!(app.selected_slot, BlockKind::ALL.len() - 1);
    app.select_slot_wrapping(1);
    assert_eq!(app.selected_slot, 0);
    app.select_slot(99);
    assert_eq!(app.selected_slot, 0);
}
