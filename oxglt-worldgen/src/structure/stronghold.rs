//! Stronghold structure generation and pieces (vanilla 26.4.1).

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks;
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;
use super::piece::StructurePiece;
use super::piece_base::PieceBase;
use super::simple_pieces::horizontal_direction;
use super::world::{GenerationStub, StructureContext};

fn s(name: &str) -> u16 {
    blocks::default_state(name)
}

fn st(name: &str, props: &[(&str, &str)]) -> u16 {
    let mut state = blocks::default_state(name);
    for &(k, v) in props {
        state = blocks::set_property_opt(state, k, v);
    }
    state
}

fn cave_air() -> u16 {
    s("cave_air")
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SmallDoorType {
    Opening,
    WoodDoor,
    Grates,
    IronDoor,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StrongholdPieceKind {
    Straight,
    PrisonHall,
    LeftTurn,
    RightTurn,
    RoomCrossing,
    StraightStairsDown,
    StairsDown,
    FiveCrossing,
    ChestCorridor,
    Library,
    PortalRoom,
}

pub struct StartData {
    previous_piece: Option<StrongholdPieceKind>,
    portal_room_piece: Option<Rc<RefCell<StrongholdPiece>>>,
    pending_children: Vec<Rc<RefCell<StrongholdPiece>>>,
}

pub enum StrongholdKind {
    Start(StartData),
    ChestCorridor {
        has_placed_chest: bool,
    },
    FillerCorridor {
        steps: i32,
    },
    FiveCrossing {
        left_low: bool,
        left_high: bool,
        right_low: bool,
        right_high: bool,
    },
    LeftTurn,
    RightTurn,
    Library {
        is_tall: bool,
    },
    PortalRoom {
        has_placed_spawner: bool,
    },
    PrisonHall,
    RoomCrossing {
        room_type: i32,
    },
    StairsDown {
        is_source: bool,
    },
    Straight {
        left_child: bool,
        right_child: bool,
    },
    StraightStairsDown,
}

pub struct StrongholdPiece {
    base: PieceBase,
    gen_depth: i32,
    entry_door: SmallDoorType,
    kind: StrongholdKind,
}

impl StrongholdPiece {
    pub(crate) fn reset_post_process_state(&mut self) {
        match &mut self.kind {
            StrongholdKind::ChestCorridor { has_placed_chest } => {
                *has_placed_chest = false;
            }
            StrongholdKind::PortalRoom { has_placed_spawner } => {
                *has_placed_spawner = false;
            }
            _ => {}
        }
    }

    pub(crate) fn bbox(&self) -> BBox {
        self.base.bbox
    }

    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.base.move_by(dx, dy, dz);
    }

    fn start_add_pending(&mut self, child: Rc<RefCell<StrongholdPiece>>) {
        if let StrongholdKind::Start(d) = &mut self.kind {
            d.pending_children.push(child);
        }
    }

    fn start_pending_len(&self) -> usize {
        match &self.kind {
            StrongholdKind::Start(d) => d.pending_children.len(),
            _ => 0,
        }
    }

    fn start_remove_pending(&mut self, idx: usize) -> Rc<RefCell<StrongholdPiece>> {
        match &mut self.kind {
            StrongholdKind::Start(d) => d.pending_children.remove(idx),
            _ => panic!("not a start"),
        }
    }

    fn start_has_portal(&self) -> bool {
        match &self.kind {
            StrongholdKind::Start(d) => d.portal_room_piece.is_some(),
            _ => false,
        }
    }

    fn start_previous_piece(&self) -> Option<StrongholdPieceKind> {
        match &self.kind {
            StrongholdKind::Start(d) => d.previous_piece,
            _ => None,
        }
    }

    fn start_set_previous_piece(&mut self, kind: StrongholdPieceKind) {
        if let StrongholdKind::Start(d) = &mut self.kind {
            d.previous_piece = Some(kind);
        }
    }

    fn start_set_portal_room(&mut self, portal: Rc<RefCell<StrongholdPiece>>) {
        if let StrongholdKind::Start(d) = &mut self.kind {
            d.portal_room_piece = Some(portal);
        }
    }
}

// ---------------------------------------------------------------------------
// Piece weights / generation state
// ---------------------------------------------------------------------------

struct PieceWeightState {
    kind: StrongholdPieceKind,
    weight: i32,
    place_count: i32,
    max_place_count: i32,
}

impl PieceWeightState {
    fn do_place(&self, depth: i32) -> bool {
        let base = self.max_place_count == 0 || self.place_count < self.max_place_count;
        match self.kind {
            StrongholdPieceKind::Library => base && depth > 4,
            StrongholdPieceKind::PortalRoom => base && depth > 5,
            _ => base,
        }
    }

    fn is_valid(&self) -> bool {
        self.max_place_count == 0 || self.place_count < self.max_place_count
    }
}

struct StrongholdGenState {
    pieces: Vec<PieceWeightState>,
    imposed_piece: Option<StrongholdPieceKind>,
}

impl StrongholdGenState {
    fn new() -> Self {
        let table: &[(StrongholdPieceKind, i32, i32)] = &[
            (StrongholdPieceKind::Straight, 40, 0),
            (StrongholdPieceKind::PrisonHall, 5, 5),
            (StrongholdPieceKind::LeftTurn, 20, 0),
            (StrongholdPieceKind::RightTurn, 20, 0),
            (StrongholdPieceKind::RoomCrossing, 10, 6),
            (StrongholdPieceKind::StraightStairsDown, 5, 5),
            (StrongholdPieceKind::StairsDown, 5, 5),
            (StrongholdPieceKind::FiveCrossing, 5, 4),
            (StrongholdPieceKind::ChestCorridor, 5, 4),
            (StrongholdPieceKind::Library, 10, 2),
            (StrongholdPieceKind::PortalRoom, 20, 1),
        ];
        let pieces = table
            .iter()
            .map(|&(kind, weight, max_place_count)| PieceWeightState {
                kind,
                weight,
                place_count: 0,
                max_place_count,
            })
            .collect();
        Self {
            pieces,
            imposed_piece: None,
        }
    }

    fn total_weight(&self) -> i32 {
        self.pieces.iter().map(|p| p.weight).sum()
    }

    fn update_piece_weight(&self) -> bool {
        self.pieces
            .iter()
            .any(|p| p.max_place_count > 0 && p.place_count < p.max_place_count)
    }
}

// ---------------------------------------------------------------------------
// Bounding box helpers
// ---------------------------------------------------------------------------

fn make_bounding_box(
    x: i32,
    y: i32,
    z: i32,
    direction: Direction,
    width: i32,
    height: i32,
    depth: i32,
) -> BBox {
    if direction.axis() == crate::math::Axis::Z {
        BBox::new(x, y, z, x + width - 1, y + height - 1, z + depth - 1)
    } else {
        BBox::new(x, y, z, x + depth - 1, y + height - 1, z + width - 1)
    }
}

fn find_collision_piece(pieces: &[StructurePiece], bb: &BBox) -> Option<BBox> {
    pieces
        .iter()
        .find(|p| p.bbox().intersects(bb))
        .map(|p| p.bbox())
}

fn is_ok_box(bb: &BBox) -> bool {
    bb.min_y > 10
}

#[allow(clippy::too_many_arguments)]
fn orient_box(
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    off_x: i32,
    off_y: i32,
    off_z: i32,
    width: i32,
    height: i32,
    depth: i32,
    dir: Direction,
) -> BBox {
    BBox::orient_box(
        foot_x, foot_y, foot_z, off_x, off_y, off_z, width, height, depth, dir,
    )
}

fn no_collision(pieces: &[StructurePiece], bb: &BBox) -> bool {
    find_collision_piece(pieces, bb).is_none()
}

// ---------------------------------------------------------------------------
// Piece constructors
// ---------------------------------------------------------------------------

fn random_small_door(random: &mut dyn RandomSource) -> SmallDoorType {
    match random.next_int_bound(5) {
        2 => SmallDoorType::WoodDoor,
        3 => SmallDoorType::Grates,
        4 => SmallDoorType::IronDoor,
        _ => SmallDoorType::Opening,
    }
}

fn new_start_piece(random: &mut dyn RandomSource, west: i32, north: i32) -> StrongholdPiece {
    let dir = horizontal_direction(random);
    let bbox = make_bounding_box(west, 64, north, dir, 5, 11, 5);
    StrongholdPiece {
        base: PieceBase::new(bbox, Some(dir)),
        gen_depth: 0,
        entry_door: SmallDoorType::Opening,
        kind: StrongholdKind::Start(StartData {
            previous_piece: None,
            portal_room_piece: None,
            pending_children: Vec::new(),
        }),
    }
}

#[allow(clippy::too_many_arguments)]
fn create_piece(
    kind: StrongholdPieceKind,
    builder: &[StructurePiece],
    random: &mut dyn RandomSource,
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
    gen_depth: i32,
) -> Option<StrongholdPiece> {
    match kind {
        StrongholdPieceKind::Straight => {
            let bb = orient_box(foot_x, foot_y, foot_z, -1, -1, 0, 5, 5, 7, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            let left_child = random.next_int_bound(2) == 0;
            let right_child = random.next_int_bound(2) == 0;
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::Straight {
                    left_child,
                    right_child,
                },
            })
        }
        StrongholdPieceKind::PrisonHall => {
            let bb = orient_box(foot_x, foot_y, foot_z, -1, -1, 0, 9, 5, 11, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::PrisonHall,
            })
        }
        StrongholdPieceKind::LeftTurn => {
            let bb = orient_box(foot_x, foot_y, foot_z, -1, -1, 0, 5, 5, 5, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::LeftTurn,
            })
        }
        StrongholdPieceKind::RightTurn => {
            let bb = orient_box(foot_x, foot_y, foot_z, -1, -1, 0, 5, 5, 5, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::RightTurn,
            })
        }
        StrongholdPieceKind::RoomCrossing => {
            let bb = orient_box(foot_x, foot_y, foot_z, -4, -1, 0, 11, 7, 11, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            let room_type = random.next_int_bound(5);
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::RoomCrossing { room_type },
            })
        }
        StrongholdPieceKind::StraightStairsDown => {
            let bb = orient_box(foot_x, foot_y, foot_z, -1, -7, 0, 5, 11, 8, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::StraightStairsDown,
            })
        }
        StrongholdPieceKind::StairsDown => {
            let bb = orient_box(foot_x, foot_y, foot_z, -1, -7, 0, 5, 11, 5, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::StairsDown { is_source: false },
            })
        }
        StrongholdPieceKind::FiveCrossing => {
            let bb = orient_box(foot_x, foot_y, foot_z, -4, -3, 0, 10, 9, 11, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            let left_low = random.next_bool();
            let left_high = random.next_bool();
            let right_low = random.next_bool();
            let right_high = random.next_int_bound(3) > 0;
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::FiveCrossing {
                    left_low,
                    left_high,
                    right_low,
                    right_high,
                },
            })
        }
        StrongholdPieceKind::ChestCorridor => {
            let bb = orient_box(foot_x, foot_y, foot_z, -1, -1, 0, 5, 5, 7, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            let door = random_small_door(random);
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::ChestCorridor {
                    has_placed_chest: false,
                },
            })
        }
        StrongholdPieceKind::Library => {
            let mut bb = orient_box(foot_x, foot_y, foot_z, -4, -1, 0, 14, 11, 15, dir);
            if !is_ok_box(&bb) || !no_collision(builder, &bb) {
                bb = orient_box(foot_x, foot_y, foot_z, -4, -1, 0, 14, 6, 15, dir);
                if !is_ok_box(&bb) || !no_collision(builder, &bb) {
                    return None;
                }
            }
            let door = random_small_door(random);
            let is_tall = bb.max_y - bb.min_y + 1 > 6;
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: door,
                kind: StrongholdKind::Library { is_tall },
            })
        }
        StrongholdPieceKind::PortalRoom => {
            let bb = orient_box(foot_x, foot_y, foot_z, -4, -1, 0, 11, 8, 16, dir);
            if !(is_ok_box(&bb) && no_collision(builder, &bb)) {
                return None;
            }
            Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth,
                entry_door: SmallDoorType::Opening,
                kind: StrongholdKind::PortalRoom {
                    has_placed_spawner: false,
                },
            })
        }
    }
}

