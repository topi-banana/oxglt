//! `JigsawPlacement` and pool element placement geometry.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks::Rotation;
use crate::feature::region::{HeightmapType, Pos};
use crate::math::{Direction, LegacyRandom, WorldgenRandom};

use super::bbox::BBox;
use super::piece::{JigsawJunction, JigsawPiece, StructurePiece};
use super::pools::{PoolElement, Projection};
use super::registry::{PoolAliasBinding, StructureRegistry};
use super::template::{LiquidSettings, TemplateStore};
use super::world::{GenerationStub, StructureContext, StructureWorld};

pub(crate) fn create_pool_alias_lookup(
    aliases: &[PoolAliasBinding],
    pos: Pos,
    seed: i64,
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if aliases.is_empty() {
        return map;
    }
    let mut r = LegacyRandom::new(seed);
    let factory = r.fork_positional();
    let mut random = factory.at(pos.x, pos.y, pos.z);
    for alias in aliases {
        alias.resolve(&mut random, &mut map);
    }
    map
}

fn same_id(a: &str, b: &str) -> bool {
    a.strip_prefix("minecraft:").unwrap_or(a) == b.strip_prefix("minecraft:").unwrap_or(b)
}

fn jigsaw_front_facing(state: u16) -> Direction {
    let orientation = crate::blocks::property(state, "orientation").unwrap_or("north_up");
    let first = orientation.split('_').next().unwrap_or("north");
    Direction::from_name(first)
}

fn jigsaw_top_facing(state: u16) -> Direction {
    let orientation = crate::blocks::property(state, "orientation").unwrap_or("north_up");
    let mut it = orientation.split('_');
    let _ = it.next();
    Direction::from_name(it.next().unwrap_or("up"))
}

fn can_attach(
    source: &super::template::JigsawBlockInfo,
    target: &super::template::JigsawBlockInfo,
) -> bool {
    let source_dir = jigsaw_front_facing(source.state);
    let target_dir = jigsaw_front_facing(target.state);
    let source_top = jigsaw_top_facing(source.state);
    let target_top = jigsaw_top_facing(target.state);
    let rollable = source.joint == super::template::JointType::Rollable;
    source_dir == target_dir.opposite()
        && (rollable || source_top == target_top)
        && (target.name.is_none() || same_id(&source.target, target.name.as_deref().unwrap()))
}

#[derive(Clone, Copy, Debug)]
struct BoxF {
    min_x: f64,
    min_y: f64,
    min_z: f64,
    max_x: f64,
    max_y: f64,
    max_z: f64,
}

impl BoxF {
    fn from_bbox(bb: &BBox) -> Self {
        Self {
            min_x: bb.min_x as f64,
            min_y: bb.min_y as f64,
            min_z: bb.min_z as f64,
            max_x: (bb.max_x + 1) as f64,
            max_y: (bb.max_y + 1) as f64,
            max_z: (bb.max_z + 1) as f64,
        }
    }
    fn deflate(self, d: f64) -> Self {
        Self {
            min_x: self.min_x + d,
            min_y: self.min_y + d,
            min_z: self.min_z + d,
            max_x: self.max_x - d,
            max_y: self.max_y - d,
            max_z: self.max_z - d,
        }
    }
    fn is_empty(&self) -> bool {
        self.min_x >= self.max_x || self.min_y >= self.max_y || self.min_z >= self.max_z
    }
    fn intersection(&self, o: &BoxF) -> Option<BoxF> {
        let r = BoxF {
            min_x: self.min_x.max(o.min_x),
            min_y: self.min_y.max(o.min_y),
            min_z: self.min_z.max(o.min_z),
            max_x: self.max_x.min(o.max_x),
            max_y: self.max_y.min(o.max_y),
            max_z: self.max_z.min(o.max_z),
        };
        if r.is_empty() {
            None
        } else {
            Some(r)
        }
    }
}

