use super::*;
use crate::blocks::STONE;
use oxglt_blocks::piston::{HONEY, SLIME, head_state, moving_state};
use oxglt_blocks::redstone::{
    comparator::{ComparatorMode, comparator_state},
    observer::observer_state,
    repeater::repeater_state,
    torch::torch_state,
    wall_torch::wall_torch_state,
    wire::WireState,
};
use oxglt_blocks::tnt::{TNT_STATE, TNT_UNSTABLE_STATE};

#[test]
fn stone_model_has_six_cube_faces_with_default_texture() {
    let raw = resolve_model(None, "block/stone").unwrap();
    let faces = bake_model(&raw);
    assert_eq!(faces.len(), 6);
    let mut normals = Vec::new();
    for face in &faces {
        assert_eq!(face.texture, "minecraft:block/stone");
        normals.push(nearest_direction_for_test(face.normal));
        for corner in &face.corners {
            for coord in [corner.x, corner.y, corner.z] {
                assert!((0.0..=1.0).contains(&coord), "{coord}");
            }
        }
        for uv in &face.uvs {
            assert!((0.0..=1.0).contains(&uv[0]));
            assert!((0.0..=1.0).contains(&uv[1]));
        }
    }
    normals.sort_by_key(|d| *d as u8);
    let mut all = Direction::ALL.to_vec();
    all.sort_by_key(|d| *d as u8);
    assert_eq!(normals, all);
}

fn nearest_direction_for_test(v: Vec3) -> Direction {
    let mut best = Direction::Down;
    let mut best_dot = f32::NEG_INFINITY;
    for dir in Direction::ALL {
        let d = v.dot(direction_vec(dir));
        if d > best_dot {
            best_dot = d;
            best = dir;
        }
    }
    best
}

#[test]
fn observer_on_swaps_the_output_texture() {
    let off = bake_model(&resolve_model(None, "block/observer").unwrap());
    let on = bake_model(&resolve_model(None, "block/observer_on").unwrap());
    assert_eq!(off.len(), 6);
    assert_eq!(on.len(), 6);
    assert!(
        off.iter()
            .any(|f| f.texture == "minecraft:block/observer_back")
    );
    assert!(
        on.iter()
            .any(|f| f.texture == "minecraft:block/observer_back_on")
    );
    assert!(
        !on.iter()
            .any(|f| f.texture == "minecraft:block/observer_back")
    );
    assert!(
        on.iter()
            .any(|f| f.texture == "minecraft:block/observer_front")
    );
}

#[test]
fn torch_and_wall_torch_models_use_block_textures() {
    let torch = bake_model(&resolve_model(None, "block/redstone_torch").unwrap());
    assert!(!torch.is_empty());
    assert!(
        torch
            .iter()
            .all(|f| f.texture == "minecraft:block/redstone_torch")
    );
    let wall = bake_model(&resolve_model(None, "block/redstone_wall_torch_off").unwrap());
    assert!(!wall.is_empty());
    assert!(
        wall.iter()
            .all(|f| f.texture == "minecraft:block/redstone_torch_off")
    );
}

#[test]
fn repeater_and_comparator_variants_bake() {
    for delay in 1..=4 {
        for powered in [false, true] {
            for locked in [false, true] {
                let suffix = match (powered, locked) {
                    (false, false) => "",
                    (true, false) => "_on",
                    (false, true) => "_locked",
                    (true, true) => "_on_locked",
                };
                let name = format!("block/repeater_{delay}tick{suffix}");
                let raw = resolve_model(None, &name).unwrap_or_else(|| panic!("missing {name}"));
                let faces = bake_model(&raw);
                assert!(faces.len() >= 12, "{name} has {} faces", faces.len());
            }
        }
    }
    let compare = bake_model(&resolve_model(None, "block/comparator").unwrap());
    let subtract = bake_model(&resolve_model(None, "block/comparator_subtract").unwrap());
    let on = bake_model(&resolve_model(None, "block/comparator_on").unwrap());
    assert!(
        compare
            .iter()
            .any(|f| f.texture == "minecraft:block/comparator")
    );
    assert!(
        subtract
            .iter()
            .any(|f| f.texture == "minecraft:block/comparator")
    );
    assert!(
        on.iter()
            .any(|f| f.texture == "minecraft:block/comparator_on")
    );
    assert!(
        on.iter()
            .any(|f| f.texture == "minecraft:block/redstone_torch")
    );
    assert!(
        compare
            .iter()
            .any(|f| f.texture == "minecraft:block/redstone_torch_off")
    );
}