fn find_filler_box(
    builder: &[StructurePiece],
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
) -> Option<BBox> {
    let mut bb = orient_box(foot_x, foot_y, foot_z, -1, -1, 0, 5, 5, 4, dir);
    let collision = find_collision_piece(builder, &bb)?;
    if collision.min_y == bb.min_y {
        for depth in (1..=2).rev() {
            bb = orient_box(foot_x, foot_y, foot_z, -1, -1, 0, 5, 5, depth, dir);
            if !collision.intersects(&bb) {
                return Some(orient_box(
                    foot_x,
                    foot_y,
                    foot_z,
                    -1,
                    -1,
                    0,
                    5,
                    5,
                    depth + 1,
                    dir,
                ));
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn generate_piece_from_small_door(
    start_rc: &Rc<RefCell<StrongholdPiece>>,
    builder: &[StructurePiece],
    random: &mut dyn RandomSource,
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
    depth: i32,
    state: &mut StrongholdGenState,
) -> Option<StrongholdPiece> {
    if !state.update_piece_weight() {
        return None;
    }
    if let Some(imposed) = state.imposed_piece.take() {
        if let Some(piece) =
            create_piece(imposed, builder, random, foot_x, foot_y, foot_z, dir, depth)
        {
            return Some(piece);
        }
    }
    let mut attempts = 0;
    while attempts < 5 {
        attempts += 1;
        let mut weight_selection = random.next_int_bound(state.total_weight());
        let mut idx = 0;
        while idx < state.pieces.len() {
            weight_selection -= state.pieces[idx].weight;
            if weight_selection < 0 {
                let can_place = state.pieces[idx].do_place(depth);
                let is_previous =
                    start_rc.borrow().start_previous_piece() == Some(state.pieces[idx].kind);
                if !can_place || is_previous {
                    break;
                }
                let kind = state.pieces[idx].kind;
                if let Some(piece) =
                    create_piece(kind, builder, random, foot_x, foot_y, foot_z, dir, depth)
                {
                    state.pieces[idx].place_count += 1;
                    start_rc.borrow_mut().start_set_previous_piece(kind);
                    let valid = state.pieces[idx].is_valid();
                    if !valid {
                        state.pieces.remove(idx);
                    }
                    return Some(piece);
                }
            }
            idx += 1;
        }
    }
    if let Some(bb) = find_filler_box(builder, foot_x, foot_y, foot_z, dir) {
        if bb.min_y > 1 {
            let steps = if dir != Direction::North && dir != Direction::South {
                bb.max_x - bb.min_x + 1
            } else {
                bb.max_z - bb.min_z + 1
            };
            return Some(StrongholdPiece {
                base: PieceBase::new(bb, Some(dir)),
                gen_depth: depth,
                entry_door: SmallDoorType::Opening,
                kind: StrongholdKind::FillerCorridor { steps },
            });
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn generate_and_add_piece(
    start_rc: &Rc<RefCell<StrongholdPiece>>,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    foot_x: i32,
    foot_y: i32,
    foot_z: i32,
    dir: Direction,
    depth: i32,
    state: &mut StrongholdGenState,
) -> Option<Rc<RefCell<StrongholdPiece>>> {
    if depth > 50 {
        return None;
    }
    let (min_x, min_z) = {
        let p = start_rc.borrow();
        (p.base.bbox.min_x, p.base.bbox.min_z)
    };
    if (foot_x - min_x).abs() > 112 || (foot_z - min_z).abs() > 112 {
        return None;
    }
    let new_piece = generate_piece_from_small_door(
        start_rc,
        builder,
        random,
        foot_x,
        foot_y,
        foot_z,
        dir,
        depth + 1,
        state,
    )?;
    let rc = Rc::new(RefCell::new(new_piece));
    builder.push(StructurePiece::Stronghold(rc.clone()));
    start_rc.borrow_mut().start_add_pending(rc.clone());
    Some(rc)
}

// ---------------------------------------------------------------------------
// Children generation
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn child_forward(
    base: &PieceBase,
    gen_depth: i32,
    start_rc: &Rc<RefCell<StrongholdPiece>>,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    x_off: i32,
    y_off: i32,
    state: &mut StrongholdGenState,
) -> Option<Rc<RefCell<StrongholdPiece>>> {
    let orientation = base.orientation?;
    let b = base.bbox;
    match orientation {
        Direction::North => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.min_x + x_off,
            b.min_y + y_off,
            b.min_z - 1,
            orientation,
            gen_depth,
            state,
        ),
        Direction::South => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.min_x + x_off,
            b.min_y + y_off,
            b.max_z + 1,
            orientation,
            gen_depth,
            state,
        ),
        Direction::West => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.min_x - 1,
            b.min_y + y_off,
            b.min_z + x_off,
            orientation,
            gen_depth,
            state,
        ),
        Direction::East => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.max_x + 1,
            b.min_y + y_off,
            b.min_z + x_off,
            orientation,
            gen_depth,
            state,
        ),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn child_left(
    base: &PieceBase,
    gen_depth: i32,
    start_rc: &Rc<RefCell<StrongholdPiece>>,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    y_off: i32,
    z_off: i32,
    state: &mut StrongholdGenState,
) -> Option<Rc<RefCell<StrongholdPiece>>> {
    let orientation = base.orientation?;
    let b = base.bbox;
    match orientation {
        Direction::North | Direction::South => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.min_x - 1,
            b.min_y + y_off,
            b.min_z + z_off,
            Direction::West,
            gen_depth,
            state,
        ),
        Direction::West | Direction::East => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.min_x + z_off,
            b.min_y + y_off,
            b.min_z - 1,
            Direction::North,
            gen_depth,
            state,
        ),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn child_right(
    base: &PieceBase,
    gen_depth: i32,
    start_rc: &Rc<RefCell<StrongholdPiece>>,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    y_off: i32,
    z_off: i32,
    state: &mut StrongholdGenState,
) -> Option<Rc<RefCell<StrongholdPiece>>> {
    let orientation = base.orientation?;
    let b = base.bbox;
    match orientation {
        Direction::North | Direction::South => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.max_x + 1,
            b.min_y + y_off,
            b.min_z + z_off,
            Direction::East,
            gen_depth,
            state,
        ),
        Direction::West | Direction::East => generate_and_add_piece(
            start_rc,
            builder,
            random,
            b.min_x + z_off,
            b.min_y + y_off,
            b.max_z + 1,
            Direction::South,
            gen_depth,
            state,
        ),
        _ => None,
    }
}

enum KindSnapshot {
    Start,
    StairsDown {
        is_source: bool,
    },
    Straight {
        left_child: bool,
        right_child: bool,
    },
    PrisonHall,
    LeftTurn,
    RightTurn,
    RoomCrossing,
    StraightStairsDown,
    FiveCrossing {
        left_low: bool,
        left_high: bool,
        right_low: bool,
        right_high: bool,
    },
    ChestCorridor,
    Library,
    PortalRoom,
    FillerCorridor,
}

fn add_children(
    piece_rc: &Rc<RefCell<StrongholdPiece>>,
    start_rc: &Rc<RefCell<StrongholdPiece>>,
    builder: &mut Vec<StructurePiece>,
    random: &mut dyn RandomSource,
    state: &mut StrongholdGenState,
) {
    let (base, gen_depth, snapshot) = {
        let p = piece_rc.borrow();
        let snap = match &p.kind {
            StrongholdKind::Start(_) => KindSnapshot::Start,
            StrongholdKind::StairsDown { is_source } => KindSnapshot::StairsDown {
                is_source: *is_source,
            },
            StrongholdKind::Straight {
                left_child,
                right_child,
            } => KindSnapshot::Straight {
                left_child: *left_child,
                right_child: *right_child,
            },
            StrongholdKind::PrisonHall => KindSnapshot::PrisonHall,
            StrongholdKind::LeftTurn => KindSnapshot::LeftTurn,
            StrongholdKind::RightTurn => KindSnapshot::RightTurn,
            StrongholdKind::RoomCrossing { .. } => KindSnapshot::RoomCrossing,
            StrongholdKind::StraightStairsDown => KindSnapshot::StraightStairsDown,
            StrongholdKind::FiveCrossing {
                left_low,
                left_high,
                right_low,
                right_high,
            } => KindSnapshot::FiveCrossing {
                left_low: *left_low,
                left_high: *left_high,
                right_low: *right_low,
                right_high: *right_high,
            },
            StrongholdKind::ChestCorridor { .. } => KindSnapshot::ChestCorridor,
            StrongholdKind::Library { .. } => KindSnapshot::Library,
            StrongholdKind::PortalRoom { .. } => KindSnapshot::PortalRoom,
            StrongholdKind::FillerCorridor { .. } => KindSnapshot::FillerCorridor,
        };
        (p.base, p.gen_depth, snap)
    };
    match snapshot {
        KindSnapshot::Start => {
            state.imposed_piece = Some(StrongholdPieceKind::FiveCrossing);
            child_forward(&base, gen_depth, start_rc, builder, random, 1, 1, state);
        }
        KindSnapshot::StairsDown { is_source } => {
            if is_source {
                state.imposed_piece = Some(StrongholdPieceKind::FiveCrossing);
            }
            child_forward(&base, gen_depth, start_rc, builder, random, 1, 1, state);
        }
        KindSnapshot::Straight {
            left_child,
            right_child,
        } => {
            child_forward(&base, gen_depth, start_rc, builder, random, 1, 1, state);
            if left_child {
                child_left(&base, gen_depth, start_rc, builder, random, 1, 2, state);
            }
            if right_child {
                child_right(&base, gen_depth, start_rc, builder, random, 1, 2, state);
            }
        }
        KindSnapshot::PrisonHall => {
            child_forward(&base, gen_depth, start_rc, builder, random, 1, 1, state);
        }
        KindSnapshot::LeftTurn => {
            let orientation = base.orientation;
            if orientation != Some(Direction::North) && orientation != Some(Direction::East) {
                child_right(&base, gen_depth, start_rc, builder, random, 1, 1, state);
            } else {
                child_left(&base, gen_depth, start_rc, builder, random, 1, 1, state);
            }
        }
        KindSnapshot::RightTurn => {
            let orientation = base.orientation;
            if orientation != Some(Direction::North) && orientation != Some(Direction::East) {
                child_left(&base, gen_depth, start_rc, builder, random, 1, 1, state);
            } else {
                child_right(&base, gen_depth, start_rc, builder, random, 1, 1, state);
            }
        }
        KindSnapshot::RoomCrossing => {
            child_forward(&base, gen_depth, start_rc, builder, random, 4, 1, state);
            child_left(&base, gen_depth, start_rc, builder, random, 1, 4, state);
            child_right(&base, gen_depth, start_rc, builder, random, 1, 4, state);
        }
        KindSnapshot::StraightStairsDown => {
            child_forward(&base, gen_depth, start_rc, builder, random, 1, 1, state);
        }
        KindSnapshot::FiveCrossing {
            left_low,
            left_high,
            right_low,
            right_high,
        } => {
            let mut z_off_a = 3;
            let mut z_off_b = 5;
            let orientation = base.orientation;
            if orientation == Some(Direction::West) || orientation == Some(Direction::North) {
                z_off_a = 8 - z_off_a;
                z_off_b = 8 - z_off_b;
            }
            child_forward(&base, gen_depth, start_rc, builder, random, 5, 1, state);
            if left_low {
                child_left(
                    &base, gen_depth, start_rc, builder, random, z_off_a, 1, state,
                );
            }
            if left_high {
                child_left(
                    &base, gen_depth, start_rc, builder, random, z_off_b, 7, state,
                );
            }
            if right_low {
                child_right(
                    &base, gen_depth, start_rc, builder, random, z_off_a, 1, state,
                );
            }
            if right_high {
                child_right(
                    &base, gen_depth, start_rc, builder, random, z_off_b, 7, state,
                );
            }
        }
        KindSnapshot::ChestCorridor => {
            child_forward(&base, gen_depth, start_rc, builder, random, 1, 1, state);
        }
        KindSnapshot::Library | KindSnapshot::FillerCorridor => {}
        KindSnapshot::PortalRoom => {
            start_rc
                .borrow_mut()
                .start_set_portal_room(piece_rc.clone());
        }
    }
}

fn pieces_bbox(pieces: &[StructurePiece]) -> BBox {
    let mut iter = pieces.iter();
    let first = iter.next().expect("pieces");
    let mut bb = first.bbox();
    for p in iter {
        bb.encapsulate(&p.bbox());
    }
    bb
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
    for p in pieces {
        p.move_by(0, dy, 0);
    }
    dy
}

pub(crate) fn find_stronghold(context: &mut StructureContext) -> Option<GenerationStub> {
    let chunk_x = context.chunk_x;
    let chunk_z = context.chunk_z;
    let stub_pos = Pos::new(chunk_x * 16, 0, chunk_z * 16);
    let mut tries: i64 = 0;
    loop {
        context
            .random
            .set_large_feature_seed(context.seed.wrapping_add(tries), chunk_x, chunk_z);
        tries += 1;
        let mut state = StrongholdGenState::new();
        let mut pieces: Vec<StructurePiece> = Vec::new();
        let start = new_start_piece(&mut context.random, chunk_x * 16 + 2, chunk_z * 16 + 2);
        let start_rc = Rc::new(RefCell::new(start));
        pieces.push(StructurePiece::Stronghold(start_rc.clone()));
        add_children(
            &start_rc,
            &start_rc,
            &mut pieces,
            &mut context.random,
            &mut state,
        );
        loop {
            let len = start_rc.borrow().start_pending_len();
            if len == 0 {
                break;
            }
            let idx = context.random.next_int_bound(len as i32) as usize;
            let child = start_rc.borrow_mut().start_remove_pending(idx);
            add_children(
                &child,
                &start_rc,
                &mut pieces,
                &mut context.random,
                &mut state,
            );
        }
        move_below_sea_level(
            &mut pieces,
            context.sea_level(),
            context.generator_min_y(),
            &mut context.random,
            10,
        );
        if !pieces.is_empty() && start_rc.borrow().start_has_portal() {
            return Some(GenerationStub::new(stub_pos, pieces));
        }
    }
}

// ---------------------------------------------------------------------------
// Post-processing helpers
// ---------------------------------------------------------------------------

fn smooth_selector(random: &mut dyn RandomSource, edge: bool) -> u16 {
    if edge {
        let selection = random.next_float();
        if selection < 0.2 {
            s("cracked_stone_bricks")
        } else if selection < 0.5 {
            s("mossy_stone_bricks")
        } else if selection < 0.55 {
            s("infested_stone_bricks")
        } else {
            s("stone_bricks")
        }
    } else {
        cave_air()
    }
}

#[allow(clippy::too_many_arguments)]
fn gen_box_sel<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
    skip_air: bool,
    random: &mut dyn RandomSource,
) {
    let mut sel =
        |r: &mut dyn RandomSource, _x: i32, _y: i32, _z: i32, edge: bool| smooth_selector(r, edge);
    base.generate_box_selector(
        region, chunk_bb, x0, y0, z0, x1, y1, z1, skip_air, random, &mut sel,
    );
}

fn wall_torch(facing: &str) -> u16 {
    st("wall_torch", &[("facing", facing)])
}

#[allow(clippy::too_many_arguments)]
fn generate_small_door<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    _random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    door: SmallDoorType,
    fx: i32,
    fy: i32,
    fz: i32,
) {
    let cave = cave_air();
    let stone = s("stone_bricks");
    match door {
        SmallDoorType::Opening => {
            base.generate_box(
                region,
                chunk_bb,
                fx,
                fy,
                fz,
                fx + 2,
                fy + 2,
                fz,
                cave,
                cave,
                false,
            );
        }
        SmallDoorType::WoodDoor => {
            for (x, y) in [
                (fx, fy),
                (fx, fy + 1),
                (fx, fy + 2),
                (fx + 1, fy + 2),
                (fx + 2, fy + 2),
                (fx + 2, fy + 1),
                (fx + 2, fy),
            ] {
                base.place_block(region, stone, x, y, fz, chunk_bb);
            }
            let lower = s("oak_door");
            let upper = blocks::with_property(lower, "half", "upper");
            base.place_block(region, lower, fx + 1, fy, fz, chunk_bb);
            base.place_block(region, upper, fx + 1, fy + 1, fz, chunk_bb);
        }
        SmallDoorType::Grates => {
            base.place_block(region, cave, fx + 1, fy, fz, chunk_bb);
            base.place_block(region, cave, fx + 1, fy + 1, fz, chunk_bb);
            let bars_w = st("iron_bars", &[("west", "true")]);
            let bars_e = st("iron_bars", &[("east", "true")]);
            let bars_ew = st("iron_bars", &[("east", "true"), ("west", "true")]);
            base.place_block(region, bars_w, fx, fy, fz, chunk_bb);
            base.place_block(region, bars_w, fx, fy + 1, fz, chunk_bb);
            base.place_block(region, bars_ew, fx, fy + 2, fz, chunk_bb);
            base.place_block(region, bars_ew, fx + 1, fy + 2, fz, chunk_bb);
            base.place_block(region, bars_ew, fx + 2, fy + 2, fz, chunk_bb);
            base.place_block(region, bars_e, fx + 2, fy + 1, fz, chunk_bb);
            base.place_block(region, bars_e, fx + 2, fy, fz, chunk_bb);
        }
        SmallDoorType::IronDoor => {
            for (x, y) in [
                (fx, fy),
                (fx, fy + 1),
                (fx, fy + 2),
                (fx + 1, fy + 2),
                (fx + 2, fy + 2),
                (fx + 2, fy + 1),
                (fx + 2, fy),
            ] {
                base.place_block(region, stone, x, y, fz, chunk_bb);
            }
            let lower = s("iron_door");
            let upper = blocks::with_property(lower, "half", "upper");
            base.place_block(region, lower, fx + 1, fy, fz, chunk_bb);
            base.place_block(region, upper, fx + 1, fy + 1, fz, chunk_bb);
            let button_n = st("stone_button", &[("facing", "north")]);
            let button_s = st("stone_button", &[("facing", "south")]);
            base.place_block(region, button_n, fx + 2, fy + 1, fz + 1, chunk_bb);
            base.place_block(region, button_s, fx + 2, fy + 1, fz - 1, chunk_bb);
        }
    }
}

fn post_process_chest_corridor<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
    has_placed_chest: &mut bool,
) {
    let stone = s("stone_bricks");
    let slab = s("stone_brick_slab");
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 4, 4, 6, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 1, 1, 0);
    generate_small_door(
        base,
        region,
        random,
        chunk_bb,
        SmallDoorType::Opening,
        1,
        1,
        6,
    );
    base.generate_box(region, chunk_bb, 3, 1, 2, 3, 1, 4, stone, stone, false);
    for (x, y, z) in [(3, 1, 1), (3, 1, 5), (3, 2, 2), (3, 2, 4)] {
        base.place_block(region, slab, x, y, z, chunk_bb);
    }
    for z in 2..=4 {
        base.place_block(region, slab, 2, 1, z, chunk_bb);
    }
    if !*has_placed_chest && chunk_bb.is_inside_pos(base.world_pos(3, 2, 3)) {
        *has_placed_chest = true;
        base.create_chest_local(region, chunk_bb, random, 3, 2, 3, None);
    }
}

