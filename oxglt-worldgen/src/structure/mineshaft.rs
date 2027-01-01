//! Mineshaft structure generation and pieces (vanilla 26.4.1).

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks;
use crate::feature::region::{FeatureRegion, HeightmapType, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;
use super::piece::StructurePiece;
use super::piece_base::{is_shape_check_block, PieceBase};
use super::world::{GenerationStub, StructureContext};

macro_rules! gen_add {
    ($start:expr, $builder:expr, $random:expr, $fx:expr, $fy:expr, $fz:expr, $dir:expr, $depth:expr $(,)?) => {{
        let fx = $fx;
        let fy = $fy;
        let fz = $fz;
        let dir = $dir;
        generate_and_add_piece($start, $builder, $random, fx, fy, fz, dir, $depth)
    }};
}

fn cave_air() -> u16 {
    blocks::default_state("cave_air")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MineshaftType {
    Normal,
    Mesa,
}

impl MineshaftType {
    fn wood_name(self) -> &'static str {
        match self {
            MineshaftType::Normal => "oak_log",
            MineshaftType::Mesa => "dark_oak_log",
        }
    }
    fn planks_name(self) -> &'static str {
        match self {
            MineshaftType::Normal => "oak_planks",
            MineshaftType::Mesa => "dark_oak_planks",
        }
    }
    fn fence_name(self) -> &'static str {
        match self {
            MineshaftType::Normal => "oak_fence",
            MineshaftType::Mesa => "dark_oak_fence",
        }
    }
    fn wood(self) -> u16 {
        blocks::default_state(self.wood_name())
    }
    fn planks(self) -> u16 {
        blocks::default_state(self.planks_name())
    }
    fn fence(self) -> u16 {
        blocks::default_state(self.fence_name())
    }
}

pub struct RoomData {
    child_entrance_boxes: Vec<BBox>,
}

pub struct CorridorData {
    has_rails: bool,
    spider_corridor: bool,
    has_placed_spider: bool,
    num_sections: i32,
}

pub struct CrossingData {
    direction: Option<Direction>,
    is_two_floored: bool,
}

pub enum MineshaftKind {
    Room(RoomData),
    Corridor(CorridorData),
    Crossing(CrossingData),
    Stairs,
}

pub struct MineshaftPiece {
    base: PieceBase,
    gen_depth: i32,
    shaft_type: MineshaftType,
    kind: MineshaftKind,
}

impl MineshaftPiece {
    pub(crate) fn reset_post_process_state(&mut self) {
        if let MineshaftKind::Corridor(c) = &mut self.kind {
            c.has_placed_spider = false;
        }
    }

