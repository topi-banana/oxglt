//! Single-threaded software rasterizer and scene preparation.

use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

use oxglt_blocks::piston::{is_moving_piston, moving::entity_at};
use oxglt_blocks::redstone::{
    comparator::is_comparator,
    observer::is_observer,
    repeater::is_repeater,
    torch::{is_torch, torch_lit},
    wall_torch::{is_wall_torch, wall_torch_lit},
    wire::{WireState, is_wire, wire_power},
};
use oxglt_core::cluster::Cluster;
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::{
    blocks::is_opaque_cube,
    math::{
        Camera, ModelRotation, Vec3, ceil, direction_vec, floor, nearest_direction, powf, sqrt, tan,
    },
    model::{
        LocalFace, PackBlockstates, StateModel, WIRE_COMPONENT_MODELS, bake_model,
        renderable_states, resolve_model,
    },
    pack::{ResourcePack, TextureImage},
    shader::ShaderPack,
    texture::fallback_texture,
};

// -- Scene -------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct BakedFace {
    pub corners: [Vec3; 4],
    pub uvs: [[f32; 2]; 4],
    pub normal: Vec3,
    pub texture: String,
    pub tint_index: Option<u8>,
    pub shade: bool,
    pub cullface: Option<Direction>,
}

#[derive(Debug, Clone, Default)]
pub struct BakedModel {
    pub faces: Vec<BakedFace>,
}

/// Prepared models and textures. Built once per [`Renderer`].
pub struct Scene {
    pub models: BTreeMap<String, BakedModel>,
    pub wire_models: Vec<BakedModel>,
    pub wire_power_models: Vec<BakedModel>,
    pub textures: BTreeMap<String, TextureImage>,
    pub warnings: Vec<String>,
    blockstates: PackBlockstates,
    pack_wire: bool,
}

impl Scene {
    pub fn build(pack: Option<&ResourcePack>) -> Self {
        let blockstates = pack.map(PackBlockstates::load).unwrap_or_default();
        let mut warnings = Vec::new();

        let mut needed_models: BTreeSet<String> = BTreeSet::new();
        for state in renderable_states() {
            if let Some(model) = blockstates.resolve_state(state) {
                needed_models.insert(model.model);
            }
        }
        let pack_wire = blockstates.has_wire_multipart();
        if pack_wire {
            needed_models.extend(blockstates.wire_model_names());
        } else {
            needed_models.extend(WIRE_COMPONENT_MODELS.iter().map(|s| s.to_string()));
        }

        let mut local_models: BTreeMap<String, Vec<LocalFace>> = BTreeMap::new();
        let mut needed_textures: BTreeSet<String> = BTreeSet::new();
        for name in &needed_models {
            let Some(raw) = resolve_model(pack, name) else {
                warnings.push(format!("missing model: {name}"));
                continue;
            };
            let faces = bake_model(&raw);
            for face in &faces {
                needed_textures.insert(face.texture.clone());
            }
            local_models.insert(name.clone(), faces);
        }
        needed_textures.insert("minecraft:block/missingno".to_string());

        let mut textures = BTreeMap::new();
        for key in &needed_textures {
            let image = match pack.and_then(|p| p.read_texture(key).ok().flatten()) {
                Some(image) => image,
                None => fallback_texture(key),
            };
            textures.insert(key.clone(), image);
        }

        let mut models = BTreeMap::new();
        for (name, local_faces) in local_models {
            let faces = local_faces
                .into_iter()
                .map(|f| BakedFace {
                    corners: f.corners,
                    uvs: f.uvs,
                    normal: f.normal,
                    texture: f.texture,
                    tint_index: f.tint_index,
                    shade: f.shade,
                    cullface: f.cullface,
                })
                .collect();
            models.insert(name, BakedModel { faces });
        }

        let mut wire_models = Vec::with_capacity(81);
        let mut wire_power_models = Vec::new();
        if pack_wire {
            let build_wire = |variants: Vec<StateModel>| -> BakedModel {
                let mut faces = Vec::new();
                for variant in variants {
                    let Some(model) = models.get(&variant.model) else {
                        continue;
                    };
                    if variant.rotation == ModelRotation::NONE {
                        faces.extend(model.faces.iter().cloned());
                    } else {
                        faces.extend(
                            model
                                .faces
                                .iter()
                                .map(|f| rotate_face_rotation(f, variant.rotation)),
                        );
                    }
                }
                BakedModel { faces }
            };
            for code in 0..81usize {
                let w = code % 3;
                let s = (code / 3) % 3;
                let e = (code / 9) % 3;
                let n = (code / 27) % 3;
                let side_name = |v: usize| match v {
                    1 => "side",
                    2 => "up",
                    _ => "none",
                };
                wire_models.push(build_wire(blockstates.wire_shape_variants(
                    side_name(n),
                    side_name(e),
                    side_name(s),
                    side_name(w),
                )));
            }
            for power in 0..16u8 {
                wire_power_models.push(build_wire(blockstates.wire_power_variants(power)));
            }
        } else {
            let mut components: [BakedModel; 6] = Default::default();
            for (i, name) in WIRE_COMPONENT_MODELS.iter().enumerate() {
                components[i] = models.get(*name).cloned().unwrap_or_default();
            }
            for code in 0..81usize {
                wire_models.push(combine_wire(&components, code));
            }
        }

        Self {
            models,
            wire_models,
            wire_power_models,
            textures,
            warnings,
            blockstates,
            pack_wire,
        }
    }