fn post_process_filler<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    steps: i32,
) {
    let stone = s("stone_bricks");
    let cave = cave_air();
    for i in 0..steps {
        for x in 0..=4 {
            base.place_block(region, stone, x, 0, i, chunk_bb);
        }
        for y in 1..=3 {
            base.place_block(region, stone, 0, y, i, chunk_bb);
            base.place_block(region, cave, 1, y, i, chunk_bb);
            base.place_block(region, cave, 2, y, i, chunk_bb);
            base.place_block(region, cave, 3, y, i, chunk_bb);
            base.place_block(region, stone, 4, y, i, chunk_bb);
        }
        for x in 0..=4 {
            base.place_block(region, stone, x, 4, i, chunk_bb);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn post_process_five_crossing<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
    left_low: bool,
    left_high: bool,
    right_low: bool,
    right_high: bool,
) {
    let cave = cave_air();
    let slab = s("smooth_stone_slab");
    let slab_double = st("smooth_stone_slab", &[("type", "double")]);
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 9, 8, 10, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 4, 3, 0);
    if left_low {
        base.generate_box(region, chunk_bb, 0, 3, 1, 0, 5, 3, cave, cave, false);
    }
    if right_low {
        base.generate_box(region, chunk_bb, 9, 3, 1, 9, 5, 3, cave, cave, false);
    }
    if left_high {
        base.generate_box(region, chunk_bb, 0, 5, 7, 0, 7, 9, cave, cave, false);
    }
    if right_high {
        base.generate_box(region, chunk_bb, 9, 5, 7, 9, 7, 9, cave, cave, false);
    }
    base.generate_box(region, chunk_bb, 5, 1, 10, 7, 3, 10, cave, cave, false);
    gen_box_sel(base, region, chunk_bb, 1, 2, 1, 8, 2, 6, false, random);
    gen_box_sel(base, region, chunk_bb, 4, 1, 5, 4, 4, 9, false, random);
    gen_box_sel(base, region, chunk_bb, 8, 1, 5, 8, 4, 9, false, random);
    gen_box_sel(base, region, chunk_bb, 1, 4, 7, 3, 4, 9, false, random);
    gen_box_sel(base, region, chunk_bb, 1, 3, 5, 3, 3, 6, false, random);
    base.generate_box(region, chunk_bb, 1, 3, 4, 3, 3, 4, slab, slab, false);
    base.generate_box(region, chunk_bb, 1, 4, 6, 3, 4, 6, slab, slab, false);
    gen_box_sel(base, region, chunk_bb, 5, 1, 7, 7, 1, 8, false, random);
    base.generate_box(region, chunk_bb, 5, 1, 9, 7, 1, 9, slab, slab, false);
    base.generate_box(region, chunk_bb, 5, 2, 7, 7, 2, 7, slab, slab, false);
    base.generate_box(region, chunk_bb, 4, 5, 7, 4, 5, 9, slab, slab, false);
    base.generate_box(region, chunk_bb, 8, 5, 7, 8, 5, 9, slab, slab, false);
    base.generate_box(
        region,
        chunk_bb,
        5,
        5,
        7,
        7,
        5,
        9,
        slab_double,
        slab_double,
        false,
    );
    base.place_block(region, wall_torch("south"), 6, 5, 6, chunk_bb);
}

fn post_process_turn<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
    left: bool,
) {
    let cave = cave_air();
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 4, 4, 4, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 1, 1, 0);
    let orientation = base.orientation;
    let cond = orientation != Some(Direction::North) && orientation != Some(Direction::East);
    let side_open = if left { cond } else { !cond };
    if side_open {
        base.generate_box(region, chunk_bb, 4, 1, 1, 4, 3, 3, cave, cave, false);
    } else {
        base.generate_box(region, chunk_bb, 0, 1, 1, 0, 3, 3, cave, cave, false);
    }
}

