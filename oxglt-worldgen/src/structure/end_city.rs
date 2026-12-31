//! End city structure and pieces (Minecraft 26.4.1).

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks::{self, Mirror, Rotation};
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;
use super::piece_base::PieceBase;
use super::registry::StructureRegistry;
use super::template::transform_pos;
use super::template::{block_ignore_structure, block_ignore_structure_and_air, LiquidSettings};
use super::template_helper::{run_template_piece, TemplatePieceParams};
use super::world::{GenerationStub, StructureContext};

#[derive(Clone)]
pub struct EndCityPiece {
    base: PieceBase,
    template_name: String,
    template_position: Pos,
    rotation: Rotation,
    overwrite: bool,
    gen_depth: i32,
}

impl EndCityPiece {
    fn new(
        registry: &StructureRegistry,
        template_name: &str,
        position: Pos,
        rotation: Rotation,
        overwrite: bool,
    ) -> Self {
        let full_name = alloc::format!("end_city/{template_name}");
        let template = registry.templates.get_or_empty(&full_name);
        let bbox = template.get_bounding_box(position, rotation, Pos::new(0, 0, 0), Mirror::None);
        Self {
            base: PieceBase::new(bbox, Some(Direction::North)),
            template_name: full_name,
            template_position: position,
            rotation,
            overwrite,
            gen_depth: 0,
        }
    }

    pub(crate) fn bbox(&self) -> BBox {
        self.base.bbox
    }

    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.base.move_by(dx, dy, dz);
        self.template_position = self.template_position.offset(dx, dy, dz);
    }

    fn set_gen_depth(&mut self, depth: i32) {
        self.gen_depth = depth;
    }

    fn gen_depth(&self) -> i32 {
        self.gen_depth
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        registry: &StructureRegistry,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
        reference_pos: Pos,
        world_seed: i64,
    ) {
        let full_name = self.template_name.clone();
        let mut params = TemplatePieceParams {
            template_name: full_name,
            position: self.template_position,
            rotation: self.rotation,
            mirror: Mirror::None,
            pivot: Pos::new(0, 0, 0),
            processors: vec![if self.overwrite {
                block_ignore_structure()
            } else {
                block_ignore_structure_and_air()
            }],
            liquid_settings: LiquidSettings::ApplyWaterlogging,
            known_shape: false,
            bounding_box: *chunk_bb,
        };
        let _ = run_template_piece(
            &mut params,
            region,
            registry,
            random,
            chunk_bb,
            reference_pos,
            world_seed,
            |region, marker, pos, random| {
                if marker.starts_with("Chest") {
                    let chest_pos = pos.below();
                    if chunk_bb.is_inside_pos(chest_pos) {
                        let state = region.get_block(chest_pos.x, chest_pos.y, chest_pos.z);
                        if is_randomizable_container(state) {
                            random.next_long();
                        }
                    }
                } else if chunk_bb.is_inside_pos(pos) {
                    // Sentry / Elytra only create entities, no block changes.
                }
            },
        );
        self.base.bbox = params.bounding_box;
    }
}

fn is_randomizable_container(state: u16) -> bool {
    matches!(
        blocks::block_name(state),
        "chest"
            | "trapped_chest"
            | "barrel"
            | "furnace"
            | "blast_furnace"
            | "smoker"
            | "dispenser"
            | "dropper"
            | "hopper"
            | "brewing_stand"
            | "shulker_box"
            | "white_shulker_box"
            | "orange_shulker_box"
            | "magenta_shulker_box"
            | "light_blue_shulker_box"
            | "yellow_shulker_box"
            | "lime_shulker_box"
            | "pink_shulker_box"
            | "gray_shulker_box"
            | "light_gray_shulker_box"
            | "cyan_shulker_box"
            | "purple_shulker_box"
            | "blue_shulker_box"
            | "brown_shulker_box"
            | "green_shulker_box"
            | "red_shulker_box"
            | "black_shulker_box"
    )
}

fn add_piece(
    registry: &StructureRegistry,
    parent: &Rc<RefCell<EndCityPiece>>,
    offset: Pos,
    template_name: &str,
    rotation: Rotation,
    overwrite: bool,
) -> EndCityPiece {
    let (parent_pos, parent_rotation) = {
        let p = parent.borrow();
        (p.template_position, p.rotation)
    };
    let mut child = EndCityPiece::new(registry, template_name, parent_pos, rotation, overwrite);
    let origin = transform_pos(offset, Mirror::None, parent_rotation, Pos::new(0, 0, 0));
    child.move_by(origin.x, origin.y, origin.z);
    child
}