    pub fn texture(&self, key: &str) -> Option<&TextureImage> {
        self.textures.get(key)
    }

    pub fn state_model(&self, state: BlockState) -> Option<StateModel> {
        self.blockstates.resolve_state(state)
    }

    pub fn model_faces(&self, model: &str) -> &[BakedFace] {
        self.models
            .get(model)
            .map(|m| m.faces.as_slice())
            .unwrap_or(&[])
    }

    pub fn uses_pack_wire(&self) -> bool {
        self.pack_wire
    }
}

fn rotate_face_y(face: &BakedFace, degrees: f32) -> BakedFace {
    let center = Vec3::new(0.5, 0.5, 0.5);
    let mut out = face.clone();
    for corner in &mut out.corners {
        *corner = crate::math::rotate_y(*corner - center, degrees) + center;
    }
    out.normal = crate::math::rotate_y(face.normal, degrees);
    out.cullface = None;
    out
}

fn rotate_face_rotation(face: &BakedFace, rotation: ModelRotation) -> BakedFace {
    let mut out = face.clone();
    for corner in &mut out.corners {
        *corner = rotation.apply_point(*corner);
    }
    out.normal = rotation.apply_dir(face.normal).normalized();
    out.cullface = face
        .cullface
        .map(|d| nearest_direction(rotation.apply_dir(direction_vec(d))));
    out
}

pub fn wire_shape_code(wire: WireState) -> usize {
    let n = wire.north.index() as usize;
    let e = wire.east.index() as usize;
    let s = wire.south.index() as usize;
    let w = wire.west.index() as usize;
    ((n * 3 + e) * 3 + s) * 3 + w
}

fn combine_wire(components: &[BakedModel; 6], code: usize) -> BakedModel {
    let w = code % 3;
    let s = (code / 3) % 3;
    let e = (code / 9) % 3;
    let n = (code / 27) % 3;
    let mut faces = Vec::new();
    let adjacent_corner =
        (n > 0 && e > 0) || (e > 0 && s > 0) || (s > 0 && w > 0) || (n > 0 && w > 0);
    let all_none = n == 0 && e == 0 && s == 0 && w == 0;
    if all_none || adjacent_corner {
        faces.extend(components[0].faces.iter().cloned());
    }
    if n > 0 {
        faces.extend(components[1].faces.iter().cloned());
    }
    if s > 0 {
        faces.extend(components[2].faces.iter().cloned());
    }
    if e > 0 {
        faces.extend(components[4].faces.iter().map(|f| rotate_face_y(f, 270.0)));
    }
    if w > 0 {
        faces.extend(components[3].faces.iter().map(|f| rotate_face_y(f, 270.0)));
    }
    let up_component = &components[5].faces;
    if n == 2 {
        faces.extend(up_component.iter().cloned());
    }
    if e == 2 {
        faces.extend(up_component.iter().map(|f| rotate_face_y(f, 90.0)));
    }
    if s == 2 {
        faces.extend(up_component.iter().map(|f| rotate_face_y(f, 180.0)));
    }
    if w == 2 {
        faces.extend(up_component.iter().map(|f| rotate_face_y(f, 270.0)));
    }
    BakedModel { faces }
}

/// Vanilla redstone dust tint for a power level `0..=15`.
pub fn wire_power_color(power: u8) -> [f32; 3] {
    let power = power.min(15);
    let f = power as f32 / 15.0;
    let g = if power == 0 { 0.3 } else { f * 0.6 + 0.4 };
    let h = (f * f * 0.7 - 0.5).clamp(0.0, 1.0);
    let i = (f * f * 0.6 - 0.7).clamp(0.0, 1.0);
    [g, h, i]
}

fn shade_for_normal(normal: Vec3) -> f32 {
    match nearest_direction(normal) {
        Direction::Up => 1.0,
        Direction::Down => 0.5,
        Direction::North | Direction::South => 0.8,
        Direction::East | Direction::West => 0.6,
    }
}