fn post_process_library<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
    is_tall: bool,
) {
    let cave = cave_air();
    let current_height = if is_tall { 11 } else { 6 };
    gen_box_sel(
        base,
        region,
        chunk_bb,
        0,
        0,
        0,
        13,
        current_height - 1,
        14,
        true,
        random,
    );
    generate_small_door(base, region, random, chunk_bb, entry_door, 4, 1, 0);
    let cobweb = s("cobweb");
    base.generate_maybe_box(
        region, chunk_bb, random, 0.07, 2, 1, 1, 11, 4, 13, cobweb, cobweb, false, false,
    );
    for d in 1..=13 {
        if (d - 1) % 4 == 0 {
            let planks = s("oak_planks");
            base.generate_box(region, chunk_bb, 1, 1, d, 1, 4, d, planks, planks, false);
            base.generate_box(region, chunk_bb, 12, 1, d, 12, 4, d, planks, planks, false);
            base.place_block(region, wall_torch("east"), 2, 3, d, chunk_bb);
            base.place_block(region, wall_torch("west"), 11, 3, d, chunk_bb);
            if is_tall {
                base.generate_box(region, chunk_bb, 1, 6, d, 1, 9, d, planks, planks, false);
                base.generate_box(region, chunk_bb, 12, 6, d, 12, 9, d, planks, planks, false);
            }
        } else {
            let bookshelf = s("bookshelf");
            base.generate_box(
                region, chunk_bb, 1, 1, d, 1, 4, d, bookshelf, bookshelf, false,
            );
            base.generate_box(
                region, chunk_bb, 12, 1, d, 12, 4, d, bookshelf, bookshelf, false,
            );
            if is_tall {
                base.generate_box(
                    region, chunk_bb, 1, 6, d, 1, 9, d, bookshelf, bookshelf, false,
                );
                base.generate_box(
                    region, chunk_bb, 12, 6, d, 12, 9, d, bookshelf, bookshelf, false,
                );
            }
        }
    }
    let bookshelf = s("bookshelf");
    let mut dx = 3;
    while dx < 12 {
        base.generate_box(
            region, chunk_bb, 3, 1, dx, 4, 3, dx, bookshelf, bookshelf, false,
        );
        base.generate_box(
            region, chunk_bb, 6, 1, dx, 7, 3, dx, bookshelf, bookshelf, false,
        );
        base.generate_box(
            region, chunk_bb, 9, 1, dx, 10, 3, dx, bookshelf, bookshelf, false,
        );
        dx += 2;
    }
    if is_tall {
        let planks = s("oak_planks");
        base.generate_box(region, chunk_bb, 1, 5, 1, 3, 5, 13, planks, planks, false);
        base.generate_box(region, chunk_bb, 10, 5, 1, 12, 5, 13, planks, planks, false);
        base.generate_box(region, chunk_bb, 4, 5, 1, 9, 5, 2, planks, planks, false);
        base.generate_box(region, chunk_bb, 4, 5, 12, 9, 5, 13, planks, planks, false);
        base.place_block(region, planks, 9, 5, 11, chunk_bb);
        base.place_block(region, planks, 8, 5, 11, chunk_bb);
        base.place_block(region, planks, 9, 5, 10, chunk_bb);
        let fence_default = s("oak_fence");
        let we_fence = st("oak_fence", &[("west", "true"), ("east", "true")]);
        let ns_fence = st("oak_fence", &[("north", "true"), ("south", "true")]);
        base.generate_box(
            region, chunk_bb, 3, 6, 3, 3, 6, 11, ns_fence, ns_fence, false,
        );
        base.generate_box(
            region, chunk_bb, 10, 6, 3, 10, 6, 9, ns_fence, ns_fence, false,
        );
        base.generate_box(
            region, chunk_bb, 4, 6, 2, 9, 6, 2, we_fence, we_fence, false,
        );
        base.generate_box(
            region, chunk_bb, 4, 6, 12, 7, 6, 12, we_fence, we_fence, false,
        );
        base.place_block(
            region,
            st("oak_fence", &[("north", "true"), ("east", "true")]),
            3,
            6,
            2,
            chunk_bb,
        );
        base.place_block(
            region,
            st("oak_fence", &[("south", "true"), ("east", "true")]),
            3,
            6,
            12,
            chunk_bb,
        );
        base.place_block(
            region,
            st("oak_fence", &[("north", "true"), ("west", "true")]),
            10,
            6,
            2,
            chunk_bb,
        );
        for i in 0..=2 {
            base.place_block(
                region,
                st("oak_fence", &[("south", "true"), ("west", "true")]),
                8 + i,
                6,
                12 - i,
                chunk_bb,
            );
            if i != 2 {
                base.place_block(
                    region,
                    st("oak_fence", &[("north", "true"), ("east", "true")]),
                    8 + i,
                    6,
                    11 - i,
                    chunk_bb,
                );
            }
        }
        let ladder = st("ladder", &[("facing", "south")]);
        for y in 1..=7 {
            base.place_block(region, ladder, 10, y, 13, chunk_bb);
        }
        let east_fence = st("oak_fence", &[("east", "true")]);
        let west_fence = st("oak_fence", &[("west", "true")]);
        base.place_block(region, east_fence, 6, 9, 7, chunk_bb);
        base.place_block(region, west_fence, 7, 9, 7, chunk_bb);
        base.place_block(region, east_fence, 6, 8, 7, chunk_bb);
        base.place_block(region, west_fence, 7, 8, 7, chunk_bb);
        let nswe_fence = st(
            "oak_fence",
            &[
                ("north", "true"),
                ("south", "true"),
                ("west", "true"),
                ("east", "true"),
            ],
        );
        base.place_block(region, nswe_fence, 6, 7, 7, chunk_bb);
        base.place_block(region, nswe_fence, 7, 7, 7, chunk_bb);
        base.place_block(region, east_fence, 5, 7, 7, chunk_bb);
        base.place_block(region, west_fence, 8, 7, 7, chunk_bb);
        base.place_block(
            region,
            st("oak_fence", &[("east", "true"), ("north", "true")]),
            6,
            7,
            6,
            chunk_bb,
        );
        base.place_block(
            region,
            st("oak_fence", &[("east", "true"), ("south", "true")]),
            6,
            7,
            8,
            chunk_bb,
        );
        base.place_block(
            region,
            st("oak_fence", &[("west", "true"), ("north", "true")]),
            7,
            7,
            6,
            chunk_bb,
        );
        base.place_block(
            region,
            st("oak_fence", &[("west", "true"), ("south", "true")]),
            7,
            7,
            8,
            chunk_bb,
        );
        let torch = s("torch");
        base.place_block(region, torch, 5, 8, 7, chunk_bb);
        base.place_block(region, torch, 8, 8, 7, chunk_bb);
        base.place_block(region, torch, 6, 8, 6, chunk_bb);
        base.place_block(region, torch, 6, 8, 8, chunk_bb);
        base.place_block(region, torch, 7, 8, 6, chunk_bb);
        base.place_block(region, torch, 7, 8, 8, chunk_bb);
        let _ = fence_default;
    }
    base.create_chest_local(region, chunk_bb, random, 3, 3, 5, None);
    if is_tall {
        base.place_block(region, cave, 12, 9, 1, chunk_bb);
        base.create_chest_local(region, chunk_bb, random, 12, 8, 1, None);
    }
}

