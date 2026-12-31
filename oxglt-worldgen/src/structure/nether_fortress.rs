//! Nether fortress structure and pieces (Minecraft 26.4.1).

use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks;
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::Direction;
use crate::math::{LegacyRandom, RandomSource};

use super::bbox::BBox;
use super::piece_base::PieceBase;
use super::world::{GenerationStub, StructureContext};

const MAX_DEPTH: i32 = 30;

macro_rules! gb {
    ($b:expr, $r:expr, $bb:expr, $x0:expr, $y0:expr, $z0:expr, $x1:expr, $y1:expr, $z1:expr, $s:expr) => {
        $b.generate_box($r, $bb, $x0, $y0, $z0, $x1, $y1, $z1, $s, $s, false)
    };
}
macro_rules! pb {
    ($b:expr, $r:expr, $bb:expr, $s:expr, $x:expr, $y:expr, $z:expr) => {
        $b.place_block($r, $s, $x, $y, $z, $bb)
    };
}
macro_rules! fill {
    ($b:expr, $r:expr, $bb:expr, $s:expr, $x:expr, $y:expr, $z:expr) => {
        $b.fill_column_down($r, $s, $x, $y, $z, $bb)
    };
}

fn nb() -> u16 {
    blocks::default_state("nether_bricks")
}
fn fence(parts: &[&str]) -> u16 {
    let mut s = blocks::default_state("nether_brick_fence");
    for p in parts {
        s = blocks::with_property(s, p, "true");
    }
    s
}
fn stairs(facing: &str) -> u16 {
    blocks::with_property(
        blocks::default_state("nether_brick_stairs"),
        "facing",
        facing,
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PieceWeightKind {
    BridgeStraight,
    BridgeCrossing,
    RoomCrossing,
    StairsRoom,
    MonsterThrone,
    CastleEntrance,
    CastleSmallCorridor,
    CastleSmallCorridorCrossing,
    CastleSmallCorridorRightTurn,
    CastleSmallCorridorLeftTurn,
    CastleCorridorStairs,
    CastleCorridorTBalcony,
    CastleStalkRoom,
}

#[derive(Clone, Copy)]
struct PieceWeight {
    kind: PieceWeightKind,
    weight: i32,
    place_count: i32,
    max_place_count: i32,
    allow_in_row: bool,
}

impl PieceWeight {
    fn do_place(&self, _depth: i32) -> bool {
        self.max_place_count == 0 || self.place_count < self.max_place_count
    }
    fn is_valid(&self) -> bool {
        self.max_place_count == 0 || self.place_count < self.max_place_count
    }
}

enum FortressKind {
    BridgeCrossing,
    BridgeEndFiller { self_seed: i32 },
    BridgeStraight,
    CastleCorridorStairs,
    CastleCorridorTBalcony,
    CastleEntrance,
    CastleSmallCorridorCrossing,
    CastleSmallCorridorLeftTurn { is_needing_chest: bool },
    CastleSmallCorridorPiece,
    CastleSmallCorridorRightTurn { is_needing_chest: bool },
    CastleStalkRoom,
    MonsterThrone { has_placed_spawner: bool },
    RoomCrossing,
    StairsRoom,
}

pub struct FortressPiece {
    base: PieceBase,
    gen_depth: i32,
    kind: FortressKind,
}

impl FortressPiece {
    pub(crate) fn bbox(&self) -> BBox {
        self.base.bbox
    }
    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.base.move_by(dx, dy, dz);
    }
    fn is_ok_box(bbox: &BBox) -> bool {
        bbox.min_y > 10
    }
}

struct FortressGen {
    pieces: Vec<Rc<RefCell<FortressPiece>>>,
    pending: Vec<Rc<RefCell<FortressPiece>>>,
    bridge_weights: Vec<PieceWeight>,
    castle_weights: Vec<PieceWeight>,
    previous_piece: Option<PieceWeightKind>,
    start_min_x: i32,
    start_min_z: i32,
}

impl FortressGen {
    fn new(_seed: i64) -> Self {
        Self {
            pieces: Vec::new(),
            pending: Vec::new(),
            bridge_weights: vec![
                PieceWeight {
                    kind: PieceWeightKind::BridgeStraight,
                    weight: 30,
                    place_count: 0,
                    max_place_count: 0,
                    allow_in_row: true,
                },
                PieceWeight {
                    kind: PieceWeightKind::BridgeCrossing,
                    weight: 10,
                    place_count: 0,
                    max_place_count: 4,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::RoomCrossing,
                    weight: 10,
                    place_count: 0,
                    max_place_count: 4,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::StairsRoom,
                    weight: 10,
                    place_count: 0,
                    max_place_count: 3,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::MonsterThrone,
                    weight: 5,
                    place_count: 0,
                    max_place_count: 2,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::CastleEntrance,
                    weight: 5,
                    place_count: 0,
                    max_place_count: 1,
                    allow_in_row: false,
                },
            ],
            castle_weights: vec![
                PieceWeight {
                    kind: PieceWeightKind::CastleSmallCorridor,
                    weight: 25,
                    place_count: 0,
                    max_place_count: 0,
                    allow_in_row: true,
                },
                PieceWeight {
                    kind: PieceWeightKind::CastleSmallCorridorCrossing,
                    weight: 15,
                    place_count: 0,
                    max_place_count: 5,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::CastleSmallCorridorRightTurn,
                    weight: 5,
                    place_count: 0,
                    max_place_count: 10,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::CastleSmallCorridorLeftTurn,
                    weight: 5,
                    place_count: 0,
                    max_place_count: 10,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::CastleCorridorStairs,
                    weight: 10,
                    place_count: 0,
                    max_place_count: 3,
                    allow_in_row: true,
                },
                PieceWeight {
                    kind: PieceWeightKind::CastleCorridorTBalcony,
                    weight: 7,
                    place_count: 0,
                    max_place_count: 2,
                    allow_in_row: false,
                },
                PieceWeight {
                    kind: PieceWeightKind::CastleStalkRoom,
                    weight: 5,
                    place_count: 0,
                    max_place_count: 2,
                    allow_in_row: false,
                },
            ],
            previous_piece: None,
            start_min_x: 0,
            start_min_z: 0,
        }
    }

    fn collision(&self, bbox: &BBox) -> bool {
        self.pieces
            .iter()
            .any(|p| p.borrow().bbox().intersects(bbox))
    }

    fn make_piece(
        &self,
        kind: FortressKind,
        bbox: BBox,
        direction: Direction,
        gen_depth: i32,
    ) -> Rc<RefCell<FortressPiece>> {
        Rc::new(RefCell::new(FortressPiece {
            base: PieceBase::new(bbox, Some(direction)),
            gen_depth,
            kind,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn create_piece(
        &mut self,
        kind: PieceWeightKind,
        random: &mut dyn RandomSource,
        foot_x: i32,
        foot_y: i32,
        foot_z: i32,
        direction: Direction,
        gen_depth: i32,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        let bbox = match kind {
            PieceWeightKind::BridgeStraight => {
                BBox::orient_box(foot_x, foot_y, foot_z, -1, -3, 0, 5, 10, 19, direction)
            }
            PieceWeightKind::BridgeCrossing => {
                BBox::orient_box(foot_x, foot_y, foot_z, -8, -3, 0, 19, 10, 19, direction)
            }
            PieceWeightKind::RoomCrossing => {
                BBox::orient_box(foot_x, foot_y, foot_z, -2, 0, 0, 7, 9, 7, direction)
            }
            PieceWeightKind::StairsRoom => {
                BBox::orient_box(foot_x, foot_y, foot_z, -2, 0, 0, 7, 11, 7, direction)
            }
            PieceWeightKind::MonsterThrone => {
                BBox::orient_box(foot_x, foot_y, foot_z, -2, 0, 0, 7, 8, 9, direction)
            }
            PieceWeightKind::CastleEntrance => {
                BBox::orient_box(foot_x, foot_y, foot_z, -5, -3, 0, 13, 14, 13, direction)
            }
            PieceWeightKind::CastleSmallCorridor => {
                BBox::orient_box(foot_x, foot_y, foot_z, -1, 0, 0, 5, 7, 5, direction)
            }
            PieceWeightKind::CastleSmallCorridorCrossing => {
                BBox::orient_box(foot_x, foot_y, foot_z, -1, 0, 0, 5, 7, 5, direction)
            }
            PieceWeightKind::CastleSmallCorridorRightTurn => {
                BBox::orient_box(foot_x, foot_y, foot_z, -1, 0, 0, 5, 7, 5, direction)
            }
            PieceWeightKind::CastleSmallCorridorLeftTurn => {
                BBox::orient_box(foot_x, foot_y, foot_z, -1, 0, 0, 5, 7, 5, direction)
            }
            PieceWeightKind::CastleCorridorStairs => {
                BBox::orient_box(foot_x, foot_y, foot_z, -1, -7, 0, 5, 14, 10, direction)
            }
            PieceWeightKind::CastleCorridorTBalcony => {
                BBox::orient_box(foot_x, foot_y, foot_z, -3, 0, 0, 9, 7, 9, direction)
            }
            PieceWeightKind::CastleStalkRoom => {
                BBox::orient_box(foot_x, foot_y, foot_z, -5, -3, 0, 13, 14, 13, direction)
            }
        };
        if !FortressPiece::is_ok_box(&bbox) || self.collision(&bbox) {
            return None;
        }
        let fk = match kind {
            PieceWeightKind::BridgeStraight => FortressKind::BridgeStraight,
            PieceWeightKind::BridgeCrossing => FortressKind::BridgeCrossing,
            PieceWeightKind::RoomCrossing => FortressKind::RoomCrossing,
            PieceWeightKind::StairsRoom => FortressKind::StairsRoom,
            PieceWeightKind::MonsterThrone => FortressKind::MonsterThrone {
                has_placed_spawner: false,
            },
            PieceWeightKind::CastleEntrance => FortressKind::CastleEntrance,
            PieceWeightKind::CastleSmallCorridor => FortressKind::CastleSmallCorridorPiece,
            PieceWeightKind::CastleSmallCorridorCrossing => {
                FortressKind::CastleSmallCorridorCrossing
            }
            PieceWeightKind::CastleSmallCorridorRightTurn => {
                let chest = random.next_int_bound(3) == 0;
                FortressKind::CastleSmallCorridorRightTurn {
                    is_needing_chest: chest,
                }
            }
            PieceWeightKind::CastleSmallCorridorLeftTurn => {
                let chest = random.next_int_bound(3) == 0;
                FortressKind::CastleSmallCorridorLeftTurn {
                    is_needing_chest: chest,
                }
            }
            PieceWeightKind::CastleCorridorStairs => FortressKind::CastleCorridorStairs,
            PieceWeightKind::CastleCorridorTBalcony => FortressKind::CastleCorridorTBalcony,
            PieceWeightKind::CastleStalkRoom => FortressKind::CastleStalkRoom,
        };
        Some(self.make_piece(fk, bbox, direction, gen_depth))
    }

    fn create_bridge_end_filler(
        &mut self,
        random: &mut dyn RandomSource,
        foot_x: i32,
        foot_y: i32,
        foot_z: i32,
        direction: Direction,
        gen_depth: i32,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        let bbox = BBox::orient_box(foot_x, foot_y, foot_z, -1, -3, 0, 5, 10, 8, direction);
        if !FortressPiece::is_ok_box(&bbox) || self.collision(&bbox) {
            return None;
        }
        let self_seed = random.next_int();
        Some(self.make_piece(
            FortressKind::BridgeEndFiller { self_seed },
            bbox,
            direction,
            gen_depth,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn create_by_kind(
        &mut self,
        kind: PieceWeightKind,
        random: &mut dyn RandomSource,
        foot_x: i32,
        foot_y: i32,
        foot_z: i32,
        direction: Direction,
        gen_depth: i32,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        self.create_piece(kind, random, foot_x, foot_y, foot_z, direction, gen_depth)
    }

    fn update_piece_weight(weights: &[PieceWeight]) -> i32 {
        let mut has_any = false;
        let mut total = 0;
        for p in weights {
            if p.max_place_count > 0 && p.place_count < p.max_place_count {
                has_any = true;
            }
            total += p.weight;
        }
        if has_any {
            total
        } else {
            -1
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn generate_piece(
        &mut self,
        is_castle: bool,
        random: &mut dyn RandomSource,
        foot_x: i32,
        foot_y: i32,
        foot_z: i32,
        direction: Direction,
        depth: i32,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        let mut weights = if is_castle {
            core::mem::take(&mut self.castle_weights)
        } else {
            core::mem::take(&mut self.bridge_weights)
        };
        let total_weight = Self::update_piece_weight(&weights);
        let do_stuff = total_weight > 0 && depth <= MAX_DEPTH;
        let mut attempts = 0;
        let mut result = None;
        while attempts < 5 && do_stuff {
            attempts += 1;
            let mut weight_selection = random.next_int_bound(total_weight);
            let mut idx = 0;
            while idx < weights.len() {
                let w = weights[idx];
                weight_selection -= w.weight;
                if weight_selection < 0 {
                    let prev = self.previous_piece == Some(w.kind);
                    if !w.do_place(depth) || (prev && !w.allow_in_row) {
                        break;
                    }
                    if let Some(piece) = self
                        .create_by_kind(w.kind, random, foot_x, foot_y, foot_z, direction, depth)
                    {
                        weights[idx].place_count += 1;
                        self.previous_piece = Some(w.kind);
                        if !weights[idx].is_valid() {
                            weights.remove(idx);
                        }
                        result = Some(piece);
                        break;
                    }
                }
                idx += 1;
            }
            if result.is_some() {
                break;
            }
        }
        if result.is_none() {
            result =
                self.create_bridge_end_filler(random, foot_x, foot_y, foot_z, direction, depth);
        }
        if is_castle {
            self.castle_weights = weights;
        } else {
            self.bridge_weights = weights;
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn generate_and_add_piece(
        &mut self,
        random: &mut dyn RandomSource,
        foot_x: i32,
        foot_y: i32,
        foot_z: i32,
        direction: Direction,
        depth: i32,
        is_castle: bool,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        if (foot_x - self.start_min_x).abs() <= 112 && (foot_z - self.start_min_z).abs() <= 112 {
            let new_piece = self.generate_piece(
                is_castle,
                random,
                foot_x,
                foot_y,
                foot_z,
                direction,
                depth + 1,
            );
            if let Some(np) = &new_piece {
                self.pieces.push(np.clone());
                self.pending.push(np.clone());
            }
            new_piece
        } else {
            self.create_bridge_end_filler(random, foot_x, foot_y, foot_z, direction, depth)
        }
    }

    fn generate_child_forward(
        &mut self,
        piece: &Rc<RefCell<FortressPiece>>,
        random: &mut dyn RandomSource,
        x_off: i32,
        y_off: i32,
        is_castle: bool,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        let (bbox, orient, gen_depth) = {
            let p = piece.borrow();
            (p.base.bbox, p.base.orientation, p.gen_depth)
        };
        let orientation = orient?;
        let (fx, fy, fz, dir) = match orientation {
            Direction::North => (
                bbox.min_x + x_off,
                bbox.min_y + y_off,
                bbox.min_z - 1,
                orientation,
            ),
            Direction::South => (
                bbox.min_x + x_off,
                bbox.min_y + y_off,
                bbox.max_z + 1,
                orientation,
            ),
            Direction::West => (
                bbox.min_x - 1,
                bbox.min_y + y_off,
                bbox.min_z + x_off,
                orientation,
            ),
            Direction::East => (
                bbox.max_x + 1,
                bbox.min_y + y_off,
                bbox.min_z + x_off,
                orientation,
            ),
            _ => return None,
        };
        self.generate_and_add_piece(random, fx, fy, fz, dir, gen_depth, is_castle)
    }

    fn generate_child_left(
        &mut self,
        piece: &Rc<RefCell<FortressPiece>>,
        random: &mut dyn RandomSource,
        y_off: i32,
        z_off: i32,
        is_castle: bool,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        let (bbox, orient, gen_depth) = {
            let p = piece.borrow();
            (p.base.bbox, p.base.orientation, p.gen_depth)
        };
        let orientation = orient?;
        let (fx, fy, fz, dir) = match orientation {
            Direction::North | Direction::South => (
                bbox.min_x - 1,
                bbox.min_y + y_off,
                bbox.min_z + z_off,
                Direction::West,
            ),
            Direction::West | Direction::East => (
                bbox.min_x + z_off,
                bbox.min_y + y_off,
                bbox.min_z - 1,
                Direction::North,
            ),
            _ => return None,
        };
        self.generate_and_add_piece(random, fx, fy, fz, dir, gen_depth, is_castle)
    }

    fn generate_child_right(
        &mut self,
        piece: &Rc<RefCell<FortressPiece>>,
        random: &mut dyn RandomSource,
        y_off: i32,
        z_off: i32,
        is_castle: bool,
    ) -> Option<Rc<RefCell<FortressPiece>>> {
        let (bbox, orient, gen_depth) = {
            let p = piece.borrow();
            (p.base.bbox, p.base.orientation, p.gen_depth)
        };
        let orientation = orient?;
        let (fx, fy, fz, dir) = match orientation {
            Direction::North | Direction::South => (
                bbox.max_x + 1,
                bbox.min_y + y_off,
                bbox.min_z + z_off,
                Direction::East,
            ),
            Direction::West | Direction::East => (
                bbox.min_x + z_off,
                bbox.min_y + y_off,
                bbox.max_z + 1,
                Direction::South,
            ),
            _ => return None,
        };
        self.generate_and_add_piece(random, fx, fy, fz, dir, gen_depth, is_castle)
    }

    fn add_children(&mut self, piece: &Rc<RefCell<FortressPiece>>, random: &mut dyn RandomSource) {
        let kind_tag = {
            let p = piece.borrow();
            match p.kind {
                FortressKind::BridgeCrossing => 0,
                FortressKind::BridgeStraight => 1,
                FortressKind::CastleCorridorStairs => 2,
                FortressKind::CastleCorridorTBalcony => 3,
                FortressKind::CastleEntrance => 4,
                FortressKind::CastleSmallCorridorCrossing => 5,
                FortressKind::CastleSmallCorridorLeftTurn { .. } => 6,
                FortressKind::CastleSmallCorridorPiece => 7,
                FortressKind::CastleSmallCorridorRightTurn { .. } => 8,
                FortressKind::CastleStalkRoom => 9,
                FortressKind::RoomCrossing => 10,
                FortressKind::StairsRoom => 11,
                FortressKind::BridgeEndFiller { .. } | FortressKind::MonsterThrone { .. } => 12,
            }
        };
        match kind_tag {
            0 => {
                self.generate_child_forward(piece, random, 8, 3, false);
                self.generate_child_left(piece, random, 3, 8, false);
                self.generate_child_right(piece, random, 3, 8, false);
            }
            1 => {
                self.generate_child_forward(piece, random, 1, 3, false);
            }
            2 => {
                self.generate_child_forward(piece, random, 1, 0, true);
            }
            3 => {
                let orientation = piece.borrow().base.orientation;
                let z_off = if matches!(orientation, Some(Direction::West) | Some(Direction::North))
                {
                    5
                } else {
                    1
                };
                let cond1 = random.next_int_bound(8) > 0;
                self.generate_child_left(piece, random, 0, z_off, cond1);
                let cond2 = random.next_int_bound(8) > 0;
                self.generate_child_right(piece, random, 0, z_off, cond2);
            }
            4 => {
                self.generate_child_forward(piece, random, 5, 3, true);
            }
            5 => {
                self.generate_child_forward(piece, random, 1, 0, true);
                self.generate_child_left(piece, random, 0, 1, true);
                self.generate_child_right(piece, random, 0, 1, true);
            }
            6 => {
                self.generate_child_left(piece, random, 0, 1, true);
            }
            7 => {
                self.generate_child_forward(piece, random, 1, 0, true);
            }
            8 => {
                self.generate_child_right(piece, random, 0, 1, true);
            }
            9 => {
                self.generate_child_forward(piece, random, 5, 3, true);
                self.generate_child_forward(piece, random, 5, 11, true);
            }
            10 => {
                self.generate_child_forward(piece, random, 2, 0, false);
                self.generate_child_left(piece, random, 0, 2, false);
                self.generate_child_right(piece, random, 0, 2, false);
            }
            11 => {
                self.generate_child_right(piece, random, 6, 2, false);
            }
            _ => {}
        }
    }
}

pub(crate) fn find_fortress(context: &mut StructureContext) -> Option<GenerationStub> {
    let chunk_min_x = context.chunk_x * 16;
    let chunk_min_z = context.chunk_z * 16;
    let start_pos = Pos::new(chunk_min_x, 64, chunk_min_z);
    let direction = Direction::HORIZONTAL[context.random.next_int_bound(4) as usize];
    let west = chunk_min_x + 2;
    let north = chunk_min_z + 2;
    let bbox = BBox::new(west, 64, north, west + 18, 64 + 9, north + 18);
    let mut gen = FortressGen::new(context.seed);
    gen.start_min_x = west;
    gen.start_min_z = north;
    let start = Rc::new(RefCell::new(FortressPiece {
        base: PieceBase::new(bbox, Some(direction)),
        gen_depth: 0,
        kind: FortressKind::BridgeCrossing,
    }));
    gen.pieces.push(start.clone());
    let start_min_x = west;
    let start_min_z = north;
    gen.start_min_x = start_min_x;
    gen.start_min_z = start_min_z;
    gen.add_children(&start, &mut context.random);
    while !gen.pending.is_empty() {
        let pos = context.random.next_int_bound(gen.pending.len() as i32) as usize;
        let piece = gen.pending.remove(pos);
        gen.add_children(&piece, &mut context.random);
    }
    // moveInsideHeights(random, 48, 70)
    let mut bbox_all = gen.pieces[0].borrow().bbox();
    for p in gen.pieces.iter().skip(1) {
        bbox_all.encapsulate(&p.borrow().bbox());
    }
    let height_span = 70 - 48 + 1 - bbox_all.y_span();
    let y0 = if height_span > 1 {
        48 + context.random.next_int_bound(height_span)
    } else {
        48
    };
    let dy = y0 - bbox_all.min_y;
    for p in &gen.pieces {
        p.borrow_mut().move_by(0, dy, 0);
    }
    Some(GenerationStub::new(
        start_pos,
        gen.pieces
            .into_iter()
            .map(super::piece::StructurePiece::Fortress)
            .collect(),
    ))
}

impl FortressPiece {
    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
    ) {
        let base = self.base;
        match &mut self.kind {
            FortressKind::BridgeCrossing => {
                gb!(base, region, chunk_bb, 7, 3, 0, 11, 4, 18, nb());
                gb!(base, region, chunk_bb, 0, 3, 7, 18, 4, 11, nb());
                gb!(base, region, chunk_bb, 8, 5, 0, 10, 7, 18, 0);
                gb!(base, region, chunk_bb, 0, 5, 8, 18, 7, 10, 0);
                gb!(base, region, chunk_bb, 7, 5, 0, 7, 5, 7, nb());
                gb!(base, region, chunk_bb, 7, 5, 11, 7, 5, 18, nb());
                gb!(base, region, chunk_bb, 11, 5, 0, 11, 5, 7, nb());
                gb!(base, region, chunk_bb, 11, 5, 11, 11, 5, 18, nb());
                gb!(base, region, chunk_bb, 0, 5, 7, 7, 5, 7, nb());
                gb!(base, region, chunk_bb, 11, 5, 7, 18, 5, 7, nb());
                gb!(base, region, chunk_bb, 0, 5, 11, 7, 5, 11, nb());
                gb!(base, region, chunk_bb, 11, 5, 11, 18, 5, 11, nb());
                gb!(base, region, chunk_bb, 7, 2, 0, 11, 2, 5, nb());
                gb!(base, region, chunk_bb, 7, 2, 13, 11, 2, 18, nb());
                gb!(base, region, chunk_bb, 7, 0, 0, 11, 1, 3, nb());
                gb!(base, region, chunk_bb, 7, 0, 15, 11, 1, 18, nb());
                for x in 7..=11 {
                    for z in 0..=2 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                        fill!(base, region, chunk_bb, nb(), x, -1, 18 - z);
                    }
                }
                gb!(base, region, chunk_bb, 0, 2, 7, 5, 2, 11, nb());
                gb!(base, region, chunk_bb, 13, 2, 7, 18, 2, 11, nb());
                gb!(base, region, chunk_bb, 0, 0, 7, 3, 1, 11, nb());
                gb!(base, region, chunk_bb, 15, 0, 7, 18, 1, 11, nb());
                for x in 0..=2 {
                    for z in 7..=11 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                        fill!(base, region, chunk_bb, nb(), 18 - x, -1, z);
                    }
                }
            }
            FortressKind::BridgeEndFiller { self_seed } => {
                let mut r = LegacyRandom::new(*self_seed as i64);
                for x in 0..=4 {
                    for y in 3..=4 {
                        let z = r.next_int_bound(8);
                        gb!(base, region, chunk_bb, x, y, 0, x, y, z, nb());
                    }
                }
                let z = r.next_int_bound(8);
                gb!(base, region, chunk_bb, 0, 5, 0, 0, 5, z, nb());
                let z = r.next_int_bound(8);
                gb!(base, region, chunk_bb, 4, 5, 0, 4, 5, z, nb());
                for x in 0..=4 {
                    let zx = r.next_int_bound(5);
                    gb!(base, region, chunk_bb, x, 2, 0, x, 2, zx, nb());
                }
                for x in 0..=4 {
                    for y in 0..=1 {
                        let zx = r.next_int_bound(3);
                        gb!(base, region, chunk_bb, x, y, 0, x, y, zx, nb());
                    }
                }
            }
            FortressKind::BridgeStraight => {
                gb!(base, region, chunk_bb, 0, 3, 0, 4, 4, 18, nb());
                gb!(base, region, chunk_bb, 1, 5, 0, 3, 7, 18, 0);
                gb!(base, region, chunk_bb, 0, 5, 0, 0, 5, 18, nb());
                gb!(base, region, chunk_bb, 4, 5, 0, 4, 5, 18, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 4, 2, 5, nb());
                gb!(base, region, chunk_bb, 0, 2, 13, 4, 2, 18, nb());
                gb!(base, region, chunk_bb, 0, 0, 0, 4, 1, 3, nb());
                gb!(base, region, chunk_bb, 0, 0, 15, 4, 1, 18, nb());
                for x in 0..=4 {
                    for z in 0..=2 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                        fill!(base, region, chunk_bb, nb(), x, -1, 18 - z);
                    }
                }
                let nse_fence = fence(&["north", "south", "east"]);
                let nsw_fence = fence(&["north", "south", "west"]);
                gb!(base, region, chunk_bb, 0, 1, 1, 0, 4, 1, nse_fence);
                gb!(base, region, chunk_bb, 0, 3, 4, 0, 4, 4, nse_fence);
                gb!(base, region, chunk_bb, 0, 3, 14, 0, 4, 14, nse_fence);
                gb!(base, region, chunk_bb, 0, 1, 17, 0, 4, 17, nse_fence);
                gb!(base, region, chunk_bb, 4, 1, 1, 4, 4, 1, nsw_fence);
                gb!(base, region, chunk_bb, 4, 3, 4, 4, 4, 4, nsw_fence);
                gb!(base, region, chunk_bb, 4, 3, 14, 4, 4, 14, nsw_fence);
                gb!(base, region, chunk_bb, 4, 1, 17, 4, 4, 17, nsw_fence);
            }
            FortressKind::CastleCorridorStairs => {
                let stair_s = stairs("south");
                let ns_fence = fence(&["north", "south"]);
                for step in 0..=9 {
                    let floor = 1.max(7 - step);
                    let roof = (floor + 5).max(14 - step).min(13);
                    gb!(base, region, chunk_bb, 0, 0, step, 4, floor, step, nb());
                    gb!(
                        base,
                        region,
                        chunk_bb,
                        1,
                        floor + 1,
                        step,
                        3,
                        roof - 1,
                        step,
                        0
                    );
                    if step <= 6 {
                        pb!(base, region, chunk_bb, stair_s, 1, floor + 1, step);
                        pb!(base, region, chunk_bb, stair_s, 2, floor + 1, step);
                        pb!(base, region, chunk_bb, stair_s, 3, floor + 1, step);
                    }
                    gb!(base, region, chunk_bb, 0, roof, step, 4, roof, step, nb());
                    gb!(
                        base,
                        region,
                        chunk_bb,
                        0,
                        floor + 1,
                        step,
                        0,
                        roof - 1,
                        step,
                        nb()
                    );
                    gb!(
                        base,
                        region,
                        chunk_bb,
                        4,
                        floor + 1,
                        step,
                        4,
                        roof - 1,
                        step,
                        nb()
                    );
                    if step & 1 == 0 {
                        gb!(
                            base,
                            region,
                            chunk_bb,
                            0,
                            floor + 2,
                            step,
                            0,
                            floor + 3,
                            step,
                            ns_fence
                        );
                        gb!(
                            base,
                            region,
                            chunk_bb,
                            4,
                            floor + 2,
                            step,
                            4,
                            floor + 3,
                            step,
                            ns_fence
                        );
                    }
                    for x in 0..=4 {
                        fill!(base, region, chunk_bb, nb(), x, -1, step);
                    }
                }
            }
            FortressKind::CastleCorridorTBalcony => {
                let ns_fence = fence(&["north", "south"]);
                let we_fence = fence(&["west", "east"]);
                gb!(base, region, chunk_bb, 0, 0, 0, 8, 1, 8, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 8, 5, 8, 0);
                gb!(base, region, chunk_bb, 0, 6, 0, 8, 6, 5, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 2, 5, 0, nb());
                gb!(base, region, chunk_bb, 6, 2, 0, 8, 5, 0, nb());
                gb!(base, region, chunk_bb, 1, 3, 0, 1, 4, 0, we_fence);
                gb!(base, region, chunk_bb, 7, 3, 0, 7, 4, 0, we_fence);
                gb!(base, region, chunk_bb, 0, 2, 4, 8, 2, 8, nb());
                gb!(base, region, chunk_bb, 1, 1, 4, 2, 2, 4, 0);
                gb!(base, region, chunk_bb, 6, 1, 4, 7, 2, 4, 0);
                gb!(base, region, chunk_bb, 1, 3, 8, 7, 3, 8, we_fence);
                pb!(base, region, chunk_bb, fence(&["east", "south"]), 0, 3, 8);
                pb!(base, region, chunk_bb, fence(&["west", "south"]), 8, 3, 8);
                gb!(base, region, chunk_bb, 0, 3, 6, 0, 3, 7, ns_fence);
                gb!(base, region, chunk_bb, 8, 3, 6, 8, 3, 7, ns_fence);
                gb!(base, region, chunk_bb, 0, 3, 4, 0, 5, 5, nb());
                gb!(base, region, chunk_bb, 8, 3, 4, 8, 5, 5, nb());
                gb!(base, region, chunk_bb, 1, 3, 5, 2, 5, 5, nb());
                gb!(base, region, chunk_bb, 6, 3, 5, 7, 5, 5, nb());
                gb!(base, region, chunk_bb, 1, 4, 5, 1, 5, 5, we_fence);
                gb!(base, region, chunk_bb, 7, 4, 5, 7, 5, 5, we_fence);
                for z in 0..=5 {
                    for x in 0..=8 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
            FortressKind::CastleEntrance => {
                gb!(base, region, chunk_bb, 0, 3, 0, 12, 4, 12, nb());
                gb!(base, region, chunk_bb, 0, 5, 0, 12, 13, 12, 0);
                gb!(base, region, chunk_bb, 0, 5, 0, 1, 12, 12, nb());
                gb!(base, region, chunk_bb, 11, 5, 0, 12, 12, 12, nb());
                gb!(base, region, chunk_bb, 2, 5, 11, 4, 12, 12, nb());
                gb!(base, region, chunk_bb, 8, 5, 11, 10, 12, 12, nb());
                gb!(base, region, chunk_bb, 5, 9, 11, 7, 12, 12, nb());
                gb!(base, region, chunk_bb, 2, 5, 0, 4, 12, 1, nb());
                gb!(base, region, chunk_bb, 8, 5, 0, 10, 12, 1, nb());
                gb!(base, region, chunk_bb, 5, 9, 0, 7, 12, 1, nb());
                gb!(base, region, chunk_bb, 2, 11, 2, 10, 12, 10, nb());
                gb!(
                    base,
                    region,
                    chunk_bb,
                    5,
                    8,
                    0,
                    7,
                    8,
                    0,
                    blocks::default_state("nether_brick_fence")
                );
                let we_fence = fence(&["west", "east"]);
                let ns_fence = fence(&["north", "south"]);
                let mut i = 1;
                while i <= 11 {
                    gb!(base, region, chunk_bb, i, 10, 0, i, 11, 0, we_fence);
                    gb!(base, region, chunk_bb, i, 10, 12, i, 11, 12, we_fence);
                    gb!(base, region, chunk_bb, 0, 10, i, 0, 11, i, ns_fence);
                    gb!(base, region, chunk_bb, 12, 10, i, 12, 11, i, ns_fence);
                    pb!(base, region, chunk_bb, nb(), i, 13, 0);
                    pb!(base, region, chunk_bb, nb(), i, 13, 12);
                    pb!(base, region, chunk_bb, nb(), 0, 13, i);
                    pb!(base, region, chunk_bb, nb(), 12, 13, i);
                    if i != 11 {
                        pb!(base, region, chunk_bb, we_fence, i + 1, 13, 0);
                        pb!(base, region, chunk_bb, we_fence, i + 1, 13, 12);
                        pb!(base, region, chunk_bb, ns_fence, 0, 13, i + 1);
                        pb!(base, region, chunk_bb, ns_fence, 12, 13, i + 1);
                    }
                    i += 2;
                }
                pb!(base, region, chunk_bb, fence(&["north", "east"]), 0, 13, 0);
                pb!(base, region, chunk_bb, fence(&["south", "east"]), 0, 13, 12);
                pb!(
                    base,
                    region,
                    chunk_bb,
                    fence(&["south", "west"]),
                    12,
                    13,
                    12
                );
                pb!(base, region, chunk_bb, fence(&["north", "west"]), 12, 13, 0);
                let nsw = fence(&["north", "south", "west"]);
                let nse = fence(&["north", "south", "east"]);
                let mut z = 3;
                while z <= 9 {
                    gb!(base, region, chunk_bb, 1, 7, z, 1, 8, z, nsw);
                    gb!(base, region, chunk_bb, 11, 7, z, 11, 8, z, nse);
                    z += 2;
                }
                gb!(base, region, chunk_bb, 4, 2, 0, 8, 2, 12, nb());
                gb!(base, region, chunk_bb, 0, 2, 4, 12, 2, 8, nb());
                gb!(base, region, chunk_bb, 4, 0, 0, 8, 1, 3, nb());
                gb!(base, region, chunk_bb, 4, 0, 9, 8, 1, 12, nb());
                gb!(base, region, chunk_bb, 0, 0, 4, 3, 1, 8, nb());
                gb!(base, region, chunk_bb, 9, 0, 4, 12, 1, 8, nb());
                for x in 4..=8 {
                    for z in 0..=2 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                        fill!(base, region, chunk_bb, nb(), x, -1, 12 - z);
                    }
                }
                for x in 0..=2 {
                    for z in 4..=8 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                        fill!(base, region, chunk_bb, nb(), 12 - x, -1, z);
                    }
                }
                gb!(base, region, chunk_bb, 5, 5, 5, 7, 5, 7, nb());
                gb!(base, region, chunk_bb, 6, 1, 6, 6, 4, 6, 0);
                pb!(base, region, chunk_bb, nb(), 6, 0, 6);
                pb!(
                    base,
                    region,
                    chunk_bb,
                    blocks::default_state("lava"),
                    6,
                    5,
                    6
                );
            }
            FortressKind::CastleSmallCorridorCrossing => {
                gb!(base, region, chunk_bb, 0, 0, 0, 4, 1, 4, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 4, 5, 4, 0);
                gb!(base, region, chunk_bb, 0, 2, 0, 0, 5, 0, nb());
                gb!(base, region, chunk_bb, 4, 2, 0, 4, 5, 0, nb());
                gb!(base, region, chunk_bb, 0, 2, 4, 0, 5, 4, nb());
                gb!(base, region, chunk_bb, 4, 2, 4, 4, 5, 4, nb());
                gb!(base, region, chunk_bb, 0, 6, 0, 4, 6, 4, nb());
                for x in 0..=4 {
                    for z in 0..=4 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
            FortressKind::CastleSmallCorridorLeftTurn { is_needing_chest } => {
                gb!(base, region, chunk_bb, 0, 0, 0, 4, 1, 4, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 4, 5, 4, 0);
                let we_fence = fence(&["west", "east"]);
                let ns_fence = fence(&["north", "south"]);
                gb!(base, region, chunk_bb, 4, 2, 0, 4, 5, 4, nb());
                gb!(base, region, chunk_bb, 4, 3, 1, 4, 4, 1, ns_fence);
                gb!(base, region, chunk_bb, 4, 3, 3, 4, 4, 3, ns_fence);
                gb!(base, region, chunk_bb, 0, 2, 0, 0, 5, 0, nb());
                gb!(base, region, chunk_bb, 0, 2, 4, 3, 5, 4, nb());
                gb!(base, region, chunk_bb, 1, 3, 4, 1, 4, 4, we_fence);
                gb!(base, region, chunk_bb, 3, 3, 4, 3, 4, 4, we_fence);
                if *is_needing_chest && chunk_bb.is_inside_pos(base.world_pos(3, 2, 3)) {
                    *is_needing_chest = false;
                    base.create_chest_local(region, chunk_bb, random, 3, 2, 3, None);
                }
                gb!(base, region, chunk_bb, 0, 6, 0, 4, 6, 4, nb());
                for x in 0..=4 {
                    for z in 0..=4 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
            FortressKind::CastleSmallCorridorPiece => {
                gb!(base, region, chunk_bb, 0, 0, 0, 4, 1, 4, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 4, 5, 4, 0);
                let ns_fence = fence(&["north", "south"]);
                gb!(base, region, chunk_bb, 0, 2, 0, 0, 5, 4, nb());
                gb!(base, region, chunk_bb, 4, 2, 0, 4, 5, 4, nb());
                gb!(base, region, chunk_bb, 0, 3, 1, 0, 4, 1, ns_fence);
                gb!(base, region, chunk_bb, 0, 3, 3, 0, 4, 3, ns_fence);
                gb!(base, region, chunk_bb, 4, 3, 1, 4, 4, 1, ns_fence);
                gb!(base, region, chunk_bb, 4, 3, 3, 4, 4, 3, ns_fence);
                gb!(base, region, chunk_bb, 0, 6, 0, 4, 6, 4, nb());
                for x in 0..=4 {
                    for z in 0..=4 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
            FortressKind::CastleSmallCorridorRightTurn { is_needing_chest } => {
                gb!(base, region, chunk_bb, 0, 0, 0, 4, 1, 4, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 4, 5, 4, 0);
                let we_fence = fence(&["west", "east"]);
                let ns_fence = fence(&["north", "south"]);
                gb!(base, region, chunk_bb, 0, 2, 0, 0, 5, 4, nb());
                gb!(base, region, chunk_bb, 0, 3, 1, 0, 4, 1, ns_fence);
                gb!(base, region, chunk_bb, 0, 3, 3, 0, 4, 3, ns_fence);
                gb!(base, region, chunk_bb, 4, 2, 0, 4, 5, 0, nb());
                gb!(base, region, chunk_bb, 1, 2, 4, 4, 5, 4, nb());
                gb!(base, region, chunk_bb, 1, 3, 4, 1, 4, 4, we_fence);
                gb!(base, region, chunk_bb, 3, 3, 4, 3, 4, 4, we_fence);
                if *is_needing_chest && chunk_bb.is_inside_pos(base.world_pos(1, 2, 3)) {
                    *is_needing_chest = false;
                    base.create_chest_local(region, chunk_bb, random, 1, 2, 3, None);
                }
                gb!(base, region, chunk_bb, 0, 6, 0, 4, 6, 4, nb());
                for x in 0..=4 {
                    for z in 0..=4 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
            FortressKind::CastleStalkRoom => {
                gb!(base, region, chunk_bb, 0, 3, 0, 12, 4, 12, nb());
                gb!(base, region, chunk_bb, 0, 5, 0, 12, 13, 12, 0);
                gb!(base, region, chunk_bb, 0, 5, 0, 1, 12, 12, nb());
                gb!(base, region, chunk_bb, 11, 5, 0, 12, 12, 12, nb());
                gb!(base, region, chunk_bb, 2, 5, 11, 4, 12, 12, nb());
                gb!(base, region, chunk_bb, 8, 5, 11, 10, 12, 12, nb());
                gb!(base, region, chunk_bb, 5, 9, 11, 7, 12, 12, nb());
                gb!(base, region, chunk_bb, 2, 5, 0, 4, 12, 1, nb());
                gb!(base, region, chunk_bb, 8, 5, 0, 10, 12, 1, nb());
                gb!(base, region, chunk_bb, 5, 9, 0, 7, 12, 1, nb());
                gb!(base, region, chunk_bb, 2, 11, 2, 10, 12, 10, nb());
                let we_fence = fence(&["west", "east"]);
                let ns_fence = fence(&["north", "south"]);
                let nsw_fence = fence(&["north", "south", "west"]);
                let nse_fence = fence(&["north", "south", "east"]);
                let mut i = 1;
                while i <= 11 {
                    gb!(base, region, chunk_bb, i, 10, 0, i, 11, 0, we_fence);
                    gb!(base, region, chunk_bb, i, 10, 12, i, 11, 12, we_fence);
                    gb!(base, region, chunk_bb, 0, 10, i, 0, 11, i, ns_fence);
                    gb!(base, region, chunk_bb, 12, 10, i, 12, 11, i, ns_fence);
                    pb!(base, region, chunk_bb, nb(), i, 13, 0);
                    pb!(base, region, chunk_bb, nb(), i, 13, 12);
                    pb!(base, region, chunk_bb, nb(), 0, 13, i);
                    pb!(base, region, chunk_bb, nb(), 12, 13, i);
                    if i != 11 {
                        pb!(base, region, chunk_bb, we_fence, i + 1, 13, 0);
                        pb!(base, region, chunk_bb, we_fence, i + 1, 13, 12);
                        pb!(base, region, chunk_bb, ns_fence, 0, 13, i + 1);
                        pb!(base, region, chunk_bb, ns_fence, 12, 13, i + 1);
                    }
                    i += 2;
                }
                pb!(base, region, chunk_bb, fence(&["north", "east"]), 0, 13, 0);
                pb!(base, region, chunk_bb, fence(&["south", "east"]), 0, 13, 12);
                pb!(
                    base,
                    region,
                    chunk_bb,
                    fence(&["south", "west"]),
                    12,
                    13,
                    12
                );
                pb!(base, region, chunk_bb, fence(&["north", "west"]), 12, 13, 0);
                let mut z = 3;
                while z <= 9 {
                    gb!(base, region, chunk_bb, 1, 7, z, 1, 8, z, nsw_fence);
                    gb!(base, region, chunk_bb, 11, 7, z, 11, 8, z, nse_fence);
                    z += 2;
                }
                let stair_n = stairs("north");
                for ix in 0..=6 {
                    let z = ix + 4;
                    for x in 5..=7 {
                        pb!(base, region, chunk_bb, stair_n, x, 5 + ix, z);
                    }
                    if (5..=8).contains(&z) {
                        gb!(base, region, chunk_bb, 5, 5, z, 7, ix + 4, z, nb());
                    } else if (9..=10).contains(&z) {
                        gb!(base, region, chunk_bb, 5, 8, z, 7, ix + 4, z, nb());
                    }
                    if ix >= 1 {
                        gb!(base, region, chunk_bb, 5, 6 + ix, z, 7, 9 + ix, z, 0);
                    }
                }
                for x in 5..=7 {
                    pb!(base, region, chunk_bb, stair_n, x, 12, 11);
                }
                gb!(base, region, chunk_bb, 5, 6, 7, 5, 7, 7, nse_fence);
                gb!(base, region, chunk_bb, 7, 6, 7, 7, 7, 7, nsw_fence);
                gb!(base, region, chunk_bb, 5, 13, 12, 7, 13, 12, 0);
                gb!(base, region, chunk_bb, 2, 5, 2, 3, 5, 3, nb());
                gb!(base, region, chunk_bb, 2, 5, 9, 3, 5, 10, nb());
                gb!(base, region, chunk_bb, 2, 5, 4, 2, 5, 8, nb());
                gb!(base, region, chunk_bb, 9, 5, 2, 10, 5, 3, nb());
                gb!(base, region, chunk_bb, 9, 5, 9, 10, 5, 10, nb());
                gb!(base, region, chunk_bb, 10, 5, 4, 10, 5, 8, nb());
                let east_stairs = stairs("east");
                let west_stairs = stairs("west");
                pb!(base, region, chunk_bb, west_stairs, 4, 5, 2);
                pb!(base, region, chunk_bb, west_stairs, 4, 5, 3);
                pb!(base, region, chunk_bb, west_stairs, 4, 5, 9);
                pb!(base, region, chunk_bb, west_stairs, 4, 5, 10);
                pb!(base, region, chunk_bb, east_stairs, 8, 5, 2);
                pb!(base, region, chunk_bb, east_stairs, 8, 5, 3);
                pb!(base, region, chunk_bb, east_stairs, 8, 5, 9);
                pb!(base, region, chunk_bb, east_stairs, 8, 5, 10);
                gb!(
                    base,
                    region,
                    chunk_bb,
                    3,
                    4,
                    4,
                    4,
                    4,
                    8,
                    blocks::default_state("soul_sand")
                );
                gb!(
                    base,
                    region,
                    chunk_bb,
                    8,
                    4,
                    4,
                    9,
                    4,
                    8,
                    blocks::default_state("soul_sand")
                );
                gb!(
                    base,
                    region,
                    chunk_bb,
                    3,
                    5,
                    4,
                    4,
                    5,
                    8,
                    blocks::default_state("nether_wart")
                );
                gb!(
                    base,
                    region,
                    chunk_bb,
                    8,
                    5,
                    4,
                    9,
                    5,
                    8,
                    blocks::default_state("nether_wart")
                );
                gb!(base, region, chunk_bb, 4, 2, 0, 8, 2, 12, nb());
                gb!(base, region, chunk_bb, 0, 2, 4, 12, 2, 8, nb());
                gb!(base, region, chunk_bb, 4, 0, 0, 8, 1, 3, nb());
                gb!(base, region, chunk_bb, 4, 0, 9, 8, 1, 12, nb());
                gb!(base, region, chunk_bb, 0, 0, 4, 3, 1, 8, nb());
                gb!(base, region, chunk_bb, 9, 0, 4, 12, 1, 8, nb());
                for x in 4..=8 {
                    for z in 0..=2 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                        fill!(base, region, chunk_bb, nb(), x, -1, 12 - z);
                    }
                }
                for x in 0..=2 {
                    for z in 4..=8 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                        fill!(base, region, chunk_bb, nb(), 12 - x, -1, z);
                    }
                }
            }
            FortressKind::MonsterThrone { has_placed_spawner } => {
                gb!(base, region, chunk_bb, 0, 2, 0, 6, 7, 7, 0);
                gb!(base, region, chunk_bb, 1, 0, 0, 5, 1, 7, nb());
                gb!(base, region, chunk_bb, 1, 2, 1, 5, 2, 7, nb());
                gb!(base, region, chunk_bb, 1, 3, 2, 5, 3, 7, nb());
                gb!(base, region, chunk_bb, 1, 4, 3, 5, 4, 7, nb());
                gb!(base, region, chunk_bb, 1, 2, 0, 1, 4, 2, nb());
                gb!(base, region, chunk_bb, 5, 2, 0, 5, 4, 2, nb());
                gb!(base, region, chunk_bb, 1, 5, 2, 1, 5, 3, nb());
                gb!(base, region, chunk_bb, 5, 5, 2, 5, 5, 3, nb());
                gb!(base, region, chunk_bb, 0, 5, 3, 0, 5, 8, nb());
                gb!(base, region, chunk_bb, 6, 5, 3, 6, 5, 8, nb());
                gb!(base, region, chunk_bb, 1, 5, 8, 5, 5, 8, nb());
                let we_fence = fence(&["west", "east"]);
                let ns_fence = fence(&["north", "south"]);
                pb!(base, region, chunk_bb, fence(&["west"]), 1, 6, 3);
                pb!(base, region, chunk_bb, fence(&["east"]), 5, 6, 3);
                pb!(base, region, chunk_bb, fence(&["east", "north"]), 0, 6, 3);
                pb!(base, region, chunk_bb, fence(&["west", "north"]), 6, 6, 3);
                gb!(base, region, chunk_bb, 0, 6, 4, 0, 6, 7, ns_fence);
                gb!(base, region, chunk_bb, 6, 6, 4, 6, 6, 7, ns_fence);
                pb!(base, region, chunk_bb, fence(&["east", "south"]), 0, 6, 8);
                pb!(base, region, chunk_bb, fence(&["west", "south"]), 6, 6, 8);
                gb!(base, region, chunk_bb, 1, 6, 8, 5, 6, 8, we_fence);
                pb!(base, region, chunk_bb, fence(&["east"]), 1, 7, 8);
                gb!(base, region, chunk_bb, 2, 7, 8, 4, 7, 8, we_fence);
                pb!(base, region, chunk_bb, fence(&["west"]), 5, 7, 8);
                pb!(base, region, chunk_bb, fence(&["east"]), 2, 8, 8);
                pb!(base, region, chunk_bb, we_fence, 3, 8, 8);
                pb!(base, region, chunk_bb, fence(&["west"]), 4, 8, 8);
                if !*has_placed_spawner {
                    let pos = base.world_pos(3, 5, 5);
                    if chunk_bb.is_inside_pos(pos) {
                        *has_placed_spawner = true;
                        pb!(
                            base,
                            region,
                            chunk_bb,
                            blocks::default_state("spawner"),
                            3,
                            5,
                            5
                        );
                    }
                }
                for x in 0..=6 {
                    for z in 0..=6 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
            FortressKind::RoomCrossing => {
                gb!(base, region, chunk_bb, 0, 0, 0, 6, 1, 6, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 6, 7, 6, 0);
                gb!(base, region, chunk_bb, 0, 2, 0, 1, 6, 0, nb());
                gb!(base, region, chunk_bb, 0, 2, 6, 1, 6, 6, nb());
                gb!(base, region, chunk_bb, 5, 2, 0, 6, 6, 0, nb());
                gb!(base, region, chunk_bb, 5, 2, 6, 6, 6, 6, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 0, 6, 1, nb());
                gb!(base, region, chunk_bb, 0, 2, 5, 0, 6, 6, nb());
                gb!(base, region, chunk_bb, 6, 2, 0, 6, 6, 1, nb());
                gb!(base, region, chunk_bb, 6, 2, 5, 6, 6, 6, nb());
                let we_fence = fence(&["west", "east"]);
                let ns_fence = fence(&["north", "south"]);
                gb!(base, region, chunk_bb, 2, 6, 0, 4, 6, 0, nb());
                gb!(base, region, chunk_bb, 2, 5, 0, 4, 5, 0, we_fence);
                gb!(base, region, chunk_bb, 2, 6, 6, 4, 6, 6, nb());
                gb!(base, region, chunk_bb, 2, 5, 6, 4, 5, 6, we_fence);
                gb!(base, region, chunk_bb, 0, 6, 2, 0, 6, 4, nb());
                gb!(base, region, chunk_bb, 0, 5, 2, 0, 5, 4, ns_fence);
                gb!(base, region, chunk_bb, 6, 6, 2, 6, 6, 4, nb());
                gb!(base, region, chunk_bb, 6, 5, 2, 6, 5, 4, ns_fence);
                for x in 0..=6 {
                    for z in 0..=6 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
            FortressKind::StairsRoom => {
                gb!(base, region, chunk_bb, 0, 0, 0, 6, 1, 6, nb());
                gb!(base, region, chunk_bb, 0, 2, 0, 6, 10, 6, 0);
                gb!(base, region, chunk_bb, 0, 2, 0, 1, 8, 0, nb());
                gb!(base, region, chunk_bb, 5, 2, 0, 6, 8, 0, nb());
                gb!(base, region, chunk_bb, 0, 2, 1, 0, 8, 6, nb());
                gb!(base, region, chunk_bb, 6, 2, 1, 6, 8, 6, nb());
                gb!(base, region, chunk_bb, 1, 2, 6, 5, 8, 6, nb());
                let we_fence = fence(&["west", "east"]);
                let ns_fence = fence(&["north", "south"]);
                gb!(base, region, chunk_bb, 0, 3, 2, 0, 5, 4, ns_fence);
                gb!(base, region, chunk_bb, 6, 3, 2, 6, 5, 2, ns_fence);
                gb!(base, region, chunk_bb, 6, 3, 4, 6, 5, 4, ns_fence);
                pb!(base, region, chunk_bb, nb(), 5, 2, 5);
                gb!(base, region, chunk_bb, 4, 2, 5, 4, 3, 5, nb());
                gb!(base, region, chunk_bb, 3, 2, 5, 3, 4, 5, nb());
                gb!(base, region, chunk_bb, 2, 2, 5, 2, 5, 5, nb());
                gb!(base, region, chunk_bb, 1, 2, 5, 1, 6, 5, nb());
                gb!(base, region, chunk_bb, 1, 7, 1, 5, 7, 4, nb());
                gb!(base, region, chunk_bb, 6, 8, 2, 6, 8, 4, 0);
                gb!(base, region, chunk_bb, 2, 6, 0, 4, 8, 0, nb());
                gb!(base, region, chunk_bb, 2, 5, 0, 4, 5, 0, we_fence);
                for x in 0..=6 {
                    for z in 0..=6 {
                        fill!(base, region, chunk_bb, nb(), x, -1, z);
                    }
                }
            }
        }
    }
}