fn is_emissive(state: BlockState) -> bool {
    (is_torch(state) && torch_lit(state))
        || (is_wall_torch(state) && wall_torch_lit(state))
        || (is_repeater(state) && oxglt_blocks::redstone::repeater::repeater_powered(state))
        || (is_comparator(state) && oxglt_blocks::redstone::comparator::comparator_powered(state))
        || (is_observer(state) && oxglt_blocks::redstone::observer::observer_powered(state))
        || (is_wire(state) && wire_power(state) > 0)
}

// -- Public render API -------------------------------------------------------

/// A rendered image with straight-alpha RGBA8 pixels, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RenderedImage {
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        debug_assert_eq!(rgba.len(), (width as usize) * (height as usize) * 4);
        Self {
            width,
            height,
            rgba,
        }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0, 0, 0, 0];
        }
        let x = x.min(self.width - 1);
        let y = y.min(self.height - 1);
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    pub fn encode_png(&self) -> Vec<u8> {
        TextureImage::new(self.width, self.height, self.rgba.clone()).encode_png()
    }
}

/// Inputs for a single software-rendered frame.
pub struct RenderOptions<'a> {
    pub width: u32,
    pub height: u32,
    pub camera: Camera,
    /// Resource pack supplying textures/models/blockstates.
    pub resource_pack: Option<&'a ResourcePack>,
    /// Shader profile; `None` uses [`ShaderPack::vanilla`].
    pub shader: Option<&'a ShaderPack>,
}

impl Default for RenderOptions<'_> {
    fn default() -> Self {
        Self {
            width: 320,
            height: 180,
            camera: Camera::default(),
            resource_pack: None,
            shader: None,
        }
    }
}

/// Prepared renderer. Reuses baked models, decoded textures and probe data
/// across multiple frames; rendering itself uses only the calling thread.
pub struct Renderer {
    pub scene: Scene,
    pub shader: ShaderPack,
}

impl Renderer {
    pub fn new(resource_pack: Option<&ResourcePack>, shader: Option<&ShaderPack>) -> Self {
        Self {
            scene: Scene::build(resource_pack),
            shader: shader.cloned().unwrap_or_else(ShaderPack::vanilla),
        }
    }

    pub fn render<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        camera: Camera,
        width: u32,
        height: u32,
    ) -> RenderedImage {
        render_scene(cluster, &self.scene, &self.shader, camera, width, height)
    }

    /// Renders with a temporary shader override (useful for comparing packs
    /// against the same baked scene).
    pub fn render_with_shader<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        camera: Camera,
        width: u32,
        height: u32,
        shader: &ShaderPack,
    ) -> RenderedImage {
        render_scene(cluster, &self.scene, shader, camera, width, height)
    }
}

/// Renders one frame from a [`Cluster`] through a fresh [`Renderer`].
pub fn render_cluster<const N: usize>(
    cluster: &Cluster<'_, N>,
    options: &RenderOptions<'_>,
) -> RenderedImage {
    let renderer = Renderer::new(options.resource_pack, options.shader);
    renderer.render(cluster, options.camera, options.width, options.height)
}

/// Convenience entry point taking camera position, radian yaw/pitch, radian
/// vertical FOV, image dimensions, optional resource pack and optional shader.
#[allow(clippy::too_many_arguments)]
pub fn render<const N: usize>(
    cluster: &Cluster<'_, N>,
    camera: Camera,
    width: u32,
    height: u32,
    resource_pack: Option<&ResourcePack>,
    shader: Option<&ShaderPack>,
) -> RenderedImage {
    render_cluster(
        cluster,
        &RenderOptions {
            width,
            height,
            camera,
            resource_pack,
            shader,
        },
    )
}

/// Convenience wrapper using degree angles.
#[allow(clippy::too_many_arguments)]
pub fn render_degrees<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: Vec3,
    yaw_degrees: f32,
    pitch_degrees: f32,
    fov_degrees: f32,
    width: u32,
    height: u32,
    resource_pack: Option<&ResourcePack>,
    shader: Option<&ShaderPack>,
) -> RenderedImage {
    render(
        cluster,
        Camera::from_degrees(pos, yaw_degrees, pitch_degrees, fov_degrees),
        width,
        height,
        resource_pack,
        shader,
    )
}

// -- Geometry collection -----------------------------------------------------

#[derive(Clone)]
struct DrawFace {
    corners: [Vec3; 4],
    uvs: [[f32; 2]; 4],
    texture: String,
    color: [f32; 3],
    translucent: bool,
}

