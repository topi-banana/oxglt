use alloc::{string::String, vec, vec::Vec};

use oxglt_blocks::piston::SLIME;
use oxglt_core::{
    block::{Block, ConductorArgs},
    cluster::Cluster,
    palette::Palette,
};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::{
    Camera, ShaderSettings,
    blocks::{BRICKS, OAK_PLANKS, STONE},
    math::Vec3,
    pack::{ResourcePack, TextureImage, decode_png},
    render::{RenderOptions, RenderedImage, render_cluster},
    shader::{ShaderKind, ShaderPack, ToneMapping},
};

struct SolidBlock;

static SOLID: SolidBlock = SolidBlock;

impl<const N: usize> Block<N> for SolidBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        true
    }
}

const SECTIONS: usize = 4;

fn palette() -> Palette<'static, SECTIONS> {
    let mut palette = Palette::new();
    oxglt_blocks::register(&mut palette);
    for state in [STONE, OAK_PLANKS, BRICKS] {
        palette.register(state, &SOLID);
    }
    palette
}

fn test_cluster() -> Cluster<'static, SECTIONS> {
    let mut cluster = Cluster::new(palette());
    cluster.set_block_state(BlockPos::new(0, 0, 0), STONE);
    cluster
}

fn solid_color_png(rgba: [u8; 4]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for _ in 0..16 * 16 {
        pixels.extend_from_slice(&rgba);
    }
    TextureImage::new(16, 16, pixels).encode_png()
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&0u32.to_be_bytes());
}