fn post_process_portal_room<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    has_placed_spawner: &mut bool,
) {
    let cave = cave_air();
    let lava = s("lava");
    let bars_ns = st("iron_bars", &[("north", "true"), ("south", "true")]);
    let bars_we = st("iron_bars", &[("west", "true"), ("east", "true")]);
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 10, 7, 15, false, random);
    generate_small_door(
        base,
        region,
        random,
        chunk_bb,
        SmallDoorType::Grates,
        4,
        1,
        0,
    );
    gen_box_sel(base, region, chunk_bb, 1, 6, 1, 1, 6, 14, false, random);
    gen_box_sel(base, region, chunk_bb, 9, 6, 1, 9, 6, 14, false, random);
    gen_box_sel(base, region, chunk_bb, 2, 6, 1, 8, 6, 2, false, random);
    gen_box_sel(base, region, chunk_bb, 2, 6, 14, 8, 6, 14, false, random);
    gen_box_sel(base, region, chunk_bb, 1, 1, 1, 2, 1, 4, false, random);
    gen_box_sel(base, region, chunk_bb, 8, 1, 1, 9, 1, 4, false, random);
    base.generate_box(region, chunk_bb, 1, 1, 1, 1, 1, 3, lava, lava, false);
    base.generate_box(region, chunk_bb, 9, 1, 1, 9, 1, 3, lava, lava, false);
    gen_box_sel(base, region, chunk_bb, 3, 1, 8, 7, 1, 12, false, random);
    base.generate_box(region, chunk_bb, 4, 1, 9, 6, 1, 11, lava, lava, false);
    let mut z = 3;
    while z < 14 {
        base.generate_box(region, chunk_bb, 0, 3, z, 0, 4, z, bars_ns, bars_ns, false);
        base.generate_box(
            region, chunk_bb, 10, 3, z, 10, 4, z, bars_ns, bars_ns, false,
        );
        z += 2;
    }
    let mut x = 2;
    while x < 9 {
        base.generate_box(
            region, chunk_bb, x, 3, 15, x, 4, 15, bars_we, bars_we, false,
        );
        x += 2;
    }
    let stairs = st("stone_brick_stairs", &[("facing", "north")]);
    gen_box_sel(base, region, chunk_bb, 4, 1, 5, 6, 1, 7, false, random);
    gen_box_sel(base, region, chunk_bb, 4, 2, 6, 6, 2, 7, false, random);
    gen_box_sel(base, region, chunk_bb, 4, 3, 7, 6, 3, 7, false, random);
    for x in 4..=6 {
        base.place_block(region, stairs, x, 1, 4, chunk_bb);
        base.place_block(region, stairs, x, 2, 5, chunk_bb);
        base.place_block(region, stairs, x, 3, 6, chunk_bb);
    }
    let north_frame = st("end_portal_frame", &[("facing", "north")]);
    let south_frame = st("end_portal_frame", &[("facing", "south")]);
    let east_frame = st("end_portal_frame", &[("facing", "east")]);
    let west_frame = st("end_portal_frame", &[("facing", "west")]);
    let mut all_eyes = true;
    let mut eyes = [false; 12];
    for eye in &mut eyes {
        *eye = random.next_float() > 0.9f32;
        all_eyes &= *eye;
    }
    let frame = |base_state: u16, eye: bool| {
        blocks::with_property(base_state, "has_eye", if eye { "true" } else { "false" })
    };
    base.place_block(region, frame(north_frame, eyes[0]), 4, 3, 8, chunk_bb);
    base.place_block(region, frame(north_frame, eyes[1]), 5, 3, 8, chunk_bb);
    base.place_block(region, frame(north_frame, eyes[2]), 6, 3, 8, chunk_bb);
    base.place_block(region, frame(south_frame, eyes[3]), 4, 3, 12, chunk_bb);
    base.place_block(region, frame(south_frame, eyes[4]), 5, 3, 12, chunk_bb);
    base.place_block(region, frame(south_frame, eyes[5]), 6, 3, 12, chunk_bb);
    base.place_block(region, frame(east_frame, eyes[6]), 3, 3, 9, chunk_bb);
    base.place_block(region, frame(east_frame, eyes[7]), 3, 3, 10, chunk_bb);
    base.place_block(region, frame(east_frame, eyes[8]), 3, 3, 11, chunk_bb);
    base.place_block(region, frame(west_frame, eyes[9]), 7, 3, 9, chunk_bb);
    base.place_block(region, frame(west_frame, eyes[10]), 7, 3, 10, chunk_bb);
    base.place_block(region, frame(west_frame, eyes[11]), 7, 3, 11, chunk_bb);
    if all_eyes {
        let portal = s("end_portal");
        for y_z in [
            (4, 9),
            (5, 9),
            (6, 9),
            (4, 10),
            (5, 10),
            (6, 10),
            (4, 11),
            (5, 11),
            (6, 11),
        ] {
            base.place_block(region, portal, y_z.0, 3, y_z.1, chunk_bb);
        }
    }
    let _ = cave;
    if !*has_placed_spawner {
        let pos = base.world_pos(5, 3, 6);
        if chunk_bb.is_inside_pos(pos) {
            *has_placed_spawner = true;
            region.set_block_with_flags(pos.x, pos.y, pos.z, s("spawner"), 2);
        }
    }
}

