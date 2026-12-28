//! Scene textures, baked models and the software-projected world renderer.

use std::collections::{BTreeSet, HashMap, HashSet};

use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2};

use oxglt_blocks::piston::{is_moving_piston, moving::entity_at};
use oxglt_blocks::redstone::wire::{WireState, is_wire, wire_power};
use oxglt_blocks::tnt::PrimedTnt;
use oxglt_core::cluster::Cluster;
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::{
    blocks::{BlockKind, SECTIONS, is_opaque_cube},
    resource_pack::ResourcePack,
};

use super::{
    atlas::Atlas,
    math::{Camera, Vec3, direction_vec, nearest_direction, rotate_y},
    model::{
        LocalFace, PackBlockstates, StateModel, WIRE_COMPONENT_MODELS, bake_model,
        renderable_states, resolve_model,
    },
};

#[derive(Debug, Clone)]
pub struct BakedFace {
    pub corners: [Vec3; 4],
    pub uvs: [[f32; 2]; 4],
    pub normal: Vec3,
    pub tint_index: Option<u8>,
    pub shade: bool,
    pub cullface: Option<Direction>,
}

#[derive(Debug, Clone, Default)]
pub struct BakedModel {
    pub faces: Vec<BakedFace>,
}

/// Flat item textures used by hotbar / held-item icons (vanilla item sprites).
pub const ICON_TEXTURES: [&str; 3] = [
    "minecraft:item/redstone",
    "minecraft:item/repeater",
    "minecraft:item/comparator",
];

pub struct SceneTextures {
    pub atlas: Atlas,
    pub models: HashMap<String, BakedModel>,
    pub wire_models: Vec<BakedModel>,
    /// Optional per-power-level wire overlay models (e.g. signal strength
    /// numbers from Redstone Tweaks-style multipart blockstates).
    pub wire_power_models: Vec<BakedModel>,
    pub missing_models: Vec<String>,
    blockstates: PackBlockstates,
}

