use super::*;
use oxglt_blocks::redstone::observer::observer_state;
use oxglt_blocks::redstone::wire::WireState;
use oxglt_blocks::redstone::{RedstoneSide, comparator::ComparatorMode, repeater::repeater_state};
use oxglt_core::cluster::Cluster;
use oxglt_core::palette::Palette;
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

fn wire_state(n: u8, e: u8, s: u8, w: u8) -> BlockState {
    let side = |v: u8| match v {
        1 => RedstoneSide::Side,
        2 => RedstoneSide::Up,
        _ => RedstoneSide::None,
    };
    WireState {
        power: 0,
        north: side(n),
        east: side(e),
        south: side(s),
        west: side(w),
    }
    .encode()
}

#[test]
fn wire_shape_codes_cover_all_ternary_combinations() {
    let mut codes = std::collections::HashSet::new();
    for n in 0..3 {
        for e in 0..3 {
            for s in 0..3 {
                for w in 0..3 {
                    let state = wire_state(n, e, s, w);
                    let wire = WireState::decode(state);
                    let code = wire_shape_code(wire);
                    assert!(code < 81);
                    assert!(codes.insert(code));
                    // WireState::encode uses (((n*3+e)*3+s)*3+w), matching our code.
                    assert_eq!(
                        code,
                        ((n as usize * 3 + e as usize) * 3 + s as usize) * 3 + w as usize
                    );
                }
            }
        }
    }
    assert_eq!(codes.len(), 81);
}

#[test]
fn wire_power_color_ranges_from_dark_to_bright() {
    let dark = wire_power_color(0);
    let bright = wire_power_color(15);
    assert_eq!(dark.r(), (0.3 * 255.0f32).round() as u8);
    assert_eq!(bright.r(), 255);
    assert!(bright.r() > dark.r());
    let mid = wire_power_color(7);
    assert!(mid.r() > dark.r() && mid.r() < bright.r());
    // Clamps above 15.
    assert_eq!(wire_power_color(99), bright);
}

#[test]
fn combine_wire_matches_vanilla_multipart_rules() {
    let mut components: [BakedModel; 6] = Default::default();
    for component in &mut components {
        component.faces = vec![BakedFace {
            corners: [Vec3::ZERO; 4],
            uvs: [[0.0; 2]; 4],
            normal: Vec3::UP,
            tint_index: Some(0),
            shade: false,
            cullface: None,
        }];
    }
    // All none -> dot only.
    assert_eq!(combine_wire(&components, 0).faces.len(), 1);
    // Straight north-south (n=1, s=1): two side arms, no dot.
    let n_s = (3 * 3 + 1) * 3;
    assert_eq!(combine_wire(&components, n_s).faces.len(), 2);
    // Corner north+east: dot + two arms.
    let n_e = (3 + 1) * 9;
    assert_eq!(combine_wire(&components, n_e).faces.len(), 3);
    // Up connection on one side adds the vertical dust model to the arm.
    let code_up_north = 2 * 27;
    assert_eq!(combine_wire(&components, code_up_north).faces.len(), 2);
    // Corner with an up connection: dot + two arms + vertical dust.
    let code_up_north_east = ((2 * 3 + 1) * 3) * 3;
    assert_eq!(combine_wire(&components, code_up_north_east).faces.len(), 4);
}

#[test]
fn scene_textures_build_builtin_atlas_and_wire_models() {
    let ctx = egui::Context::default();
    let scene = SceneTextures::build(&ctx, None);
    assert!(scene.missing_models.is_empty());
    assert_eq!(scene.wire_models.len(), 81);
    for name in [
        "block/stone",
        "block/repeater_1tick",
        "block/observer",
        "block/comparator",
    ] {
        assert!(scene.models.contains_key(name), "missing model {name}");
        assert!(!scene.model_faces(name).is_empty(), "empty model {name}");
    }
    for key in ICON_TEXTURES {
        assert!(scene.atlas.sprites.contains_key(key), "missing icon {key}");
    }
    assert!(
        scene
            .models
            .get("block/repeater_1tick")
            .unwrap()
            .faces
            .iter()
            .any(|f| {
                f.uvs
                    .iter()
                    .all(|uv| uv[0] >= 0.0 && uv[0] <= 1.0 && uv[1] >= 0.0 && uv[1] <= 1.0)
            })
    );
}