    pub(crate) fn bbox(&self) -> BBox {
        self.base.bbox
    }

    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.base.move_by(dx, dy, dz);
        if let MineshaftKind::Room(r) = &mut self.kind {
            for bb in &mut r.child_entrance_boxes {
                *bb = bb.moved(dx, dy, dz);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

fn pieces_bbox(pieces: &[StructurePiece]) -> BBox {
    let mut iter = pieces.iter();
    let first = iter.next().expect("pieces");
    let mut bb = first.bbox();
    for p in iter {
        bb.encapsulate(&p.bbox());
    }
    bb
}

fn offset_pieces(pieces: &mut [StructurePiece], dy: i32) {
    for p in pieces {
        p.move_by(0, dy, 0);
    }
}

fn find_collision_piece(pieces: &[StructurePiece], bb: &BBox) -> bool {
    pieces.iter().any(|p| p.bbox().intersects(bb))
}

fn new_room(
    gen_depth: i32,
    random: &mut dyn RandomSource,
    west: i32,
    north: i32,
    ty: MineshaftType,
) -> MineshaftPiece {
    let max_x = west + 7 + random.next_int_bound(6);
    let max_y = 54 + random.next_int_bound(6);
    let max_z = north + 7 + random.next_int_bound(6);
    let bbox = BBox::new(west, 50, north, max_x, max_y, max_z);
    MineshaftPiece {
        base: PieceBase::new(bbox, None),
        gen_depth,
        shaft_type: ty,
        kind: MineshaftKind::Room(RoomData {
            child_entrance_boxes: Vec::new(),
        }),
    }
}

fn new_corridor(
    gen_depth: i32,
    random: &mut dyn RandomSource,
    bbox: BBox,
    dir: Direction,
    ty: MineshaftType,
) -> MineshaftPiece {
    let has_rails = random.next_int_bound(3) == 0;
    let spider_corridor = if !has_rails {
        random.next_int_bound(23) == 0
    } else {
        false
    };
    let num_sections = if dir.axis() == crate::math::Axis::Z {
        (bbox.max_z - bbox.min_z + 1) / 5
    } else {
        (bbox.max_x - bbox.min_x + 1) / 5
    };
    MineshaftPiece {
        base: PieceBase::new(bbox, Some(dir)),
        gen_depth,
        shaft_type: ty,
        kind: MineshaftKind::Corridor(CorridorData {
            has_rails,
            spider_corridor,
            has_placed_spider: false,
            num_sections,
        }),
    }
}

fn find_corridor_size(
    builder: &[StructurePiece],
    random: &mut dyn RandomSource,
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
) -> Option<BBox> {
    let mut corridor_length = random.next_int_bound(3) + 2;
    while corridor_length > 0 {
        let block_length = corridor_length * 5;
        let mut bb = match dir {
            Direction::South => BBox::new(0, 0, 0, 2, 2, block_length - 1),
            Direction::West => BBox::new(-(block_length - 1), 0, 0, 0, 2, 2),
            Direction::East => BBox::new(0, 0, 0, block_length - 1, 2, 2),
            _ => BBox::new(0, 0, -(block_length - 1), 2, 2, 0),
        };
        bb = bb.moved(foot_x, foot_y, foot_z);
        if !find_collision_piece(builder, &bb) {
            return Some(bb);
        }
        corridor_length -= 1;
    }
    None
}

fn new_crossing(
    gen_depth: i32,
    bbox: BBox,
    dir: Option<Direction>,
    ty: MineshaftType,
) -> MineshaftPiece {
    let is_two_floored = bbox.max_y - bbox.min_y + 1 > 3;
    MineshaftPiece {
        base: PieceBase::new(bbox, None),
        gen_depth,
        shaft_type: ty,
        kind: MineshaftKind::Crossing(CrossingData {
            direction: dir,
            is_two_floored,
        }),
    }
}

fn find_crossing(
    builder: &[StructurePiece],
    random: &mut dyn RandomSource,
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
) -> Option<BBox> {
    let y1 = if random.next_int_bound(4) == 0 { 6 } else { 2 };
    let mut bb = match dir {
        Direction::South => BBox::new(-1, 0, 0, 3, y1, 4),
        Direction::West => BBox::new(-4, 0, -1, 0, y1, 3),
        Direction::East => BBox::new(0, 0, -1, 4, y1, 3),
        _ => BBox::new(-1, 0, -4, 3, y1, 0),
    };
    bb = bb.moved(foot_x, foot_y, foot_z);
    if find_collision_piece(builder, &bb) {
        None
    } else {
        Some(bb)
    }
}

fn new_stairs(gen_depth: i32, bbox: BBox, dir: Direction, ty: MineshaftType) -> MineshaftPiece {
    MineshaftPiece {
        base: PieceBase::new(bbox, Some(dir)),
        gen_depth,
        shaft_type: ty,
        kind: MineshaftKind::Stairs,
    }
}

fn find_stairs(
    builder: &[StructurePiece],
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
) -> Option<BBox> {
    let mut bb = match dir {
        Direction::South => BBox::new(0, -5, 0, 2, 2, 8),
        Direction::West => BBox::new(-8, -5, 0, 0, 2, 2),
        Direction::East => BBox::new(0, -5, 0, 8, 2, 2),
        _ => BBox::new(0, -5, -8, 2, 2, 0),
    };
    bb = bb.moved(foot_x, foot_y, foot_z);
    if find_collision_piece(builder, &bb) {
        None
    } else {
        Some(bb)
    }
}

#[allow(clippy::too_many_arguments)]
fn create_random_shaft_piece(
    builder: &[StructurePiece],
    random: &mut dyn RandomSource,
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
    gen_depth: i32,
    ty: MineshaftType,
) -> Option<MineshaftPiece> {
    let sel = random.next_int_bound(100);
    if sel >= 80 {
        let bb = find_crossing(builder, random, foot_x, foot_y, foot_z, dir)?;
        Some(new_crossing(gen_depth, bb, Some(dir), ty))
    } else if sel >= 70 {
        let bb = find_stairs(builder, foot_x, foot_y, foot_z, dir)?;
        Some(new_stairs(gen_depth, bb, dir, ty))
    } else {
        let bb = find_corridor_size(builder, random, foot_x, foot_y, foot_z, dir)?;
        Some(new_corridor(gen_depth, random, bb, dir, ty))
    }
}

#[allow(clippy::too_many_arguments)]
fn generate_and_add_piece(
    start_piece: &StructurePiece,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
    depth: i32,
) -> Option<Rc<RefCell<MineshaftPiece>>> {
    if depth > 8 {
        return None;
    }
    let (start_min_x, start_min_z, ty) = match start_piece {
        StructurePiece::Mineshaft(rc) => {
            let p = rc.borrow();
            (p.base.bbox.min_x, p.base.bbox.min_z, p.shaft_type)
        }
        _ => return None,
    };
    if (foot_x - start_min_x).abs() > 80 || (foot_z - start_min_z).abs() > 80 {
        return None;
    }
    let piece =
        create_random_shaft_piece(builder, random, foot_x, foot_y, foot_z, dir, depth + 1, ty)?;
    let rc = Rc::new(RefCell::new(piece));
    builder.push(StructurePiece::Mineshaft(rc.clone()));
    add_children(&rc, start_piece, builder, random);
    Some(rc)
}

fn add_children(
    piece_rc: &Rc<RefCell<MineshaftPiece>>,
    start_piece: &StructurePiece,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
) {
    let (kind_is, depth, base, crossing_dir, crossing_two) = {
        let p = piece_rc.borrow();
        match &p.kind {
            MineshaftKind::Room(_) => (0, p.gen_depth, p.base, None, false),
            MineshaftKind::Corridor(_) => (1, p.gen_depth, p.base, None, false),
            MineshaftKind::Crossing(c) => (2, p.gen_depth, p.base, c.direction, c.is_two_floored),
            MineshaftKind::Stairs => (3, p.gen_depth, p.base, None, false),
        }
    };
    match kind_is {
        0 => room_add_children(piece_rc, start_piece, builder, random, depth, base),
        1 => corridor_add_children(piece_rc, start_piece, builder, random, depth, base),
        2 => crossing_add_children_data(
            start_piece,
            builder,
            random,
            depth,
            base,
            crossing_dir,
            crossing_two,
        ),
        _ => stairs_add_children(start_piece, builder, random, depth, base),
    }
}

fn room_add_children(
    piece_rc: &Rc<RefCell<MineshaftPiece>>,
    start_piece: &StructurePiece,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    depth: i32,
    bb: PieceBase,
) {
    let x_span = bb.bbox.max_x - bb.bbox.min_x + 1;
    let y_span = bb.bbox.max_y - bb.bbox.min_y + 1;
    let z_span = bb.bbox.max_z - bb.bbox.min_z + 1;
    let mut height_space = y_span - 3 - 1;
    if height_space <= 0 {
        height_space = 1;
    }

    let mut pos = 0;
    while pos < x_span {
        pos += random.next_int_bound(x_span);
        if pos + 3 > x_span {
            break;
        }
        let child = gen_add!(
            start_piece,
            builder,
            random,
            bb.bbox.min_x + pos,
            bb.bbox.min_y + random.next_int_bound(height_space) + 1,
            bb.bbox.min_z - 1,
            Direction::North,
            depth,
        );
        if let Some(child) = child {
            let child_bb = child.borrow().base.bbox;
            piece_rc.borrow_mut().room_push_entrance(BBox::new(
                child_bb.min_x,
                child_bb.min_y,
                bb.bbox.min_z,
                child_bb.max_x,
                child_bb.max_y,
                bb.bbox.min_z + 1,
            ));
        }
        pos += 4;
    }

    pos = 0;
    while pos < x_span {
        pos += random.next_int_bound(x_span);
        if pos + 3 > x_span {
            break;
        }
        let child = gen_add!(
            start_piece,
            builder,
            random,
            bb.bbox.min_x + pos,
            bb.bbox.min_y + random.next_int_bound(height_space) + 1,
            bb.bbox.max_z + 1,
            Direction::South,
            depth,
        );
        if let Some(child) = child {
            let child_bb = child.borrow().base.bbox;
            piece_rc.borrow_mut().room_push_entrance(BBox::new(
                child_bb.min_x,
                child_bb.min_y,
                bb.bbox.max_z - 1,
                child_bb.max_x,
                child_bb.max_y,
                bb.bbox.max_z,
            ));
        }
        pos += 4;
    }

    pos = 0;
    while pos < z_span {
        pos += random.next_int_bound(z_span);
        if pos + 3 > z_span {
            break;
        }
        let child = gen_add!(
            start_piece,
            builder,
            random,
            bb.bbox.min_x - 1,
            bb.bbox.min_y + random.next_int_bound(height_space) + 1,
            bb.bbox.min_z + pos,
            Direction::West,
            depth,
        );
        if let Some(child) = child {
            let child_bb = child.borrow().base.bbox;
            piece_rc.borrow_mut().room_push_entrance(BBox::new(
                bb.bbox.min_x,
                child_bb.min_y,
                child_bb.min_z,
                bb.bbox.min_x + 1,
                child_bb.max_y,
                child_bb.max_z,
            ));
        }
        pos += 4;
    }

    pos = 0;
    while pos < z_span {
        pos += random.next_int_bound(z_span);
        if pos + 3 > z_span {
            break;
        }
        let child = gen_add!(
            start_piece,
            builder,
            random,
            bb.bbox.max_x + 1,
            bb.bbox.min_y + random.next_int_bound(height_space) + 1,
            bb.bbox.min_z + pos,
            Direction::East,
            depth,
        );
        if let Some(child) = child {
            let child_bb = child.borrow().base.bbox;
            piece_rc.borrow_mut().room_push_entrance(BBox::new(
                bb.bbox.max_x - 1,
                child_bb.min_y,
                child_bb.min_z,
                bb.bbox.max_x,
                child_bb.max_y,
                child_bb.max_z,
            ));
        }
        pos += 4;
    }
}

impl MineshaftPiece {
    fn room_push_entrance(&mut self, bb: BBox) {
        if let MineshaftKind::Room(r) = &mut self.kind {
            r.child_entrance_boxes.push(bb);
        }
    }
}

fn corridor_add_children(
    _piece_rc: &Rc<RefCell<MineshaftPiece>>,
    start_piece: &StructurePiece,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    depth: i32,
    base: PieceBase,
) {
    let end_selection = random.next_int_bound(4);
    let orientation = base.orientation.unwrap_or(Direction::North);
    let b = base.bbox;
    match orientation {
        Direction::North => {
            if end_selection <= 1 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.min_x,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.min_z - 1,
                    orientation,
                    depth
                );
            } else if end_selection == 2 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.min_x - 1,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.min_z,
                    Direction::West,
                    depth
                );
            } else {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.max_x + 1,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.min_z,
                    Direction::East,
                    depth
                );
            }
        }
        Direction::South => {
            if end_selection <= 1 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.min_x,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.max_z + 1,
                    orientation,
                    depth
                );
            } else if end_selection == 2 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.min_x - 1,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.max_z - 3,
                    Direction::West,
                    depth
                );
            } else {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.max_x + 1,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.max_z - 3,
                    Direction::East,
                    depth
                );
            }
        }
        Direction::West => {
            if end_selection <= 1 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.min_x - 1,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.min_z,
                    orientation,
                    depth
                );
            } else if end_selection == 2 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.min_x,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.min_z - 1,
                    Direction::North,
                    depth
                );
            } else {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.min_x,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.max_z + 1,
                    Direction::South,
                    depth
                );
            }
        }
        Direction::East => {
            if end_selection <= 1 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.max_x + 1,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.min_z,
                    orientation,
                    depth
                );
            } else if end_selection == 2 {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.max_x - 3,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.min_z - 1,
                    Direction::North,
                    depth
                );
            } else {
                gen_add!(
                    start_piece,
                    builder,
                    random,
                    b.max_x - 3,
                    b.min_y - 1 + random.next_int_bound(3),
                    b.max_z + 1,
                    Direction::South,
                    depth
                );
            }
        }
        _ => {}
    }

    if depth < 8 {
        if orientation != Direction::North && orientation != Direction::South {
            let mut x = b.min_x + 3;
            while x + 3 <= b.max_x {
                let sel = random.next_int_bound(5);
                if sel == 0 {
                    gen_add!(
                        start_piece,
                        builder,
                        random,
                        x,
                        b.min_y,
                        b.min_z - 1,
                        Direction::North,
                        depth + 1
                    );
                } else if sel == 1 {
                    gen_add!(
                        start_piece,
                        builder,
                        random,
                        x,
                        b.min_y,
                        b.max_z + 1,
                        Direction::South,
                        depth + 1
                    );
                }
                x += 5;
            }
        } else {
            let mut z = b.min_z + 3;
            while z + 3 <= b.max_z {
                let sel = random.next_int_bound(5);
                if sel == 0 {
                    gen_add!(
                        start_piece,
                        builder,
                        random,
                        b.min_x - 1,
                        b.min_y,
                        z,
                        Direction::West,
                        depth + 1
                    );
                } else if sel == 1 {
                    gen_add!(
                        start_piece,
                        builder,
                        random,
                        b.max_x + 1,
                        b.min_y,
                        z,
                        Direction::East,
                        depth + 1
                    );
                }
                z += 5;
            }
        }
    }
}