fn subtract_box(b: BoxF, cut: BoxF) -> Vec<BoxF> {
    let Some(inter) = b.intersection(&cut) else {
        return vec![b];
    };
    let mut out = Vec::new();
    let mut push = |min_x: f64, min_y: f64, min_z: f64, max_x: f64, max_y: f64, max_z: f64| {
        let r = BoxF {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
        };
        if !r.is_empty() {
            out.push(r);
        }
    };
    // left/right along x
    push(b.min_x, b.min_y, b.min_z, inter.min_x, b.max_y, b.max_z);
    push(inter.max_x, b.min_y, b.min_z, b.max_x, b.max_y, b.max_z);
    // bottom/top along y in the x slab
    push(
        inter.min_x,
        b.min_y,
        b.min_z,
        inter.max_x,
        inter.min_y,
        b.max_z,
    );
    push(
        inter.min_x,
        inter.max_y,
        b.min_z,
        inter.max_x,
        b.max_y,
        b.max_z,
    );
    // front/back along z in the x/y slab
    push(
        inter.min_x,
        inter.min_y,
        b.min_z,
        inter.max_x,
        inter.max_y,
        inter.min_z,
    );
    push(
        inter.min_x,
        inter.min_y,
        inter.max_z,
        inter.max_x,
        inter.max_y,
        b.max_z,
    );
    out
}

#[derive(Clone)]
struct FreeShape {
    boxes: Vec<BoxF>,
}

impl FreeShape {
    fn single(b: BoxF) -> Self {
        Self { boxes: vec![b] }
    }

    fn box_minus(outer: BoxF, inner: BoxF) -> Self {
        Self {
            boxes: subtract_box(outer, inner),
        }
    }

    /// `Shapes.join(self, box, BooleanOp.ONLY_FIRST)` (subtract box).
    fn add_box(&mut self, b: BoxF) {
        if b.is_empty() {
            return;
        }
        let mut out = Vec::new();
        for &existing in &self.boxes {
            out.extend(subtract_box(existing, b));
        }
        self.boxes = out;
    }

    /// `Shapes.joinIsNotEmpty(self, target_deflated, BooleanOp.ONLY_SECOND)`.
    ///
    /// All shape boxes have integer coordinates and the deflated target box is
    /// shrunk by 0.25 on every side, so coverage is constant on each unit cell
    /// of the target's integer bounding box. Rasterize the union of free boxes
    /// into a compact y-bitset per (x,z) column.
    fn join_is_not_empty_only_second(&self, target: BoxF) -> bool {
        if target.is_empty() {
            return false;
        }
        let i0x = libm::floor(target.min_x) as i32;
        let i0y = libm::floor(target.min_y) as i32;
        let i0z = libm::floor(target.min_z) as i32;
        let i1x = libm::floor(target.max_x - 1e-9) as i32;
        let i1y = libm::floor(target.max_y - 1e-9) as i32;
        let i1z = libm::floor(target.max_z - 1e-9) as i32;
        let wx = (i1x - i0x + 1).max(0);
        let wy = (i1y - i0y + 1).max(0);
        let wz = (i1z - i0z + 1).max(0);
        if wx == 0 || wy == 0 || wz == 0 {
            return false;
        }
        let words_y = (wy as usize).div_ceil(64);
        let mut bits = vec![0u64; wx as usize * wz as usize * words_y];
        for fb in &self.boxes {
            let bx0 = (libm::floor(fb.min_x) as i32).max(i0x);
            let by0 = (libm::floor(fb.min_y) as i32).max(i0y);
            let bz0 = (libm::floor(fb.min_z) as i32).max(i0z);
            let bx1 = ((libm::ceil(fb.max_x) as i32) - 1).min(i1x);
            let by1 = ((libm::ceil(fb.max_y) as i32) - 1).min(i1y);
            let bz1 = ((libm::ceil(fb.max_z) as i32) - 1).min(i1z);
            if bx0 > bx1 || by0 > by1 || bz0 > bz1 {
                continue;
            }
            let y_lo = (by0 - i0y) as usize;
            let y_hi = (by1 - i0y) as usize;
            let w0 = y_lo / 64;
            let w1 = y_hi / 64;
            let lo_mask = u64::MAX << (y_lo % 64);
            let hi_mask = if y_hi % 64 == 63 {
                u64::MAX
            } else {
                (1u64 << ((y_hi % 64) + 1)) - 1
            };
            for x in bx0..=bx1 {
                let lx = (x - i0x) as usize;
                for z in bz0..=bz1 {
                    let lz = (z - i0z) as usize;
                    let base = (lz * wx as usize + lx) * words_y;
                    if w0 == w1 {
                        bits[base + w0] |= lo_mask & hi_mask;
                    } else {
                        bits[base + w0] |= lo_mask;
                        for w in (w0 + 1)..w1 {
                            bits[base + w] = u64::MAX;
                        }
                        bits[base + w1] |= hi_mask;
                    }
                }
            }
        }
        let last_bits = ((wy as usize - 1) % 64) + 1;
        let last_mask = if last_bits == 64 {
            u64::MAX
        } else {
            (1u64 << last_bits) - 1
        };
        let full_words = (wy as usize) / 64;
        for col in 0..(wx as usize * wz as usize) {
            let base = col * words_y;
            for w in 0..words_y {
                let need = if w + 1 == words_y {
                    last_mask
                } else {
                    u64::MAX
                };
                if bits[base + w] & need != need {
                    return true;
                }
            }
            let _ = full_words;
        }
        false
    }
}