const MAX_CLIP_VERTS: usize = 12;
const NEAR_PLANE: f32 = 0.05;
const SUN_DIRECTION: Vec3 = Vec3::new(0.35, 0.78, -0.52);

#[derive(Clone, Copy)]
struct ClipVertex {
    view: Vec3,
    uv: [f32; 2],
    color: [f32; 3],
}

fn render_scene<const N: usize>(
    cluster: &Cluster<'_, N>,
    scene: &Scene,
    shader: &ShaderPack,
    camera: Camera,
    width: u32,
    height: u32,
) -> RenderedImage {
    let width = width.max(1) as usize;
    let height = height.max(1) as usize;
    let settings = &shader.settings;
    let fov_y = camera.fov_y.clamp(0.01, core::f32::consts::PI - 0.01);
    let focal = (height as f32 * 0.5) / tan(fov_y * 0.5);
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let tan_half = tan(fov_y * 0.5);
    let aspect = width as f32 / height as f32;
    let kx = tan_half * aspect;
    let ky = tan_half;

    let mut opaque: Vec<DrawFace> = Vec::new();
    let mut translucent: Vec<DrawFace> = Vec::new();

    for (chunk_pos, chunk) in cluster.chunks() {
        let min_x = chunk_pos.min_block_x();
        let min_z = chunk_pos.min_block_z();
        for (section_idx, section) in chunk.sections.iter().enumerate() {
            let base_y = (section_idx as i32) * 16;
            for ly in 0..16 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let state = section.get_block(lx, ly, lz);
                        if state == BlockState::AIR {
                            continue;
                        }
                        let pos =
                            BlockPos::new(min_x + lx as i32, base_y + ly as i32, min_z + lz as i32);
                        let base = Vec3::new(pos.x() as f32, pos.y() as f32, pos.z() as f32);

                        if is_wire(state) {
                            let wire = WireState::decode(state);
                            let code = wire_shape_code(wire);
                            if let Some(model) = scene.wire_models.get(code) {
                                for face in &model.faces {
                                    queue_face(
                                        &mut opaque,
                                        &mut translucent,
                                        cluster,
                                        scene,
                                        shader,
                                        camera,
                                        face,
                                        state,
                                        base,
                                        Vec3::ZERO,
                                        ModelRotation::NONE,
                                        pos,
                                    );
                                }
                            }
                            if scene.pack_wire
                                && let Some(model) =
                                    scene.wire_power_models.get(wire_power(state) as usize)
                            {
                                for face in &model.faces {
                                    queue_face(
                                        &mut opaque,
                                        &mut translucent,
                                        cluster,
                                        scene,
                                        shader,
                                        camera,
                                        face,
                                        state,
                                        base,
                                        Vec3::ZERO,
                                        ModelRotation::NONE,
                                        pos,
                                    );
                                }
                            }
                            continue;
                        }

                        if is_moving_piston(state)
                            && let Some(entity) = entity_at(cluster, pos)
                            && entity.moved_state != BlockState::AIR
                        {
                            let progress = (entity.progress + entity.progress_o) * 0.5;
                            let offset = direction_vec(entity.push_direction()) * (progress - 1.0);
                            if let Some(StateModel { model, rotation }) =
                                scene.state_model(entity.moved_state)
                            {
                                for face in scene.model_faces(&model) {
                                    queue_face(
                                        &mut opaque,
                                        &mut translucent,
                                        cluster,
                                        scene,
                                        shader,
                                        camera,
                                        face,
                                        entity.moved_state,
                                        base,
                                        offset,
                                        rotation,
                                        pos,
                                    );
                                }
                            }
                            continue;
                        }

                        let Some(StateModel { model, rotation }) = scene.state_model(state) else {
                            continue;
                        };
                        for face in scene.model_faces(&model) {
                            queue_face(
                                &mut opaque,
                                &mut translucent,
                                cluster,
                                scene,
                                shader,
                                camera,
                                face,
                                state,
                                base,
                                Vec3::ZERO,
                                rotation,
                                pos,
                            );
                        }
                    }
                }
            }
        }
    }

    let mut target = RenderTarget::new(width, height);
    // Sky/background.
    let right = camera.right();
    let up = camera.up();
    let forward = camera.forward();
    for y in 0..height {
        for x in 0..width {
            let sx = (x as f32 + 0.5 - cx) / focal;
            let sy = (cy - (y as f32 + 0.5)) / focal;
            let dir = (forward + right * sx + up * sy).normalized();
            let color = sky_color(dir, camera.pos, settings);
            target.set(x, y, color, f32::INFINITY);
        }
    }

    // Opaque/cutout pass.
    opaque.sort_by(|a, b| {
        let da = face_depth(a, camera);
        let db = face_depth(b, camera);
        da.partial_cmp(&db).unwrap_or(core::cmp::Ordering::Equal)
    });
    for face in &opaque {
        draw_face(
            &mut target,
            scene,
            shader,
            camera,
            focal,
            cx,
            cy,
            kx,
            ky,
            face,
            false,
        );
    }

    // Translucent pass, back-to-front.
    translucent.sort_by(|a, b| {
        let da = face_depth(a, camera);
        let db = face_depth(b, camera);
        db.partial_cmp(&da).unwrap_or(core::cmp::Ordering::Equal)
    });
    for face in &translucent {
        draw_face(
            &mut target,
            scene,
            shader,
            camera,
            focal,
            cx,
            cy,
            kx,
            ky,
            face,
            true,
        );
    }

    post_process(&mut target, shader);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for pixel in &target.color {
        for &value in &pixel[..3] {
            rgba.push((value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
        rgba.push(255);
    }
    RenderedImage::new(width as u32, height as u32, rgba)
}

fn face_depth(face: &DrawFace, camera: Camera) -> f32 {
    let mut center = Vec3::ZERO;
    for corner in face.corners {
        center += corner;
    }
    (center * 0.25 - camera.pos).length_squared()
}

#[allow(clippy::too_many_arguments)]
fn queue_face<const N: usize>(
    opaque: &mut Vec<DrawFace>,
    translucent: &mut Vec<DrawFace>,
    cluster: &Cluster<'_, N>,
    scene: &Scene,
    shader: &ShaderPack,
    camera: Camera,
    face: &BakedFace,
    state: BlockState,
    base: Vec3,
    world_offset: Vec3,
    rotation: ModelRotation,
    pos: BlockPos,
) {
    let rot_normal = rotation.apply_dir(face.normal).normalized();
    let world_normal = nearest_direction(rot_normal);
    let neighbor_pos = pos.relative(world_normal);
    let neighbor_state = cluster
        .get_block_state(neighbor_pos)
        .unwrap_or(BlockState::AIR);
    let neighbor_opaque = is_opaque_cube(neighbor_state);

    if neighbor_opaque {
        let cull_dir = face
            .cullface
            .map(|d| nearest_direction(rotation.apply_dir(direction_vec(d))));
        if cull_dir == Some(world_normal) {
            return;
        }
        if face_on_boundary(face, rotation, world_normal) {
            return;
        }
    }

    let mut corners = [Vec3::ZERO; 4];
    let mut center = Vec3::ZERO;
    for (i, corner) in face.corners.iter().enumerate() {
        let p = base + world_offset + rotation.apply_point(*corner);
        corners[i] = p;
        center += p;
    }
    center = center * 0.25;

    if rot_normal.dot(camera.pos - center) <= 0.0 {
        return;
    }

    let tint = if face.tint_index.is_some() && is_wire(state) {
        wire_power_color(wire_power(state))
    } else {
        [1.0, 1.0, 1.0]
    };
    let mut brightness = if face.shade {
        shade_for_normal(rot_normal)
    } else {
        1.0
    };
    let settings = &shader.settings;
    brightness *= settings.ambient;
    if settings.shadows {
        let sun = SUN_DIRECTION.normalized();
        let ndl = rot_normal.dot(sun).max(0.0);
        let lit = 0.72 + 0.28 * ndl;
        brightness *= 1.0 - settings.shadow_strength * 0.35 + settings.shadow_strength * 0.35 * lit;
    }
    if is_emissive(state) {
        brightness *= 1.0 + settings.emissive_boost.max(0.0);
    }
    let color = [
        tint[0] * brightness,
        tint[1] * brightness,
        tint[2] * brightness,
    ];

    let draw = DrawFace {
        corners,
        uvs: face.uvs,
        texture: face.texture.clone(),
        color,
        translucent: crate::blocks::is_translucent_full_cube(state),
    };
    let _ = scene;
    if draw.translucent {
        translucent.push(draw);
    } else {
        opaque.push(draw);
    }
}

fn face_on_boundary(face: &BakedFace, rotation: ModelRotation, normal: Direction) -> bool {
    let rotated: [Vec3; 4] = core::array::from_fn(|i| rotation.apply_point(face.corners[i]));
    let eps = 1e-3;
    match normal {
        Direction::Up => rotated.iter().all(|p| (p.y - 1.0).abs() < eps),
        Direction::Down => rotated.iter().all(|p| p.y.abs() < eps),
        Direction::East => rotated.iter().all(|p| (p.x - 1.0).abs() < eps),
        Direction::West => rotated.iter().all(|p| p.x.abs() < eps),
        Direction::South => rotated.iter().all(|p| (p.z - 1.0).abs() < eps),
        Direction::North => rotated.iter().all(|p| p.z.abs() < eps),
    }
}

// -- Sky ---------------------------------------------------------------------

fn sky_color(dir: Vec3, camera_pos: Vec3, settings: &crate::shader::ShaderSettings) -> [f32; 3] {
    let h = dir.y.clamp(-1.0, 1.0);
    let mut color = if h >= 0.0 {
        let t = powf(h, 0.5);
        lerp3(settings.sky_horizon, settings.sky_zenith, t)
    } else {
        let t = powf(-h, 0.5);
        lerp3(settings.sky_horizon, settings.sky_void, t)
    };

    let sun_dir = SUN_DIRECTION.normalized();
    let sun_dot = dir.dot(sun_dir).max(0.0);
    if settings.sun_intensity > 0.0 {
        let disk = if sun_dot > 0.9994 { 1.0 } else { 0.0 };
        let glow = powf(sun_dot, 64.0) * 0.18;
        let amount = (disk + glow) * settings.sun_intensity;
        color = add_scaled(color, settings.sun_color, amount);
    }
    let moon_dir = -sun_dir;
    let moon_dot = dir.dot(moon_dir).max(0.0);
    if moon_dot > 0.9996 {
        color = add_scaled(color, settings.moon_color, 0.75);
    }

    if settings.clouds && dir.y > 0.025 {
        let t = (42.0 - camera_pos.y) / dir.y;
        if t > 0.0 && t < 1200.0 {
            let wx = camera_pos.x + dir.x * t;
            let wz = camera_pos.z + dir.z * t;
            let cell_x = floor(wx / 14.0);
            let cell_z = floor(wz / 14.0);
            let hash = cell_hash(cell_x as i64, cell_z as i64);
            if hash < 0.22 {
                let fade = (dir.y * 6.0).clamp(0.0, 1.0) * 0.32;
                color = lerp3(color, [1.0, 1.0, 1.0], fade);
            }
        }
    }
    color
}

fn cell_hash(x: i64, z: i64) -> f32 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    ((h & 0xFFFF) as f32) / 65535.0
}

// -- Rasterizer --------------------------------------------------------------

struct RenderTarget {
    width: usize,
    height: usize,
    color: Vec<[f32; 3]>,
    depth: Vec<f32>,
}

impl RenderTarget {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            color: vec![[0.0, 0.0, 0.0]; width * height],
            depth: vec![f32::INFINITY; width * height],
        }
    }

    fn set(&mut self, x: usize, y: usize, color: [f32; 3], depth: f32) {
        let i = y * self.width + x;
        self.color[i] = color;
        self.depth[i] = depth;
    }
}