#[test]
fn piston_slime_and_honey_models_bake() {
    let piston = bake_model(&resolve_model(None, "block/piston").unwrap());
    assert!(
        piston
            .iter()
            .any(|f| f.texture == "minecraft:block/piston_top")
    );
    assert!(
        piston
            .iter()
            .any(|f| f.texture == "minecraft:block/piston_side")
    );
    assert!(
        piston
            .iter()
            .any(|f| f.texture == "minecraft:block/piston_bottom")
    );
    let extended = bake_model(&resolve_model(None, "block/piston_extended").unwrap());
    assert!(
        extended
            .iter()
            .any(|f| f.texture == "minecraft:block/piston_inner")
    );
    let sticky = bake_model(&resolve_model(None, "block/sticky_piston").unwrap());
    assert!(
        sticky
            .iter()
            .any(|f| f.texture == "minecraft:block/piston_top_sticky")
    );
    for name in [
        "block/piston_head",
        "block/piston_head_sticky",
        "block/piston_head_short",
        "block/piston_head_short_sticky",
        "block/moving_piston",
    ] {
        let faces = bake_model(&resolve_model(None, name).unwrap());
        assert!(!faces.is_empty(), "{name}");
    }
    let slime = bake_model(&resolve_model(None, "block/slime_block").unwrap());
    assert_eq!(slime.len(), 6);
    assert!(
        slime
            .iter()
            .all(|f| f.texture == "minecraft:block/slime_block")
    );
    let honey = bake_model(&resolve_model(None, "block/honey_block").unwrap());
    assert_eq!(honey.len(), 6);
    for texture in [
        "minecraft:block/honey_block_top",
        "minecraft:block/honey_block_side",
        "minecraft:block/honey_block_bottom",
    ] {
        assert!(honey.iter().any(|f| f.texture == texture), "{texture}");
    }

    let expected_rotations = [
        (Direction::North, ModelRotation::new(0.0, 0.0)),
        (Direction::East, ModelRotation::new(0.0, 90.0)),
        (Direction::South, ModelRotation::new(0.0, 180.0)),
        (Direction::West, ModelRotation::new(0.0, 270.0)),
        (Direction::Up, ModelRotation::new(90.0, 0.0)),
        (Direction::Down, ModelRotation::new(270.0, 0.0)),
    ];
    for (facing, rot) in expected_rotations {
        let m = state_model(piston_state(facing, false, false)).unwrap();
        assert_eq!(m.model, "block/piston");
        assert_eq!(m.rotation, rot);
        let m = state_model(piston_state(facing, true, true)).unwrap();
        assert_eq!(m.model, "block/sticky_piston_extended");
        assert_eq!(m.rotation, rot);
        let m = state_model(head_state(
            facing,
            oxglt_blocks::piston::PistonType::Sticky,
            false,
        ))
        .unwrap();
        assert_eq!(m.model, "block/piston_head_sticky");
        assert_eq!(m.rotation, rot);
        let m = state_model(moving_state(
            facing,
            oxglt_blocks::piston::PistonType::Default,
        ))
        .unwrap();
        assert_eq!(m.model, "block/moving_piston");
        assert_eq!(m.rotation, rot);
    }
    assert_eq!(state_model(SLIME).unwrap().model, "block/slime_block");
    assert_eq!(state_model(HONEY).unwrap().model, "block/honey_block");
}

#[test]
fn tnt_model_bakes_with_side_top_and_bottom_textures() {
    let tnt = bake_model(&resolve_model(None, "block/tnt").unwrap());
    assert_eq!(tnt.len(), 6);
    for texture in [
        "minecraft:block/tnt_side",
        "minecraft:block/tnt_top",
        "minecraft:block/tnt_bottom",
    ] {
        assert!(tnt.iter().any(|f| f.texture == texture), "{texture}");
    }
    assert!(tnt.iter().all(|f| f.cullface.is_some()));
    assert_eq!(state_model(TNT_STATE).unwrap().model, "block/tnt");
    assert_eq!(state_model(TNT_UNSTABLE_STATE).unwrap().model, "block/tnt");
    let (block, props) = state_block_properties(TNT_UNSTABLE_STATE).unwrap();
    assert_eq!(block, "tnt");
    assert_eq!(props, vec![("unstable".to_string(), "true".to_string())]);
}

