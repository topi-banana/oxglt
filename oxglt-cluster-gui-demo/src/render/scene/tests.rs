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

fn test_camera() -> Camera {
    Camera {
        pos: Vec3::new(0.0, 0.0, 0.0),
        yaw: 0.0,
        pitch: 0.0,
        fov_y: 70f32.to_radians(),
    }
}

/// Casts a screen pixel back to the plane `x = 0.2` and returns the face's
/// true perspective UV at that point, if the ray hits the face.
fn raycast_wall_uv(
    pos: egui::Pos2,
    rect: Rect,
    focal: f32,
    camera: Camera,
    uv_min: [f32; 2],
    uv_span: [f32; 2],
) -> Option<[f32; 2]> {
    let dx = pos.x - rect.center().x;
    if dx <= 0.0 {
        return None;
    }
    let dy = pos.y - rect.center().y;
    let view_dir = Vec3::new(dx / focal, -dy / focal, 1.0).normalized();
    let world_dir =
        camera.right() * view_dir.x + camera.up() * view_dir.y + camera.forward() * view_dir.z;
    let t = 0.2 / world_dir.x;
    if t <= 0.0 {
        return None;
    }
    let hit = camera.pos + world_dir * t;
    // Wall spans x=0.2, z in [-1.1, -0.1], y in [-0.5, 0.5].
    let s = (-0.1 - hit.z) / 1.0;
    let ty = hit.y + 0.5;
    if !(0.0..=1.0).contains(&s) || !(0.0..=1.0).contains(&ty) {
        return None;
    }
    Some([
        uv_min[0] + s * uv_span[0],
        uv_min[1] + (1.0 - ty) * uv_span[1],
    ])
}

#[test]
fn close_grazing_face_gets_perspective_correct_uvs() {
    let camera = test_camera();
    let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(640.0, 400.0));
    let focal = (rect.height() * 0.5) / (camera.fov_y * 0.5).tan();
    let atlas_size = [256.0f32, 256.0];
    let uv_min = [0.30f32, 0.40];
    let uv_span = [15.0 / 256.0, 15.0 / 256.0];
    let face = RawFace {
        corners: [
            Vec3::new(0.2, -0.5, -0.1),
            Vec3::new(0.2, -0.5, -1.1),
            Vec3::new(0.2, 0.5, -1.1),
            Vec3::new(0.2, 0.5, -0.1),
        ],
        uvs: [
            [uv_min[0], uv_min[1] + uv_span[1]],
            [uv_min[0] + uv_span[0], uv_min[1] + uv_span[1]],
            [uv_min[0] + uv_span[0], uv_min[1]],
            [uv_min[0], uv_min[1]],
        ],
        color: Color32::WHITE,
        depth: 0.0,
    };

    let mut mesh = Mesh::default();
    assert!(add_projected_face(
        &mut mesh, rect, focal, camera, &face, atlas_size
    ));
    assert!(
        mesh.indices.len() > 6,
        "grazing face should be tessellated, got {} indices",
        mesh.indices.len()
    );

    let mut checked = 0usize;
    let mut max_err = 0.0f32;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let verts = [
            mesh.vertices[tri[0] as usize],
            mesh.vertices[tri[1] as usize],
            mesh.vertices[tri[2] as usize],
        ];
        let weights = [
            [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0],
            [0.6, 0.2, 0.2],
            [0.2, 0.6, 0.2],
            [0.2, 0.2, 0.6],
            [0.5, 0.25, 0.25],
            [0.25, 0.5, 0.25],
            [0.25, 0.25, 0.5],
        ];
        for w in weights {
            let screen = egui::pos2(
                w[0] * verts[0].pos.x + w[1] * verts[1].pos.x + w[2] * verts[2].pos.x,
                w[0] * verts[0].pos.y + w[1] * verts[1].pos.y + w[2] * verts[2].pos.y,
            );
            let Some(true_uv) = raycast_wall_uv(screen, rect, focal, camera, uv_min, uv_span)
            else {
                continue;
            };
            let linear_uv = [
                w[0] * verts[0].uv.x + w[1] * verts[1].uv.x + w[2] * verts[2].uv.x,
                w[0] * verts[0].uv.y + w[1] * verts[1].uv.y + w[2] * verts[2].uv.y,
            ];
            let err = ((linear_uv[0] - true_uv[0]).abs() * atlas_size[0])
                .max((linear_uv[1] - true_uv[1]).abs() * atlas_size[1]);
            max_err = max_err.max(err);
            checked += 1;
        }
    }
    assert!(checked > 50, "expected many visible samples, got {checked}");
    assert!(
        max_err < 0.5,
        "perspective UV error too high: {max_err} texels"
    );
}