fn post_process_prison_hall<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
) {
    let cave = cave_air();
    let bars_ns = st("iron_bars", &[("north", "true"), ("south", "true")]);
    let bars_nse = st(
        "iron_bars",
        &[("north", "true"), ("south", "true"), ("east", "true")],
    );
    let bars_we = st("iron_bars", &[("west", "true"), ("east", "true")]);
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 8, 4, 10, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 1, 1, 0);
    base.generate_box(region, chunk_bb, 1, 1, 10, 3, 3, 10, cave, cave, false);
    gen_box_sel(base, region, chunk_bb, 4, 1, 1, 4, 3, 1, false, random);
    gen_box_sel(base, region, chunk_bb, 4, 1, 3, 4, 3, 3, false, random);
    gen_box_sel(base, region, chunk_bb, 4, 1, 7, 4, 3, 7, false, random);
    gen_box_sel(base, region, chunk_bb, 4, 1, 9, 4, 3, 9, false, random);
    for y in 1..=3 {
        base.place_block(region, bars_ns, 4, y, 4, chunk_bb);
        base.place_block(region, bars_nse, 4, y, 5, chunk_bb);
        base.place_block(region, bars_ns, 4, y, 6, chunk_bb);
        base.place_block(region, bars_we, 5, y, 5, chunk_bb);
        base.place_block(region, bars_we, 6, y, 5, chunk_bb);
        base.place_block(region, bars_we, 7, y, 5, chunk_bb);
    }
    base.place_block(region, bars_ns, 4, 3, 2, chunk_bb);
    base.place_block(region, bars_ns, 4, 3, 8, chunk_bb);
    let door_bottom = st("iron_door", &[("facing", "west")]);
    let door_top = st("iron_door", &[("facing", "west"), ("half", "upper")]);
    base.place_block(region, door_bottom, 4, 1, 2, chunk_bb);
    base.place_block(region, door_top, 4, 2, 2, chunk_bb);
    base.place_block(region, door_bottom, 4, 1, 8, chunk_bb);
    base.place_block(region, door_top, 4, 2, 8, chunk_bb);
}