#[test]
fn wire_component_models_have_tinted_and_overlay_faces() {
    for model in WIRE_COMPONENT_MODELS {
        let raw = resolve_model(None, model).unwrap_or_else(|| panic!("missing {model}"));
        let faces = bake_model(&raw);
        assert!(!faces.is_empty(), "{model}");
        assert!(faces.iter().any(|f| f.tint_index == Some(0)), "{model}");
        assert!(
            faces
                .iter()
                .any(|f| f.texture.ends_with("redstone_dust_overlay")),
            "{model}"
        );
    }
}

#[test]
fn state_model_follows_vanilla_facing_rotations() {
    let solid = state_model(STONE).unwrap();
    assert_eq!(solid.model, "block/stone");
    assert_eq!(solid.rotation, ModelRotation::NONE);

    let expected_repeater_y = [
        (Direction::South, 0.0),
        (Direction::West, 90.0),
        (Direction::North, 180.0),
        (Direction::East, 270.0),
    ];
    for (facing, y) in expected_repeater_y {
        let state = repeater_state(facing, 3, false, true);
        let m = state_model(state).unwrap();
        assert_eq!(m.model, "block/repeater_3tick_on");
        assert_eq!(m.rotation.y, y);
        let comp = comparator_state(facing, ComparatorMode::Subtract, false, 0);
        let cm = state_model(comp).unwrap();
        assert_eq!(cm.model, "block/comparator_subtract");
        assert_eq!(cm.rotation.y, y);
    }

    let unlock_unpowered = state_model(repeater_state(Direction::North, 2, true, false)).unwrap();
    assert_eq!(unlock_unpowered.model, "block/repeater_2tick_locked");
    let locked_powered = state_model(repeater_state(Direction::North, 4, true, true)).unwrap();
    assert_eq!(locked_powered.model, "block/repeater_4tick_on_locked");

    let expected_observer = [
        (Direction::North, ModelRotation::new(0.0, 0.0)),
        (Direction::East, ModelRotation::new(0.0, 90.0)),
        (Direction::South, ModelRotation::new(0.0, 180.0)),
        (Direction::West, ModelRotation::new(0.0, 270.0)),
        (Direction::Up, ModelRotation::new(90.0, 0.0)),
        (Direction::Down, ModelRotation::new(270.0, 0.0)),
    ];
    for (facing, rot) in expected_observer {
        let m = state_model(observer_state(facing, true)).unwrap();
        assert_eq!(m.model, "block/observer_on");
        assert_eq!(m.rotation, rot);
    }

    let expected_wall_y = [
        (Direction::East, 0.0),
        (Direction::South, 90.0),
        (Direction::West, 180.0),
        (Direction::North, 270.0),
    ];
    for (facing, y) in expected_wall_y {
        let m = state_model(wall_torch_state(facing, true)).unwrap();
        assert_eq!(m.model, "block/redstone_wall_torch");
        assert_eq!(m.rotation.y, y);
    }

    assert_eq!(
        state_model(torch_state(false)).unwrap().model,
        "block/redstone_torch_off"
    );
    let wire = WireState {
        power: 3,
        north: oxglt_blocks::redstone::RedstoneSide::None,
        east: oxglt_blocks::redstone::RedstoneSide::None,
        south: oxglt_blocks::redstone::RedstoneSide::None,
        west: oxglt_blocks::redstone::RedstoneSide::None,
    }
    .encode();
    assert!(state_model(wire).is_none());
}