#[test]
fn fronto_parallel_face_is_not_subdivided() {
    let camera = test_camera();
    let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(640.0, 400.0));
    let focal = (rect.height() * 0.5) / (camera.fov_y * 0.5).tan();
    let face = RawFace {
        corners: [
            Vec3::new(-0.5, 0.5, -2.0),
            Vec3::new(0.5, 0.5, -2.0),
            Vec3::new(0.5, -0.5, -2.0),
            Vec3::new(-0.5, -0.5, -2.0),
        ],
        uvs: [
            [0.0, 0.0],
            [15.0 / 256.0, 0.0],
            [15.0 / 256.0, 15.0 / 256.0],
            [0.0, 15.0 / 256.0],
        ],
        color: Color32::WHITE,
        depth: 0.0,
    };
    let mut mesh = Mesh::default();
    assert!(add_projected_face(
        &mut mesh,
        rect,
        focal,
        camera,
        &face,
        [256.0, 256.0]
    ));
    // Constant depth has no perspective distortion, so the quad stays as its
    // two original triangles.
    assert_eq!(mesh.indices.len(), 6);
    assert_eq!(mesh.vertices.len(), 6);
}

#[test]
fn clipped_face_stays_inside_viewport() {
    let camera = test_camera();
    let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(640.0, 400.0));
    let focal = (rect.height() * 0.5) / (camera.fov_y * 0.5).tan();
    let face = RawFace {
        corners: [
            Vec3::new(0.2, -0.5, 0.5),
            Vec3::new(0.2, -0.5, -5.0),
            Vec3::new(0.2, 0.5, -5.0),
            Vec3::new(0.2, 0.5, 0.5),
        ],
        uvs: [
            [0.0, 0.0],
            [15.0 / 256.0, 0.0],
            [15.0 / 256.0, 15.0 / 256.0],
            [0.0, 15.0 / 256.0],
        ],
        color: Color32::WHITE,
        depth: 0.0,
    };
    let mut mesh = Mesh::default();
    assert!(add_projected_face(
        &mut mesh,
        rect,
        focal,
        camera,
        &face,
        [256.0, 256.0]
    ));
    assert!(!mesh.is_empty());
    let min_x = rect.left() - SCREEN_CLIP_MARGIN - 0.01;
    let max_x = rect.right() + SCREEN_CLIP_MARGIN + 0.01;
    let min_y = rect.top() - SCREEN_CLIP_MARGIN - 0.01;
    let max_y = rect.bottom() + SCREEN_CLIP_MARGIN + 0.01;
    for v in &mesh.vertices {
        assert!(v.pos.x >= min_x && v.pos.x <= max_x, "x={}", v.pos.x);
        assert!(v.pos.y >= min_y && v.pos.y <= max_y, "y={}", v.pos.y);
    }
    assert!(mesh.indices.len() / 3 <= 2 * (1 << MAX_SUBDIV_DEPTH));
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
        "block/piston",
        "block/sticky_piston",
        "block/piston_head",
        "block/moving_piston",
        "block/slime_block",
        "block/honey_block",
        "block/tnt",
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
fn primed_tnt_entity_contributes_faces_to_scene_draw() {
    let ctx = egui::Context::default();
    let scene = SceneTextures::build(&ctx, None);
    let mut palette: Palette<'static, SECTIONS> = Palette::new();
    oxglt_blocks::register(&mut palette);
    let mut cluster = Cluster::new(palette);
    oxglt_blocks::tnt::prime(&mut cluster, BlockPos::new(0, 0, 0));
    let camera = Camera {
        pos: Vec3::new(0.5, 0.5, 3.0),
        yaw: 0.0,
        pitch: 0.0,
        fov_y: 70f32.to_radians(),
    };
    let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(320.0, 240.0));
    let tracked = HashSet::new();
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ui| {
            let stats = draw_world(ui.painter(), rect, &scene, &cluster, &tracked, camera);
            assert_eq!(stats.blocks, 0);
            assert!(stats.queued_faces > 0);
            assert!(stats.drawn_faces > 0);
        },
    );
    output.textures_delta.clear();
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
            for (i, kind) in [
                BlockKind::Piston,
                BlockKind::StickyPiston,
                BlockKind::Slime,
                BlockKind::Honey,
            ]
            .into_iter()
            .enumerate()
            {
                paint_item_icon(
                    painter,
                    Rect::from_min_size(
                        egui::Pos2::new(180.0 + i as f32 * 52.0, 0.0),
                        Vec2::splat(48.0),
                    ),
                    &scene,
                    kind,
                );
            }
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
