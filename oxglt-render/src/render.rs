//! Single-threaded software rasterizer and scene preparation.

use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::cell::RefCell;

use oxglt_blocks::glass_pane::{GLASS_PANE_BASE, GLASS_PANE_COUNT, GlassPaneState, is_glass_pane};
use oxglt_blocks::redstone::{
    comparator::is_comparator,
    observer::is_observer,
    repeater::is_repeater,
    torch::{is_torch, torch_lit},
    wall_torch::{is_wall_torch, wall_torch_lit},
    wire::{WireState, is_wire, wire_power},
};
use oxglt_blocks::{
    piston::{is_moving_piston, moving::entity_at},
    tnt::PrimedTnt,
};
use oxglt_core::cluster::Cluster;
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::{
    blocks::is_opaque_cube,
    math::{
        Camera, ModelRotation, Vec3, ceil, direction_vec, fast_inv_fourth, fast_pow_unit,
        fast_rsqrt, fast_rsqrt2, fast_sqrt, floor, nearest_direction, pow64, sqrt, tan,
    },
    model::{
        LocalFace, PANE_COMPONENT_MODELS, PackBlockstates, StateModel, WIRE_COMPONENT_MODELS,
        bake_model, builtin_glass_pane_variants, is_known_state, renderable_states, resolve_model,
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

#[derive(Clone, Copy, Default)]
struct PreparedRange {
    start: u32,
    len: u32,
}

struct PreparedTexture {
    width: usize,
    height: usize,
    width_f: f32,
    height_f: f32,
    pixels: Vec<[f32; 4]>,
    all_opaque: bool,
}

#[derive(Clone, Copy)]
struct PreparedStateModel {
    faces: PreparedRange,
    emissive: bool,
    translucent: bool,
}

#[derive(Clone, Copy)]
struct PreparedFace {
    /// Rotated corners in local block space.
    corners: [Vec3; 4],
    uvs: [[f32; 2]; 4],
    /// Rotated, normalized face normal.
    normal: Vec3,
    normal_dir: Direction,
    texture: u32,
    cull_dir: Option<Direction>,
    boundary: bool,
    /// `shade_for_normal(normal)` when `shade` is set, otherwise `1.0`.
    shade_base: f32,
    /// `normal.dot(SUN_DIRECTION.normalized()).max(0.0)`.
    ndl_sun: f32,
    tinted: bool,
}

/// Prepared models and textures. Built once per [`Renderer`].
pub struct Scene {
    pub models: BTreeMap<String, BakedModel>,
    pub wire_models: Vec<BakedModel>,
    pub wire_power_models: Vec<BakedModel>,
    /// Combined multipart models for each glass pane state, indexed by
    /// `state.raw() - GLASS_PANE_BASE`.
    pub pane_models: Vec<BakedModel>,
    pub textures: BTreeMap<String, TextureImage>,
    pub warnings: Vec<String>,
    blockstates: PackBlockstates,
    pack_wire: bool,
    prepared_faces: Vec<PreparedFace>,
    prepared_models: Vec<PreparedStateModel>,
    state_lookup: Vec<u16>,
    wire_shape_faces: Vec<PreparedRange>,
    wire_power_faces: Vec<PreparedRange>,
    prepared_textures: Vec<PreparedTexture>,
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
        let pack_pane = blockstates.has_pane_multipart();
        if pack_pane {
            needed_models.extend(blockstates.pane_model_names());
        } else {
            needed_models.extend(PANE_COMPONENT_MODELS.iter().map(|s| s.to_string()));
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

        let mut pane_models = Vec::with_capacity(GLASS_PANE_COUNT as usize);
        for offset in 0..GLASS_PANE_COUNT {
            let state = BlockState::new(GLASS_PANE_BASE + offset);
            let variants = blockstates
                .resolve_pane_models(state)
                .unwrap_or_else(|| builtin_glass_pane_variants(state));
            pane_models.push(combine_state_models(&models, &variants));
        }

        let mut wire_models = Vec::with_capacity(81);
        let mut wire_power_models = Vec::new();
        if pack_wire {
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
                let variants = blockstates.wire_shape_variants(
                    side_name(n),
                    side_name(e),
                    side_name(s),
                    side_name(w),
                );
                wire_models.push(combine_state_models(&models, &variants));
            }
            for power in 0..16u8 {
                let variants = blockstates.wire_power_variants(power);
                wire_power_models.push(combine_state_models(&models, &variants));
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

        let texture_keys: Vec<String> = textures.keys().cloned().collect();
        let mut texture_index = BTreeMap::new();
        for (i, key) in texture_keys.iter().enumerate() {
            texture_index.insert(key.clone(), i as u32);
        }

        let sun_dir = SUN_DIRECTION.normalized();
        let mut prepared_faces = Vec::new();
        let mut prepared_models = Vec::new();
        let mut state_lookup = vec![u16::MAX; u16::MAX as usize + 1];
        for (offset, model) in pane_models.iter().enumerate() {
            let range = prepare_faces(
                &model.faces,
                ModelRotation::NONE,
                &texture_index,
                sun_dir,
                &mut prepared_faces,
            );
            debug_assert!(prepared_models.len() < u16::MAX as usize);
            let idx = prepared_models.len() as u16;
            prepared_models.push(PreparedStateModel {
                faces: range,
                emissive: false,
                translucent: true,
            });
            state_lookup[GLASS_PANE_BASE as usize + offset] = idx;
        }
        let mut model_cache: BTreeMap<(String, u32, u32, bool, bool), u16> = BTreeMap::new();
        for raw in 1..=u16::MAX {
            let state = BlockState::new(raw);
            if !is_known_state(state) || is_wire(state) || is_glass_pane(state) {
                continue;
            }
            let Some(resolved) = blockstates.resolve_state(state) else {
                continue;
            };
            let emissive = is_emissive(state);
            let translucent = crate::blocks::is_translucent(state);
            let key = (
                resolved.model.clone(),
                resolved.rotation.x.to_bits(),
                resolved.rotation.y.to_bits(),
                emissive,
                translucent,
            );
            let model_idx = if let Some(&idx) = model_cache.get(&key) {
                idx
            } else {
                let faces = models
                    .get(&resolved.model)
                    .map(|m| m.faces.as_slice())
                    .unwrap_or(&[]);
                let range = prepare_faces(
                    faces,
                    resolved.rotation,
                    &texture_index,
                    sun_dir,
                    &mut prepared_faces,
                );
                debug_assert!(prepared_models.len() < u16::MAX as usize);
                let idx = prepared_models.len() as u16;
                prepared_models.push(PreparedStateModel {
                    faces: range,
                    emissive,
                    translucent,
                });
                model_cache.insert(key, idx);
                idx
            };
            state_lookup[raw as usize] = model_idx;
        }

        let mut wire_shape_faces = Vec::with_capacity(wire_models.len());
        for model in &wire_models {
            wire_shape_faces.push(prepare_faces(
                &model.faces,
                ModelRotation::NONE,
                &texture_index,
                sun_dir,
                &mut prepared_faces,
            ));
        }
        let mut wire_power_faces = Vec::with_capacity(wire_power_models.len());
        for model in &wire_power_models {
            wire_power_faces.push(prepare_faces(
                &model.faces,
                ModelRotation::NONE,
                &texture_index,
                sun_dir,
                &mut prepared_faces,
            ));
        }

        let mut prepared_textures = Vec::with_capacity(texture_keys.len());
        for key in &texture_keys {
            let image = &textures[key];
            let mut pixels = Vec::with_capacity(image.width as usize * image.height as usize);
            let mut all_opaque = true;
            for chunk in image.rgba.as_chunks::<4>().0 {
                if chunk[3] != 255 {
                    all_opaque = false;
                }
                pixels.push([
                    BYTE_TO_F32[chunk[0] as usize],
                    BYTE_TO_F32[chunk[1] as usize],
                    BYTE_TO_F32[chunk[2] as usize],
                    BYTE_TO_F32[chunk[3] as usize],
                ]);
            }
            prepared_textures.push(PreparedTexture {
                width: image.width as usize,
                height: image.height as usize,
                width_f: image.width as f32,
                height_f: image.height as f32,
                pixels,
                all_opaque,
            });
        }

        Self {
            models,
            wire_models,
            wire_power_models,
            pane_models,
            textures,
            warnings,
            blockstates,
            pack_wire,
            prepared_faces,
            prepared_models,
            state_lookup,
            wire_shape_faces,
            wire_power_faces,
            prepared_textures,
        }
    }

    pub fn texture(&self, key: &str) -> Option<&TextureImage> {
        self.textures.get(key)
    }

    fn prepared_state(&self, state: BlockState) -> Option<PreparedStateModel> {
        let idx = *self.state_lookup.get(state.raw() as usize)?;
        if idx == u16::MAX {
            return None;
        }
        self.prepared_models.get(idx as usize).copied()
    }

    fn texture_at(&self, slot: u32) -> Option<&PreparedTexture> {
        self.prepared_textures.get(slot as usize)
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

fn combine_state_models(
    models: &BTreeMap<String, BakedModel>,
    variants: &[StateModel],
) -> BakedModel {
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
}

fn prepare_faces(
    faces: &[BakedFace],
    rotation: ModelRotation,
    texture_index: &BTreeMap<String, u32>,
    sun_dir: Vec3,
    out: &mut Vec<PreparedFace>,
) -> PreparedRange {
    let start = out.len() as u32;
    for face in faces {
        let corners = [
            rotation.apply_point(face.corners[0]),
            rotation.apply_point(face.corners[1]),
            rotation.apply_point(face.corners[2]),
            rotation.apply_point(face.corners[3]),
        ];
        let normal = rotation.apply_dir(face.normal).normalized();
        let normal_dir = nearest_direction(normal);
        let cull_dir = face
            .cullface
            .map(|d| nearest_direction(rotation.apply_dir(direction_vec(d))));
        let boundary = corners_on_boundary(&corners, normal_dir);
        let shade_base = if face.shade {
            shade_for_normal(normal)
        } else {
            1.0
        };
        let ndl_sun = normal.dot(sun_dir).max(0.0);
        let texture = texture_index.get(&face.texture).copied().unwrap_or(0);
        out.push(PreparedFace {
            corners,
            uvs: face.uvs,
            normal,
            normal_dir,
            texture,
            cull_dir,
            boundary,
            shade_base,
            ndl_sun,
            tinted: face.tint_index.is_some(),
        });
    }
    PreparedRange {
        start,
        len: out.len() as u32 - start,
    }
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

#[derive(Default)]
struct RenderScratch {
    color: Vec<f32>,
    depth: Vec<f32>,
    bloom_ring: Vec<f32>,
    bloom_acc: Vec<f32>,
    bloom_row: Vec<f32>,
    sky_x: Vec<f32>,
    sky_fade: Vec<f32>,
    cloud_grid: Vec<u8>,
    opaque: Vec<DrawFace>,
    translucent: Vec<DrawFace>,
}

impl RenderScratch {
    fn prepare_target(&mut self, width: usize, height: usize) {
        let n = width * height;
        let color_len = n * 3;
        if self.color.len() < color_len {
            self.color.resize(color_len, 0.0);
        } else if self.color.len() > color_len {
            self.color.truncate(color_len);
        }
        if self.depth.len() < n {
            self.depth.resize(n, 0.0);
        } else {
            if self.depth.len() > n {
                self.depth.truncate(n);
            }
            self.depth.fill(0.0);
        }
    }
}

/// Prepared renderer. Reuses baked models, decoded textures, scratch buffers
/// across multiple frames; rendering itself uses only the calling thread.
pub struct Renderer {
    pub scene: Scene,
    pub shader: ShaderPack,
    scratch: RefCell<RenderScratch>,
}

impl Renderer {
    pub fn new(resource_pack: Option<&ResourcePack>, shader: Option<&ShaderPack>) -> Self {
        Self {
            scene: Scene::build(resource_pack),
            shader: shader.cloned().unwrap_or_else(ShaderPack::vanilla),
            scratch: RefCell::new(RenderScratch::default()),
        }
    }

    pub fn render<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        camera: Camera,
        width: u32,
        height: u32,
    ) -> RenderedImage {
        let mut scratch = self.scratch.borrow_mut();
        render_scene(
            cluster,
            &self.scene,
            &self.shader,
            camera,
            width,
            height,
            &mut scratch,
        )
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
        let mut scratch = self.scratch.borrow_mut();
        render_scene(
            cluster,
            &self.scene,
            shader,
            camera,
            width,
            height,
            &mut scratch,
        )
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

#[derive(Clone, Copy)]
struct DrawFace {
    face: u32,
    origin: Vec3,
    /// Uniform scale around the block center (`1.0` for block models).
    scale: f32,
    color: [f32; 3],
    depth: f32,
}

const BLOCK_CENTER: Vec3 = Vec3::new(0.5, 0.5, 0.5);

#[inline]
fn scale_model_corner(corner: Vec3, scale: f32) -> Vec3 {
    if scale == 1.0 {
        corner
    } else {
        BLOCK_CENTER + (corner - BLOCK_CENTER) * scale
    }
}

const MAX_CLIP_VERTS: usize = 12;
const NEAR_PLANE: f32 = 0.05;
const SUN_DIRECTION: Vec3 = Vec3::new(0.35, 0.78, -0.52);
/// Largest `x` for which `libm::powf(x, 64.0)` underflows to `0.0` (f32).
const SUN_GLOW_CUTOFF: f32 = f32::from_bits(0x3e49_b9bd);
const BYTE_TO_F32: [f32; 256] = {
    let mut table = [0.0f32; 256];
    let mut i = 0usize;
    while i < 256 {
        table[i] = i as f32 / 255.0;
        i += 1;
    }
    table
};

#[derive(Clone, Copy)]
struct ClipVertex {
    view: Vec3,
    uv: [f32; 2],
    color: [f32; 3],
}

#[allow(clippy::too_many_arguments)]
fn render_scene<const N: usize>(
    cluster: &Cluster<'_, N>,
    scene: &Scene,
    shader: &ShaderPack,
    camera: Camera,
    width: u32,
    height: u32,
    scratch: &mut RenderScratch,
) -> RenderedImage {
    let width = width.max(1) as usize;
    let height = height.max(1) as usize;
    let n = width * height;
    let settings = &shader.settings;
    let fov_y = camera.fov_y.clamp(0.01, core::f32::consts::PI - 0.01);
    let focal = (height as f32 * 0.5) / tan(fov_y * 0.5);
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let tan_half = tan(fov_y * 0.5);
    let aspect = width as f32 / height as f32;
    let kx = tan_half * aspect;
    let ky = tan_half;

    scratch.prepare_target(width, height);
    let RenderScratch {
        color,
        depth,
        bloom_ring,
        bloom_acc,
        bloom_row,
        sky_x,
        sky_fade,
        cloud_grid,
        opaque,
        translucent,
    } = scratch;
    opaque.clear();
    translucent.clear();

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
                            let power = wire_power(state);
                            let emissive = is_emissive(state);
                            let tint = wire_power_color(power);
                            if let Some(&range) = scene.wire_shape_faces.get(code) {
                                queue_range(
                                    opaque,
                                    translucent,
                                    cluster,
                                    scene,
                                    shader,
                                    camera,
                                    range,
                                    base,
                                    Vec3::ZERO,
                                    emissive,
                                    false,
                                    Some(tint),
                                    pos,
                                );
                            }
                            if scene.pack_wire
                                && let Some(&range) = scene.wire_power_faces.get(power as usize)
                            {
                                queue_range(
                                    opaque,
                                    translucent,
                                    cluster,
                                    scene,
                                    shader,
                                    camera,
                                    range,
                                    base,
                                    Vec3::ZERO,
                                    emissive,
                                    false,
                                    Some(tint),
                                    pos,
                                );
                            }
                            continue;
                        }

                        if is_moving_piston(state)
                            && let Some(entity) = entity_at(cluster, pos)
                            && entity.moved_state != BlockState::AIR
                        {
                            let progress = (entity.progress + entity.progress_o) * 0.5;
                            let offset = direction_vec(entity.push_direction()) * (progress - 1.0);
                            if let Some(model) = scene.prepared_state(entity.moved_state) {
                                queue_range(
                                    opaque,
                                    translucent,
                                    cluster,
                                    scene,
                                    shader,
                                    camera,
                                    model.faces,
                                    base,
                                    offset,
                                    model.emissive,
                                    model.translucent,
                                    None,
                                    pos,
                                );
                            }
                            continue;
                        }

                        let Some(model) = scene.prepared_state(state) else {
                            continue;
                        };
                        queue_range(
                            opaque,
                            translucent,
                            cluster,
                            scene,
                            shader,
                            camera,
                            model.faces,
                            base,
                            Vec3::ZERO,
                            model.emissive,
                            model.translucent,
                            None,
                            pos,
                        );
                    }
                }
            }
        }
    }

    // Entities render independently of the block grid. The provisional
    // entity set is just primed TNT, drawn with its TNT block model slightly
    // shrunk to vanilla's 0.98 entity size.
    for entity in cluster.entities() {
        let Some(tnt) = entity.as_any().downcast_ref::<PrimedTnt>() else {
            continue;
        };
        let Some(model) = scene.prepared_state(tnt.get_block_state()) else {
            continue;
        };
        let pos = tnt.pos();
        let bbox = tnt.bounding_box();
        let base = Vec3::new(bbox.min_x as f32, bbox.min_y as f32, bbox.min_z as f32);
        queue_range_scaled(
            opaque,
            translucent,
            cluster,
            scene,
            shader,
            camera,
            model.faces,
            base,
            Vec3::ZERO,
            model.emissive,
            model.translucent,
            None,
            pos,
            1.0,
            false,
        );
    }

    let (r, rest) = color.as_mut_slice().split_at_mut(n);
    let (g, b) = rest.split_at_mut(n);
    let mut target = RenderTarget {
        width,
        height,
        r,
        g,
        b,
        depth: depth.as_mut_slice(),
    };

    // Sky/background. Base gradient, sun/moon and clouds are applied per row
    // while the row is hot in cache.
    let basis = CameraBasis::new(camera);
    let right = basis.right;
    let up = basis.up;
    let forward = basis.forward;
    let sun_dir = SUN_DIRECTION.normalized();
    let sun_skip_threshold = sun_skip_threshold(settings);
    if sky_x.len() < width {
        sky_x.resize(width, 0.0);
    } else if sky_x.len() > width {
        sky_x.truncate(width);
    }
    for (x, slot) in sky_x.iter_mut().enumerate() {
        *slot = (x as f32 + 0.5 - cx) / focal;
    }

    let horizon = settings.sky_horizon;
    let zenith = settings.sky_zenith;
    let void = settings.sky_void;
    let sun_intensity = settings.sun_intensity;
    let sun_cutoff_eff = match sun_skip_threshold {
        Some(t) => SUN_GLOW_CUTOFF.max(t),
        None => SUN_GLOW_CUTOFF,
    };
    let sun_possible = sun_intensity > 0.0;
    let sun_color = settings.sun_color;
    let moon_color = settings.moon_color;
    let f_sun = forward.dot(sun_dir);
    let r_sun = right.dot(sun_dir);
    let u_sun = up.dot(sun_dir);
    let moon_cut = -0.9996 * 0.9995;
    let clouds_enabled = settings.clouds;
    let cloud_h = 42.0f32 - camera.pos.y;
    let min_dir_y = 0.025f32.max(cloud_h / 1200.0);
    let min_dir_y2 = min_dir_y * min_dir_y;
    let cam_x = camera.pos.x;
    let cam_z = camera.pos.z;
    if sky_fade.len() < width {
        sky_fade.resize(width, 0.0);
    } else if sky_fade.len() > width {
        sky_fade.truncate(width);
    }
    const CLOUD_GRID_HALF: i64 = 87;
    const CLOUD_GRID_N: usize = (CLOUD_GRID_HALF * 2 + 1) as usize;
    let raw_y_top = forward.y + up.y * ((cy - 0.5) / focal);
    let raw_y_bottom = forward.y + up.y * ((cy - (height as f32 - 0.5)) / focal);
    let raw_y_max = raw_y_top.max(raw_y_bottom);
    let build_cloud_grid = clouds_enabled && cloud_h > 0.0 && raw_y_max > min_dir_y && width > 0;
    let cloud_base_x = if build_cloud_grid {
        floor(cam_x / 14.0) as i64 - CLOUD_GRID_HALF
    } else {
        0
    };
    let cloud_base_z = if build_cloud_grid {
        floor(cam_z / 14.0) as i64 - CLOUD_GRID_HALF
    } else {
        0
    };
    if build_cloud_grid {
        if cloud_grid.len() < CLOUD_GRID_N * CLOUD_GRID_N {
            cloud_grid.resize(CLOUD_GRID_N * CLOUD_GRID_N, 0);
        }
        for iz in 0..CLOUD_GRID_N {
            let cz = cloud_base_z + iz as i64;
            let row_base = iz * CLOUD_GRID_N;
            for ix in 0..CLOUD_GRID_N {
                let cx = cloud_base_x + ix as i64;
                cloud_grid[row_base + ix] = if cell_hash(cx, cz) < 0.22 { 1 } else { 0 };
            }
        }
    }

    for y in 0..height {
        let sy = (cy - (y as f32 + 0.5)) / focal;
        let sy2 = sy * sy;
        let raw_y = forward.y + up.y * sy;
        let row = y * width;
        let r_row = &mut target.r[row..row + width];
        let g_row = &mut target.g[row..row + width];
        let b_row = &mut target.b[row..row + width];

        sky_gradient_row(
            sky_x, sy2, raw_y, horizon, zenith, void, r_row, g_row, b_row,
        );

        let raw_sun_row = f_sun + u_sun * sy;
        if sun_possible {
            let cutoff_eff = match sun_skip_threshold {
                Some(_) => sun_cutoff_eff,
                None => SUN_GLOW_CUTOFF,
            };
            // raw_sun = raw_sun_row + r_sun * sx > cutoff_eff
            let (x0, x1) = if r_sun > 0.0 {
                let cut = (cutoff_eff - raw_sun_row) / r_sun;
                (sky_x.partition_point(|&sx| sx <= cut), width)
            } else if r_sun < 0.0 {
                let cut = (cutoff_eff - raw_sun_row) / r_sun;
                (0, sky_x.partition_point(|&sx| sx < cut))
            } else if raw_sun_row > cutoff_eff {
                (0, width)
            } else {
                (width, width)
            };
            if x0 < x1 {
                if let Some(threshold) = sun_skip_threshold {
                    apply_sun_row(
                        &sky_x[x0..x1],
                        &mut r_row[x0..x1],
                        &mut g_row[x0..x1],
                        &mut b_row[x0..x1],
                        raw_sun_row,
                        r_sun,
                        sy2,
                        SUN_GLOW_CUTOFF.max(threshold),
                        sun_color,
                        sun_intensity,
                    );
                } else {
                    for x in x0..x1 {
                        let sx = sky_x[x];
                        let raw_sun = raw_sun_row + r_sun * sx;
                        let inv = fast_rsqrt(1.0 + sx * sx + sy2);
                        let sun_dot = (raw_sun * inv).max(0.0);
                        if sun_dot > SUN_GLOW_CUTOFF {
                            let disk = if sun_dot > 0.9994 { 1.0 } else { 0.0 };
                            let negligible = disk == 0.0
                                && sun_glow_negligible(
                                    sun_dot,
                                    [r_row[x], g_row[x], b_row[x]],
                                    sun_color,
                                    sun_intensity,
                                );
                            if !negligible {
                                let glow = pow64(sun_dot) * 0.18;
                                let amount = (disk + glow) * sun_intensity;
                                r_row[x] += sun_color[0] * amount;
                                g_row[x] += sun_color[1] * amount;
                                b_row[x] += sun_color[2] * amount;
                            }
                        }
                    }
                }
            }
        }

        {
            // Moon contribution requires -raw_sun / norm > 0.9996, hence
            // raw_sun < -0.9996 (norm >= 1). Add a small safety margin.
            let (x0, x1) = if r_sun > 0.0 {
                let cut = (moon_cut - raw_sun_row) / r_sun;
                (0, sky_x.partition_point(|&sx| sx < cut))
            } else if r_sun < 0.0 {
                let cut = (moon_cut - raw_sun_row) / r_sun;
                (sky_x.partition_point(|&sx| sx <= cut), width)
            } else if raw_sun_row < moon_cut {
                (0, width)
            } else {
                (width, width)
            };
            for x in x0..x1 {
                let sx = sky_x[x];
                let raw_sun = raw_sun_row + r_sun * sx;
                let inv = fast_rsqrt(1.0 + sx * sx + sy2);
                let moon_dot = (-(raw_sun * inv)).max(0.0);
                if moon_dot > 0.9996 {
                    r_row[x] += moon_color[0] * 0.75;
                    g_row[x] += moon_color[1] * 0.75;
                    b_row[x] += moon_color[2] * 0.75;
                }
            }
        }

        if clouds_enabled && cloud_h > 0.0 && raw_y > 0.0 {
            // raw_y^2 > min_dir_y^2 * (1 + sx^2 + sy^2)
            let limit_sx2 = raw_y * raw_y / min_dir_y2 - 1.0 - sy2;
            if limit_sx2 > 0.0 {
                let sx_lim = fast_sqrt(limit_sx2);
                let x0 = sky_x.partition_point(|&sx| sx <= -sx_lim);
                let x1 = sky_x.partition_point(|&sx| sx < sx_lim);
                if x0 < x1 {
                    let raw_x_row = forward.x + up.x * sy;
                    let raw_z_row = forward.z + up.z * sy;
                    let scale = cloud_h / raw_y;
                    let cell_base_x = (cam_x + raw_x_row * scale) / 14.0;
                    let cell_step_x = (right.x * scale) / 14.0;
                    let cell_base_z = (cam_z + raw_z_row * scale) / 14.0;
                    let cell_step_z = (right.z * scale) / 14.0;
                    cloud_fade_row(&sky_x[x0..x1], raw_y, sy2, &mut sky_fade[x0..x1]);
                    for x in x0..x1 {
                        let sx = sky_x[x];
                        let cell_x = fast_floor_i64(cell_base_x + cell_step_x * sx);
                        let cell_z = fast_floor_i64(cell_base_z + cell_step_z * sx);
                        let in_cloud = if build_cloud_grid {
                            let rx = cell_x - cloud_base_x;
                            let rz = cell_z - cloud_base_z;
                            if rx >= 0
                                && rx < CLOUD_GRID_N as i64
                                && rz >= 0
                                && rz < CLOUD_GRID_N as i64
                            {
                                cloud_grid[rz as usize * CLOUD_GRID_N + rx as usize] != 0
                            } else {
                                cell_hash(cell_x, cell_z) < 0.22
                            }
                        } else {
                            cell_hash(cell_x, cell_z) < 0.22
                        };
                        if in_cloud {
                            let fade = sky_fade[x];
                            r_row[x] += (1.0 - r_row[x]) * fade;
                            g_row[x] += (1.0 - g_row[x]) * fade;
                            b_row[x] += (1.0 - b_row[x]) * fade;
                        }
                    }
                }
            }
        }
    }

    // Opaque/cutout pass.
    opaque.sort_by(|a, b| {
        a.depth
            .partial_cmp(&b.depth)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    for face in opaque.iter() {
        draw_face::<false>(
            &mut target,
            scene,
            shader,
            &basis,
            focal,
            cx,
            cy,
            kx,
            ky,
            face,
        );
    }

    // Translucent pass, back-to-front.
    translucent.sort_by(|a, b| {
        b.depth
            .partial_cmp(&a.depth)
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    for face in translucent.iter() {
        draw_face::<true>(
            &mut target,
            scene,
            shader,
            &basis,
            focal,
            cx,
            cy,
            kx,
            ky,
            face,
        );
    }

    post_process(&mut target, shader, bloom_ring, bloom_acc, bloom_row, sky_x);
    let mut rgba = vec![0u8; n * 4];
    if settings.vignette > 0.0 {
        let factors: &[f32] = target.depth;
        quantize_pack_rgba_vignette(target.r, target.g, target.b, factors, &mut rgba);
    } else {
        quantize_pack_rgba(target.r, target.g, target.b, &mut rgba);
    }
    RenderedImage::new(width as u32, height as u32, rgba)
}

#[allow(clippy::too_many_arguments)]
fn queue_range<const N: usize>(
    opaque: &mut Vec<DrawFace>,
    translucent: &mut Vec<DrawFace>,
    cluster: &Cluster<'_, N>,
    scene: &Scene,
    shader: &ShaderPack,
    camera: Camera,
    range: PreparedRange,
    base: Vec3,
    world_offset: Vec3,
    emissive: bool,
    translucent_state: bool,
    wire_tint: Option<[f32; 3]>,
    pos: BlockPos,
) {
    queue_range_scaled(
        opaque,
        translucent,
        cluster,
        scene,
        shader,
        camera,
        range,
        base,
        world_offset,
        emissive,
        translucent_state,
        wire_tint,
        pos,
        1.0,
        true,
    );
}

#[allow(clippy::too_many_arguments)]
fn queue_range_scaled<const N: usize>(
    opaque: &mut Vec<DrawFace>,
    translucent: &mut Vec<DrawFace>,
    cluster: &Cluster<'_, N>,
    scene: &Scene,
    shader: &ShaderPack,
    camera: Camera,
    range: PreparedRange,
    base: Vec3,
    world_offset: Vec3,
    emissive: bool,
    translucent_state: bool,
    wire_tint: Option<[f32; 3]>,
    pos: BlockPos,
    scale: f32,
    cull: bool,
) {
    for offset in 0..range.len {
        queue_prepared_face(
            opaque,
            translucent,
            cluster,
            scene,
            shader,
            camera,
            range.start + offset,
            base,
            world_offset,
            emissive,
            translucent_state,
            wire_tint,
            pos,
            scale,
            cull,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn queue_prepared_face<const N: usize>(
    opaque: &mut Vec<DrawFace>,
    translucent: &mut Vec<DrawFace>,
    cluster: &Cluster<'_, N>,
    scene: &Scene,
    shader: &ShaderPack,
    camera: Camera,
    face_index: u32,
    base: Vec3,
    world_offset: Vec3,
    emissive: bool,
    translucent_state: bool,
    wire_tint: Option<[f32; 3]>,
    pos: BlockPos,
    scale: f32,
    cull: bool,
) {
    let prepared = &scene.prepared_faces[face_index as usize];
    if cull {
        let neighbor_pos = pos.relative(prepared.normal_dir);
        let neighbor_state = cluster
            .get_block_state(neighbor_pos)
            .unwrap_or(BlockState::AIR);
        if is_glass_pane(neighbor_state) {
            let current_state = cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
            if is_glass_pane(current_state) {
                let direction = prepared.normal_dir;
                // `IronBarsBlock#skipRendering`: stacked panes skip their
                // horizontal faces, and connected neighbours skip the facing
                // arm caps.
                let skip = if direction.is_horizontal() {
                    GlassPaneState::decode(current_state).side(direction)
                        && GlassPaneState::decode(neighbor_state).side(direction.opposite())
                } else {
                    true
                };
                if skip {
                    return;
                }
            }
        }
        if is_opaque_cube(neighbor_state) {
            if prepared.cull_dir == Some(prepared.normal_dir) {
                return;
            }
            if prepared.boundary {
                return;
            }
        }
    }

    let origin = base + world_offset;
    let mut center = Vec3::ZERO;
    for corner in &prepared.corners {
        center += origin + scale_model_corner(*corner, scale);
    }
    center = center * 0.25;

    if prepared.normal.dot(camera.pos - center) <= 0.0 {
        return;
    }

    let tint = match wire_tint {
        Some(tint) if prepared.tinted => tint,
        _ => [1.0, 1.0, 1.0],
    };
    let mut brightness = prepared.shade_base;
    let settings = &shader.settings;
    brightness *= settings.ambient;
    if settings.shadows {
        let ndl = prepared.ndl_sun;
        let lit = 0.72 + 0.28 * ndl;
        brightness *= 1.0 - settings.shadow_strength * 0.35 + settings.shadow_strength * 0.35 * lit;
    }
    if emissive {
        brightness *= 1.0 + settings.emissive_boost.max(0.0);
    }
    let color = [
        tint[0] * brightness,
        tint[1] * brightness,
        tint[2] * brightness,
    ];
    let depth = (center - camera.pos).length_squared();
    let draw = DrawFace {
        face: face_index,
        origin,
        scale,
        color,
        depth,
    };
    if translucent_state {
        translucent.push(draw);
    } else {
        opaque.push(draw);
    }
}

fn corners_on_boundary(rotated: &[Vec3; 4], normal: Direction) -> bool {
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

#[doc(hidden)]
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn apply_sun_row(
    sx: &[f32],
    r: &mut [f32],
    g: &mut [f32],
    b: &mut [f32],
    raw_sun_row: f32,
    r_sun: f32,
    sy2: f32,
    cutoff_eff: f32,
    sun_color: [f32; 3],
    intensity: f32,
) {
    for (((&x, rr), gg), bb) in sx
        .iter()
        .zip(r.iter_mut())
        .zip(g.iter_mut())
        .zip(b.iter_mut())
    {
        let raw_sun = raw_sun_row + r_sun * x;
        let inv = fast_rsqrt2(1.0 + x * x + sy2);
        let sun_dot = (raw_sun * inv).max(0.0);
        let disk = if sun_dot > 0.9994 { 1.0 } else { 0.0 };
        let glow = pow64(sun_dot) * 0.18;
        let amount = if sun_dot > cutoff_eff {
            (disk + glow) * intensity
        } else {
            0.0
        };
        *rr += sun_color[0] * amount;
        *gg += sun_color[1] * amount;
        *bb += sun_color[2] * amount;
    }
}

#[doc(hidden)]
#[inline]
pub fn cloud_fade_row(sx: &[f32], raw_y: f32, sy2: f32, out: &mut [f32]) {
    for (&x, o) in sx.iter().zip(out.iter_mut()) {
        let inv = fast_rsqrt2(1.0 + x * x + sy2);
        let dir_y = raw_y * inv;
        *o = (dir_y * 6.0).clamp(0.0, 1.0) * 0.32;
    }
}

#[doc(hidden)]
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn sky_gradient_row(
    sx: &[f32],
    sy2: f32,
    raw_y: f32,
    horizon: [f32; 3],
    zenith: [f32; 3],
    void: [f32; 3],
    r: &mut [f32],
    g: &mut [f32],
    b: &mut [f32],
) {
    let hz_r = horizon[0];
    let hz_g = horizon[1];
    let hz_b = horizon[2];
    let dz_r = zenith[0] - hz_r;
    let dz_g = zenith[1] - hz_g;
    let dz_b = zenith[2] - hz_b;
    let dv_r = void[0] - hz_r;
    let dv_g = void[1] - hz_g;
    let dv_b = void[2] - hz_b;
    let upper = raw_y >= 0.0;
    let dr = if upper { dz_r } else { dv_r };
    let dg = if upper { dz_g } else { dv_g };
    let db = if upper { dz_b } else { dv_b };
    let sqrt_raw = fast_sqrt(raw_y.abs());
    for (((&x, rr), gg), bb) in sx
        .iter()
        .zip(r.iter_mut())
        .zip(g.iter_mut())
        .zip(b.iter_mut())
    {
        let norm2 = 1.0 + x * x + sy2;
        let t = sqrt_raw * fast_inv_fourth(norm2);
        *rr = hz_r + dr * t;
        *gg = hz_g + dg * t;
        *bb = hz_b + db * t;
    }
}

/// Per-frame conservative threshold below which the sun glow is too small to
/// change the sky color in f32. Falls back to per-pixel checks when settings
/// contain non-positive or non-finite colors.
fn sun_skip_threshold(settings: &crate::shader::ShaderSettings) -> Option<f32> {
    let mut min_color = f32::INFINITY;
    for c in [settings.sky_horizon, settings.sky_zenith, settings.sky_void] {
        for v in c {
            if !v.is_finite() {
                return None;
            }
            min_color = min_color.min(v);
        }
    }
    if !min_color.is_finite() || min_color <= 0.0 {
        return None;
    }
    let lower = min_color * 0.98 - 1e-4;
    let bits = lower.to_bits();
    let exp = (bits >> 23) & 0xff;
    if lower <= 0.0 || exp == 0 || exp == 0xff {
        return None;
    }
    let half_ulp = f64::from_bits(((exp as u64) + 872) << 52);
    let mut max_sun = 0.0f64;
    for v in settings.sun_color {
        if !v.is_finite() {
            return None;
        }
        max_sun = max_sun.max((v as f64).abs());
    }
    let intensity = settings.sun_intensity as f64;
    if !intensity.is_finite() || intensity <= 0.0 || max_sun <= 0.0 {
        return None;
    }
    let denom = 0.18 * max_sun * intensity * 1.01;
    let ratio = half_ulp / denom;
    if !ratio.is_finite() || ratio <= 0.0 {
        return None;
    }
    let mut t = ratio;
    for _ in 0..6 {
        t = libm::sqrt(t);
    }
    let threshold = (t * 0.98).min(0.9994);
    Some(threshold as f32)
}

/// Returns `true` when the sun glow contribution is guaranteed to be too small
/// to change any color component after f32 rounding, so the expensive `powf`
/// evaluation can be skipped without changing a single pixel.
#[inline]
fn sun_glow_negligible(sun_dot: f32, color: [f32; 3], sun_color: [f32; 3], intensity: f32) -> bool {
    // `powf(sun_dot, 64.0)` without the libm call, computed in f64 as an upper
    // bound. `sun_dot <= 1.0` here (the disk branch is handled separately).
    let xd = sun_dot as f64;
    let x2 = xd * xd;
    let x4 = x2 * x2;
    let x8 = x4 * x4;
    let x16 = x8 * x8;
    let x32 = x16 * x16;
    let x64 = x32 * x32;
    // Subnormal f32 results can round up by up to one minimum normal step;
    // clamping the bound to `f32::MIN_POSITIVE` keeps it an upper bound.
    let x64_upper = x64.max(f32::MIN_POSITIVE as f64) * (1.0 + 1e-12);
    let amount_upper = x64_upper * 0.18 * (intensity as f64);
    let amount_upper = amount_upper * (1.0 + 1e-4) + 1e-44;

    for k in 0..3 {
        let a = color[k];
        let bits = a.to_bits();
        let exp = (bits >> 23) & 0xff;
        if !a.is_finite() || exp == 0 || exp == 0xff {
            return false;
        }
        let b = sun_color[k];
        if !b.is_finite() {
            return false;
        }
        let contrib = (b as f64).abs() * amount_upper * (1.0 + 1e-4) + 1e-44;
        // Half an ulp of a normal f32 in this binade, represented in f64.
        let half_ulp = f64::from_bits(((exp as u64) + 872) << 52);
        if contrib.partial_cmp(&half_ulp) != Some(core::cmp::Ordering::Less) {
            return false;
        }
    }
    true
}

#[inline]
fn fast_floor_i64(v: f32) -> i64 {
    let t = v as i32;
    let f = if v < t as f32 { t - 1 } else { t };
    f as i64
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

#[derive(Clone, Copy)]
struct CameraBasis {
    pos: Vec3,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
}

impl CameraBasis {
    fn new(camera: Camera) -> Self {
        Self {
            pos: camera.pos,
            right: camera.right(),
            up: camera.up(),
            forward: camera.forward(),
        }
    }

    #[inline]
    fn to_view(self, p: Vec3) -> Vec3 {
        let rel = p - self.pos;
        Vec3::new(rel.dot(self.right), rel.dot(self.up), rel.dot(self.forward))
    }
}

struct RenderTarget<'a> {
    width: usize,
    height: usize,
    r: &'a mut [f32],
    g: &'a mut [f32],
    b: &'a mut [f32],
    depth: &'a mut [f32],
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
fn draw_face<const BLEND: bool>(
    target: &mut RenderTarget<'_>,
    scene: &Scene,
    shader: &ShaderPack,
    basis: &CameraBasis,
    focal: f32,
    cx: f32,
    cy: f32,
    kx: f32,
    ky: f32,
    face: &DrawFace,
) {
    let prepared = &scene.prepared_faces[face.face as usize];
    let Some(texture) = scene.texture_at(prepared.texture) else {
        return;
    };
    if texture.width == 0 || texture.height == 0 {
        return;
    }
    let mut poly = [ClipVertex {
        view: Vec3::ZERO,
        uv: [0.0, 0.0],
        color: [1.0, 1.0, 1.0],
    }; MAX_CLIP_VERTS];
    for i in 0..4 {
        poly[i] = ClipVertex {
            view: basis.to_view(face.origin + scale_model_corner(prepared.corners[i], face.scale)),
            uv: prepared.uvs[i],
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
    let mut max_z = f32::NEG_INFINITY;
    for (i, vertex) in poly[..len].iter().enumerate() {
        max_z = max_z.max(vertex.view.z);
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
    let settings = &shader.settings;
    let fog_enabled =
        settings.fog && settings.fog_end > settings.fog_start && max_z > settings.fog_start;
    let uv_unit = prepared
        .uvs
        .iter()
        .all(|uv| uv[0] >= 0.0 && uv[0] <= 1.0 && uv[1] >= 0.0 && uv[1] <= 1.0);
    for i in 1..(len - 1) {
        let tri = [screen[0], screen[i], screen[i + 1]];
        if BLEND {
            if fog_enabled {
                raster_triangle::<true, true, false, false>(target, texture, shader, tri);
            } else {
                raster_triangle::<true, false, false, false>(target, texture, shader, tri);
            }
        } else if texture.all_opaque {
            if fog_enabled {
                raster_triangle::<false, true, true, false>(target, texture, shader, tri);
            } else if uv_unit {
                raster_triangle::<false, false, true, true>(target, texture, shader, tri);
            } else {
                raster_triangle::<false, false, true, false>(target, texture, shader, tri);
            }
        } else if fog_enabled {
            raster_triangle::<false, true, false, false>(target, texture, shader, tri);
        } else {
            raster_triangle::<false, false, false, false>(target, texture, shader, tri);
        }
    }
}

fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

fn raster_triangle<
    const BLEND: bool,
    const FOG: bool,
    const OPAQUE_TEX: bool,
    const UV_UNIT: bool,
>(
    target: &mut RenderTarget<'_>,
    texture: &PreparedTexture,
    shader: &ShaderPack,
    tri: [ScreenVertex; 3],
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
    let inv_area = 1.0 / area;
    let settings = &shader.settings;
    let (fog_start, fog_inv_range, fog_color) = if FOG {
        (
            settings.fog_start,
            1.0 / (settings.fog_end - settings.fog_start),
            settings.fog_color,
        )
    } else {
        (0.0, 1.0, [0.0; 3])
    };
    let width = target.width;
    let dst_r = &mut *target.r;
    let dst_g = &mut *target.g;
    let dst_b = &mut *target.b;
    let depth = &mut *target.depth;

    let w0_dx = tri[2].y - tri[1].y;
    let w0_dy = tri[2].x - tri[1].x;
    let w1_dx = tri[0].y - tri[2].y;
    let w1_dy = tri[0].x - tri[2].x;
    let dw0_dx = w0_dx * inv_area;
    let dw1_dx = w1_dx * inv_area;

    let iz2 = tri[2].inv_z;
    let diz0 = tri[0].inv_z - iz2;
    let diz1 = tri[1].inv_z - iz2;
    let uz2 = tri[2].u * iz2;
    let duz0 = tri[0].u * tri[0].inv_z - uz2;
    let duz1 = tri[1].u * tri[1].inv_z - uz2;
    let vz2 = tri[2].v * iz2;
    let dvz0 = tri[0].v * tri[0].inv_z - vz2;
    let dvz1 = tri[1].v * tri[1].inv_z - vz2;
    let rz2 = tri[2].color[0] * iz2;
    let drz0 = tri[0].color[0] * tri[0].inv_z - rz2;
    let drz1 = tri[1].color[0] * tri[1].inv_z - rz2;
    let gz2 = tri[2].color[1] * iz2;
    let dgz0 = tri[0].color[1] * tri[0].inv_z - gz2;
    let dgz1 = tri[1].color[1] * tri[1].inv_z - gz2;
    let bz2 = tri[2].color[2] * iz2;
    let dbz0 = tri[0].color[2] * tri[0].inv_z - bz2;
    let dbz1 = tri[1].color[2] * tri[1].inv_z - bz2;

    let tex_w = texture.width;
    let tex_h = texture.height;
    let tex_w_f = texture.width_f;
    let tex_h_f = texture.height_f;
    let tex_pixels = &texture.pixels;
    let fx0 = min_x as f32 + 0.5;
    let dw2_dx = -(dw0_dx + dw1_dx);

    for py in min_y..=max_y {
        let fy = py as f32 + 0.5;
        let row_offset = py as usize * width;
        let w0_row = ((fx0 - tri[1].x) * w0_dx - (fy - tri[1].y) * w0_dy) * inv_area;
        let w1_row = ((fx0 - tri[2].x) * w1_dx - (fy - tri[2].y) * w1_dy) * inv_area;
        // Restrict the scanline to the pixels that can satisfy the three edge
        // tolerances. Add a small safety margin so the exact per-pixel edge
        // test below still decides boundary coverage.
        let w2_row = 1.0 - w0_row - w1_row;
        let eps = 1e-4;
        let max_rel = (max_x - min_x) as f32;
        let mut lo = 0.0f32;
        let mut hi = max_rel;
        let mut valid = true;
        let mut constrain = |c: f32, slope: f32| {
            if slope > 0.0 {
                let b = (-eps - c) / slope;
                if b > lo {
                    lo = b;
                }
            } else if slope < 0.0 {
                let b = (-eps - c) / slope;
                if b < hi {
                    hi = b;
                }
            } else if c < -eps {
                valid = false;
            }
        };
        constrain(w0_row, dw0_dx);
        constrain(w1_row, dw1_dx);
        constrain(w2_row, dw2_dx);
        if !valid || lo > hi + 1e-3 {
            continue;
        }
        let px_start = min_x + ceil(lo.max(0.0) - 1e-3).max(0.0) as i64;
        let px_end = min_x + floor((hi + 1e-3).min(max_rel)) as i64;
        if px_start > px_end {
            continue;
        }
        let rel_start = (px_start - min_x) as f32;
        let mut w0_cur = w0_row + rel_start * dw0_dx;
        let mut w1_cur = w1_row + rel_start * dw1_dx;
        for px in px_start..=px_end {
            let w0 = w0_cur;
            let w1 = w1_cur;
            w0_cur += dw0_dx;
            w1_cur += dw1_dx;
            let inv_z = iz2 + w0 * diz0 + w1 * diz1;
            let idx = row_offset + px as usize;
            if inv_z <= depth[idx] {
                continue;
            }
            let z = 1.0 / inv_z;
            let u = (uz2 + w0 * duz0 + w1 * duz1) * z;
            let v = (vz2 + w0 * dvz0 + w1 * dvz1) * z;
            let r = (rz2 + w0 * drz0 + w1 * drz1) * z;
            let g = (gz2 + w0 * dgz0 + w1 * dgz1) * z;
            let b = (bz2 + w0 * dbz0 + w1 * dbz1) * z;

            let (tx, ty) = if UV_UNIT {
                (
                    ((u * tex_w_f) as usize).min(tex_w - 1),
                    ((v * tex_h_f) as usize).min(tex_h - 1),
                )
            } else {
                let tx = if (0.0..1.0).contains(&u) {
                    ((u * tex_w_f) as usize).min(tex_w - 1)
                } else {
                    let uf = u - floor(u);
                    ((uf * tex_w_f) as i64).clamp(0, tex_w as i64 - 1) as usize
                };
                let ty = if (0.0..1.0).contains(&v) {
                    ((v * tex_h_f) as usize).min(tex_h - 1)
                } else {
                    let vf = v - floor(v);
                    ((vf * tex_h_f) as i64).clamp(0, tex_h as i64 - 1) as usize
                };
                (tx, ty)
            };
            let texel = tex_pixels[ty * tex_w + tx];
            if BLEND {
                let alpha = texel[3];
                if alpha < 0.004 {
                    continue;
                }
                let mut cr = texel[0] * r;
                let mut cg = texel[1] * g;
                let mut cb = texel[2] * b;
                if FOG {
                    let fog_t = ((z - fog_start) * fog_inv_range).clamp(0.0, 1.0);
                    if fog_t > 0.0 {
                        cr += (fog_color[0] - cr) * fog_t;
                        cg += (fog_color[1] - cg) * fog_t;
                        cb += (fog_color[2] - cb) * fog_t;
                    }
                }
                let a = alpha.clamp(0.0, 1.0);
                dst_r[idx] = cr * a + dst_r[idx] * (1.0 - a);
                dst_g[idx] = cg * a + dst_g[idx] * (1.0 - a);
                dst_b[idx] = cb * a + dst_b[idx] * (1.0 - a);
            } else {
                if !OPAQUE_TEX && texel[3] < 0.5 {
                    continue;
                }
                let mut cr = texel[0] * r;
                let mut cg = texel[1] * g;
                let mut cb = texel[2] * b;
                if FOG {
                    let fog_t = ((z - fog_start) * fog_inv_range).clamp(0.0, 1.0);
                    if fog_t > 0.0 {
                        cr += (fog_color[0] - cr) * fog_t;
                        cg += (fog_color[1] - cg) * fog_t;
                        cb += (fog_color[2] - cb) * fog_t;
                    }
                }
                dst_r[idx] = cr;
                dst_g[idx] = cg;
                dst_b[idx] = cb;
                depth[idx] = inv_z;
            }
        }
    }
}

// -- Post processing ---------------------------------------------------------

fn post_process(
    target: &mut RenderTarget<'_>,
    shader: &ShaderPack,
    bloom_ring: &mut Vec<f32>,
    bloom_acc: &mut Vec<f32>,
    bloom_row: &mut Vec<f32>,
    column_scratch: &mut Vec<f32>,
) {
    let s = &shader.settings;
    let w = target.width;
    let h = target.height;
    let r = &mut *target.r;
    let g = &mut *target.g;
    let b = &mut *target.b;
    let depth = &mut *target.depth;

    if s.bloom > 0.001 {
        ensure_f32_len(bloom_ring, 6 * 3 * w);
        ensure_f32_len(bloom_acc, 3 * w);
        ensure_f32_len(bloom_row, 3 * w);
        let (row_r, rest) = bloom_row.as_mut_slice().split_at_mut(w);
        let (row_g, row_b) = rest.split_at_mut(w);
        let (acc_r, rest) = bloom_acc.as_mut_slice().split_at_mut(w);
        let (acc_g, acc_b) = rest.split_at_mut(w);
        let mut prepared = 0usize;
        for y in 0..h {
            let need = (y + 2).min(h - 1);
            while prepared <= need {
                let src_row = prepared;
                let start = src_row * w;
                let sr = &r[start..start + w];
                let sg = &g[start..start + w];
                let sb = &b[start..start + w];
                bloom_bright_row(sr, sg, sb, row_r, row_g, row_b);
                let slot_base = (src_row % 6) * 3 * w;
                let (ring_r, rest) = bloom_ring[slot_base..slot_base + 3 * w].split_at_mut(w);
                let (ring_g, ring_b) = rest.split_at_mut(w);
                blur_h_row(row_r, ring_r, w);
                blur_h_row(row_g, ring_g, w);
                blur_h_row(row_b, ring_b, w);
                prepared += 1;
            }
            if y == 0 {
                let s3 = 1.min(h - 1);
                let s4 = 2.min(h - 1);
                let base0 = 0usize;
                let base3 = (s3 % 6) * 3 * w;
                let base4 = (s4 % 6) * 3 * w;
                let (r0, rest0) = bloom_ring[base0..base0 + 3 * w].split_at(w);
                let (g0, b0) = rest0.split_at(w);
                let (r3, rest3) = bloom_ring[base3..base3 + 3 * w].split_at(w);
                let (g3, b3) = rest3.split_at(w);
                let (r4, rest4) = bloom_ring[base4..base4 + 3 * w].split_at(w);
                let (g4, b4) = rest4.split_at(w);
                for (((a, v0), v3), v4) in acc_r
                    .iter_mut()
                    .zip(r0.iter())
                    .zip(r3.iter())
                    .zip(r4.iter())
                {
                    *a = *v0 * 3.0 + *v3 + *v4;
                }
                for (((a, v0), v3), v4) in acc_g
                    .iter_mut()
                    .zip(g0.iter())
                    .zip(g3.iter())
                    .zip(g4.iter())
                {
                    *a = *v0 * 3.0 + *v3 + *v4;
                }
                for (((a, v0), v3), v4) in acc_b
                    .iter_mut()
                    .zip(b0.iter())
                    .zip(b3.iter())
                    .zip(b4.iter())
                {
                    *a = *v0 * 3.0 + *v3 + *v4;
                }
            } else {
                let new_row = (y + 2).min(h - 1);
                let old_row = y.saturating_sub(3);
                let new_base = (new_row % 6) * 3 * w;
                let old_base = (old_row % 6) * 3 * w;
                let (nr, restn) = bloom_ring[new_base..new_base + 3 * w].split_at(w);
                let (ng, nb) = restn.split_at(w);
                let (or, resto) = bloom_ring[old_base..old_base + 3 * w].split_at(w);
                let (og, ob) = resto.split_at(w);
                for ((a, n), o) in acc_r.iter_mut().zip(nr.iter()).zip(or.iter()) {
                    *a += *n - *o;
                }
                for ((a, n), o) in acc_g.iter_mut().zip(ng.iter()).zip(og.iter()) {
                    *a += *n - *o;
                }
                for ((a, n), o) in acc_b.iter_mut().zip(nb.iter()).zip(ob.iter()) {
                    *a += *n - *o;
                }
            }
            let dst_start = y * w;
            blend_bloom_acc(
                acc_r,
                acc_g,
                acc_b,
                w,
                &mut r[dst_start..dst_start + w],
                &mut g[dst_start..dst_start + w],
                &mut b[dst_start..dst_start + w],
                s.bloom,
            );
        }
    }

    let tone = match s.tone_mapping {
        crate::shader::ToneMapping::None => 0u8,
        crate::shader::ToneMapping::Reinhard => 1,
        crate::shader::ToneMapping::Filmic => 2,
        crate::shader::ToneMapping::Aces => 3,
    };
    let sat = s.saturation != 1.0 || s.contrast != 1.0;
    let gamma = s.gamma != 1.0;
    if s.exposure != 1.0 || tone != 0 || sat || gamma {
        let inv_gamma = if gamma { 1.0 / s.gamma } else { 1.0 };
        macro_rules! dispatch_booleans {
            ($tm:literal) => {
                match (sat, gamma) {
                    (false, false) => post_color_loop::<$tm, false, false>(
                        r,
                        g,
                        b,
                        s.exposure,
                        s.saturation,
                        s.contrast,
                        inv_gamma,
                    ),
                    (true, false) => post_color_loop::<$tm, true, false>(
                        r,
                        g,
                        b,
                        s.exposure,
                        s.saturation,
                        s.contrast,
                        inv_gamma,
                    ),
                    (false, true) => post_color_loop::<$tm, false, true>(
                        r,
                        g,
                        b,
                        s.exposure,
                        s.saturation,
                        s.contrast,
                        inv_gamma,
                    ),
                    (true, true) => post_color_loop::<$tm, true, true>(
                        r,
                        g,
                        b,
                        s.exposure,
                        s.saturation,
                        s.contrast,
                        inv_gamma,
                    ),
                }
            };
        }
        match tone {
            0 => dispatch_booleans!(0),
            1 => dispatch_booleans!(1),
            2 => dispatch_booleans!(2),
            _ => dispatch_booleans!(3),
        }
    }

    if s.vignette > 0.0 {
        compute_vignette_factors(depth, w, h, s.vignette, column_scratch);
    }
}

fn ensure_f32_len(buf: &mut Vec<f32>, len: usize) {
    if buf.len() < len {
        buf.resize(len, 0.0);
    } else if buf.len() > len {
        buf.truncate(len);
    }
}

#[doc(hidden)]
#[inline]
pub fn bloom_bright_row(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    out_r: &mut [f32],
    out_g: &mut [f32],
    out_b: &mut [f32],
) {
    for (((&cr, &cg), &cb), ((dr, dg), db)) in r
        .iter()
        .zip(g.iter())
        .zip(b.iter())
        .zip(out_r.iter_mut().zip(out_g.iter_mut()).zip(out_b.iter_mut()))
    {
        let luma = cr * 0.2126 + cg * 0.7152 + cb * 0.0722;
        let factor = ((luma - 0.65) / 0.35).clamp(0.0, 1.0);
        *dr = cr * factor;
        *dg = cg * factor;
        *db = cb * factor;
    }
}

#[doc(hidden)]
#[inline]
pub fn blur_h_row(row: &[f32], out: &mut [f32], w: usize) {
    if w >= 5 {
        for (x, slot) in out[..2].iter_mut().enumerate() {
            let mut sum = 0.0f32;
            for d in -2i32..=2 {
                let sx = (x as i32 + d).clamp(0, w as i32 - 1) as usize;
                sum += row[sx];
            }
            *slot = sum / 5.0;
        }
        for (window, dst) in row.windows(5).zip(out[2..w - 2].iter_mut()) {
            let mut sum = 0.0f32;
            sum += window[0];
            sum += window[1];
            sum += window[2];
            sum += window[3];
            sum += window[4];
            *dst = sum / 5.0;
        }
        for (offset, slot) in out[w - 2..w].iter_mut().enumerate() {
            let x = w - 2 + offset;
            let mut sum = 0.0f32;
            for d in -2i32..=2 {
                let sx = (x as i32 + d).clamp(0, w as i32 - 1) as usize;
                sum += row[sx];
            }
            *slot = sum / 5.0;
        }
    } else {
        for (x, slot) in out[..w].iter_mut().enumerate() {
            let mut sum = 0.0f32;
            for d in -2i32..=2 {
                let sx = (x as i32 + d).clamp(0, w as i32 - 1) as usize;
                sum += row[sx];
            }
            *slot = sum / 5.0;
        }
    }
}

#[doc(hidden)]
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn blend_bloom_acc(
    acc_r: &[f32],
    acc_g: &[f32],
    acc_b: &[f32],
    w: usize,
    dst_r: &mut [f32],
    dst_g: &mut [f32],
    dst_b: &mut [f32],
    bloom: f32,
) {
    let inv5 = 1.0 / 5.0;
    for (((&ar, &ag), &ab), ((dr, dg), db)) in acc_r[..w]
        .iter()
        .zip(acc_g[..w].iter())
        .zip(acc_b[..w].iter())
        .zip(
            dst_r[..w]
                .iter_mut()
                .zip(dst_g[..w].iter_mut())
                .zip(dst_b[..w].iter_mut()),
        )
    {
        *dr = (*dr + (ar * inv5) * bloom).clamp(0.0, 4.0);
        *dg = (*dg + (ag * inv5) * bloom).clamp(0.0, 4.0);
        *db = (*db + (ab * inv5) * bloom).clamp(0.0, 4.0);
    }
}

#[doc(hidden)]
#[inline]
pub fn blend_bloom_row(
    ring: &[f32],
    slots: [usize; 5],
    channel: usize,
    w: usize,
    dst_row: &mut [f32],
    bloom: f32,
) {
    let stride = 3 * w;
    let base0 = slots[0] * stride + channel * w;
    let base1 = slots[1] * stride + channel * w;
    let base2 = slots[2] * stride + channel * w;
    let base3 = slots[3] * stride + channel * w;
    let base4 = slots[4] * stride + channel * w;
    let row0 = &ring[base0..base0 + w];
    let row1 = &ring[base1..base1 + w];
    let row2 = &ring[base2..base2 + w];
    let row3 = &ring[base3..base3 + w];
    let row4 = &ring[base4..base4 + w];
    for (((((&a, &b), &c), &d), &e), out) in row0
        .iter()
        .zip(row1.iter())
        .zip(row2.iter())
        .zip(row3.iter())
        .zip(row4.iter())
        .zip(dst_row.iter_mut())
    {
        let mut sum = 0.0f32;
        sum += a;
        sum += b;
        sum += c;
        sum += d;
        sum += e;
        let blurred = sum / 5.0;
        *out = (*out + blurred * bloom).clamp(0.0, 4.0);
    }
}

#[doc(hidden)]
#[inline]
pub fn post_color_loop<const TM: u8, const SAT: bool, const GAMMA: bool>(
    r: &mut [f32],
    g: &mut [f32],
    b: &mut [f32],
    exposure: f32,
    saturation: f32,
    contrast: f32,
    inv_gamma: f32,
) {
    for ((cr, cg), cb) in r.iter_mut().zip(g.iter_mut()).zip(b.iter_mut()) {
        let mut vr = *cr * exposure;
        let mut vg = *cg * exposure;
        let mut vb = *cb * exposure;
        if TM != 0 {
            if TM == 3 {
                vr *= 0.6;
                vg *= 0.6;
                vb *= 0.6;
            }
            let map = |v: f32| -> f32 {
                if TM == 1 {
                    v / (1.0 + v)
                } else {
                    let x = v.max(0.0);
                    let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
                    mapped.clamp(0.0, 1.0)
                }
            };
            vr = map(vr);
            vg = map(vg);
            vb = map(vb);
        }
        if SAT {
            let l = vr * 0.2126 + vg * 0.7152 + vb * 0.0722;
            vr = (l + (vr - l) * saturation - 0.5) * contrast + 0.5;
            vg = (l + (vg - l) * saturation - 0.5) * contrast + 0.5;
            vb = (l + (vb - l) * saturation - 0.5) * contrast + 0.5;
        }
        if GAMMA {
            vr = fast_pow_unit(vr, inv_gamma);
            vg = fast_pow_unit(vg, inv_gamma);
            vb = fast_pow_unit(vb, inv_gamma);
        }
        *cr = vr;
        *cg = vg;
        *cb = vb;
    }
}

#[doc(hidden)]
#[inline]
pub fn scale_colors(colors: &mut [f32], exposure: f32) {
    for c in colors.iter_mut() {
        *c *= exposure;
    }
}

#[doc(hidden)]
#[inline]
pub fn apply_reinhard(colors: &mut [f32]) {
    for v in colors.iter_mut() {
        *v = *v / (1.0 + *v);
    }
}

#[doc(hidden)]
#[inline]
pub fn apply_filmic(colors: &mut [f32]) {
    for v in colors.iter_mut() {
        let x = (*v).max(0.0);
        let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
        *v = mapped.clamp(0.0, 1.0);
    }
}

#[doc(hidden)]
#[inline]
pub fn apply_aces(colors: &mut [f32]) {
    for v in colors.iter_mut() {
        let x = (*v).max(0.0) * 0.6;
        let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
        *v = mapped.clamp(0.0, 1.0);
    }
}

#[doc(hidden)]
#[inline]
pub fn compute_luma(r: &[f32], g: &[f32], b: &[f32], luma: &mut [f32]) {
    for (((&cr, &cg), &cb), l) in r.iter().zip(g.iter()).zip(b.iter()).zip(luma.iter_mut()) {
        *l = cr * 0.2126 + cg * 0.7152 + cb * 0.0722;
    }
}

#[doc(hidden)]
#[inline]
pub fn apply_saturation_contrast(colors: &mut [f32], luma: &[f32], saturation: f32, contrast: f32) {
    for (v, &l) in colors.iter_mut().zip(luma.iter()) {
        *v = (l + (*v - l) * saturation - 0.5) * contrast + 0.5;
    }
}

#[doc(hidden)]
#[inline]
pub fn apply_gamma(colors: &mut [f32], inv_gamma: f32) {
    for v in colors.iter_mut() {
        *v = fast_pow_unit(*v, inv_gamma);
    }
}

#[doc(hidden)]
#[inline]
pub fn compute_vignette_factors(
    factors: &mut [f32],
    w: usize,
    h: usize,
    vignette: f32,
    column_scratch: &mut Vec<f32>,
) {
    let cx = (w as f32 - 1.0) * 0.5;
    let cy = (h as f32 - 1.0) * 0.5;
    let max_dist = sqrt(cx * cx + cy * cy).max(1.0);
    let inv_max_dist2 = 1.0 / (max_dist * max_dist);
    ensure_f32_len(column_scratch, w);
    for (x, slot) in column_scratch.iter_mut().enumerate() {
        let dx = x as f32 - cx;
        *slot = dx * dx;
    }
    for y in 0..h {
        let dy = y as f32 - cy;
        let dy2 = dy * dy;
        let row = &mut factors[y * w..y * w + w];
        for (factor, &dx2) in row.iter_mut().zip(column_scratch.iter()) {
            let f = 1.0 - vignette * (dx2 + dy2) * inv_max_dist2;
            *factor = f.clamp(0.0, 1.0);
        }
    }
}

#[inline]
fn fast_quant_byte(v: f32) -> u8 {
    // Round-to-nearest via the 1.5 * 2^23 magic constant: the low mantissa
    // bits of the sum are the rounded integer. The tiny positive bias makes
    // exact half ties round up like `floor(v * 255 + 0.5)` and keeps every
    // operation auto-vectorizable.
    let u = v.clamp(0.0, 1.0) * 255.0 + 1.0e-4;
    ((u + 12_582_912.0).to_bits() & 0xff) as u8
}

#[doc(hidden)]
#[inline]
pub fn quantize_pack_rgba(r: &[f32], g: &[f32], b: &[f32], out: &mut [u8]) {
    for (((&cr, &cg), &cb), px) in r
        .iter()
        .zip(g.iter())
        .zip(b.iter())
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        let rq = fast_quant_byte(cr) as u32;
        let gq = fast_quant_byte(cg) as u32;
        let bq = fast_quant_byte(cb) as u32;
        #[cfg(target_endian = "little")]
        let word = rq | (gq << 8) | (bq << 16) | 0xff00_0000;
        #[cfg(target_endian = "big")]
        let word = u32::from_ne_bytes([rq as u8, gq as u8, bq as u8, 255]);
        px.copy_from_slice(&word.to_ne_bytes());
    }
}

#[doc(hidden)]
#[inline]
pub fn quantize_pack_rgba_vignette(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    factors: &[f32],
    out: &mut [u8],
) {
    for ((((&cr, &cg), &cb), &factor), px) in r
        .iter()
        .zip(g.iter())
        .zip(b.iter())
        .zip(factors.iter())
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        let rq = fast_quant_byte(cr * factor) as u32;
        let gq = fast_quant_byte(cg * factor) as u32;
        let bq = fast_quant_byte(cb * factor) as u32;
        #[cfg(target_endian = "little")]
        let word = rq | (gq << 8) | (bq << 16) | 0xff00_0000;
        #[cfg(target_endian = "big")]
        let word = u32::from_ne_bytes([rq as u8, gq as u8, bq as u8, 255]);
        px.copy_from_slice(&word.to_ne_bytes());
    }
}

#[doc(hidden)]
#[inline]
pub fn quantize_plane(src: &[f32], dst: &mut [u8]) {
    for (&s, d) in src.iter().zip(dst.iter_mut()) {
        *d = fast_quant_byte(s);
    }
}

#[doc(hidden)]
#[inline]
pub fn quantize_plane_vignette(src: &[f32], factors: &[f32], dst: &mut [u8]) {
    for ((&s, &factor), d) in src.iter().zip(factors.iter()).zip(dst.iter_mut()) {
        *d = fast_quant_byte(s * factor);
    }
}

#[doc(hidden)]
#[inline]
pub fn pack_rgba_from_planes(r: &[u8], g: &[u8], b: &[u8], out: &mut [u8]) {
    for (((&cr, &cg), &cb), px) in r
        .iter()
        .zip(g.iter())
        .zip(b.iter())
        .zip(out.as_chunks_mut::<4>().0.iter_mut())
    {
        *px = [cr, cg, cb, 255];
    }
}