#[test]
fn pack_model_override_and_parent_inheritance_are_supported() {
    let dir = std::env::temp_dir().join(format!("oxglt-model-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/minecraft/models/block")).unwrap();
    std::fs::write(
        dir.join("pack.mcmeta"),
        r#"{"pack":{"pack_format":15,"description":"Model Test"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("assets/minecraft/models/block/stone.json"),
        r#"{"parent":"minecraft:block/cube_all","textures":{"all":"minecraft:block/custom_stone"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("assets/minecraft/models/block/oak_planks.json"),
        r#"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"minecraft:block/custom_top"}}}]}"#,
    )
    .unwrap();
    // Malformed override must fall back to the built-in model.
    std::fs::write(
        dir.join("assets/minecraft/models/block/bricks.json"),
        "{ not valid json",
    )
    .unwrap();

    let pack = ResourcePack::open(&dir).unwrap();
    let stone = bake_model(&resolve_model(Some(&pack), "block/stone").unwrap());
    assert_eq!(stone.len(), 6);
    assert!(
        stone
            .iter()
            .all(|f| f.texture == "minecraft:block/custom_stone")
    );

    let planks = bake_model(&resolve_model(Some(&pack), "block/oak_planks").unwrap());
    assert_eq!(planks.len(), 1);
    assert_eq!(planks[0].texture, "minecraft:block/custom_top");

    let bricks = bake_model(&resolve_model(Some(&pack), "block/bricks").unwrap());
    assert_eq!(bricks.len(), 6);
    assert!(bricks.iter().all(|f| f.texture == "minecraft:block/bricks"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_texture_variable_resolves_to_missingno() {
    let raw = resolve_model(None, "block/stone").unwrap();
    let mut raw = raw;
    raw.textures
        .insert("all".to_string(), "#nonexistent".to_string());
    let faces = bake_model(&raw);
    assert!(
        faces
            .iter()
            .all(|f| f.texture == "minecraft:block/missingno")
    );
}

#[test]
fn required_models_are_all_available_builtin() {
    for name in required_model_names() {
        assert!(
            resolve_model(None, &name).is_some(),
            "builtin model {name} is missing"
        );
    }
}

#[test]
fn pack_blockstates_select_variants_rotations_and_wire_multipart() {
    let dir = std::env::temp_dir().join(format!("oxglt-blockstate-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/minecraft/blockstates")).unwrap();
    std::fs::write(
        dir.join("assets/minecraft/blockstates/observer.json"),
        r#"{"variants":{"facing=up,powered=true":{"model":"minecraft:block/custom/observer_on","x":270},"facing=north,powered=false":{"model":"minecraft:block/observer"}}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("assets/minecraft/blockstates/redstone_wire.json"),
        r#"{"multipart":[
            {"when":{"OR":[{"north":"none","east":"none","south":"none","west":"none"}]},"apply":{"model":"minecraft:block/dust/dot"}},
            {"when":{"north":"side|up"},"apply":{"model":"minecraft:block/dust/side0"}},
            {"when":{"power":3},"apply":{"model":"minecraft:block/dust/power3"}}
        ]}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("assets/minecraft/blockstates/tnt.json"),
        r#"{"variants":{"unstable=false":{"model":"minecraft:block/tnt"},"unstable=true":{"model":"minecraft:block/custom/tnt_unstable"}}}"#,
    )
    .unwrap();

    let pack = ResourcePack::open(&dir).unwrap();
    let blockstates = PackBlockstates::load(&pack);
    let up = blockstates
        .resolve_state(observer_state(Direction::Up, true))
        .unwrap();
    assert_eq!(up.model, "block/custom/observer_on");
    assert_eq!(up.rotation, ModelRotation::new(90.0, 0.0));
    let fallback = blockstates
        .resolve_state(observer_state(Direction::South, true))
        .unwrap();
    assert_eq!(fallback.model, "block/observer_on");

    assert!(blockstates.has_wire_multipart());
    let dot = blockstates.wire_shape_variants("none", "none", "none", "none");
    assert_eq!(dot.len(), 1);
    assert_eq!(dot[0].model, "block/dust/dot");
    let side = blockstates.wire_shape_variants("side", "none", "none", "none");
    assert_eq!(side.len(), 1);
    assert_eq!(side[0].model, "block/dust/side0");
    // Power-only parts never leak into shape models.
    assert!(
        blockstates
            .wire_shape_variants("side", "none", "none", "none")
            .iter()
            .all(|m| m.model != "block/dust/power3")
    );
    let power = blockstates.wire_power_variants(3);
    assert_eq!(power.len(), 1);
    assert_eq!(power[0].model, "block/dust/power3");
    assert!(blockstates.wire_power_variants(4).is_empty());

    assert_eq!(
        blockstates.resolve_state(TNT_STATE).unwrap().model,
        "block/tnt"
    );
    assert_eq!(
        blockstates.resolve_state(TNT_UNSTABLE_STATE).unwrap().model,
        "block/custom/tnt_unstable"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