fn build_png(
    width: u32,
    height: u32,
    bit_depth: u8,
    color_type: u8,
    idat_raw: &[u8],
    palette: &[u8],
    trns: &[u8],
) -> Vec<u8> {
    let mut out = Vec::from([137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[bit_depth, color_type, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    if !palette.is_empty() {
        png_chunk(&mut out, b"PLTE", palette);
    }
    if !trns.is_empty() {
        png_chunk(&mut out, b"tRNS", trns);
    }
    let zlib = miniz_oxide::deflate::compress_to_vec_zlib(idat_raw, 6);
    png_chunk(&mut out, b"IDAT", &zlib);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

fn camera_looking_at_origin_block() -> Camera {
    Camera::from_degrees(Vec3::new(0.5, 0.5, 3.0), 0.0, 0.0, 70.0)
}

fn render_test(cluster: &Cluster<'static, SECTIONS>, pack: Option<&ResourcePack>) -> RenderedImage {
    render_cluster(
        cluster,
        &RenderOptions {
            width: 64,
            height: 64,
            camera: camera_looking_at_origin_block(),
            resource_pack: pack,
            shader: None,
        },
    )
}

#[test]
fn png_roundtrip_preserves_rgba_pixels() {
    let mut rgba = Vec::new();
    for y in 0..4u8 {
        for x in 0..4u8 {
            rgba.extend_from_slice(&[x * 16, y * 32, 7, if x == 0 { 0 } else { 255 }]);
        }
    }
    let image = TextureImage::new(4, 4, rgba);
    let encoded = image.encode_png();
    assert_eq!(&encoded[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let decoded = decode_png(&encoded).expect("decode");
    assert_eq!(decoded, image);
    assert_eq!(decoded.pixel(1, 0), [16, 0, 7, 255]);
    assert_eq!(decoded.sample(0.25, 0.25), [16, 32, 7, 255]);
    assert_eq!(decoded.sample(-0.1, 0.0), [48, 0, 7, 255]);
}

#[test]
fn resource_pack_reads_texture_with_legacy_path_and_case_fallback() {
    let mut pack = ResourcePack::new();
    pack.insert(
        "assets/minecraft/textures/blocks/Stone.PNG",
        solid_color_png([12, 34, 56, 255]),
    );
    let tex = pack
        .read_texture("minecraft:block/stone")
        .expect("valid png")
        .expect("texture");
    assert_eq!(tex.pixel(0, 0), [12, 34, 56, 255]);
    assert_eq!(
        pack.read_asset("ASSETS/MINECRAFT/TEXTURES/block/stone.png"),
        None
    );
    assert!(
        pack.read_asset("assets/minecraft/textures/blocks/stone.png")
            .is_some()
    );
}

fn build_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let local_offset = out.len() as u32;
        let name_bytes = name.as_bytes();
        // Local file header.
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory entry.
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn resource_pack_loads_zip_with_nested_root() {
    let png = solid_color_png([100, 150, 200, 255]);
    let meta = br#"{"pack":{"pack_format":22,"description":"test"}}"#;
    let zip = build_stored_zip(&[
        ("MyPack/pack.mcmeta", meta),
        ("MyPack/assets/minecraft/textures/block/stone.png", &png),
    ]);
    let pack = ResourcePack::from_zip_bytes(&zip).expect("zip");
    assert_eq!(pack.pack_format, Some(22));
    assert_eq!(pack.description, "test");
    let tex = pack
        .read_texture("minecraft:block/stone")
        .expect("png")
        .expect("texture");
    assert_eq!(tex.pixel(0, 0), [100, 150, 200, 255]);
    assert!(ResourcePack::from_zip_bytes(b"not a zip").is_err());
}

#[test]
fn shader_detection_and_option_parsing() {
    assert_eq!(
        ShaderPack::detect(&ResourcePack::new()),
        ShaderKind::Vanilla
    );
    assert_eq!(
        ShaderPack::from_pack(&ResourcePack::new()).kind,
        ShaderKind::Vanilla
    );

    let mut optifine = ResourcePack::new();
    optifine.insert(
        "shaders/shaders.properties",
        "shadowDistance=80\nfogColor=#FF8000\nexposure=1.2\nsun=false\n",
    );
    optifine.insert(
        "shaders/gbuffers_terrain.vsh",
        "#define SATURATION 1.4\n// vignette\n",
    );
    optifine.insert(
        "shaders/composite.fsh",
        "// bloom and ACES tonemap\nconst float dummy = 0.0;\n",
    );
    optifine.insert(
        "shaders/block.properties",
        "block.1=minecraft:stone minecraft:granite\n",
    );
    let shader = ShaderPack::from_pack(&optifine);
    assert_eq!(shader.kind, ShaderKind::OptiFine);
    assert_eq!(shader.settings.shadow_distance, 80.0);
    assert!(shader.settings.shadows);
    assert_eq!(shader.settings.fog_color, [1.0, 128.0 / 255.0, 0.0]);
    assert_eq!(shader.settings.exposure, 1.2);
    assert_eq!(shader.settings.saturation, 1.4);
    assert_eq!(shader.settings.sun_intensity, 0.0);
    assert_eq!(shader.settings.tone_mapping, ToneMapping::Aces);
    assert!(shader.settings.bloom > 0.0);
    assert!(shader.settings.vignette > 0.0);
    assert_eq!(shader.programs.len(), 2);
    assert_eq!(
        shader.block_properties.get(&1),
        Some(&vec![
            String::from("minecraft:stone"),
            String::from("minecraft:granite")
        ])
    );
    assert!(!shader.warnings.is_empty());

    let mut iris = ResourcePack::new();
    iris.insert("shaders/iris.properties", "enableShadows=true\n");
    iris.insert("shaders/final.fsh", "// filmic\n");
    let iris_shader = ShaderPack::from_pack(&iris);
    assert_eq!(iris_shader.kind, ShaderKind::Iris);
    assert_eq!(iris_shader.settings.tone_mapping, ToneMapping::Filmic);

    let manual = ShaderPack::vanilla().with_option("exposure", "2.0");
    assert_eq!(manual.settings.exposure, 2.0);
    assert_eq!(ShaderKind::OptiFine.name(), "optifine");
}

#[test]
fn renders_sky_and_builtin_block_geometry() {
    let cluster = test_cluster();
    let image = render_test(&cluster, None);
    assert_eq!((image.width, image.height), (64, 64));
    let center = image.pixel(32, 32);
    let top = image.pixel(32, 1);
    // Center looks at the stone block; top is sky.
    assert!(center[0] > 20 && center[0] == center[1] && center[1] == center[2]);
    assert!(top[2] > top[0], "sky should be blue-ish: {top:?}");
    // Deterministic rendering.
    assert_eq!(image, render_test(&cluster, None));
    assert_eq!(&image.encode_png()[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
}

#[test]
fn pack_textures_override_fallback_and_blockstate_models_work() {
    let cluster = test_cluster();
    let mut pack = ResourcePack::new();
    pack.insert(
        "assets/minecraft/textures/block/stone.png",
        solid_color_png([220, 30, 40, 255]),
    );
    let image = render_test(&cluster, Some(&pack));
    let center = image.pixel(32, 32);
    assert!(
        center[0] > center[1] * 2 && center[0] > 80,
        "expected red stone texture, got {center:?}"
    );

    let mut custom = ResourcePack::new();
    custom.insert(
        "assets/minecraft/blockstates/stone.json",
        r#"{"variants":{"":{"model":"block/custom_stone"}}}"#,
    );
    custom.insert(
        "assets/minecraft/models/block/custom_stone.json",
        r#"{"parent":"block/cube_all","textures":{"all":"minecraft:block/custom"}}"#,
    );
    custom.insert(
        "assets/minecraft/textures/block/custom.png",
        solid_color_png([20, 40, 230, 255]),
    );
    let image = render_test(&cluster, Some(&custom));
    let center = image.pixel(32, 32);
    assert!(
        center[2] > center[0] * 2 && center[2] > 90,
        "expected blue custom model, got {center:?}"
    );
}

#[test]
fn camera_fov_and_shader_change_the_image() {
    let cluster = test_cluster();
    let base = render_test(&cluster, None);

    let narrow = render_cluster(
        &cluster,
        &RenderOptions {
            width: 64,
            height: 64,
            camera: Camera::from_degrees(Vec3::new(0.5, 0.5, 3.0), 0.0, 0.0, 25.0),
            resource_pack: None,
            shader: None,
        },
    );
    assert_ne!(base, narrow);

    let opposite = render_cluster(
        &cluster,
        &RenderOptions {
            width: 64,
            height: 64,
            camera: Camera::from_degrees(Vec3::new(0.5, 0.5, 3.0), 180.0, 0.0, 70.0),
            resource_pack: None,
            shader: None,
        },
    );
    assert_ne!(base, opposite);

    let bright = ShaderPack {
        kind: ShaderKind::Iris,
        name: String::from("test"),
        settings: ShaderSettings {
            exposure: 2.0,
            saturation: 0.0,
            ..ShaderSettings::default()
        },
        ..ShaderPack::vanilla()
    };
    let tinted = render_cluster(
        &cluster,
        &RenderOptions {
            width: 64,
            height: 64,
            camera: camera_looking_at_origin_block(),
            resource_pack: None,
            shader: Some(&bright),
        },
    );
    assert_ne!(base, tinted);
    let center = tinted.pixel(32, 32);
    assert_eq!(center[0], center[1]);
    assert_eq!(center[1], center[2]);
}

#[test]
fn redstone_block_renders_as_opaque_red_cube() {
    let state = oxglt_blocks::redstone::REDSTONE_BLOCK_STATE;
    assert!(crate::blocks::is_opaque_cube(state));
    assert_eq!(
        crate::model::state_model(state)
            .expect("redstone block model")
            .model,
        "block/redstone_block"
    );

    let mut cluster = Cluster::new(palette());
    cluster.set_block_state(BlockPos::new(0, 0, 0), state);
    let sky = render_test(&Cluster::new(palette()), None);
    let image = render_test(&cluster, None);
    assert_ne!(image, sky);
    let center = image.pixel(32, 32);
    assert!(
        center[0] > center[1].saturating_add(30)
            && center[0] > center[2].saturating_add(30)
            && center[0] > 40,
        "expected red redstone block pixels, got {center:?}"
    );

    // Resource-pack blockstate/model overrides must be picked up too.
    let mut pack = ResourcePack::new();
    pack.insert(
        "assets/minecraft/blockstates/redstone_block.json",
        r#"{"variants":{"":{"model":"block/custom_redstone_block"}}}"#,
    );
    pack.insert(
        "assets/minecraft/models/block/custom_redstone_block.json",
        r#"{"parent":"block/cube_all","textures":{"all":"minecraft:block/custom_redstone"}}"#,
    );
    pack.insert(
        "assets/minecraft/textures/block/custom_redstone.png",
        solid_color_png([20, 40, 230, 255]),
    );
    let custom = render_test(&cluster, Some(&pack));
    let center = custom.pixel(32, 32);
    assert!(
        center[2] > center[0] * 2 && center[2] > 90,
        "expected blue override, got {center:?}"
    );
}

#[test]
fn translucent_blocks_render() {
    let mut cluster = Cluster::new(palette());
    cluster.set_block_state(BlockPos::new(0, 0, 0), SLIME);
    let image = render_test(&cluster, None);
    let center = image.pixel(32, 32);
    assert!(
        center[1] > center[0],
        "slime should be green-ish: {center:?}"
    );
}

#[test]
fn glass_pane_renders_translucent_with_connections_and_pack_multipart() {
    use oxglt_blocks::glass_pane::{GLASS_PANE_DEFAULT_STATE, glass_pane_state, is_glass_pane};

    assert!(is_glass_pane(GLASS_PANE_DEFAULT_STATE));
    assert!(!crate::blocks::is_opaque_cube(GLASS_PANE_DEFAULT_STATE));
    assert!(!crate::blocks::is_full_cube(GLASS_PANE_DEFAULT_STATE));
    assert!(crate::blocks::is_translucent(GLASS_PANE_DEFAULT_STATE));
    assert!(crate::model::is_known_state(GLASS_PANE_DEFAULT_STATE));
    assert!(crate::model::state_model(GLASS_PANE_DEFAULT_STATE).is_none());

    let pane_states = crate::model::renderable_states()
        .into_iter()
        .filter(|state| is_glass_pane(*state))
        .count();
    assert_eq!(pane_states, 32);
    for name in crate::model::PANE_COMPONENT_MODELS {
        assert!(
            crate::model::resolve_model(None, name).is_some(),
            "missing built-in glass pane model {name}"
        );
    }

    let renderer = crate::render::Renderer::new(None, None);
    assert_eq!(renderer.scene.pane_models.len(), 32);
    assert!(
        !renderer
            .scene
            .model_faces("block/glass_pane_post")
            .is_empty()
    );
    assert!(renderer.scene.texture("minecraft:block/glass").is_some());
    assert!(
        renderer
            .scene
            .texture("minecraft:block/glass_pane_top")
            .is_some()
    );

    // Put a pane directly in front of the stone block. The glass texture's
    // centre is transparent, so the centre ray still shows the stone, while
    // the edge/frame pixels blend glass over it.
    let background = test_cluster();
    let base_image = render_test(&background, None);
    let mut with_pane = Cluster::new(palette());
    with_pane.set_block_state(BlockPos::new(0, 0, 0), STONE);
    with_pane.set_block_state(BlockPos::new(0, 0, 1), GLASS_PANE_DEFAULT_STATE);
    let pane_image = render_test(&with_pane, None);
    assert_ne!(base_image, pane_image, "pane geometry should be visible");
    assert_eq!(
        pane_image.pixel(32, 32),
        base_image.pixel(32, 32),
        "the transparent pane centre should reveal the block behind it"
    );
    let changed = pane_image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(base_image.rgba.as_chunks::<4>().0.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        changed > 8,
        "expected visible glass edge pixels, got {changed}"
    );

    // Arms change the multipart geometry.
    let mut connected = Cluster::new(palette());
    connected.set_block_state(BlockPos::new(0, 0, 0), STONE);
    connected.set_block_state(
        BlockPos::new(0, 0, 1),
        glass_pane_state(true, true, true, true, false),
    );
    let connected_image = render_test(&connected, None);
    assert_ne!(pane_image, connected_image);
    assert_eq!(
        connected_image,
        render_test(&connected, None),
        "glass pane rendering must be deterministic"
    );

    // Resource packs select multipart models from `glass_pane.json` and may
    // use 26.x sprite-object texture entries.
    let mut pack = ResourcePack::new();
    pack.insert(
        "assets/minecraft/blockstates/glass_pane.json",
        r#"{"multipart":[{"apply":{"model":"block/custom_pane"}}]}"#,
    );
    pack.insert(
        "assets/minecraft/models/block/custom_pane.json",
        r#"{"parent":"block/cube_all","textures":{"all":{"sprite":"minecraft:block/custom_pane_tex","force_translucent":true}}}"#,
    );
    pack.insert(
        "assets/minecraft/textures/block/custom_pane_tex.png",
        solid_color_png([20, 40, 230, 255]),
    );
    let custom = render_test(&with_pane, Some(&pack));
    let center = custom.pixel(32, 32);
    assert!(
        center[2] > center[0].saturating_mul(2) && center[2] > 90,
        "expected blue multipart override, got {center:?}"
    );

    // Conditions in a pack multipart choose parts from the pane properties.
    let mut conditional = ResourcePack::new();
    conditional.insert(
        "assets/minecraft/blockstates/glass_pane.json",
        r#"{"multipart":[
            {"apply":{"model":"block/pane_post"}},
            {"apply":{"model":"block/pane_north"},"when":{"north":"true"}},
            {"apply":{"model":"block/pane_water"},"when":{"waterlogged":"true"}}
        ]}"#,
    );
    let defs = crate::model::PackBlockstates::load(&conditional);
    let north = defs.pane_shape_variants(true, false, false, false, false);
    assert_eq!(north.len(), 2);
    assert_eq!(north[0].model, "block/pane_post");
    assert_eq!(north[1].model, "block/pane_north");
    let waterlogged = defs.pane_shape_variants(false, false, false, false, true);
    assert_eq!(waterlogged.len(), 2);
    assert_eq!(waterlogged[1].model, "block/pane_water");
    assert_eq!(defs.pane_model_names().len(), 3);
}

#[test]
fn builtin_piston_models_match_vanilla_face_uv_rotations() {
    let raw = crate::model::resolve_model(None, "block/piston").expect("piston model");
    let body = &raw.elements.as_ref().expect("elements")[0];
    let face = |dir| {
        body.faces
            .iter()
            .find(|(d, _)| *d == dir)
            .map(|(_, f)| f)
            .expect("face")
    };
    assert_eq!(face(Direction::Down).rotation, 180);
    assert_eq!(face(Direction::Up).rotation, 0);
    assert_eq!(face(Direction::East).rotation, 90);
    assert_eq!(face(Direction::West).rotation, 270);
    assert_eq!(face(Direction::North).texture, "#platform");
    assert_eq!(face(Direction::South).texture, "#bottom");

    let baked = crate::model::bake_model(&raw);
    let east = baked
        .iter()
        .find(|f| f.normal == crate::math::direction_vec(Direction::East))
        .expect("east face");
    // 90 degrees clockwise: TL <- old BL, TR <- old TL, BR <- old TR, BL <- old BR.
    assert_eq!(east.uvs, [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);

    let extended =
        crate::model::resolve_model(None, "block/piston_extended").expect("extended piston model");
    let extended_body = &extended.elements.as_ref().expect("elements")[0];
    let extended_side = extended_body
        .faces
        .iter()
        .find(|(d, _)| *d == Direction::East)
        .map(|(_, f)| f)
        .expect("east face");
    assert_eq!(extended_side.uv, [0.0, 4.0, 16.0, 16.0]);
    assert_eq!(extended_side.rotation, 90);

    let head = crate::model::resolve_model(None, "block/piston_head").expect("piston head model");
    let elements = head.elements.as_ref().expect("elements");
    let plate_side = elements[0]
        .faces
        .iter()
        .find(|(d, _)| *d == Direction::West)
        .map(|(_, f)| f)
        .expect("west face");
    assert_eq!(plate_side.uv, [0.0, 0.0, 16.0, 4.0]);
    assert_eq!(plate_side.rotation, 270);

    let short_head = crate::model::resolve_model(None, "block/piston_head_short")
        .expect("short piston head model");
    assert_eq!(
        short_head.elements.as_ref().expect("elements")[1].to,
        [10.0, 10.0, 16.0]
    );
}

#[test]
fn primed_tnt_entity_renders_with_the_tnt_model() {
    let mut cluster = Cluster::new(palette());
    let sky = render_test(&cluster, None);

    let pos = BlockPos::new(0, 0, 0);
    assert!(oxglt_blocks::tnt::prime(&mut cluster, pos));
    let image = render_test(&cluster, None);
    assert_ne!(image, sky);
    let changed = image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(sky.rgba.as_chunks::<4>().0.iter())
        .filter(|(a, b)| a != b)
        .map(|(a, _)| a)
        .collect::<Vec<_>>();
    assert!(!changed.is_empty(), "TNT entity changed no pixels");
    assert!(
        changed.iter().any(|px| {
            px[0] > px[1].saturating_add(30) && px[0] > px[2].saturating_add(30) && px[0] > 60
        }),
        "expected red TNT pixels in rendered image"
    );

    // The entity renders even though no TNT block exists at its position.
    assert_eq!(
        cluster.get_block_state(pos).unwrap_or(BlockState::AIR),
        BlockState::AIR
    );
    assert_eq!(cluster.entity_count(), 1);
}

#[test]
fn empty_cluster_renders_sky_without_panicking_on_tiny_images() {
    let cluster: Cluster<'static, SECTIONS> = Cluster::default();
    for (w, h) in [(1, 1), (2, 3), (17, 9)] {
        let image = render_cluster(
            &cluster,
            &RenderOptions {
                width: w,
                height: h,
                camera: Camera::default(),
                resource_pack: None,
                shader: None,
            },
        );
        assert_eq!((image.width, image.height), (w, h));
        assert_eq!(image.rgba.len(), (w * h * 4) as usize);
    }
}

#[test]
fn png_decoder_handles_palette_trns_and_scanline_filters() {
    // 4x2 indexed PNG at 2 bits/pixel; second row uses the Sub filter.
    let palette = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
    let trns = [255, 128, 0];
    let raw = [0u8, 0x1B, 1u8, 0x1B];
    let png = build_png(4, 2, 2, 3, &raw, &palette, &trns);
    let image = decode_png(&png).expect("indexed png");
    assert_eq!(image.pixel(0, 0), [10, 20, 30, 255]);
    assert_eq!(image.pixel(1, 0), [40, 50, 60, 128]);
    assert_eq!(image.pixel(2, 0), [70, 80, 90, 0]);
    assert_eq!(image.pixel(3, 0), [100, 110, 120, 255]);
    assert_eq!(image.pixel(2, 1), [70, 80, 90, 0]);

    // Grayscale 1-bit with a transparent (black) key.
    let gray_raw = [0u8, 0b0101_0000];
    let gray = build_png(4, 1, 1, 0, &gray_raw, &[], &[0, 0]);
    let image = decode_png(&gray).expect("gray png");
    assert_eq!(image.pixel(0, 0), [0, 0, 0, 0]);
    assert_eq!(image.pixel(1, 0), [255, 255, 255, 255]);
    assert!(decode_png(b"not png").is_err());
}

fn build_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data, deflated) in entries {
        let local_offset = out.len() as u32;
        let stored: Vec<u8> = if deflated {
            miniz_oxide::deflate::compress_to_vec(data, 6)
        } else {
            data.to_vec()
        };
        let method: u16 = if deflated { 8 } else { 0 };
        let name_bytes = name.as_bytes();
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0]);
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(stored.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&stored);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&[0, 0, 0, 0]);
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(stored.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn resource_pack_loads_deflated_zip_and_updates_metadata_on_insert() {
    let raw = b"hello shader pack\nline two";
    let zip = build_zip(&[("shaders/shaders.properties", raw, true)]);
    let pack = ResourcePack::from_zip_bytes(&zip).expect("deflated zip");
    assert_eq!(
        pack.read_text("shaders/shaders.properties").as_deref(),
        Some("hello shader pack\nline two")
    );

    let mut manual = ResourcePack::new();
    manual.insert(
        "pack.mcmeta",
        r#"{"pack":{"pack_format":34,"description":{"text":"Manual"},"supported_formats":[30,40]}}"#,
    );
    assert_eq!(manual.pack_format, Some(34));
    assert_eq!(manual.description, "Manual");
    assert_eq!(manual.supported_formats.as_deref(), Some("30..=40"));
}

#[test]
fn vanilla_asset_shaders_are_recognized_as_vanilla() {
    let mut pack = ResourcePack::new();
    pack.insert(
        "assets/minecraft/shaders/core/rendertype_solid.vsh",
        "#version 150",
    );
    pack.insert("assets/minecraft/shaders/post/invert.json", "{}");
    assert_eq!(ShaderPack::detect(&pack), ShaderKind::Vanilla);
    assert_eq!(ShaderPack::from_pack(&pack).kind, ShaderKind::Vanilla);
}

#[test]
fn all_builtin_renderable_states_render_and_renderer_is_reusable() {
    let mut cluster = Cluster::new(palette());
    let states = crate::model::renderable_states();
    for (i, state) in states.iter().enumerate() {
        let x = (i % 16) as i32;
        let z = (i / 16) as i32;
        cluster.set_block_state(BlockPos::new(x, 0, z), *state);
    }
    let camera = Camera::from_degrees(Vec3::new(8.0, 16.0, 28.0), 0.0, -28.0, 68.0);
    let renderer = crate::render::Renderer::new(None, Some(&ShaderPack::vanilla()));
    let a = renderer.render(&cluster, camera, 96, 64);
    let b = renderer.render(&cluster, camera, 96, 64);
    assert_eq!(a, b);
    let corner = a.pixel(0, 0);
    assert!(
        a.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| { p[0] != corner[0] || p[1] != corner[1] || p[2] != corner[2] })
    );

    let wire_cluster = {
        let mut c = Cluster::new(palette());
        c.set_block_state(
            BlockPos::new(0, 0, 0),
            oxglt_blocks::redstone::wire::WireState {
                power: 15,
                north: oxglt_blocks::redstone::RedstoneSide::Side,
                east: oxglt_blocks::redstone::RedstoneSide::Side,
                south: oxglt_blocks::redstone::RedstoneSide::None,
                west: oxglt_blocks::redstone::RedstoneSide::None,
            }
            .encode(),
        );
        c
    };
    let top = Camera::from_degrees(Vec3::new(0.5, 2.0, 0.5), 0.0, -89.0, 70.0);
    let img = crate::render::render(&wire_cluster, top, 48, 48, None, None);
    assert_eq!(img.rgba.len(), 48 * 48 * 4);
}