fn crossing_add_children_data(
    start_piece: &StructurePiece,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    depth: i32,
    base: PieceBase,
    direction: Option<Direction>,
    is_two_floored: bool,
) {
    let b = base.bbox;
    match direction.unwrap_or(Direction::North) {
        Direction::North => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y,
                b.min_z - 1,
                Direction::North,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x - 1,
                b.min_y,
                b.min_z + 1,
                Direction::West,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.max_x + 1,
                b.min_y,
                b.min_z + 1,
                Direction::East,
                depth
            );
        }
        Direction::South => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y,
                b.max_z + 1,
                Direction::South,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x - 1,
                b.min_y,
                b.min_z + 1,
                Direction::West,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.max_x + 1,
                b.min_y,
                b.min_z + 1,
                Direction::East,
                depth
            );
        }
        Direction::West => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y,
                b.min_z - 1,
                Direction::North,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y,
                b.max_z + 1,
                Direction::South,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x - 1,
                b.min_y,
                b.min_z + 1,
                Direction::West,
                depth
            );
        }
        Direction::East => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y,
                b.min_z - 1,
                Direction::North,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y,
                b.max_z + 1,
                Direction::South,
                depth
            );
            gen_add!(
                start_piece,
                builder,
                random,
                b.max_x + 1,
                b.min_y,
                b.min_z + 1,
                Direction::East,
                depth
            );
        }
        _ => {}
    }
    if is_two_floored {
        if random.next_bool() {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y + 3 + 1,
                b.min_z - 1,
                Direction::North,
                depth
            );
        }
        if random.next_bool() {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x - 1,
                b.min_y + 3 + 1,
                b.min_z + 1,
                Direction::West,
                depth
            );
        }
        if random.next_bool() {
            gen_add!(
                start_piece,
                builder,
                random,
                b.max_x + 1,
                b.min_y + 3 + 1,
                b.min_z + 1,
                Direction::East,
                depth
            );
        }
        if random.next_bool() {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x + 1,
                b.min_y + 3 + 1,
                b.max_z + 1,
                Direction::South,
                depth
            );
        }
    }
}