fn add_helper(
    pieces: &mut Vec<Rc<RefCell<EndCityPiece>>>,
    piece: EndCityPiece,
) -> Rc<RefCell<EndCityPiece>> {
    let rc = Rc::new(RefCell::new(piece));
    pieces.push(rc.clone());
    rc
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SectionGenerator {
    HouseTower,
    Tower,
    TowerBridge,
    FatTower,
}

fn find_collision_piece(
    pieces: &[Rc<RefCell<EndCityPiece>>],
    bbox: &BBox,
) -> Option<Rc<RefCell<EndCityPiece>>> {
    for piece in pieces {
        if piece.borrow().bbox().intersects(bbox) {
            return Some(piece.clone());
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn recursive_children(
    registry: &StructureRegistry,
    generator: SectionGenerator,
    gen_depth: i32,
    parent: &Rc<RefCell<EndCityPiece>>,
    offset: Option<Pos>,
    pieces: &mut Vec<Rc<RefCell<EndCityPiece>>>,
    random: &mut dyn RandomSource,
    ship_created: &mut bool,
) -> bool {
    if gen_depth > 8 {
        return false;
    }
    let mut child_pieces: Vec<Rc<RefCell<EndCityPiece>>> = Vec::new();
    if generate_section(
        registry,
        generator,
        gen_depth,
        parent,
        offset,
        &mut child_pieces,
        random,
        ship_created,
    ) {
        let mut collision = false;
        let child_tag = random.next_int();
        let parent_depth = parent.borrow().gen_depth();
        for child in &child_pieces {
            child.borrow_mut().set_gen_depth(child_tag);
            let bb = child.borrow().bbox();
            if let Some(collision_piece) = find_collision_piece(pieces, &bb) {
                if collision_piece.borrow().gen_depth() != parent_depth {
                    collision = true;
                    break;
                }
            }
        }
        if !collision {
            pieces.extend(child_pieces);
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn generate_section(
    registry: &StructureRegistry,
    generator: SectionGenerator,
    gen_depth: i32,
    parent: &Rc<RefCell<EndCityPiece>>,
    offset: Option<Pos>,
    pieces: &mut Vec<Rc<RefCell<EndCityPiece>>>,
    random: &mut dyn RandomSource,
    ship_created: &mut bool,
) -> bool {
    match generator {
        SectionGenerator::HouseTower => {
            if gen_depth > 8 {
                return false;
            }
            let rotation = parent.borrow().rotation;
            let mut last = add_helper(
                pieces,
                add_piece(
                    registry,
                    parent,
                    offset.unwrap_or(Pos::new(0, 0, 0)),
                    "base_floor",
                    rotation,
                    true,
                ),
            );
            let num_floors = random.next_int_bound(3);
            if num_floors == 0 {
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 4, -1),
                        "base_roof",
                        rotation,
                        true,
                    ),
                );
            } else if num_floors == 1 {
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 0, -1),
                        "second_floor_2",
                        rotation,
                        false,
                    ),
                );
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 8, -1),
                        "second_roof",
                        rotation,
                        false,
                    ),
                );
                recursive_children(
                    registry,
                    SectionGenerator::Tower,
                    gen_depth + 1,
                    &last,
                    None,
                    pieces,
                    random,
                    ship_created,
                );
            } else if num_floors == 2 {
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 0, -1),
                        "second_floor_2",
                        rotation,
                        false,
                    ),
                );
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 4, -1),
                        "third_floor_2",
                        rotation,
                        false,
                    ),
                );
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 8, -1),
                        "third_roof",
                        rotation,
                        true,
                    ),
                );
                recursive_children(
                    registry,
                    SectionGenerator::Tower,
                    gen_depth + 1,
                    &last,
                    None,
                    pieces,
                    random,
                    ship_created,
                );
            }
            let _ = last;
            true
        }
        SectionGenerator::Tower => {
            let rotation = parent.borrow().rotation;
            let mut last = add_helper(
                pieces,
                add_piece(
                    registry,
                    parent,
                    Pos::new(
                        3 + random.next_int_bound(2),
                        -3,
                        3 + random.next_int_bound(2),
                    ),
                    "tower_base",
                    rotation,
                    true,
                ),
            );
            last = add_helper(
                pieces,
                add_piece(
                    registry,
                    &last,
                    Pos::new(0, 7, 0),
                    "tower_piece",
                    rotation,
                    true,
                ),
            );
            let mut bridge_piece = if random.next_int_bound(3) == 0 {
                Some(last.clone())
            } else {
                None
            };
            let tower_height = 1 + random.next_int_bound(3);
            for i in 0..tower_height {
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(0, 4, 0),
                        "tower_piece",
                        rotation,
                        true,
                    ),
                );
                if i < tower_height - 1 && random.next_bool() {
                    bridge_piece = Some(last.clone());
                }
            }
            if let Some(bp) = bridge_piece {
                for (bridge_rot, bridge_offset) in [
                    (Rotation::None, Pos::new(1, -1, 0)),
                    (Rotation::Clockwise90, Pos::new(6, -1, 1)),
                    (Rotation::CounterClockwise90, Pos::new(0, -1, 5)),
                    (Rotation::Clockwise180, Pos::new(5, -1, 6)),
                ] {
                    if random.next_bool() {
                        let bridge_start = add_helper(
                            pieces,
                            add_piece(
                                registry,
                                &bp,
                                bridge_offset,
                                "bridge_end",
                                rotation.get_rotated(bridge_rot),
                                true,
                            ),
                        );
                        recursive_children(
                            registry,
                            SectionGenerator::TowerBridge,
                            gen_depth + 1,
                            &bridge_start,
                            None,
                            pieces,
                            random,
                            ship_created,
                        );
                    }
                }
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 4, -1),
                        "tower_top",
                        rotation,
                        true,
                    ),
                );
            } else {
                if gen_depth != 7 {
                    return recursive_children(
                        registry,
                        SectionGenerator::FatTower,
                        gen_depth + 1,
                        &last,
                        None,
                        pieces,
                        random,
                        ship_created,
                    );
                }
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(-1, 4, -1),
                        "tower_top",
                        rotation,
                        true,
                    ),
                );
            }
            let _ = last;
            true
        }
        SectionGenerator::TowerBridge => {
            let rotation = parent.borrow().rotation;
            let bridge_length = random.next_int_bound(4) + 1;
            let mut last = add_helper(
                pieces,
                add_piece(
                    registry,
                    parent,
                    Pos::new(0, 0, -4),
                    "bridge_piece",
                    rotation,
                    true,
                ),
            );
            last.borrow_mut().set_gen_depth(-1);
            let mut next_y = 0;
            for _ in 0..bridge_length {
                if random.next_bool() {
                    last = add_helper(
                        pieces,
                        add_piece(
                            registry,
                            &last,
                            Pos::new(0, next_y, -4),
                            "bridge_piece",
                            rotation,
                            true,
                        ),
                    );
                    next_y = 0;
                } else if random.next_bool() {
                    last = add_helper(
                        pieces,
                        add_piece(
                            registry,
                            &last,
                            Pos::new(0, next_y, -4),
                            "bridge_steep_stairs",
                            rotation,
                            true,
                        ),
                    );
                    next_y = 4;
                } else {
                    last = add_helper(
                        pieces,
                        add_piece(
                            registry,
                            &last,
                            Pos::new(0, next_y, -8),
                            "bridge_gentle_stairs",
                            rotation,
                            true,
                        ),
                    );
                    next_y = 4;
                }
            }
            if !*ship_created && random.next_int_bound(10 - gen_depth) == 0 {
                let ship_offset = Pos::new(
                    -8 + random.next_int_bound(8),
                    next_y,
                    -70 + random.next_int_bound(10),
                );
                add_helper(
                    pieces,
                    add_piece(registry, &last, ship_offset, "ship", rotation, true),
                );
                *ship_created = true;
            } else if !recursive_children(
                registry,
                SectionGenerator::HouseTower,
                gen_depth + 1,
                &last,
                Some(Pos::new(-3, next_y + 1, -11)),
                pieces,
                random,
                ship_created,
            ) {
                return false;
            }
            last = add_helper(
                pieces,
                add_piece(
                    registry,
                    &last,
                    Pos::new(4, next_y, 0),
                    "bridge_end",
                    rotation.get_rotated(Rotation::Clockwise180),
                    true,
                ),
            );
            last.borrow_mut().set_gen_depth(-1);
            true
        }
        SectionGenerator::FatTower => {
            let rotation = parent.borrow().rotation;
            let mut last = add_helper(
                pieces,
                add_piece(
                    registry,
                    parent,
                    Pos::new(-3, 4, -3),
                    "fat_tower_base",
                    rotation,
                    true,
                ),
            );
            last = add_helper(
                pieces,
                add_piece(
                    registry,
                    &last,
                    Pos::new(0, 4, 0),
                    "fat_tower_middle",
                    rotation,
                    true,
                ),
            );
            let mut i = 0;
            while i < 2 && random.next_int_bound(3) != 0 {
                last = add_helper(
                    pieces,
                    add_piece(
                        registry,
                        &last,
                        Pos::new(0, 8, 0),
                        "fat_tower_middle",
                        rotation,
                        true,
                    ),
                );
                for (bridge_rot, bridge_offset) in [
                    (Rotation::None, Pos::new(4, -1, 0)),
                    (Rotation::Clockwise90, Pos::new(12, -1, 4)),
                    (Rotation::CounterClockwise90, Pos::new(0, -1, 8)),
                    (Rotation::Clockwise180, Pos::new(8, -1, 12)),
                ] {
                    if random.next_bool() {
                        let bridge_start = add_helper(
                            pieces,
                            add_piece(
                                registry,
                                &last,
                                bridge_offset,
                                "bridge_end",
                                rotation.get_rotated(bridge_rot),
                                true,
                            ),
                        );
                        recursive_children(
                            registry,
                            SectionGenerator::TowerBridge,
                            gen_depth + 1,
                            &bridge_start,
                            None,
                            pieces,
                            random,
                            ship_created,
                        );
                    }
                }
                i += 1;
            }
            last = add_helper(
                pieces,
                add_piece(
                    registry,
                    &last,
                    Pos::new(-2, 8, -2),
                    "fat_tower_top",
                    rotation,
                    true,
                ),
            );
            let _ = last;
            true
        }
    }
}