fn clip_polygon<F: Fn(Vec3) -> f32>(
    poly: &mut [ClipVertex; MAX_CLIP_VERTS],
    len: &mut usize,
    scratch: &mut [ClipVertex; MAX_CLIP_VERTS],
    distance: F,
) {
    if *len == 0 {
        return;
    }
    let n = *len;
    let mut out_len = 0usize;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let da = distance(a.view);
        let db = distance(b.view);
        let a_in = da >= 0.0;
        let b_in = db >= 0.0;
        if a_in && out_len < MAX_CLIP_VERTS {
            scratch[out_len] = a;
            out_len += 1;
        }
        if a_in != b_in && out_len < MAX_CLIP_VERTS {
            let denom = da - db;
            let t = if denom.abs() > 1e-8 { da / denom } else { 0.0 };
            let view = a.view.lerp(b.view, t);
            scratch[out_len] = ClipVertex {
                view,
                uv: [
                    a.uv[0] + (b.uv[0] - a.uv[0]) * t,
                    a.uv[1] + (b.uv[1] - a.uv[1]) * t,
                ],
                color: [
                    a.color[0] + (b.color[0] - a.color[0]) * t,
                    a.color[1] + (b.color[1] - a.color[1]) * t,
                    a.color[2] + (b.color[2] - a.color[2]) * t,
                ],
            };
            out_len += 1;
        }
    }
    poly[..out_len].copy_from_slice(&scratch[..out_len]);
    *len = out_len;
}