fn post_process_room_crossing<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
    room_type: i32,
) {
    let cave = cave_air();
    let stone = s("stone_bricks");
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 10, 6, 10, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 4, 1, 0);
    base.generate_box(region, chunk_bb, 4, 1, 10, 6, 3, 10, cave, cave, false);
    base.generate_box(region, chunk_bb, 0, 1, 4, 0, 3, 6, cave, cave, false);
    base.generate_box(region, chunk_bb, 10, 1, 4, 10, 3, 6, cave, cave, false);
    match room_type {
        0 => {
            for y in 1..=3 {
                base.place_block(region, stone, 5, y, 5, chunk_bb);
            }
            base.place_block(region, wall_torch("west"), 4, 3, 5, chunk_bb);
            base.place_block(region, wall_torch("east"), 6, 3, 5, chunk_bb);
            base.place_block(region, wall_torch("south"), 5, 3, 4, chunk_bb);
            base.place_block(region, wall_torch("north"), 5, 3, 6, chunk_bb);
            let slab = s("smooth_stone_slab");
            for (x, z) in [
                (4, 4),
                (4, 5),
                (4, 6),
                (6, 4),
                (6, 5),
                (6, 6),
                (5, 4),
                (5, 6),
            ] {
                base.place_block(region, slab, x, 1, z, chunk_bb);
            }
        }
        1 => {
            for i in 0..5 {
                base.place_block(region, stone, 3, 1, 3 + i, chunk_bb);
                base.place_block(region, stone, 7, 1, 3 + i, chunk_bb);
                base.place_block(region, stone, 3 + i, 1, 3, chunk_bb);
                base.place_block(region, stone, 3 + i, 1, 7, chunk_bb);
            }
            for y in 1..=3 {
                base.place_block(region, stone, 5, y, 5, chunk_bb);
            }
            base.place_block(region, s("water"), 5, 4, 5, chunk_bb);
        }
        2 => {
            let cobble = s("cobblestone");
            for z in 1..=9 {
                base.place_block(region, cobble, 1, 3, z, chunk_bb);
                base.place_block(region, cobble, 9, 3, z, chunk_bb);
            }
            for x in 1..=9 {
                base.place_block(region, cobble, x, 3, 1, chunk_bb);
                base.place_block(region, cobble, x, 3, 9, chunk_bb);
            }
            for (x, y, z) in [
                (5, 1, 4),
                (5, 1, 6),
                (5, 3, 4),
                (5, 3, 6),
                (4, 1, 5),
                (6, 1, 5),
                (4, 3, 5),
                (6, 3, 5),
            ] {
                base.place_block(region, cobble, x, y, z, chunk_bb);
            }
            for y in 1..=3 {
                base.place_block(region, cobble, 4, y, 4, chunk_bb);
                base.place_block(region, cobble, 6, y, 4, chunk_bb);
                base.place_block(region, cobble, 4, y, 6, chunk_bb);
                base.place_block(region, cobble, 6, y, 6, chunk_bb);
            }
            base.place_block(region, s("wall_torch"), 5, 3, 5, chunk_bb);
            let planks = s("oak_planks");
            for z in 2..=8 {
                base.place_block(region, planks, 2, 3, z, chunk_bb);
                base.place_block(region, planks, 3, 3, z, chunk_bb);
                if z <= 3 || z >= 7 {
                    base.place_block(region, planks, 4, 3, z, chunk_bb);
                    base.place_block(region, planks, 5, 3, z, chunk_bb);
                    base.place_block(region, planks, 6, 3, z, chunk_bb);
                }
                base.place_block(region, planks, 7, 3, z, chunk_bb);
                base.place_block(region, planks, 8, 3, z, chunk_bb);
            }
            let ladder = st("ladder", &[("facing", "west")]);
            base.place_block(region, ladder, 9, 1, 3, chunk_bb);
            base.place_block(region, ladder, 9, 2, 3, chunk_bb);
            base.place_block(region, ladder, 9, 3, 3, chunk_bb);
            base.create_chest_local(region, chunk_bb, random, 3, 4, 8, None);
        }
        _ => {}
    }
}