fn stairs_add_children(
    start_piece: &StructurePiece,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    depth: i32,
    base: PieceBase,
) {
    let orientation = base.orientation.unwrap_or(Direction::North);
    let b = base.bbox;
    match orientation {
        Direction::North => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x,
                b.min_y,
                b.min_z - 1,
                Direction::North,
                depth
            );
        }
        Direction::South => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x,
                b.min_y,
                b.max_z + 1,
                Direction::South,
                depth
            );
        }
        Direction::West => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.min_x - 1,
                b.min_y,
                b.min_z,
                Direction::West,
                depth
            );
        }
        Direction::East => {
            gen_add!(
                start_piece,
                builder,
                random,
                b.max_x + 1,
                b.min_y,
                b.min_z,
                Direction::East,
                depth
            );
        }
        _ => {}
    }
}

fn move_below_sea_level(
    pieces: &mut [StructurePiece],
    sea_level: i32,
    min_y: i32,
    random: &mut dyn RandomSource,
    offset: i32,
) -> i32 {
    let max_y = sea_level - offset;
    let bb = pieces_bbox(pieces);
    let mut y1_pos = bb.max_y - bb.min_y + 1 + min_y + 1;
    if y1_pos < max_y {
        y1_pos += random.next_int_bound(max_y - y1_pos);
    }
    let dy = y1_pos - bb.max_y;
    offset_pieces(pieces, dy);
    dy
}

pub(crate) fn find_mineshaft(context: &mut StructureContext, mesa: bool) -> Option<GenerationStub> {
    context.random.next_double();
    let ty = if mesa {
        MineshaftType::Mesa
    } else {
        MineshaftType::Normal
    };
    let chunk_min_x = context.chunk_x * 16;
    let chunk_min_z = context.chunk_z * 16;
    let start_pos = Pos::new(context.chunk_x * 16 + 8, 50, chunk_min_z);
    let mut pieces: Vec<StructurePiece> = Vec::new();
    let room = new_room(0, &mut context.random, chunk_min_x + 2, chunk_min_z + 2, ty);
    let room_rc = Rc::new(RefCell::new(room));
    let start_piece = StructurePiece::Mineshaft(room_rc.clone());
    pieces.push(start_piece.clone());
    let room_base = room_rc.borrow().base;
    room_add_children(
        &room_rc,
        &start_piece,
        &mut pieces,
        &mut context.random,
        0,
        room_base,
    );
    let sea = context.sea_level();
    let dy = if mesa {
        let center = pieces_bbox(&pieces).center();
        let surface = context.first_free_height(center.x, center.z, HeightmapType::WorldSurfaceWg);
        let target = if surface <= sea {
            sea
        } else {
            sea + context.random.next_int_bound(surface - sea + 1)
        };
        let dy = target - center.y;
        offset_pieces(&mut pieces, dy);
        dy
    } else {
        let min_y = context.generator_min_y();
        move_below_sea_level(&mut pieces, sea, min_y, &mut context.random, 10)
    };
    Some(GenerationStub::new(start_pos.offset(0, dy, 0), pieces))
}

// ---------------------------------------------------------------------------
// Placement helpers
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn ms_place<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    state: u16,
    x: i32,
    y: i32,
    z: i32,
    chunk_bb: &BBox,
) {
    let pos = base.world_pos(x, y, z);
    if !chunk_bb.is_inside_pos(pos) {
        return;
    }
    let existing = region.get_block(pos.x, pos.y, pos.z);
    let name = blocks::block_name(existing);
    if name == ty.planks_name()
        || name == ty.wood_name()
        || name == ty.fence_name()
        || name == "iron_chain"
    {
        return;
    }
    let st = blocks::transform_state(state, base.mirror, base.rotation);
    region.set_block_with_flags(pos.x, pos.y, pos.z, st, 2);
    if is_shape_check_block(st) {
        region.mark_pos(pos);
    }
}