#[derive(Clone, Copy)]
struct ScreenVertex {
    x: f32,
    y: f32,
    inv_z: f32,
    u: f32,
    v: f32,
    color: [f32; 3],
}

#[allow(clippy::too_many_arguments)]
fn draw_face(
    target: &mut RenderTarget,
    scene: &Scene,
    shader: &ShaderPack,
    camera: Camera,
    focal: f32,
    cx: f32,
    cy: f32,
    kx: f32,
    ky: f32,
    face: &DrawFace,
    blend: bool,
) {
    let Some(texture) = scene.texture(&face.texture) else {
        return;
    };
    let mut poly = [ClipVertex {
        view: Vec3::ZERO,
        uv: [0.0, 0.0],
        color: [1.0, 1.0, 1.0],
    }; MAX_CLIP_VERTS];
    for i in 0..4 {
        poly[i] = ClipVertex {
            view: camera.to_view(face.corners[i]),
            uv: face.uvs[i],
            color: face.color,
        };
    }
    let mut len = 4usize;
    let mut scratch = [poly[0]; MAX_CLIP_VERTS];
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| v.z - NEAR_PLANE);
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| v.x + kx * v.z);
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| kx * v.z - v.x);
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| v.y + ky * v.z);
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| ky * v.z - v.y);
    if len < 3 {
        return;
    }

    let mut screen = [ScreenVertex {
        x: 0.0,
        y: 0.0,
        inv_z: 0.0,
        u: 0.0,
        v: 0.0,
        color: [0.0; 3],
    }; MAX_CLIP_VERTS];
    for (i, vertex) in poly[..len].iter().enumerate() {
        let inv_z = 1.0 / vertex.view.z.max(NEAR_PLANE);
        screen[i] = ScreenVertex {
            x: cx + vertex.view.x * inv_z * focal,
            y: cy - vertex.view.y * inv_z * focal,
            inv_z,
            u: vertex.uv[0],
            v: vertex.uv[1],
            color: vertex.color,
        };
    }
    for i in 1..(len - 1) {
        raster_triangle(
            target,
            texture,
            shader,
            camera,
            [screen[0], screen[i], screen[i + 1]],
            blend,
        );
    }
}

fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

#[allow(clippy::too_many_arguments)]
fn raster_triangle(
    target: &mut RenderTarget,
    texture: &TextureImage,
    shader: &ShaderPack,
    camera: Camera,
    tri: [ScreenVertex; 3],
    blend: bool,
) {
    let min_x = floor(tri.iter().map(|v| v.x).fold(f32::INFINITY, f32::min)).max(0.0) as i64;
    let max_x = ceil(tri.iter().map(|v| v.x).fold(f32::NEG_INFINITY, f32::max))
        .min(target.width as f32 - 1.0) as i64;
    let min_y = floor(tri.iter().map(|v| v.y).fold(f32::INFINITY, f32::min)).max(0.0) as i64;
    let max_y = ceil(tri.iter().map(|v| v.y).fold(f32::NEG_INFINITY, f32::max))
        .min(target.height as f32 - 1.0) as i64;
    if min_x > max_x || min_y > max_y {
        return;
    }
    let area = edge(tri[0].x, tri[0].y, tri[1].x, tri[1].y, tri[2].x, tri[2].y);
    if area.abs() < 1e-7 {
        return;
    }
    let settings = &shader.settings;

    for py in min_y..=max_y {
        let fy = py as f32 + 0.5;
        for px in min_x..=max_x {
            let fx = px as f32 + 0.5;
            let w0 = edge(tri[1].x, tri[1].y, tri[2].x, tri[2].y, fx, fy) / area;
            let w1 = edge(tri[2].x, tri[2].y, tri[0].x, tri[0].y, fx, fy) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }
            let inv_z = w0 * tri[0].inv_z + w1 * tri[1].inv_z + w2 * tri[2].inv_z;
            if inv_z <= 0.0 {
                continue;
            }
            let z = 1.0 / inv_z;
            let idx = py as usize * target.width + px as usize;
            if z >= target.depth[idx] {
                continue;
            }
            let u = (w0 * tri[0].u * tri[0].inv_z
                + w1 * tri[1].u * tri[1].inv_z
                + w2 * tri[2].u * tri[2].inv_z)
                * z;
            let v = (w0 * tri[0].v * tri[0].inv_z
                + w1 * tri[1].v * tri[1].inv_z
                + w2 * tri[2].v * tri[2].inv_z)
                * z;
            let r = (w0 * tri[0].color[0] * tri[0].inv_z
                + w1 * tri[1].color[0] * tri[1].inv_z
                + w2 * tri[2].color[0] * tri[2].inv_z)
                * z;
            let g = (w0 * tri[0].color[1] * tri[0].inv_z
                + w1 * tri[1].color[1] * tri[1].inv_z
                + w2 * tri[2].color[1] * tri[2].inv_z)
                * z;
            let b = (w0 * tri[0].color[2] * tri[0].inv_z
                + w1 * tri[1].color[2] * tri[1].inv_z
                + w2 * tri[2].color[2] * tri[2].inv_z)
                * z;

            let texel = texture.sample(u, v);
            let alpha = texel[3] as f32 / 255.0;
            if !blend && alpha < 0.5 {
                continue;
            }
            if blend && alpha < 0.004 {
                continue;
            }
            let mut color = [
                texel[0] as f32 / 255.0 * r,
                texel[1] as f32 / 255.0 * g,
                texel[2] as f32 / 255.0 * b,
            ];
            // Distance fog in view space.
            if settings.fog && settings.fog_end > settings.fog_start {
                let fog_t = ((z - settings.fog_start) / (settings.fog_end - settings.fog_start))
                    .clamp(0.0, 1.0);
                if fog_t > 0.0 {
                    color = lerp3(color, settings.fog_color, fog_t);
                }
            }
            if blend {
                let dst = target.color[idx];
                let a = alpha.clamp(0.0, 1.0);
                target.color[idx] = [
                    color[0] * a + dst[0] * (1.0 - a),
                    color[1] * a + dst[1] * (1.0 - a),
                    color[2] * a + dst[2] * (1.0 - a),
                ];
            } else {
                target.color[idx] = color;
                target.depth[idx] = z;
            }
            let _ = camera;
        }
    }
}