fn post_process_stairs_down<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
) {
    let stone = s("stone_bricks");
    let slab = s("smooth_stone_slab");
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 4, 10, 4, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 1, 7, 0);
    generate_small_door(
        base,
        region,
        random,
        chunk_bb,
        SmallDoorType::Opening,
        1,
        1,
        4,
    );
    for (x, y, z, state) in [
        (2, 6, 1, stone),
        (1, 5, 1, stone),
        (1, 6, 1, slab),
        (1, 5, 2, stone),
        (1, 4, 3, stone),
        (1, 5, 3, slab),
        (2, 4, 3, stone),
        (3, 3, 3, stone),
        (3, 4, 3, slab),
        (3, 3, 2, stone),
        (3, 2, 1, stone),
        (3, 3, 1, slab),
        (2, 2, 1, stone),
        (1, 1, 1, stone),
        (1, 2, 1, slab),
        (1, 1, 2, stone),
        (1, 1, 3, slab),
    ] {
        base.place_block(region, state, x, y, z, chunk_bb);
    }
}

fn post_process_straight<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
    left_child: bool,
    right_child: bool,
) {
    let cave = cave_air();
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 4, 4, 6, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 1, 1, 0);
    generate_small_door(
        base,
        region,
        random,
        chunk_bb,
        SmallDoorType::Opening,
        1,
        1,
        6,
    );
    let east_torch = wall_torch("east");
    let west_torch = wall_torch("west");
    base.maybe_generate_block(region, chunk_bb, random, 0.1, 1, 2, 1, east_torch);
    base.maybe_generate_block(region, chunk_bb, random, 0.1, 3, 2, 1, west_torch);
    base.maybe_generate_block(region, chunk_bb, random, 0.1, 1, 2, 5, east_torch);
    base.maybe_generate_block(region, chunk_bb, random, 0.1, 3, 2, 5, west_torch);
    if left_child {
        base.generate_box(region, chunk_bb, 0, 1, 2, 0, 3, 4, cave, cave, false);
    }
    if right_child {
        base.generate_box(region, chunk_bb, 4, 1, 2, 4, 3, 4, cave, cave, false);
    }
}

fn post_process_straight_stairs_down<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    entry_door: SmallDoorType,
) {
    let stone = s("stone_bricks");
    gen_box_sel(base, region, chunk_bb, 0, 0, 0, 4, 10, 7, true, random);
    generate_small_door(base, region, random, chunk_bb, entry_door, 1, 7, 0);
    generate_small_door(
        base,
        region,
        random,
        chunk_bb,
        SmallDoorType::Opening,
        1,
        1,
        7,
    );
    let stairs = st("cobblestone_stairs", &[("facing", "south")]);
    for i in 0..6 {
        base.place_block(region, stairs, 1, 6 - i, 1 + i, chunk_bb);
        base.place_block(region, stairs, 2, 6 - i, 1 + i, chunk_bb);
        base.place_block(region, stairs, 3, 6 - i, 1 + i, chunk_bb);
        if i < 5 {
            base.place_block(region, stone, 1, 5 - i, 1 + i, chunk_bb);
            base.place_block(region, stone, 2, 5 - i, 1 + i, chunk_bb);
            base.place_block(region, stone, 3, 5 - i, 1 + i, chunk_bb);
        }
    }
}

pub(crate) fn post_process_piece<const N: usize>(
    piece: &Rc<RefCell<StrongholdPiece>>,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
) {
    let mut p = piece.borrow_mut();
    let base = p.base;
    let entry_door = p.entry_door;
    match &mut p.kind {
        StrongholdKind::Start(_) => {
            post_process_stairs_down(&base, region, random, chunk_bb, entry_door);
        }
        StrongholdKind::ChestCorridor { has_placed_chest } => {
            post_process_chest_corridor(
                &base,
                region,
                random,
                chunk_bb,
                entry_door,
                has_placed_chest,
            );
        }
        StrongholdKind::FillerCorridor { steps } => {
            post_process_filler(&base, region, chunk_bb, *steps);
        }
        StrongholdKind::FiveCrossing {
            left_low,
            left_high,
            right_low,
            right_high,
        } => {
            post_process_five_crossing(
                &base,
                region,
                random,
                chunk_bb,
                entry_door,
                *left_low,
                *left_high,
                *right_low,
                *right_high,
            );
        }
        StrongholdKind::LeftTurn => {
            post_process_turn(&base, region, random, chunk_bb, entry_door, true);
        }
        StrongholdKind::RightTurn => {
            post_process_turn(&base, region, random, chunk_bb, entry_door, false);
        }
        StrongholdKind::Library { is_tall } => {
            post_process_library(&base, region, random, chunk_bb, entry_door, *is_tall);
        }
        StrongholdKind::PortalRoom { has_placed_spawner } => {
            post_process_portal_room(&base, region, random, chunk_bb, has_placed_spawner);
        }
        StrongholdKind::PrisonHall => {
            post_process_prison_hall(&base, region, random, chunk_bb, entry_door);
        }
        StrongholdKind::RoomCrossing { room_type } => {
            post_process_room_crossing(&base, region, random, chunk_bb, entry_door, *room_type);
        }
        StrongholdKind::StairsDown { .. } => {
            post_process_stairs_down(&base, region, random, chunk_bb, entry_door);
        }
        StrongholdKind::Straight {
            left_child,
            right_child,
        } => {
            post_process_straight(
                &base,
                region,
                random,
                chunk_bb,
                entry_door,
                *left_child,
                *right_child,
            );
        }
        StrongholdKind::StraightStairsDown => {
            post_process_straight_stairs_down(&base, region, random, chunk_bb, entry_door);
        }
    }
}