fn ms_get<const N: usize>(
    base: &PieceBase,
    region: &FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    chunk_bb: &BBox,
) -> u16 {
    base.get_block(region, x, y, z, chunk_bb)
}

#[allow(clippy::too_many_arguments)]
fn ms_generate_box<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
    edge: u16,
    fill: u16,
    skip_air: bool,
) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in z0..=z1 {
                if !skip_air || !blocks::is_air(ms_get(base, region, x, y, z, chunk_bb)) {
                    if y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1 {
                        ms_place(base, ty, region, fill, x, y, z, chunk_bb);
                    } else {
                        ms_place(base, ty, region, edge, x, y, z, chunk_bb);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ms_generate_maybe_box<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    random: &mut dyn RandomSource,
    probability: f32,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
    edge: u16,
    fill: u16,
    skip_air: bool,
    has_to_be_inside: bool,
) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in z0..=z1 {
                if random.next_float().partial_cmp(&probability)
                    != Some(core::cmp::Ordering::Greater)
                    && (!skip_air || !blocks::is_air(ms_get(base, region, x, y, z, chunk_bb)))
                    && (!has_to_be_inside || base.is_interior(region, x, y, z, chunk_bb))
                {
                    if y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1 {
                        ms_place(base, ty, region, fill, x, y, z, chunk_bb);
                    } else {
                        ms_place(base, ty, region, edge, x, y, z, chunk_bb);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ms_maybe_generate_block<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    random: &mut dyn RandomSource,
    probability: f32,
    x: i32,
    y: i32,
    z: i32,
    state: u16,
) {
    if random.next_float() < probability {
        ms_place(base, ty, region, state, x, y, z, chunk_bb);
    }
}

#[allow(clippy::too_many_arguments)]
fn ms_generate_upper_half_sphere<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
    fill: u16,
    skip_air: bool,
) {
    let diag_x = (x1 - x0 + 1) as f32;
    let diag_y = (y1 - y0 + 1) as f32;
    let diag_z = (z1 - z0 + 1) as f32;
    let cx = x0 as f32 + diag_x / 2.0;
    let cz = z0 as f32 + diag_z / 2.0;
    for y in y0..=y1 {
        let ny = (y - y0) as f32 / diag_y;
        for x in x0..=x1 {
            let nx = (x as f32 - cx) / (diag_x * 0.5);
            for z in z0..=z1 {
                let nz = (z as f32 - cz) / (diag_z * 0.5);
                if !skip_air || !blocks::is_air(ms_get(base, region, x, y, z, chunk_bb)) {
                    let dist = nx * nx + ny * ny + nz * nz;
                    if dist <= 1.05 {
                        ms_place(base, ty, region, fill, x, y, z, chunk_bb);
                    }
                }
            }
        }
    }
}

fn is_replaceable_by_structures(state: u16) -> bool {
    if blocks::is_air(state) || blocks::is_liquid(state) {
        return true;
    }
    matches!(
        blocks::block_name(state),
        "glow_lichen" | "seagrass" | "tall_seagrass"
    )
}

fn is_falling_block(state: u16) -> bool {
    let name = blocks::block_name(state);
    if name.ends_with("_concrete_powder") {
        return true;
    }
    matches!(
        name,
        "anvil" | "chipped_anvil" | "damaged_anvil" | "dragon_egg" | "gravel" | "red_sand" | "sand"
    )
}

fn can_place_column_on_top_of<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    state: u16,
) -> bool {
    let _ = (region, pos);
    blocks::is_face_sturdy(state, Direction::Up)
}

fn can_hang_chain_below<const N: usize>(region: &FeatureRegion<N>, pos: Pos, state: u16) -> bool {
    let _ = (region, pos);
    !blocks::is_in_tag(state, "unstable_bottom_center")
        && blocks::can_support_center(state, Direction::Down)
        && !is_falling_block(state)
}

fn fill_column_between<const N: usize>(
    region: &mut FeatureRegion<N>,
    state: u16,
    x: i32,
    z: i32,
    bottom_inclusive: i32,
    top_exclusive: i32,
) {
    for y in bottom_inclusive..top_exclusive {
        region.set_block_with_flags(x, y, z, state, 2);
    }
}

#[allow(clippy::too_many_arguments)]
fn ms_fill_pillar_down_or_chain_up<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    pillar_state: u16,
    x: i32,
    y: i32,
    z: i32,
) {
    let mut pos = base.world_pos(x, y, z);
    if !chunk_bb.is_inside_pos(pos) {
        return;
    }
    let world_y = pos.y;
    let mut distance = 1;
    let mut check_below = true;
    let mut check_above = true;
    while check_below || check_above {
        if check_below {
            pos.y = world_y - distance;
            let below_state = region.get_block(pos.x, pos.y, pos.z);
            let empty_below = is_replaceable_by_structures(below_state)
                && blocks::block_name(below_state) != "lava";
            if !empty_below && can_place_column_on_top_of(region, pos, below_state) {
                fill_column_between(
                    region,
                    pillar_state,
                    pos.x,
                    pos.z,
                    world_y - distance + 1,
                    world_y,
                );
                return;
            }
            check_below = distance <= 20 && empty_below && pos.y > region.min_y + 1;
        }
        if check_above {
            pos.y = world_y + distance;
            let above_state = region.get_block(pos.x, pos.y, pos.z);
            let empty_above = is_replaceable_by_structures(above_state);
            if !empty_above && can_hang_chain_below(region, pos, above_state) {
                region.set_block_with_flags(pos.x, world_y + 1, pos.z, ty.fence(), 2);
                fill_column_between(
                    region,
                    blocks::default_state("iron_chain"),
                    pos.x,
                    pos.z,
                    world_y + 2,
                    world_y + distance,
                );
                return;
            }
            check_above = distance <= 50 && empty_above && pos.y < region.min_y + region.height - 1;
        }
        distance += 1;
    }
}

fn ms_is_supporting_box<const N: usize>(
    base: &PieceBase,
    region: &FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    x1: i32,
    y1: i32,
    z0: i32,
) -> bool {
    for x in x0..=x1 {
        if blocks::is_air(ms_get(base, region, x, y1 + 1, z0, chunk_bb)) {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn ms_place_support<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    y0: i32,
    z: i32,
    y1: i32,
    x1: i32,
    random: &mut dyn RandomSource,
) {
    if !ms_is_supporting_box(base, region, chunk_bb, x0, x1, y1, z) {
        return;
    }
    let planks = ty.planks();
    let fence = ty.fence();
    let fence_west = blocks::with_property(fence, "west", "true");
    let fence_east = blocks::with_property(fence, "east", "true");
    let cave = cave_air();
    ms_generate_box(
        base,
        ty,
        region,
        chunk_bb,
        x0,
        y0,
        z,
        x0,
        y1 - 1,
        z,
        fence_west,
        cave,
        false,
    );
    ms_generate_box(
        base,
        ty,
        region,
        chunk_bb,
        x1,
        y0,
        z,
        x1,
        y1 - 1,
        z,
        fence_east,
        cave,
        false,
    );
    if random.next_int_bound(4) == 0 {
        ms_generate_box(
            base, ty, region, chunk_bb, x0, y1, z, x0, y1, z, planks, cave, false,
        );
        ms_generate_box(
            base, ty, region, chunk_bb, x1, y1, z, x1, y1, z, planks, cave, false,
        );
    } else {
        ms_generate_box(
            base, ty, region, chunk_bb, x0, y1, z, x1, y1, z, planks, cave, false,
        );
        ms_maybe_generate_block(
            base,
            ty,
            region,
            chunk_bb,
            random,
            0.05,
            x0 + 1,
            y1,
            z - 1,
            blocks::with_property(blocks::default_state("wall_torch"), "facing", "south"),
        );
        ms_maybe_generate_block(
            base,
            ty,
            region,
            chunk_bb,
            random,
            0.05,
            x0 + 1,
            y1,
            z + 1,
            blocks::with_property(blocks::default_state("wall_torch"), "facing", "north"),
        );
    }
}

fn ms_has_sturdy_neighbours<const N: usize>(
    base: &PieceBase,
    region: &FeatureRegion<N>,
    chunk_bb: &BBox,
    x: i32,
    y: i32,
    z: i32,
    count: i32,
) -> bool {
    let world = base.world_pos(x, y, z);
    let mut sturdy = 0;
    for d in Direction::VALUES {
        let wx = world.x + d.step_x();
        let wy = world.y + d.step_y();
        let wz = world.z + d.step_z();
        if chunk_bb.is_inside(wx, wy, wz) {
            let ns = region.get_block(wx, wy, wz);
            if blocks::is_face_sturdy(ns, d.opposite()) {
                sturdy += 1;
                if sturdy >= count {
                    return true;
                }
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn ms_maybe_place_cobweb<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    random: &mut dyn RandomSource,
    probability: f32,
    x: i32,
    y: i32,
    z: i32,
) {
    if base.is_interior(region, x, y, z, chunk_bb)
        && random.next_float() < probability
        && ms_has_sturdy_neighbours(base, region, chunk_bb, x, y, z, 2)
    {
        ms_place(
            base,
            ty,
            region,
            blocks::default_state("cobweb"),
            x,
            y,
            z,
            chunk_bb,
        );
    }
}

fn ms_is_in_invalid_location<const N: usize>(
    piece: &MineshaftPiece,
    region: &FeatureRegion<N>,
    chunk_bb: &BBox,
) -> bool {
    let bb = piece.base.bbox;
    let x0 = (bb.min_x - 1).max(chunk_bb.min_x);
    let y0 = (bb.min_y - 1).max(chunk_bb.min_y);
    let z0 = (bb.min_z - 1).max(chunk_bb.min_z);
    let x1 = (bb.max_x + 1).min(chunk_bb.max_x);
    let y1 = (bb.max_y + 1).min(chunk_bb.max_y);
    let z1 = (bb.max_z + 1).min(chunk_bb.max_z);
    let cx = (x0 + x1) / 2;
    let cy = (y0 + y1) / 2;
    let cz = (z0 + z1) / 2;
    let biome = region.get_biome(cx, cy, cz);
    if crate::generated::structure_data::biome_tag_values("mineshaft_blocking")
        .map(|v| v.contains(&biome))
        .unwrap_or(false)
    {
        return true;
    }
    for x in x0..=x1 {
        for z in z0..=z1 {
            if blocks::is_liquid(region.get_block(x, y0, z)) {
                return true;
            }
            if blocks::is_liquid(region.get_block(x, y1, z)) {
                return true;
            }
        }
    }
    for x in x0..=x1 {
        for y in y0..=y1 {
            if blocks::is_liquid(region.get_block(x, y, z0)) {
                return true;
            }
            if blocks::is_liquid(region.get_block(x, y, z1)) {
                return true;
            }
        }
    }
    for z in z0..=z1 {
        for y in y0..=y1 {
            if blocks::is_liquid(region.get_block(x0, y, z)) {
                return true;
            }
            if blocks::is_liquid(region.get_block(x1, y, z)) {
                return true;
            }
        }
    }
    false
}

fn ms_set_planks_block<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    planks: u16,
    x: i32,
    y: i32,
    z: i32,
) {
    if base.is_interior(region, x, y, z, chunk_bb) {
        let pos = base.world_pos(x, y, z);
        let existing = region.get_block(pos.x, pos.y, pos.z);
        if !blocks::is_face_sturdy(existing, Direction::Up) {
            region.set_block_with_flags(pos.x, pos.y, pos.z, planks, 2);
        }
    }
}

// ---------------------------------------------------------------------------
// Post-processing
// ---------------------------------------------------------------------------

fn post_process_room<const N: usize>(
    p: &MineshaftPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    if ms_is_in_invalid_location(p, region, chunk_bb) {
        return;
    }
    let base = p.base;
    let ty = p.shaft_type;
    let b = base.bbox;
    let cave = cave_air();
    ms_generate_box(
        &base,
        ty,
        region,
        chunk_bb,
        b.min_x,
        b.min_y + 1,
        b.min_z,
        b.max_x,
        (b.min_y + 3).min(b.max_y),
        b.max_z,
        cave,
        cave,
        false,
    );
    if let MineshaftKind::Room(r) = &p.kind {
        for entrance in &r.child_entrance_boxes {
            ms_generate_box(
                &base,
                ty,
                region,
                chunk_bb,
                entrance.min_x,
                entrance.max_y - 2,
                entrance.min_z,
                entrance.max_x,
                entrance.max_y,
                entrance.max_z,
                cave,
                cave,
                false,
            );
        }
    }
    ms_generate_upper_half_sphere(
        &base,
        ty,
        region,
        chunk_bb,
        b.min_x,
        b.min_y + 4,
        b.min_z,
        b.max_x,
        b.max_y,
        b.max_z,
        cave,
        false,
    );
}

fn post_process_crossing<const N: usize>(
    p: &MineshaftPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    if ms_is_in_invalid_location(p, region, chunk_bb) {
        return;
    }
    let base = p.base;
    let ty = p.shaft_type;
    let b = base.bbox;
    let cave = cave_air();
    let planks = ty.planks();
    let (is_two_floored,) = match &p.kind {
        MineshaftKind::Crossing(c) => (c.is_two_floored,),
        _ => (false,),
    };
    if is_two_floored {
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            b.min_x + 1,
            b.min_y,
            b.min_z,
            b.max_x - 1,
            b.min_y + 3 - 1,
            b.max_z,
            cave,
            cave,
            false,
        );
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            b.min_x,
            b.min_y,
            b.min_z + 1,
            b.max_x,
            b.min_y + 3 - 1,
            b.max_z - 1,
            cave,
            cave,
            false,
        );
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            b.min_x + 1,
            b.max_y - 2,
            b.min_z,
            b.max_x - 1,
            b.max_y,
            b.max_z,
            cave,
            cave,
            false,
        );
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            b.min_x,
            b.max_y - 2,
            b.min_z + 1,
            b.max_x,
            b.max_y,
            b.max_z - 1,
            cave,
            cave,
            false,
        );
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            b.min_x + 1,
            b.min_y + 3,
            b.min_z + 1,
            b.max_x - 1,
            b.min_y + 3,
            b.max_z - 1,
            cave,
            cave,
            false,
        );
    } else {
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            b.min_x + 1,
            b.min_y,
            b.min_z,
            b.max_x - 1,
            b.max_y,
            b.max_z,
            cave,
            cave,
            false,
        );
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            b.min_x,
            b.min_y,
            b.min_z + 1,
            b.max_x,
            b.max_y,
            b.max_z - 1,
            cave,
            cave,
            false,
        );
    }
    let mut place_pillar = |x: i32, y0: i32, z: i32, y1: i32| {
        if !blocks::is_air(ms_get(&base, region, x, y1 + 1, z, chunk_bb)) {
            ms_generate_box(
                &base, ty, region, chunk_bb, x, y0, z, x, y1, z, planks, cave, false,
            );
        }
    };
    place_pillar(b.min_x + 1, b.min_y, b.min_z + 1, b.max_y);
    place_pillar(b.min_x + 1, b.min_y, b.max_z - 1, b.max_y);
    place_pillar(b.max_x - 1, b.min_y, b.min_z + 1, b.max_y);
    place_pillar(b.max_x - 1, b.min_y, b.max_z - 1, b.max_y);
    let y = b.min_y - 1;
    for x in b.min_x..=b.max_x {
        for z in b.min_z..=b.max_z {
            ms_set_planks_block(&base, region, chunk_bb, planks, x, y, z);
        }
    }
}