struct PieceState {
    piece_idx: usize,
    free: Rc<RefCell<Option<FreeShape>>>,
    depth: i32,
}

struct SequencedPriorityQueue {
    queues: BTreeMap<i32, VecDeque<PieceState>>,
}

impl SequencedPriorityQueue {
    fn new() -> Self {
        Self {
            queues: BTreeMap::new(),
        }
    }
    fn add(&mut self, state: PieceState, priority: i32) {
        self.queues.entry(priority).or_default().push_back(state);
    }
    fn next(&mut self) -> Option<PieceState> {
        loop {
            let key = *self.queues.keys().next_back()?;
            if let Some(q) = self.queues.get_mut(&key) {
                if let Some(s) = q.pop_front() {
                    return Some(s);
                }
            }
            self.queues.remove(&key);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn add_pieces(
    context: &mut StructureContext,
    start_pool: &str,
    start_jigsaw: Option<&str>,
    max_depth: i32,
    position: Pos,
    do_expansion_hack: bool,
    project_start_to_heightmap: Option<HeightmapType>,
    max_horizontal: i32,
    max_vertical: i32,
    pool_alias_lookup: &BTreeMap<String, String>,
    dimension_padding: (i32, i32),
    liquid_settings: LiquidSettings,
) -> Option<GenerationStub> {
    let registry = context.registry;
    let templates = &registry.templates;
    let min_y = context.min_y();
    let max_y = context.max_y();

    let center_rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
    let start_pool_name = start_pool.strip_prefix("minecraft:").unwrap_or(start_pool);
    let mapped_start = pool_alias_lookup
        .get(start_pool_name)
        .map(|s| s.as_str())
        .unwrap_or(start_pool_name);
    let center_pool = registry.get_pool(mapped_start);
    let center_element = center_pool
        .get_random_template(&mut context.random, &registry.empty_element)
        .clone();
    if matches!(center_element.as_ref(), PoolElement::Empty { .. }) {
        return None;
    }

    let anchored_position = if let Some(target_jigsaw_id) = start_jigsaw {
        let jigsaws = center_element.get_shuffled_jigsaw_blocks(
            templates,
            position,
            center_rotation,
            &mut context.random,
        );
        let found = jigsaws.iter().find(|j| {
            j.name
                .as_deref()
                .map(|n| same_id(n, target_jigsaw_id))
                .unwrap_or(false)
        });
        {
            let j = found?;
            j.pos
        }
    } else {
        position
    };
    let local_anchor_position = anchored_position.offset(-position.x, -position.y, -position.z);
    let adjusted_position = position.offset(
        -local_anchor_position.x,
        -local_anchor_position.y,
        -local_anchor_position.z,
    );
    let center_bb =
        center_element.get_bounding_box(templates, adjusted_position, center_rotation)?;
    let mut center_piece = JigsawPiece {
        element: center_element.clone(),
        position: adjusted_position,
        ground_level_delta: 1,
        rotation: center_rotation,
        bbox: center_bb,
        junctions: Vec::new(),
        liquid_settings,
    };
    let box_bb = center_piece.bbox;
    let center_x = (box_bb.max_x + box_bb.min_x) / 2;
    let center_z = (box_bb.max_z + box_bb.min_z) / 2;
    let bottom_y = if let Some(hm) = project_start_to_heightmap {
        if !context.could_structure_exist_in_column(center_x, center_z, min_y, max_y) {
            return None;
        }
        position.y + context.first_free_height(center_x, center_z, hm)
    } else {
        adjusted_position.y
    };
    let old_abs_ground_y = box_bb.min_y + center_piece.ground_level_delta;
    center_piece.move_by(0, bottom_y - old_abs_ground_y, 0);
    let moved_bb = center_piece.bbox;
    if dimension_padding != (0, 0) {
        let min_with_pad = min_y + dimension_padding.0;
        let max_with_pad = max_y - dimension_padding.1;
        if moved_bb.min_y < min_with_pad || moved_bb.max_y > max_with_pad {
            return None;
        }
    }
    let center_y = bottom_y + local_anchor_position.y;
    let stub_pos = Pos::new(center_x, center_y, center_z);

    let mut pieces: Vec<JigsawPiece> = vec![center_piece];
    if max_depth > 0 {
        let aabb = BoxF {
            min_x: (center_x - max_horizontal) as f64,
            min_y: (center_y - max_vertical).max(min_y + dimension_padding.0) as f64,
            min_z: (center_z - max_horizontal) as f64,
            max_x: (center_x + max_horizontal + 1) as f64,
            max_y: (center_y + max_vertical + 1).min(max_y + 1 - dimension_padding.1) as f64,
            max_z: (center_z + max_horizontal + 1) as f64,
        };
        let free = FreeShape::box_minus(aabb, BoxF::from_bbox(&moved_bb));
        let context_free = Rc::new(RefCell::new(Some(free)));
        let mut placer = Placer::new(
            registry,
            templates,
            max_depth,
            do_expansion_hack,
            pool_alias_lookup,
            liquid_settings,
        );
        placer.try_placing_children(
            context.world,
            &mut context.random,
            &mut pieces,
            0,
            context_free,
            0,
            position,
        );
        while let Some(state) = placer.placing.next() {
            placer.try_placing_children(
                context.world,
                &mut context.random,
                &mut pieces,
                state.piece_idx,
                state.free,
                state.depth,
                position,
            );
        }
    }
    let out_pieces: Vec<StructurePiece> = pieces.into_iter().map(StructurePiece::Jigsaw).collect();
    Some(GenerationStub::new(stub_pos, out_pieces))
}

struct Placer<'a> {
    registry: &'a StructureRegistry,
    templates: &'a TemplateStore,
    max_depth: i32,
    do_expansion_hack: bool,
    pool_alias_lookup: &'a BTreeMap<String, String>,
    liquid_settings: LiquidSettings,
    placing: SequencedPriorityQueue,
}

impl<'a> Placer<'a> {
    fn new(
        registry: &'a StructureRegistry,
        templates: &'a TemplateStore,
        max_depth: i32,
        do_expansion_hack: bool,
        pool_alias_lookup: &'a BTreeMap<String, String>,
        liquid_settings: LiquidSettings,
    ) -> Self {
        Self {
            registry,
            templates,
            max_depth,
            do_expansion_hack,
            pool_alias_lookup,
            liquid_settings,
            placing: SequencedPriorityQueue::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn try_placing_children(
        &mut self,
        world: &mut dyn StructureWorld,
        random: &mut WorldgenRandom,
        pieces: &mut Vec<JigsawPiece>,
        source_idx: usize,
        context_free: Rc<RefCell<Option<FreeShape>>>,
        depth: i32,
        _start_position: Pos,
    ) {
        let source_element = pieces[source_idx].element.clone();
        let source_box_position = pieces[source_idx].position;
        let source_rotation = pieces[source_idx].rotation;
        let source_projection = source_element.projection();
        let source_rigid = source_projection == Projection::Rigid;
        let source_bb = pieces[source_idx].bbox;
        let source_box_y = source_bb.min_y;
        let source_ground_delta = pieces[source_idx].ground_level_delta;
        let source_liquid_settings = self.liquid_settings;

        let source_free: Rc<RefCell<Option<FreeShape>>> = Rc::new(RefCell::new(None));
        let shuffled = source_element.get_shuffled_jigsaw_blocks(
            self.templates,
            source_box_position,
            source_rotation,
            random,
        );
        'source_jigsaw_loop: for source_jigsaw in shuffled {
            let source_direction = jigsaw_front_facing(source_jigsaw.state);
            let source_jigsaw_pos = source_jigsaw.pos;
            let target_jigsaw_pos = source_jigsaw_pos.relative(source_direction);
            let source_jigsaw_local_y = source_jigsaw_pos.y - source_box_y;
            let mut source_jigsaw_base_height = i32::MIN;
            let pool_name_raw = source_jigsaw
                .pool
                .strip_prefix("minecraft:")
                .unwrap_or(&source_jigsaw.pool);
            let pool_name = self
                .pool_alias_lookup
                .get(pool_name_raw)
                .map(|s| s.as_str())
                .unwrap_or(pool_name_raw);
            let target_pool = self.registry.get_pool(pool_name);
            let fallback = self.registry.get_pool(&target_pool.fallback);
            let attach_inside_source = source_bb.is_inside_pos(target_jigsaw_pos);
            let children_free = if attach_inside_source {
                if source_free.borrow().is_none() {
                    *source_free.borrow_mut() =
                        Some(FreeShape::single(BoxF::from_bbox(&source_bb)));
                }
                source_free.clone()
            } else {
                context_free.clone()
            };
            let mut target_pieces: Vec<Rc<PoolElement>> = Vec::new();
            if depth != self.max_depth {
                target_pieces.extend(target_pool.get_shuffled_templates(random));
            }
            target_pieces.extend(fallback.get_shuffled_templates(random));
            let placement_priority = source_jigsaw.placement_priority;
            for target_element in target_pieces {
                if matches!(target_element.as_ref(), PoolElement::Empty { .. }) {
                    break;
                }
                let mut rotations = Rotation::VALUES.to_vec();
                crate::feature::tree::shuffle(&mut rotations, random);
                for target_rotation in rotations {
                    let target_jigsaws = target_element.get_shuffled_jigsaw_blocks(
                        self.templates,
                        Pos::new(0, 0, 0),
                        target_rotation,
                        random,
                    );
                    let hack_box = match target_element.get_bounding_box(
                        self.templates,
                        Pos::new(0, 0, 0),
                        target_rotation,
                    ) {
                        Some(b) => b,
                        None => continue,
                    };
                    let expand_to = if self.do_expansion_hack && hack_box.y_span() <= 16 {
                        let mut max_child = 0;
                        for tj in &target_jigsaws {
                            let front = jigsaw_front_facing(tj.state);
                            let check_pos = tj.pos.relative(front);
                            if !hack_box.is_inside_pos(check_pos) {
                                continue;
                            }
                            let child_pool_name_raw =
                                tj.pool.strip_prefix("minecraft:").unwrap_or(&tj.pool);
                            let child_pool_name = self
                                .pool_alias_lookup
                                .get(child_pool_name_raw)
                                .map(|s| s.as_str())
                                .unwrap_or(child_pool_name_raw);
                            let child_pool = self.registry.get_pool(child_pool_name);
                            let child_fallback = self.registry.get_pool(&child_pool.fallback);
                            let child_pool_size = child_pool.get_max_size(self.templates);
                            let child_fallback_size = child_fallback.get_max_size(self.templates);
                            max_child = max_child.max(child_pool_size.max(child_fallback_size));
                        }
                        max_child
                    } else {
                        0
                    };
                    for target_jigsaw in target_jigsaws {
                        if !can_attach(&source_jigsaw, &target_jigsaw) {
                            continue;
                        }
                        let target_jigsaw_local_pos = target_jigsaw.pos;
                        let raw_target_box_pos = target_jigsaw_pos.offset(
                            -target_jigsaw_local_pos.x,
                            -target_jigsaw_local_pos.y,
                            -target_jigsaw_local_pos.z,
                        );
                        let raw_target_bb = match target_element.get_bounding_box(
                            self.templates,
                            raw_target_box_pos,
                            target_rotation,
                        ) {
                            Some(b) => b,
                            None => continue,
                        };
                        let raw_target_y = raw_target_bb.min_y;
                        let target_projection = target_element.projection();
                        let target_rigid = target_projection == Projection::Rigid;
                        let target_jigsaw_local_y = target_jigsaw_local_pos.y;
                        let delta_y = source_jigsaw_local_y - target_jigsaw_local_y
                            + source_direction.step_y();
                        let target_box_y = if source_rigid && target_rigid {
                            source_box_y + delta_y
                        } else {
                            if source_jigsaw_base_height == i32::MIN {
                                source_jigsaw_base_height = world.first_free_height(
                                    source_jigsaw_pos.x,
                                    source_jigsaw_pos.z,
                                    HeightmapType::WorldSurfaceWg,
                                );
                            }
                            source_jigsaw_base_height - target_jigsaw_local_y
                        };
                        let y_offset = target_box_y - raw_target_y;
                        let mut target_bb = raw_target_bb.moved(0, y_offset, 0);
                        let target_box_position = raw_target_box_pos.offset(0, y_offset, 0);
                        if expand_to > 0 {
                            let new_size = (expand_to + 1).max(target_bb.max_y - target_bb.min_y);
                            target_bb.encapsulate_pos(Pos::new(
                                target_bb.min_x,
                                target_bb.min_y + new_size,
                                target_bb.min_z,
                            ));
                        }
                        let blocked = {
                            let mut free = children_free.borrow_mut();
                            let shape = free.as_mut().unwrap();
                            shape.join_is_not_empty_only_second(
                                BoxF::from_bbox(&target_bb).deflate(0.25),
                            )
                        };
                        if !blocked {
                            let target_ground_level_delta = if target_rigid {
                                source_ground_delta - delta_y
                            } else {
                                1
                            };
                            {
                                let mut free = children_free.borrow_mut();
                                let shape = free.as_mut().unwrap();
                                shape.add_box(BoxF::from_bbox(&target_bb));
                            }
                            let mut target_piece = JigsawPiece {
                                element: target_element.clone(),
                                position: target_box_position,
                                ground_level_delta: target_ground_level_delta,
                                rotation: target_rotation,
                                bbox: target_bb,
                                junctions: Vec::new(),
                                liquid_settings: source_liquid_settings,
                            };
                            let junction_y = if source_rigid {
                                source_box_y + source_jigsaw_local_y
                            } else if target_rigid {
                                target_box_y + target_jigsaw_local_y
                            } else {
                                if source_jigsaw_base_height == i32::MIN {
                                    source_jigsaw_base_height = world.first_free_height(
                                        source_jigsaw_pos.x,
                                        source_jigsaw_pos.z,
                                        HeightmapType::WorldSurfaceWg,
                                    );
                                }
                                source_jigsaw_base_height + delta_y / 2
                            };
                            pieces[source_idx].junctions.push(JigsawJunction {
                                source_x: target_jigsaw_pos.x,
                                source_ground_y: junction_y - source_jigsaw_local_y
                                    + source_ground_delta,
                                source_z: target_jigsaw_pos.z,
                                delta_y,
                                dest_projection: target_projection,
                            });
                            target_piece.junctions.push(JigsawJunction {
                                source_x: source_jigsaw_pos.x,
                                source_ground_y: junction_y - target_jigsaw_local_y
                                    + target_ground_level_delta,
                                source_z: source_jigsaw_pos.z,
                                delta_y: -delta_y,
                                dest_projection: source_projection,
                            });
                            let target_idx = pieces.len();
                            pieces.push(target_piece);
                            if depth < self.max_depth {
                                self.placing.add(
                                    PieceState {
                                        piece_idx: target_idx,
                                        free: children_free.clone(),
                                        depth: depth + 1,
                                    },
                                    placement_priority,
                                );
                            }
                            continue 'source_jigsaw_loop;
                        }
                    }
                }
            }
        }
    }
}