#[test]
fn world_draw_and_outline_run_headlessly() {
    let ctx = egui::Context::default();
    let scene = SceneTextures::build(&ctx, None);
    let mut palette: Palette<'static, SECTIONS> = Palette::new();
    oxglt_blocks::register(&mut palette);
    palette.register(crate::blocks::STONE, &crate::blocks::SOLID_BLOCK);
    let mut cluster = Cluster::new(palette);
    let mut tracked = HashSet::new();
    for x in -2..2 {
        for z in -2..2 {
            let pos = BlockPos::new(x, 0, z);
            cluster.set_block_state(pos, crate::blocks::STONE);
            tracked.insert(pos);
        }
    }
    cluster.set_block_state(BlockPos::new(0, 1, -2), crate::blocks::STONE);
    tracked.insert(BlockPos::new(0, 1, -2));
    let wire_state = wire_state(1, 1, 1, 1);
    cluster.set_block_state(BlockPos::new(0, 1, 0), wire_state);
    tracked.insert(BlockPos::new(0, 1, 0));
    let repeater = repeater_state(Direction::North, 2, false, true);
    cluster.set_block_state(BlockPos::new(1, 1, -1), repeater);
    tracked.insert(BlockPos::new(1, 1, -1));

    let camera = Camera {
        pos: Vec3::new(0.5, 2.62, 1.5),
        yaw: 0.0,
        pitch: -0.35,
        fov_y: 70f32.to_radians(),
    };
    let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(640.0, 400.0));
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ui| {
            let painter = ui.painter();
            let stats = draw_world(painter, rect, &scene, &cluster, &tracked, camera);
            assert!(stats.blocks >= 18);
            assert!(stats.drawn_faces > 0);
            draw_block_outline(
                painter,
                rect,
                camera,
                &cluster,
                BlockPos::new(0, 0, 0),
                crate::blocks::STONE,
                Color32::BLACK,
                2.0,
            );
            draw_block_outline(
                painter,
                rect,
                camera,
                &cluster,
                BlockPos::new(0, 1, 0),
                wire_state,
                Color32::BLACK,
                2.0,
            );
            paint_item_icon(
                painter,
                Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(48.0)),
                &scene,
                BlockKind::Observer,
            );
            paint_item_icon(
                painter,
                Rect::from_min_size(egui::Pos2::new(60.0, 0.0), Vec2::splat(48.0)),
                &scene,
                BlockKind::Repeater,
            );
            paint_held_item(
                painter,
                Rect::from_min_size(egui::Pos2::new(120.0, 0.0), Vec2::splat(120.0)),
                &scene,
                BlockKind::Stone,
                0.0,
            );
        },
    );
    assert!(!output.shapes.is_empty());
    output.textures_delta.clear();
}

#[test]
fn selection_boxes_match_block_shapes() {
    assert_eq!(
        selection_box(crate::blocks::STONE),
        ([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
    );
    let (_min, max) = selection_box(wire_state(0, 0, 0, 0));
    assert_eq!(max[1], 0.0625);
    let rep = repeater_state(Direction::North, 1, false, false);
    assert_eq!(selection_box(rep).1[1], 0.125);
    let _ = ComparatorMode::Compare;
    let _ = BlockState::AIR;
}

#[test]
fn scene_textures_use_pack_blockstate_models_and_multipart_wire() {
    use crate::render::atlas::TextureSource;

    fn tiny_png(rgba: [u8; 4]) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba(rgba));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    let dir = std::env::temp_dir().join(format!("oxglt-scene-blockstate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = &dir;
    std::fs::create_dir_all(root.join("assets/minecraft/blockstates")).unwrap();
    std::fs::create_dir_all(root.join("assets/minecraft/models/block/custom")).unwrap();
    std::fs::create_dir_all(root.join("assets/minecraft/textures/block/custom")).unwrap();
    std::fs::write(
        root.join("pack.mcmeta"),
        r#"{"pack":{"pack_format":42,"description":"Blockstate Test"}}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("assets/minecraft/blockstates/observer.json"),
        r#"{"variants":{"facing=north,powered=true":{"model":"minecraft:block/custom/observer"}}}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("assets/minecraft/blockstates/redstone_wire.json"),
        r#"{"multipart":[
            {"when":{"north":"none","east":"none","south":"none","west":"none"},"apply":{"model":"minecraft:block/custom/dot"}},
            {"when":{"power":5},"apply":{"model":"minecraft:block/custom/power5"}}
        ]}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("assets/minecraft/models/block/custom/observer.json"),
        r#"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"north":{"texture":"minecraft:block/custom/observer"}}}]}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("assets/minecraft/models/block/custom/dot.json"),
        r#"{"elements":[{"from":[0,0.25,0],"to":[16,0.25,16],"faces":{"up":{"texture":"minecraft:block/custom/dot"}}}]}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("assets/minecraft/models/block/custom/power5.json"),
        r#"{"elements":[{"from":[6,0.2,6],"to":[10,0.3,10],"faces":{"up":{"texture":"minecraft:block/custom/power5"}}}]}"#,
    )
    .unwrap();
    for name in ["observer", "dot", "power5"] {
        std::fs::write(
            root.join(format!("assets/minecraft/textures/block/custom/{name}.png")),
            tiny_png([10, 20, 30, 255]),
        )
        .unwrap();
    }

    let pack = crate::resource_pack::ResourcePack::open(root).unwrap();
    let ctx = egui::Context::default();
    let scene = SceneTextures::build(&ctx, Some(&pack));

    let resolved = scene
        .state_model(observer_state(Direction::North, true))
        .unwrap();
    assert_eq!(resolved.model, "block/custom/observer");
    assert_eq!(scene.model_faces("block/custom/observer").len(), 1);
    for key in [
        "minecraft:block/custom/observer",
        "minecraft:block/custom/dot",
        "minecraft:block/custom/power5",
    ] {
        assert_eq!(
            scene.atlas.sources.get(key),
            Some(&TextureSource::Pack),
            "{key}"
        );
    }
    // all-none wire shape selects the custom dot model only.
    assert_eq!(scene.wire_models[0].faces.len(), 1);
    assert_eq!(scene.wire_power_models[5].faces.len(), 1);
    assert!(scene.wire_power_models[4].faces.is_empty());
    assert!(scene.missing_models.is_empty());

    let _ = std::fs::remove_dir_all(root);
}