fn post_process_stairs<const N: usize>(
    p: &MineshaftPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    if ms_is_in_invalid_location(p, region, chunk_bb) {
        return;
    }
    let base = p.base;
    let ty = p.shaft_type;
    let cave = cave_air();
    ms_generate_box(
        &base, ty, region, chunk_bb, 0, 5, 0, 2, 7, 1, cave, cave, false,
    );
    ms_generate_box(
        &base, ty, region, chunk_bb, 0, 0, 7, 2, 2, 8, cave, cave, false,
    );
    for i in 0..5 {
        let y0 = 5 - i - if i < 4 { 1 } else { 0 };
        ms_generate_box(
            &base,
            ty,
            region,
            chunk_bb,
            0,
            y0,
            2 + i,
            2,
            7 - i,
            2 + i,
            cave,
            cave,
            false,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn corridor_create_chest<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    random: &mut dyn RandomSource,
    x: i32,
    y: i32,
    z: i32,
) -> bool {
    let pos = base.world_pos(x, y, z);
    if chunk_bb.is_inside_pos(pos) {
        let state = region.get_block(pos.x, pos.y, pos.z);
        let below = region.get_block(pos.x, pos.y - 1, pos.z);
        if blocks::is_air(state) && !blocks::is_air(below) {
            let shape = if random.next_bool() {
                "north_south"
            } else {
                "east_west"
            };
            let rail = blocks::with_property(blocks::default_state("rail"), "shape", shape);
            ms_place(base, ty, region, rail, x, y, z, chunk_bb);
            random.next_long();
            return true;
        }
    }
    false
}

fn place_double_lower_or_upper_support<const N: usize>(
    base: &PieceBase,
    ty: MineshaftType,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x: i32,
    y: i32,
    z: i32,
) {
    let wood = ty.wood();
    let planks_name = ty.planks_name();
    if blocks::block_name(ms_get(base, region, x, y, z, chunk_bb)) == planks_name {
        ms_fill_pillar_down_or_chain_up(base, ty, region, chunk_bb, wood, x, y, z);
    }
    if blocks::block_name(ms_get(base, region, x + 2, y, z, chunk_bb)) == planks_name {
        ms_fill_pillar_down_or_chain_up(base, ty, region, chunk_bb, wood, x + 2, y, z);
    }
}

pub(crate) fn post_process_piece<const N: usize>(
    piece: &Rc<RefCell<MineshaftPiece>>,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
) {
    let (kind_id, base, ty) = {
        let p = piece.borrow();
        let k = match &p.kind {
            MineshaftKind::Room(_) => 0,
            MineshaftKind::Corridor(_) => 1,
            MineshaftKind::Crossing(_) => 2,
            MineshaftKind::Stairs => 3,
        };
        (k, p.base, p.shaft_type)
    };
    match kind_id {
        0 => {
            let p = piece.borrow();
            post_process_room(&p, region, chunk_bb);
        }
        1 => {
            // Corridor post-processing needs mutable has_placed_spider.
            corridor_post_process_mut(piece, region, random, chunk_bb);
        }
        2 => {
            let p = piece.borrow();
            post_process_crossing(&p, region, chunk_bb);
        }
        _ => {
            let p = piece.borrow();
            post_process_stairs(&p, region, chunk_bb);
        }
    }
    let _ = (base, ty);
}

fn corridor_post_process_mut<const N: usize>(
    piece: &Rc<RefCell<MineshaftPiece>>,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
) {
    // Reborrow fields locally. The piece is borrowed immutably while reading, and
    // mutated only when placing the spider spawner.
    let (base, ty, has_rails, spider_corridor, mut has_placed_spider, num_sections) = {
        let p = piece.borrow();
        match &p.kind {
            MineshaftKind::Corridor(c) => (
                p.base,
                p.shaft_type,
                c.has_rails,
                c.spider_corridor,
                c.has_placed_spider,
                c.num_sections,
            ),
            _ => return,
        }
    };
    if ms_is_in_invalid_location_ref(piece, region, chunk_bb) {
        return;
    }
    let cave = cave_air();
    let planks = ty.planks();
    let length = num_sections * 5 - 1;
    ms_generate_box(
        &base, ty, region, chunk_bb, 0, 0, 0, 2, 1, length, cave, cave, false,
    );
    ms_generate_maybe_box(
        &base, ty, region, chunk_bb, random, 0.8, 0, 2, 0, 2, 2, length, cave, cave, false, false,
    );
    if spider_corridor {
        ms_generate_maybe_box(
            &base,
            ty,
            region,
            chunk_bb,
            random,
            0.6,
            0,
            0,
            0,
            2,
            1,
            length,
            blocks::default_state("cobweb"),
            cave,
            false,
            true,
        );
    }
    for section in 0..num_sections {
        let z = 2 + section * 5;
        ms_place_support(&base, ty, region, chunk_bb, 0, 0, z, 2, 2, random);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.1, 0, 2, z - 1);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.1, 2, 2, z - 1);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.1, 0, 2, z + 1);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.1, 2, 2, z + 1);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.05, 0, 2, z - 2);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.05, 2, 2, z - 2);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.05, 0, 2, z + 2);
        ms_maybe_place_cobweb(&base, ty, region, chunk_bb, random, 0.05, 2, 2, z + 2);
        if random.next_int_bound(100) == 0 {
            corridor_create_chest(&base, ty, region, chunk_bb, random, 2, 0, z - 1);
        }
        if random.next_int_bound(100) == 0 {
            corridor_create_chest(&base, ty, region, chunk_bb, random, 0, 0, z + 1);
        }
        if spider_corridor && !has_placed_spider {
            let new_z = z - 1 + random.next_int_bound(3);
            let pos = base.world_pos(1, 0, new_z);
            if chunk_bb.is_inside_pos(pos) && base.is_interior(region, 1, 0, new_z, chunk_bb) {
                has_placed_spider = true;
                region.set_block_with_flags(
                    pos.x,
                    pos.y,
                    pos.z,
                    blocks::default_state("spawner"),
                    2,
                );
                if let MineshaftKind::Corridor(c) = &mut piece.borrow_mut().kind {
                    c.has_placed_spider = true;
                }
            }
        }
    }
    for x in 0..=2 {
        for zx in 0..=length {
            ms_set_planks_block(&base, region, chunk_bb, planks, x, -1, zx);
        }
    }
    place_double_lower_or_upper_support(&base, ty, region, chunk_bb, 0, -1, 2);
    if num_sections > 1 {
        let last = length - 2;
        place_double_lower_or_upper_support(&base, ty, region, chunk_bb, 0, -1, last);
    }
    if has_rails {
        let rail_ns = blocks::with_property(blocks::default_state("rail"), "shape", "north_south");
        for zx in 0..=length {
            let floor = ms_get(&base, region, 1, -1, zx, chunk_bb);
            if !blocks::is_air(floor) && blocks::is_solid_render(floor) {
                let prob = if base.is_interior(region, 1, 0, zx, chunk_bb) {
                    0.7f32
                } else {
                    0.9f32
                };
                ms_maybe_generate_block(
                    &base, ty, region, chunk_bb, random, prob, 1, 0, zx, rail_ns,
                );
            }
        }
    }
    let _ = has_placed_spider;
}

fn ms_is_in_invalid_location_ref<const N: usize>(
    piece: &Rc<RefCell<MineshaftPiece>>,
    region: &FeatureRegion<N>,
    chunk_bb: &BBox,
) -> bool {
    let p = piece.borrow();
    ms_is_in_invalid_location(&p, region, chunk_bb)
}