fn start_house_tower(
    registry: &StructureRegistry,
    origin: Pos,
    rotation: Rotation,
    random: &mut dyn RandomSource,
) -> Vec<Rc<RefCell<EndCityPiece>>> {
    let mut pieces: Vec<Rc<RefCell<EndCityPiece>>> = Vec::new();
    let mut ship_created = false;
    let mut last = add_helper(
        &mut pieces,
        EndCityPiece::new(registry, "base_floor", origin, rotation, true),
    );
    last = add_helper(
        &mut pieces,
        add_piece(
            registry,
            &last,
            Pos::new(-1, 0, -1),
            "second_floor_1",
            rotation,
            false,
        ),
    );
    last = add_helper(
        &mut pieces,
        add_piece(
            registry,
            &last,
            Pos::new(-1, 4, -1),
            "third_floor_1",
            rotation,
            false,
        ),
    );
    last = add_helper(
        &mut pieces,
        add_piece(
            registry,
            &last,
            Pos::new(-1, 8, -1),
            "third_roof",
            rotation,
            true,
        ),
    );
    recursive_children(
        registry,
        SectionGenerator::Tower,
        1,
        &last,
        None,
        &mut pieces,
        random,
        &mut ship_created,
    );
    pieces
}

pub(crate) fn find_end_city(context: &mut StructureContext) -> Option<GenerationStub> {
    let block_x = context.chunk_x * 16 + 7;
    let block_z = context.chunk_z * 16 + 7;
    if !context.could_valid_biome_exist_in_terrain_column(block_x, block_z) {
        return None;
    }
    let rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
    let (offset_x, offset_z) = match rotation {
        Rotation::Clockwise90 => (-5, 5),
        Rotation::Clockwise180 => (-5, -5),
        Rotation::CounterClockwise90 => (5, -5),
        Rotation::None => (5, 5),
    };
    let by = super::structures::get_lowest_y(context, block_x, block_z, offset_x, offset_z);
    if by < 60 {
        return None;
    }
    let start_pos = Pos::new(block_x, by, block_z);
    let registry = context.registry;
    let pieces = start_house_tower(registry, start_pos, rotation, &mut context.random);
    let out = pieces
        .into_iter()
        .map(super::piece::StructurePiece::EndCity)
        .collect();
    Some(GenerationStub::new(start_pos, out))
}