// -- Post processing ---------------------------------------------------------

fn post_process(target: &mut RenderTarget, shader: &ShaderPack) {
    let s = &shader.settings;
    if s.bloom > 0.001 {
        let w = target.width;
        let h = target.height;
        // Bright-pass along with a simple separable 5-tap blur.
        let mut bright = vec![[0.0f32; 3]; w * h];
        for (i, color) in target.color.iter().enumerate() {
            let luma = color[0] * 0.2126 + color[1] * 0.7152 + color[2] * 0.0722;
            let factor = ((luma - 0.65) / 0.35).clamp(0.0, 1.0);
            bright[i] = [color[0] * factor, color[1] * factor, color[2] * factor];
        }
        let mut temp = vec![[0.0f32; 3]; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f32; 3];
                let mut count = 0.0f32;
                for d in -2i32..=2 {
                    let sx = (x as i32 + d).clamp(0, w as i32 - 1) as usize;
                    let c = bright[y * w + sx];
                    for k in 0..3 {
                        sum[k] += c[k];
                    }
                    count += 1.0;
                }
                temp[y * w + x] = [sum[0] / count, sum[1] / count, sum[2] / count];
            }
        }
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f32; 3];
                let mut count = 0.0f32;
                for d in -2i32..=2 {
                    let sy = (y as i32 + d).clamp(0, h as i32 - 1) as usize;
                    let c = temp[sy * w + x];
                    for k in 0..3 {
                        sum[k] += c[k];
                    }
                    count += 1.0;
                }
                let blurred = [sum[0] / count, sum[1] / count, sum[2] / count];
                let dst = &mut target.color[y * w + x];
                for k in 0..3 {
                    dst[k] = (dst[k] + blurred[k] * s.bloom).clamp(0.0, 4.0);
                }
            }
        }
    }

    let w = target.width;
    let h = target.height;
    let cx = (w as f32 - 1.0) * 0.5;
    let cy = (h as f32 - 1.0) * 0.5;
    let max_dist = sqrt(cx * cx + cy * cy).max(1.0);
    for y in 0..h {
        for x in 0..w {
            let mut c = target.color[y * w + x];
            c[0] *= s.exposure;
            c[1] *= s.exposure;
            c[2] *= s.exposure;
            match s.tone_mapping {
                crate::shader::ToneMapping::None => {}
                crate::shader::ToneMapping::Reinhard => {
                    for v in &mut c {
                        *v = *v / (1.0 + *v);
                    }
                }
                crate::shader::ToneMapping::Filmic => {
                    for v in &mut c {
                        let x = v.max(0.0);
                        let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
                        *v = mapped.clamp(0.0, 1.0);
                    }
                }
                crate::shader::ToneMapping::Aces => {
                    for v in &mut c {
                        let x = v.max(0.0) * 0.6;
                        let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
                        *v = mapped.clamp(0.0, 1.0);
                    }
                }
            }
            let luma = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
            for v in &mut c {
                *v = (luma + (*v - luma) * s.saturation - 0.5) * s.contrast + 0.5;
                if s.gamma != 1.0 {
                    let value = v.clamp(0.0, 1.0);
                    *v = powf(value.max(0.0), 1.0 / s.gamma);
                }
            }
            if s.vignette > 0.0 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let dist = sqrt(dx * dx + dy * dy) / max_dist;
                let factor = 1.0 - s.vignette * dist * dist;
                for v in &mut c {
                    *v *= factor.clamp(0.0, 1.0);
                }
            }
            target.color[y * w + x] = c;
        }
    }
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn add_scaled(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + b[0] * t, a[1] + b[1] * t, a[2] + b[2] * t]
}