impl SceneTextures {
    pub fn build(ctx: &egui::Context, pack: Option<&ResourcePack>) -> Self {
        let blockstates = pack.map(PackBlockstates::load).unwrap_or_default();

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

        let mut local_models: HashMap<String, Vec<LocalFace>> = HashMap::new();
        let mut needed_textures = BTreeSet::new();
        let mut missing_models = Vec::new();

        for name in &needed_models {
            let Some(raw) = resolve_model(pack, name) else {
                missing_models.push(name.clone());
                continue;
            };
            let faces = bake_model(&raw);
            for face in &faces {
                needed_textures.insert(face.texture.clone());
            }
            local_models.insert(name.clone(), faces);
        }
        for sprite in ICON_TEXTURES {
            needed_textures.insert(sprite.to_string());
        }

        let atlas = Atlas::build(ctx, pack, &needed_textures);

        let mut models = HashMap::new();
        for (name, local_faces) in &local_models {
            models.insert(
                name.clone(),
                BakedModel {
                    faces: remap_faces(local_faces, &atlas),
                },
            );
        }

        let mut wire_models = Vec::with_capacity(81);
        let mut wire_power_models = Vec::with_capacity(16);
        if pack_wire {
            let build_wire = |variants: Vec<StateModel>| -> BakedModel {
                let mut faces = Vec::new();
                for variant in variants {
                    let Some(model) = models.get(&variant.model) else {
                        continue;
                    };
                    if variant.rotation == super::math::ModelRotation::NONE {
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
            atlas,
            models,
            wire_models,
            wire_power_models,
            missing_models,
            blockstates,
        }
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
}

fn remap_faces(local_faces: &[LocalFace], atlas: &Atlas) -> Vec<BakedFace> {
    let fallback = atlas.sprites.get("minecraft:block/missingno");
    let mut faces = Vec::with_capacity(local_faces.len());
    for face in local_faces {
        let Some(sprite) = atlas.sprites.get(&face.texture).or(fallback) else {
            continue;
        };
        let mut uvs = [[0.0f32; 2]; 4];
        for (i, uv) in face.uvs.iter().enumerate() {
            uvs[i] = [
                sprite.min.x + uv[0] * sprite.width(),
                sprite.min.y + uv[1] * sprite.height(),
            ];
        }
        faces.push(BakedFace {
            corners: face.corners,
            uvs,
            normal: face.normal,
            tint_index: face.tint_index,
            shade: face.shade,
            cullface: face.cullface,
        });
    }
    faces
}

/// Ternary wire connection shape code matching `WireState::encode`'s side
/// ordering: `(((north*3 + east)*3 + south)*3 + west)`.
pub fn wire_shape_code(wire: WireState) -> usize {
    let n = wire.north.index() as usize;
    let e = wire.east.index() as usize;
    let s = wire.south.index() as usize;
    let w = wire.west.index() as usize;
    ((n * 3 + e) * 3 + s) * 3 + w
}

fn rotate_face_y(face: &BakedFace, degrees: f32) -> BakedFace {
    let center = Vec3::new(0.5, 0.5, 0.5);
    let mut out = face.clone();
    for corner in &mut out.corners {
        *corner = rotate_y(*corner - center, degrees) + center;
    }
    out.normal = rotate_y(face.normal, degrees);
    out.cullface = None;
    out
}

fn rotate_face_rotation(face: &BakedFace, rotation: super::math::ModelRotation) -> BakedFace {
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
pub fn wire_power_color(power: u8) -> Color32 {
    let power = power.min(15);
    let f = power as f32 / 15.0;
    let g = if power == 0 { 0.3 } else { f * 0.6 + 0.4 };
    let h = (f * f * 0.7 - 0.5).clamp(0.0, 1.0);
    let i = (f * f * 0.6 - 0.7).clamp(0.0, 1.0);
    Color32::from_rgb(
        (g * 255.0).round() as u8,
        (h * 255.0).round() as u8,
        (i * 255.0).round() as u8,
    )
}

fn shade_for_normal(normal: Vec3) -> f32 {
    match nearest_direction(normal) {
        Direction::Up => 1.0,
        Direction::Down => 0.5,
        Direction::North | Direction::South => 0.8,
        Direction::East | Direction::West => 0.6,
    }
}

fn tint_for_state(state: BlockState, face: &BakedFace) -> Color32 {
    if face.tint_index.is_some() && is_wire(state) {
        wire_power_color(wire_power(state))
    } else {
        Color32::WHITE
    }
}

fn face_color(state: BlockState, face: &BakedFace, normal: Vec3) -> Color32 {
    let tint = tint_for_state(state, face);
    let shade = if face.shade {
        shade_for_normal(normal)
    } else {
        1.0
    };
    Color32::from_rgb(
        (tint.r() as f32 * shade).round().clamp(0.0, 255.0) as u8,
        (tint.g() as f32 * shade).round().clamp(0.0, 255.0) as u8,
        (tint.b() as f32 * shade).round().clamp(0.0, 255.0) as u8,
    )
}

/// A projected face ready to be sorted and drawn.
struct RawFace {
    corners: [Vec3; 4],
    uvs: [[f32; 2]; 4],
    color: Color32,
    depth: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DrawStats {
    pub blocks: usize,
    pub queued_faces: usize,
    pub drawn_faces: usize,
}

/// Draws the sky and the world into `rect` with the given camera.
pub fn draw_world(
    painter: &Painter,
    rect: Rect,
    textures: &SceneTextures,
    cluster: &Cluster<'static, SECTIONS>,
    tracked: &HashSet<BlockPos>,
    camera: Camera,
) -> DrawStats {
    draw_sky(painter, rect, camera);

    let mut queued: Vec<RawFace> = Vec::new();
    let mut stats = DrawStats::default();
    let forward = camera.forward();

    for &pos in tracked {
        let Some(state) = cluster.get_block_state(pos) else {
            continue;
        };
        if state == BlockState::AIR {
            continue;
        }
        stats.blocks += 1;
        let base = Vec3::new(pos.x() as f32, pos.y() as f32, pos.z() as f32);

        if is_wire(state) {
            let wire = WireState::decode(state);
            let code = wire_shape_code(wire);
            if let Some(model) = textures.wire_models.get(code) {
                for face in &model.faces {
                    queue_face(
                        &mut queued,
                        face,
                        state,
                        base,
                        Default::default(),
                        cluster,
                        pos,
                        camera,
                        forward,
                    );
                }
            }
            if let Some(model) = textures.wire_power_models.get(wire_power(state) as usize) {
                for face in &model.faces {
                    queue_face(
                        &mut queued,
                        face,
                        state,
                        base,
                        Default::default(),
                        cluster,
                        pos,
                        camera,
                        forward,
                    );
                }
            }
            continue;
        }

        // A moving-piston block entity carries the block state being moved and
        // which is rendered client-side in vanilla. Draw that state instead
        // of the technical moving-piston placeholder block.
        if is_moving_piston(state)
            && let Some(entity) = entity_at(cluster, pos)
            && entity.moved_state != BlockState::AIR
            && let Some(StateModel { model, rotation }) = textures.state_model(entity.moved_state)
        {
            for face in textures.model_faces(&model) {
                queue_face(
                    &mut queued,
                    face,
                    entity.moved_state,
                    base,
                    rotation,
                    cluster,
                    pos,
                    camera,
                    forward,
                );
            }
            continue;
        }

        let Some(StateModel { model, rotation }) = textures.state_model(state) else {
            continue;
        };
        for face in textures.model_faces(&model) {
            queue_face(
                &mut queued,
                face,
                state,
                base,
                rotation,
                cluster,
                pos,
                camera,
                forward,
            );
        }
    }

    // Entities render independently of the block grid. The provisional entity
    // set is just primed TNT, drawn with its TNT block model at vanilla's 0.98
    // entity size and without block-neighbor culling.
    for entity in cluster.entities() {
        let Some(tnt) = entity.as_any().downcast_ref::<PrimedTnt>() else {
            continue;
        };
        let state = tnt.get_block_state();
        let Some(StateModel { model, rotation }) = textures.state_model(state) else {
            continue;
        };
        let pos = tnt.pos();
        let bbox = tnt.bounding_box();
        let base = Vec3::new(bbox.min_x as f32, bbox.min_y as f32, bbox.min_z as f32);
        for face in textures.model_faces(&model) {
            queue_face_scaled(
                &mut queued,
                face,
                state,
                base,
                rotation,
                cluster,
                pos,
                camera,
                forward,
                1.0,
                false,
            );
        }
    }

    queued.sort_by(|a, b| {
        b.depth
            .partial_cmp(&a.depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let focal = (rect.height() * 0.5) / (camera.fov_y * 0.5).tan();
    let [atlas_w, atlas_h] = textures.atlas.handle.resolution();
    let atlas_size = [atlas_w.max(1) as f32, atlas_h.max(1) as f32];
    let mut mesh = Mesh::with_texture(textures.atlas.handle.id());
    mesh.reserve_triangles(queued.len() * 2);
    mesh.reserve_vertices(queued.len() * 4);

    for face in &queued {
        if add_projected_face(&mut mesh, rect, focal, camera, face, atlas_size) {
            stats.drawn_faces += 1;
        }
    }
    stats.queued_faces = queued.len();
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
    stats
}

#[allow(clippy::too_many_arguments)]
fn queue_face(
    queued: &mut Vec<RawFace>,
    face: &BakedFace,
    state: BlockState,
    base: Vec3,
    rotation: super::math::ModelRotation,
    cluster: &Cluster<'static, SECTIONS>,
    pos: BlockPos,
    camera: Camera,
    forward: Vec3,
) {
    queue_face_scaled(
        queued, face, state, base, rotation, cluster, pos, camera, forward, 1.0, true,
    );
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

#[allow(clippy::too_many_arguments)]
fn queue_face_scaled(
    queued: &mut Vec<RawFace>,
    face: &BakedFace,
    state: BlockState,
    base: Vec3,
    rotation: super::math::ModelRotation,
    cluster: &Cluster<'static, SECTIONS>,
    pos: BlockPos,
    camera: Camera,
    forward: Vec3,
    scale: f32,
    cull: bool,
) {
    let rot_normal = rotation.apply_dir(face.normal).normalized();
    let world_normal = nearest_direction(rot_normal);
    if cull {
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
            // Boundary fallback: any face lying on the outer block boundary is
            // hidden by an opaque neighbor even when a pack model omitted
            // cullface.
            if face_on_boundary(face, rotation, world_normal) {
                return;
            }
        }
    }

    let mut corners = [Vec3::ZERO; 4];
    let mut center = Vec3::ZERO;
    for (i, corner) in face.corners.iter().enumerate() {
        let p = base + scale_model_corner(rotation.apply_point(*corner), scale);
        corners[i] = p;
        center += p;
    }
    center = center * 0.25;

    let to_camera = camera.pos - center;
    if rot_normal.dot(to_camera) <= 0.0 {
        return;
    }
    let depth = (center - camera.pos).length_squared();
    let _ = forward;
    let color = face_color(state, face, rot_normal);
    queued.push(RawFace {
        corners,
        uvs: face.uvs,
        color,
        depth,
    });
}

fn face_on_boundary(
    face: &BakedFace,
    rotation: super::math::ModelRotation,
    normal: Direction,
) -> bool {
    let rotated: [Vec3; 4] = std::array::from_fn(|i| rotation.apply_point(face.corners[i]));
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

const NEAR_PLANE: f32 = 0.05;
/// Extra screen-space margin kept when clipping projected faces against the
/// viewport.
const SCREEN_CLIP_MARGIN: f32 = 4.0;
const MAX_CLIP_VERTS: usize = 16;
/// Maximum affine-interpolation error tolerated per screen triangle, measured
/// in atlas texels.
const MAX_UV_ERROR_TEXELS: f32 = 0.15;
/// Triangles smaller than this on screen are no longer subdivided.
const MIN_SUBDIV_EDGE_PX: f32 = 0.75;
const MAX_SUBDIV_DEPTH: u32 = 12;

#[derive(Clone, Copy)]
struct ClipVertex {
    view: Vec3,
    uv: [f32; 2],
    color: Color32,
}

/// A projected vertex carrying `1 / z` so midpoint subdivision can compute
/// perspective-correct UVs. egui only interpolates UVs linearly in screen
/// space, so faces are tessellated until that affine error is negligible.
#[derive(Clone, Copy)]
struct ScreenVertex {
    pos: Pos2,
    uv: [f32; 2],
    inv_z: f32,
    color: Color32,
}

fn clip_polygon<F: Fn(Vec3) -> f32>(
    poly: &mut [ClipVertex; MAX_CLIP_VERTS],
    len: &mut usize,
    scratch: &mut [ClipVertex; MAX_CLIP_VERTS],
    signed_distance: F,
) {
    if *len == 0 {
        return;
    }
    let n = *len;
    let mut out_len = 0usize;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let da = signed_distance(a.view);
        let db = signed_distance(b.view);
        let a_in = da >= 0.0;
        let b_in = db >= 0.0;
        if a_in && out_len < MAX_CLIP_VERTS {
            scratch[out_len] = a;
            out_len += 1;
        }
        if a_in != b_in {
            let t = da / (da - db);
            let view = a.view + (b.view - a.view) * t;
            let uv = [
                a.uv[0] + (b.uv[0] - a.uv[0]) * t,
                a.uv[1] + (b.uv[1] - a.uv[1]) * t,
            ];
            if out_len < MAX_CLIP_VERTS {
                scratch[out_len] = ClipVertex {
                    view,
                    uv,
                    color: a.color,
                };
                out_len += 1;
            }
        }
    }
    poly[..out_len].copy_from_slice(&scratch[..out_len]);
    *len = out_len;
}

fn add_projected_face(
    mesh: &mut Mesh,
    rect: Rect,
    focal: f32,
    camera: Camera,
    face: &RawFace,
    atlas_size: [f32; 2],
) -> bool {
    let mut poly = [ClipVertex {
        view: Vec3::ZERO,
        uv: [0.0, 0.0],
        color: face.color,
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

    clip_polygon(&mut poly, &mut len, &mut scratch, |view| {
        view.z - NEAR_PLANE
    });
    if len < 3 {
        return false;
    }

    // Clip to the viewport too, so off-screen parts of near faces do not get
    // tessellated and projected.
    let center = rect.center();
    let k_left = (rect.left() - SCREEN_CLIP_MARGIN - center.x) / focal;
    let k_right = (rect.right() + SCREEN_CLIP_MARGIN - center.x) / focal;
    let k_top = (rect.top() - SCREEN_CLIP_MARGIN - center.y) / focal;
    let k_bottom = (rect.bottom() + SCREEN_CLIP_MARGIN - center.y) / focal;
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| v.x - k_left * v.z);
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| k_right * v.z - v.x);
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| -v.y - k_top * v.z);
    clip_polygon(&mut poly, &mut len, &mut scratch, |v| v.y + k_bottom * v.z);
    if len < 3 {
        return false;
    }

    let mut screen = [ScreenVertex {
        pos: Pos2::ZERO,
        uv: [0.0, 0.0],
        inv_z: 0.0,
        color: face.color,
    }; MAX_CLIP_VERTS];
    for (i, vertex) in poly[..len].iter().enumerate() {
        let z = vertex.view.z.max(NEAR_PLANE);
        let inv_z = 1.0 / z;
        screen[i] = ScreenVertex {
            pos: pos2(
                center.x + vertex.view.x * inv_z * focal,
                center.y - vertex.view.y * inv_z * focal,
            ),
            uv: vertex.uv,
            inv_z,
            color: vertex.color,
        };
    }

    for i in 1..(len - 1) {
        emit_projected_triangle(mesh, [screen[0], screen[i], screen[i + 1]], atlas_size, 0);
    }
    true
}

fn emit_projected_triangle(
    mesh: &mut Mesh,
    tri: [ScreenVertex; 3],
    atlas_size: [f32; 2],
    depth: u32,
) {
    if depth < MAX_SUBDIV_DEPTH && triangle_needs_subdivision(&tri, atlas_size) {
        let edges = [(0usize, 1usize, 2usize), (1, 2, 0), (2, 0, 1)];
        let longest = edges
            .into_iter()
            .max_by(|a, b| {
                let la = (tri[a.0].pos - tri[a.1].pos).length_sq();
                let lb = (tri[b.0].pos - tri[b.1].pos).length_sq();
                la.partial_cmp(&lb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap();
        let (i, j, k) = longest;
        let mid = midpoint(&tri[i], &tri[j]);
        emit_projected_triangle(mesh, [tri[i], mid, tri[k]], atlas_size, depth + 1);
        emit_projected_triangle(mesh, [mid, tri[j], tri[k]], atlas_size, depth + 1);
        return;
    }

    let base = mesh.vertices.len() as u32;
    for vertex in tri {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: vertex.pos,
            uv: pos2(vertex.uv[0], vertex.uv[1]),
            color: vertex.color,
        });
    }
    mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
}

fn midpoint(a: &ScreenVertex, b: &ScreenVertex) -> ScreenVertex {
    let inv_z = (a.inv_z + b.inv_z) * 0.5;
    let uv = [
        (a.uv[0] * a.inv_z + b.uv[0] * b.inv_z) / (2.0 * inv_z),
        (a.uv[1] * a.inv_z + b.uv[1] * b.inv_z) / (2.0 * inv_z),
    ];
    ScreenVertex {
        pos: a.pos + (b.pos - a.pos) * 0.5,
        uv,
        inv_z,
        color: a.color,
    }
}

fn triangle_needs_subdivision(tri: &[ScreenVertex; 3], atlas_size: [f32; 2]) -> bool {
    let mut max_edge_sq = 0.0f32;
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        max_edge_sq = max_edge_sq.max((tri[a].pos - tri[b].pos).length_sq());
    }
    if max_edge_sq <= MIN_SUBDIV_EDGE_PX * MIN_SUBDIV_EDGE_PX {
        return false;
    }
    perspective_uv_error_texels(tri, atlas_size) > MAX_UV_ERROR_TEXELS
}

fn perspective_uv_error_texels(tri: &[ScreenVertex; 3], atlas_size: [f32; 2]) -> f32 {
    // Sample the centroid and edge midpoints. Vertices themselves have zero
    // error; the rational interpolation error peaks inside / on edges.
    const SAMPLES: [[f32; 3]; 4] = [
        [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0],
        [0.5, 0.5, 0.0],
        [0.5, 0.0, 0.5],
        [0.0, 0.5, 0.5],
    ];
    let mut max_err = 0.0f32;
    for weights in SAMPLES {
        let mut inv_z = 0.0f32;
        let mut correct = [0.0f32; 2];
        let mut linear = [0.0f32; 2];
        for i in 0..3 {
            let w = weights[i];
            inv_z += w * tri[i].inv_z;
            for c in 0..2 {
                correct[c] += w * tri[i].uv[c] * tri[i].inv_z;
                linear[c] += w * tri[i].uv[c];
            }
        }
        if inv_z <= 0.0 {
            continue;
        }
        let inv_z = 1.0 / inv_z;
        for c in 0..2 {
            let err = (correct[c] * inv_z - linear[c]).abs() * atlas_size[c];
            max_err = max_err.max(err);
        }
    }
    max_err
}

fn draw_sky(painter: &Painter, rect: Rect, camera: Camera) {
    let focal = (rect.height() * 0.5) / (camera.fov_y * 0.5).tan();
    let horizon = (rect.center().y + camera.pitch.tan() * focal)
        .clamp(rect.top() - rect.height(), rect.bottom() + rect.height());

    let zenith = Color32::from_rgb(70, 125, 235);
    let horizon_color = Color32::from_rgb(176, 205, 255);
    let void_bottom = Color32::from_rgb(32, 36, 46);

    let mut mesh = Mesh::default();
    let top = rect.top();
    let bottom = rect.bottom();
    // Upper sky band.
    if horizon > top {
        let h = horizon.min(bottom);
        add_vertical_gradient(&mut mesh, rect, top, h, zenith, horizon_color);
    }
    // Lower band (fog/void below the horizon).
    if horizon < bottom {
        let h = horizon.max(top);
        add_vertical_gradient(&mut mesh, rect, h, bottom, horizon_color, void_bottom);
    }
    if horizon <= top {
        add_vertical_gradient(&mut mesh, rect, top, bottom, horizon_color, void_bottom);
    }
    if horizon >= bottom {
        add_vertical_gradient(&mut mesh, rect, top, bottom, zenith, horizon_color);
    }
    painter.add(Shape::mesh(mesh));
}

fn add_vertical_gradient(
    mesh: &mut Mesh,
    rect: Rect,
    y_top: f32,
    y_bottom: f32,
    top_color: Color32,
    bottom_color: Color32,
) {
    if y_bottom <= y_top {
        return;
    }
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(pos2(rect.left(), y_top), top_color);
    mesh.colored_vertex(pos2(rect.right(), y_top), top_color);
    mesh.colored_vertex(pos2(rect.right(), y_bottom), bottom_color);
    mesh.colored_vertex(pos2(rect.left(), y_bottom), bottom_color);
    mesh.indices
        .extend_from_slice(&[idx, idx + 1, idx + 2, idx, idx + 2, idx + 3]);
}

// -- Item icons and held item ------------------------------------------------

/// Flat item sprite resource location for non-cube items, matching vanilla's
/// `item/generated` models.
fn item_sprite_key(kind: BlockKind) -> Option<&'static str> {
    match kind {
        BlockKind::Wire => Some("minecraft:item/redstone"),
        BlockKind::Torch | BlockKind::WallTorch => Some("minecraft:block/redstone_torch"),
        BlockKind::Repeater => Some("minecraft:item/repeater"),
        BlockKind::Comparator => Some("minecraft:item/comparator"),
        BlockKind::Stone
        | BlockKind::OakPlanks
        | BlockKind::Bricks
        | BlockKind::Observer
        | BlockKind::Piston
        | BlockKind::StickyPiston
        | BlockKind::Slime
        | BlockKind::Honey
        | BlockKind::Tnt => None,
    }
}

/// Draws an icon of the selected item inside `rect`.
pub fn paint_item_icon(painter: &Painter, rect: Rect, textures: &SceneTextures, kind: BlockKind) {
    if let Some(key) = item_sprite_key(kind)
        && let Some(sprite) = textures.atlas.sprites.get(key)
    {
        paint_sprite_quad(
            painter,
            rect,
            textures.atlas.handle.id(),
            *sprite,
            0.0,
            Color32::WHITE,
        );
        return;
    }
    let model_name = format!("block/{}", kind.icon_model());
    let faces: &[BakedFace] = if kind == BlockKind::Wire {
        textures
            .wire_models
            .first()
            .map(|m| m.faces.as_slice())
            .unwrap_or(&[])
    } else {
        textures.model_faces(&model_name)
    };
    let power = if kind == BlockKind::Wire { 15 } else { 0 };
    paint_iso_faces(
        painter,
        rect,
        textures.atlas.handle.id(),
        faces,
        power,
        Vec3::new(1.0, 1.0, 1.0),
    );
}

/// Draws the first-person held item in the bottom-right corner.
pub fn paint_held_item(
    painter: &Painter,
    rect: Rect,
    textures: &SceneTextures,
    kind: BlockKind,
    bob: f32,
) {
    if let Some(key) = item_sprite_key(kind)
        && let Some(sprite) = textures.atlas.sprites.get(key)
    {
        let rotated_rect = rect.shrink2(Vec2::new(rect.width() * 0.12, rect.height() * 0.08));
        paint_sprite_quad(
            painter,
            rotated_rect,
            textures.atlas.handle.id(),
            *sprite,
            -0.28 + bob * 0.02,
            Color32::WHITE,
        );
        return;
    }
    let model_name = format!("block/{}", kind.icon_model());
    let faces: &[BakedFace] = if kind == BlockKind::Wire {
        textures
            .wire_models
            .first()
            .map(|m| m.faces.as_slice())
            .unwrap_or(&[])
    } else {
        textures.model_faces(&model_name)
    };
    let power = if kind == BlockKind::Wire { 15 } else { 0 };
    let view_dir = Vec3::new(1.15, 0.85 + bob * 0.08, 0.7);
    paint_iso_faces(
        painter,
        rect,
        textures.atlas.handle.id(),
        faces,
        power,
        view_dir,
    );
}

/// Paints a single atlas sprite as a (optionally rotated) textured quad.
fn paint_sprite_quad(
    painter: &Painter,
    rect: Rect,
    texture_id: egui::TextureId,
    sprite: Rect,
    angle: f32,
    color: Color32,
) {
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let side = rect.width().min(rect.height());
    let center = rect.center();
    let half = side * 0.5;
    let (s, c) = angle.sin_cos();
    let rotate = |p: Vec2| Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c);
    let corners = [
        center + rotate(Vec2::new(-half, -half)),
        center + rotate(Vec2::new(half, -half)),
        center + rotate(Vec2::new(half, half)),
        center + rotate(Vec2::new(-half, half)),
    ];
    let uvs = [
        sprite.left_top(),
        sprite.right_top(),
        sprite.right_bottom(),
        sprite.left_bottom(),
    ];
    let mut mesh = Mesh::with_texture(texture_id);
    for (corner, uv) in corners.iter().zip(uvs.iter()) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *corner,
            uv: *uv,
            color,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

fn paint_iso_faces(
    painter: &Painter,
    rect: Rect,
    texture_id: egui::TextureId,
    faces: &[BakedFace],
    wire_power: u8,
    view_dir: Vec3,
) {
    if faces.is_empty() || rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let center = Vec3::new(0.5, 0.5, 0.5);
    let dir_to_cam = view_dir.normalized();
    let world_up = Vec3::UP;
    // A camera looking from `dir_to_cam` toward the origin.
    let forward = -dir_to_cam;
    let right = forward.cross(world_up).normalized();
    let up = right.cross(forward).normalized();

    struct IconFace {
        points: [Vec2; 4],
        uvs: [[f32; 2]; 4],
        color: Color32,
        depth: f32,
    }
    let mut visible: Vec<IconFace> = Vec::new();
    for face in faces {
        let normal = face.normal.normalized();
        if normal.dot(dir_to_cam) <= 0.001 {
            continue;
        }
        let mut points = [Vec2::ZERO; 4];
        let mut center_c = Vec3::ZERO;
        for i in 0..4 {
            let p = face.corners[i] - center;
            let x = p.dot(right);
            let y = p.dot(up);
            points[i] = Vec2::new(x, -y);
            center_c += p;
        }
        center_c = center_c * 0.25;
        let tint = if face.tint_index.is_some() {
            wire_power_color(wire_power)
        } else {
            Color32::WHITE
        };
        let shade = if face.shade {
            shade_for_normal(face.normal)
        } else {
            1.0
        };
        let color = Color32::from_rgb(
            (tint.r() as f32 * shade).round().clamp(0.0, 255.0) as u8,
            (tint.g() as f32 * shade).round().clamp(0.0, 255.0) as u8,
            (tint.b() as f32 * shade).round().clamp(0.0, 255.0) as u8,
        );
        visible.push(IconFace {
            points,
            uvs: face.uvs,
            color,
            depth: center_c.dot(dir_to_cam),
        });
    }
    if visible.is_empty() {
        return;
    }

    let mut radius_x = 0.0f32;
    let mut radius_y = 0.0f32;
    for f in &visible {
        for p in &f.points {
            radius_x = radius_x.max(p.x.abs());
            radius_y = radius_y.max(p.y.abs());
        }
    }
    if radius_x <= 1e-5 || radius_y <= 1e-5 {
        return;
    }
    let margin = 0.06f32;
    let avail = rect.shrink2(Vec2::new(rect.width() * margin, rect.height() * margin));
    let scale = (avail.width() / (radius_x * 2.0)).min(avail.height() / (radius_y * 2.0));
    let center_screen = rect.center();

    visible.sort_by(|a, b| {
        a.depth
            .partial_cmp(&b.depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut mesh = Mesh::with_texture(texture_id);
    for f in &visible {
        let base = mesh.vertices.len() as u32;
        for i in 0..4 {
            let screen = pos2(
                center_screen.x + f.points[i].x * scale,
                center_screen.y + f.points[i].y * scale,
            );
            mesh.vertices.push(egui::epaint::Vertex {
                pos: screen,
                uv: pos2(f.uvs[i][0], f.uvs[i][1]),
                color: f.color,
            });
        }
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    painter.add(Shape::mesh(mesh));
}

// -- Selection outline -------------------------------------------------------

/// Local-space selection box for a block state.
fn selection_box(state: BlockState) -> ([f32; 3], [f32; 3]) {
    use oxglt_blocks::redstone::{
        comparator::is_comparator,
        observer::is_observer,
        repeater::is_repeater,
        torch::is_torch,
        wall_torch::{is_wall_torch, wall_torch_facing},
    };
    if is_wire(state) {
        return ([0.0, 0.0, 0.0], [1.0, 0.0625, 1.0]);
    }
    if is_repeater(state) || is_comparator(state) {
        return ([0.0, 0.0, 0.0], [1.0, 0.125, 1.0]);
    }
    if is_torch(state) {
        return ([0.4375, 0.0, 0.4375], [0.5625, 0.625, 0.5625]);
    }
    if is_wall_torch(state) {
        let facing = wall_torch_facing(state);
        let (dx, dz) = (facing.normal().0 as f32, facing.normal().2 as f32);
        let cx = 0.5 - dx * 0.33;
        let cz = 0.5 - dz * 0.33;
        return (
            [
                (cx - 0.13).clamp(0.0, 0.74),
                0.15,
                (cz - 0.13).clamp(0.0, 0.74),
            ],
            [
                (cx + 0.13).clamp(0.26, 1.0),
                0.85,
                (cz + 0.13).clamp(0.26, 1.0),
            ],
        );
    }
    if is_observer(state) {
        return ([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    }
    ([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
}

/// Draws the classic black block-selection outline, hiding edges behind the
/// target cube and opaque neighbors (there is no depth buffer in egui meshes).
#[allow(clippy::too_many_arguments)]
pub fn draw_block_outline(
    painter: &Painter,
    rect: Rect,
    camera: Camera,
    cluster: &Cluster<'static, SECTIONS>,
    pos: BlockPos,
    state: BlockState,
    color: Color32,
    width: f32,
) {
    let (min_l, max_l) = selection_box(state);
    let eps = 0.0035;
    let x0 = pos.x() as f32 + min_l[0] - eps;
    let y0 = pos.y() as f32 + min_l[1] - eps;
    let z0 = pos.z() as f32 + min_l[2] - eps;
    let x1 = pos.x() as f32 + max_l[0] + eps;
    let y1 = pos.y() as f32 + max_l[1] + eps;
    let z1 = pos.z() as f32 + max_l[2] + eps;
    let corners = [
        Vec3::new(x0, y0, z0),
        Vec3::new(x1, y0, z0),
        Vec3::new(x1, y0, z1),
        Vec3::new(x0, y0, z1),
        Vec3::new(x0, y1, z0),
        Vec3::new(x1, y1, z0),
        Vec3::new(x1, y1, z1),
        Vec3::new(x0, y1, z1),
    ];
    let touches_boundary = [
        (min_l[1] <= 1e-4),       // down
        (max_l[1] >= 1.0 - 1e-4), // up
        (min_l[2] <= 1e-4),       // north
        (max_l[2] >= 1.0 - 1e-4), // south
        (min_l[0] <= 1e-4),       // west
        (max_l[0] >= 1.0 - 1e-4), // east
    ];
    let mut face_visible = [false; 6];
    for (idx, dir) in Direction::ALL.iter().enumerate() {
        let dir = *dir;
        let neighbor_pos = pos.relative(dir);
        let neighbor_state = cluster
            .get_block_state(neighbor_pos)
            .unwrap_or(BlockState::AIR);
        let occluded_by_neighbor = touches_boundary[idx] && is_opaque_cube(neighbor_state);
        if occluded_by_neighbor {
            continue;
        }
        // Face center in world space.
        let center_local = Vec3::new(
            (min_l[0] + max_l[0]) * 0.5,
            (min_l[1] + max_l[1]) * 0.5,
            (min_l[2] + max_l[2]) * 0.5,
        );
        let half = Vec3::new(
            (max_l[0] - min_l[0]) * 0.5,
            (max_l[1] - min_l[1]) * 0.5,
            (max_l[2] - min_l[2]) * 0.5,
        );
        let n = direction_vec(dir);
        let face_center_world = Vec3::new(pos.x() as f32, pos.y() as f32, pos.z() as f32)
            + center_local
            + Vec3::new(n.x * half.x, n.y * half.y, n.z * half.z);
        let front_facing = n.dot(camera.pos - face_center_world) > 0.0;
        face_visible[idx] = front_facing;
    }
    // Directions indices in Direction::ALL order: Down, Up, North, South, West, East.
    const DOWN: usize = 0;
    const UP: usize = 1;
    const NORTH: usize = 2;
    const SOUTH: usize = 3;
    const WEST: usize = 4;
    const EAST: usize = 5;
    let edges = [
        (0, 1, DOWN, NORTH),
        (1, 2, DOWN, EAST),
        (2, 3, DOWN, SOUTH),
        (3, 0, DOWN, WEST),
        (4, 5, UP, NORTH),
        (5, 6, UP, EAST),
        (6, 7, UP, SOUTH),
        (7, 4, UP, WEST),
        (0, 4, NORTH, WEST),
        (1, 5, NORTH, EAST),
        (2, 6, SOUTH, EAST),
        (3, 7, SOUTH, WEST),
    ];
    let focal = (rect.height() * 0.5) / (camera.fov_y * 0.5).tan();
    let center = rect.center();
    for (a, b, f1, f2) in edges {
        if !face_visible[f1] && !face_visible[f2] {
            continue;
        }
        let va = camera.to_view(corners[a]);
        let vb = camera.to_view(corners[b]);
        let Some((pa, pb)) = clip_segment_near(va, vb) else {
            continue;
        };
        let sa = pos2(
            center.x + pa.x / pa.z * focal,
            center.y - pa.y / pa.z * focal,
        );
        let sb = pos2(
            center.x + pb.x / pb.z * focal,
            center.y - pb.y / pb.z * focal,
        );
        painter.line_segment([sa, sb], egui::Stroke::new(width, color));
    }
}

fn clip_segment_near(a: Vec3, b: Vec3) -> Option<(Vec3, Vec3)> {
    let a_in = a.z >= NEAR_PLANE;
    let b_in = b.z >= NEAR_PLANE;
    match (a_in, b_in) {
        (false, false) => None,
        (true, true) => Some((a, b)),
        (true, false) => {
            let t = (NEAR_PLANE - a.z) / (b.z - a.z);
            Some((a, a + (b - a) * t))
        }
        (false, true) => {
            let t = (NEAR_PLANE - a.z) / (b.z - a.z);
            Some((a + (b - a) * t, b))
        }
    }
}

#[cfg(test)]
mod tests;
