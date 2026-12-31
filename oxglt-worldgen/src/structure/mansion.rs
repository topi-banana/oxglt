//! Woodland mansion structure generation and pieces (vanilla 26.4.1).

use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks::{self, Mirror, Rotation};
use crate::feature::region::{FeatureRegion, HeightmapType, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;
use super::piece::StructurePiece;
use super::piece_base::PieceBase;
use super::registry::StructureRegistry;
use super::template::{
    block_ignore_structure, get_zero_position_with_transform, transform_pos, LiquidSettings,
};
use super::template_helper::{run_template_piece, TemplatePieceParams};
use super::world::{GenerationStub, StructureContext};

fn rel(pos: Pos, dir: Direction, n: i32) -> Pos {
    pos.offset(dir.step_x() * n, 0, dir.step_z() * n)
}

fn rotate_pos(pos: Pos, rotation: Rotation) -> Pos {
    transform_pos(pos, Mirror::None, rotation, Pos::new(0, 0, 0))
}

fn shuffle<T>(items: &mut [T], random: &mut dyn RandomSource) {
    let mut i = items.len();
    while i > 1 {
        let j = random.next_int_bound(i as i32) as usize;
        items.swap(i - 1, j);
        i -= 1;
    }
}

// ---------------------------------------------------------------------------
// Grids
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SimpleGrid {
    grid: Vec<i32>,
    width: i32,
    height: i32,
    value_if_outside: i32,
}

impl SimpleGrid {
    fn new(width: i32, height: i32, value_if_outside: i32) -> Self {
        Self {
            grid: alloc::vec![0; (width * height) as usize],
            width,
            height,
            value_if_outside,
        }
    }

    fn set(&mut self, x: i32, y: i32, value: i32) {
        if x >= 0 && x < self.width && y >= 0 && y < self.height {
            self.grid[(x * self.height + y) as usize] = value;
        }
    }

    fn set_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, value: i32) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, value);
            }
        }
    }

    fn get(&self, x: i32, y: i32) -> i32 {
        if x >= 0 && x < self.width && y >= 0 && y < self.height {
            self.grid[(x * self.height + y) as usize]
        } else {
            self.value_if_outside
        }
    }

    fn set_if(&mut self, x: i32, y: i32, if_value: i32, value: i32) {
        if self.get(x, y) == if_value {
            self.set(x, y, value);
        }
    }

    fn edges_to(&self, x: i32, y: i32, if_value: i32) -> bool {
        self.get(x - 1, y) == if_value
            || self.get(x + 1, y) == if_value
            || self.get(x, y + 1) == if_value
            || self.get(x, y - 1) == if_value
    }
}

fn is_house(grid: &SimpleGrid, x: i32, y: i32) -> bool {
    let value = grid.get(x, y);
    matches!(value, 1..=4)
}

const ROOM_TYPE_MASK: i32 = 983040;
const ROOM_ID_MASK: i32 = 65535;
const ROOM_1X1: i32 = 65536;
const ROOM_1X2: i32 = 131072;
const ROOM_2X2: i32 = 262144;
const ROOM_ORIGIN_FLAG: i32 = 1048576;
const ROOM_DOOR_FLAG: i32 = 2097152;
const ROOM_STAIRS_FLAG: i32 = 4194304;
const ROOM_CORRIDOR_FLAG: i32 = 8388608;

struct MansionGrid {
    base_grid: SimpleGrid,
    third_floor_grid: SimpleGrid,
    floor_rooms: [SimpleGrid; 3],
    entrance_x: i32,
    entrance_y: i32,
}

impl MansionGrid {
    fn new(random: &mut dyn RandomSource) -> Self {
        let entrance_x = 7;
        let entrance_y = 4;
        let mut base_grid = SimpleGrid::new(11, 11, 5);
        base_grid.set_rect(entrance_x, entrance_y, entrance_x + 1, entrance_y + 1, 3);
        base_grid.set_rect(
            entrance_x - 1,
            entrance_y,
            entrance_x - 1,
            entrance_y + 1,
            2,
        );
        base_grid.set_rect(
            entrance_x + 2,
            entrance_y - 2,
            entrance_x + 3,
            entrance_y + 3,
            5,
        );
        base_grid.set_rect(
            entrance_x + 1,
            entrance_y - 2,
            entrance_x + 1,
            entrance_y - 1,
            1,
        );
        base_grid.set_rect(
            entrance_x + 1,
            entrance_y + 2,
            entrance_x + 1,
            entrance_y + 3,
            1,
        );
        base_grid.set(entrance_x - 1, entrance_y - 1, 1);
        base_grid.set(entrance_x - 1, entrance_y + 2, 1);
        base_grid.set_rect(0, 0, 11, 1, 5);
        base_grid.set_rect(0, 9, 11, 11, 5);
        recursive_corridor(
            &mut base_grid,
            entrance_x,
            entrance_y - 2,
            Direction::West,
            6,
            random,
        );
        recursive_corridor(
            &mut base_grid,
            entrance_x,
            entrance_y + 3,
            Direction::West,
            6,
            random,
        );
        recursive_corridor(
            &mut base_grid,
            entrance_x - 2,
            entrance_y - 1,
            Direction::West,
            3,
            random,
        );
        recursive_corridor(
            &mut base_grid,
            entrance_x - 2,
            entrance_y + 2,
            Direction::West,
            3,
            random,
        );
        while clean_edges(&mut base_grid) {}

        let mut floor_rooms = [
            SimpleGrid::new(11, 11, 5),
            SimpleGrid::new(11, 11, 5),
            SimpleGrid::new(11, 11, 5),
        ];
        identify_rooms(&base_grid, &mut floor_rooms[0], random);
        identify_rooms(&base_grid, &mut floor_rooms[1], random);
        floor_rooms[0].set_rect(
            entrance_x + 1,
            entrance_y,
            entrance_x + 1,
            entrance_y + 1,
            ROOM_CORRIDOR_FLAG,
        );
        floor_rooms[1].set_rect(
            entrance_x + 1,
            entrance_y,
            entrance_x + 1,
            entrance_y + 1,
            ROOM_CORRIDOR_FLAG,
        );
        let mut third_floor_grid = SimpleGrid::new(base_grid.width, base_grid.height, 5);
        setup_third_floor(&base_grid, &mut third_floor_grid, &mut floor_rooms, random);
        identify_rooms(&third_floor_grid, &mut floor_rooms[2], random);
        Self {
            base_grid,
            third_floor_grid,
            floor_rooms,
            entrance_x,
            entrance_y,
        }
    }

    fn is_room_id(&self, _grid: &SimpleGrid, x: i32, y: i32, floor: usize, room_id: i32) -> bool {
        (self.floor_rooms[floor].get(x, y) & ROOM_ID_MASK) == room_id
    }

    fn get_1x2_room_direction(
        &self,
        grid: &SimpleGrid,
        x: i32,
        y: i32,
        floor: usize,
        room_id: i32,
    ) -> Option<Direction> {
        Direction::HORIZONTAL.into_iter().find(|&direction| {
            self.is_room_id(
                grid,
                x + direction.step_x(),
                y + direction.step_z(),
                floor,
                room_id,
            )
        })
    }
}

fn recursive_corridor(
    grid: &mut SimpleGrid,
    x: i32,
    y: i32,
    heading: Direction,
    depth: i32,
    random: &mut dyn RandomSource,
) {
    if depth > 0 {
        grid.set(x, y, 1);
        grid.set_if(x + heading.step_x(), y + heading.step_z(), 0, 1);
        for _ in 0..8 {
            let next_dir = Direction::from_2d_data_value(random.next_int_bound(4));
            if next_dir != heading.opposite()
                && (next_dir != Direction::East || !random.next_bool())
            {
                let nx = x + heading.step_x();
                let ny = y + heading.step_z();
                if grid.get(nx + next_dir.step_x(), ny + next_dir.step_z()) == 0
                    && grid.get(nx + next_dir.step_x() * 2, ny + next_dir.step_z() * 2) == 0
                {
                    recursive_corridor(
                        grid,
                        x + heading.step_x() + next_dir.step_x(),
                        y + heading.step_z() + next_dir.step_z(),
                        next_dir,
                        depth - 1,
                        random,
                    );
                    break;
                }
            }
        }
        let cw = heading.clockwise();
        let ccw = heading.counter_clockwise();
        grid.set_if(x + cw.step_x(), y + cw.step_z(), 0, 2);
        grid.set_if(x + ccw.step_x(), y + ccw.step_z(), 0, 2);
        grid.set_if(
            x + heading.step_x() + cw.step_x(),
            y + heading.step_z() + cw.step_z(),
            0,
            2,
        );
        grid.set_if(
            x + heading.step_x() + ccw.step_x(),
            y + heading.step_z() + ccw.step_z(),
            0,
            2,
        );
        grid.set_if(x + heading.step_x() * 2, y + heading.step_z() * 2, 0, 2);
        grid.set_if(x + cw.step_x() * 2, y + cw.step_z() * 2, 0, 2);
        grid.set_if(x + ccw.step_x() * 2, y + ccw.step_z() * 2, 0, 2);
    }
}

fn clean_edges(grid: &mut SimpleGrid) -> bool {
    let mut touched = false;
    for y in 0..grid.height {
        for x in 0..grid.width {
            if grid.get(x, y) == 0 {
                let mut direct_neighbors = 0;
                if is_house(grid, x + 1, y) {
                    direct_neighbors += 1;
                }
                if is_house(grid, x - 1, y) {
                    direct_neighbors += 1;
                }
                if is_house(grid, x, y + 1) {
                    direct_neighbors += 1;
                }
                if is_house(grid, x, y - 1) {
                    direct_neighbors += 1;
                }
                if direct_neighbors >= 3 {
                    grid.set(x, y, 2);
                    touched = true;
                } else if direct_neighbors == 2 {
                    let mut diagonal_neighbors = 0;
                    if is_house(grid, x + 1, y + 1) {
                        diagonal_neighbors += 1;
                    }
                    if is_house(grid, x - 1, y + 1) {
                        diagonal_neighbors += 1;
                    }
                    if is_house(grid, x + 1, y - 1) {
                        diagonal_neighbors += 1;
                    }
                    if is_house(grid, x - 1, y - 1) {
                        diagonal_neighbors += 1;
                    }
                    if diagonal_neighbors <= 1 {
                        grid.set(x, y, 2);
                        touched = true;
                    }
                }
            }
        }
    }
    touched
}

fn setup_third_floor(
    base_grid: &SimpleGrid,
    third_floor_grid: &mut SimpleGrid,
    floor_rooms: &mut [SimpleGrid; 3],
    random: &mut dyn RandomSource,
) {
    let mut potential_rooms: Vec<(i32, i32)> = Vec::new();
    let floor = &floor_rooms[1];
    for y in 0..third_floor_grid.height {
        for x in 0..third_floor_grid.width {
            let room_data = floor.get(x, y);
            let room_type = room_data & ROOM_TYPE_MASK;
            if room_type == ROOM_1X2 && (room_data & ROOM_DOOR_FLAG) == ROOM_DOOR_FLAG {
                potential_rooms.push((x, y));
            }
        }
    }
    if potential_rooms.is_empty() {
        third_floor_grid.set_rect(0, 0, third_floor_grid.width, third_floor_grid.height, 5);
        return;
    }
    let room_pos = potential_rooms[random.next_int_bound(potential_rooms.len() as i32) as usize];
    let room_data = floor_rooms[1].get(room_pos.0, room_pos.1);
    floor_rooms[1].set(room_pos.0, room_pos.1, room_data | ROOM_STAIRS_FLAG);
    let room_dir = {
        // get1x2RoomDirection uses floorRooms[1]
        let mut found = None;
        for direction in Direction::HORIZONTAL {
            if (floor_rooms[1].get(
                room_pos.0 + direction.step_x(),
                room_pos.1 + direction.step_z(),
            ) & ROOM_ID_MASK)
                == (room_data & ROOM_ID_MASK)
            {
                found = Some(direction);
                break;
            }
        }
        found.unwrap_or(Direction::North)
    };
    let room_end_x = room_pos.0 + room_dir.step_x();
    let room_end_y = room_pos.1 + room_dir.step_z();
    for y in 0..third_floor_grid.height {
        for xx in 0..third_floor_grid.width {
            if !is_house(base_grid, xx, y) {
                third_floor_grid.set(xx, y, 5);
            } else if xx == room_pos.0 && y == room_pos.1 {
                third_floor_grid.set(xx, y, 3);
            } else if xx == room_end_x && y == room_end_y {
                third_floor_grid.set(xx, y, 3);
                floor_rooms[2].set(xx, y, ROOM_CORRIDOR_FLAG);
            }
        }
    }
    let mut potential_corridors: Vec<Direction> = Vec::new();
    for direction in Direction::HORIZONTAL {
        if third_floor_grid.get(
            room_end_x + direction.step_x(),
            room_end_y + direction.step_z(),
        ) == 0
        {
            potential_corridors.push(direction);
        }
    }
    if potential_corridors.is_empty() {
        third_floor_grid.set_rect(0, 0, third_floor_grid.width, third_floor_grid.height, 5);
        floor_rooms[1].set(room_pos.0, room_pos.1, room_data);
    } else {
        let corridor_dir =
            potential_corridors[random.next_int_bound(potential_corridors.len() as i32) as usize];
        recursive_corridor(
            third_floor_grid,
            room_end_x + corridor_dir.step_x(),
            room_end_y + corridor_dir.step_z(),
            corridor_dir,
            4,
            random,
        );
        while clean_edges(third_floor_grid) {}
    }
}

fn identify_rooms(
    from_grid: &SimpleGrid,
    room_grid: &mut SimpleGrid,
    random: &mut dyn RandomSource,
) {
    let mut room_pos: Vec<(i32, i32)> = Vec::new();
    for y in 0..from_grid.height {
        for x in 0..from_grid.width {
            if from_grid.get(x, y) == 2 {
                room_pos.push((x, y));
            }
        }
    }
    shuffle(&mut room_pos, random);
    let mut room_id = 10;
    for (xx, y) in room_pos {
        if room_grid.get(xx, y) != 0 {
            continue;
        }
        let mut x0 = xx;
        let mut x1 = xx;
        let mut y0 = y;
        let mut y1 = y;
        let mut room_type = ROOM_1X1;
        if room_grid.get(xx + 1, y) == 0
            && room_grid.get(xx, y + 1) == 0
            && room_grid.get(xx + 1, y + 1) == 0
            && from_grid.get(xx + 1, y) == 2
            && from_grid.get(xx, y + 1) == 2
            && from_grid.get(xx + 1, y + 1) == 2
        {
            x1 = xx + 1;
            y1 = y + 1;
            room_type = ROOM_2X2;
        } else if room_grid.get(xx - 1, y) == 0
            && room_grid.get(xx, y + 1) == 0
            && room_grid.get(xx - 1, y + 1) == 0
            && from_grid.get(xx - 1, y) == 2
            && from_grid.get(xx, y + 1) == 2
            && from_grid.get(xx - 1, y + 1) == 2
        {
            x0 = xx - 1;
            y1 = y + 1;
            room_type = ROOM_2X2;
        } else if room_grid.get(xx - 1, y) == 0
            && room_grid.get(xx, y - 1) == 0
            && room_grid.get(xx - 1, y - 1) == 0
            && from_grid.get(xx - 1, y) == 2
            && from_grid.get(xx, y - 1) == 2
            && from_grid.get(xx - 1, y - 1) == 2
        {
            x0 = xx - 1;
            y0 = y - 1;
            room_type = ROOM_2X2;
        } else if room_grid.get(xx + 1, y) == 0 && from_grid.get(xx + 1, y) == 2 {
            x1 = xx + 1;
            room_type = ROOM_1X2;
        } else if room_grid.get(xx, y + 1) == 0 && from_grid.get(xx, y + 1) == 2 {
            y1 = y + 1;
            room_type = ROOM_1X2;
        } else if room_grid.get(xx - 1, y) == 0 && from_grid.get(xx - 1, y) == 2 {
            x0 = xx - 1;
            room_type = ROOM_1X2;
        } else if room_grid.get(xx, y - 1) == 0 && from_grid.get(xx, y - 1) == 2 {
            y0 = y - 1;
            room_type = ROOM_1X2;
        }
        let mut door_x = if random.next_bool() { x0 } else { x1 };
        let mut door_y = if random.next_bool() { y0 } else { y1 };
        let mut door_flag = ROOM_DOOR_FLAG;
        if !from_grid.edges_to(door_x, door_y, 1) {
            door_x = if door_x == x0 { x1 } else { x0 };
            door_y = if door_y == y0 { y1 } else { y0 };
            if !from_grid.edges_to(door_x, door_y, 1) {
                door_y = if door_y == y0 { y1 } else { y0 };
                if !from_grid.edges_to(door_x, door_y, 1) {
                    door_x = if door_x == x0 { x1 } else { x0 };
                    door_y = if door_y == y0 { y1 } else { y0 };
                    if !from_grid.edges_to(door_x, door_y, 1) {
                        door_flag = 0;
                        door_x = x0;
                        door_y = y0;
                    }
                }
            }
        }
        for ry in y0..=y1 {
            for rx in x0..=x1 {
                if rx == door_x && ry == door_y {
                    room_grid.set(rx, ry, ROOM_ORIGIN_FLAG | door_flag | room_type | room_id);
                } else {
                    room_grid.set(rx, ry, room_type | room_id);
                }
            }
        }
        room_id += 1;
    }
}

// ---------------------------------------------------------------------------
// Floor room collections
// ---------------------------------------------------------------------------

fn get_1x1(floor: usize, random: &mut dyn RandomSource) -> String {
    let prefix = if floor == 0 { "1x1_a" } else { "1x1_b" };
    alloc::format!("{}{}", prefix, random.next_int_bound(5) + 1)
}

fn get_1x1_secret(_floor: usize, random: &mut dyn RandomSource) -> String {
    alloc::format!("1x1_as{}", random.next_int_bound(4) + 1)
}

fn get_1x2_side_entrance(
    floor: usize,
    random: &mut dyn RandomSource,
    is_stairs_room: bool,
) -> String {
    if floor == 0 {
        alloc::format!("1x2_a{}", random.next_int_bound(9) + 1)
    } else if is_stairs_room {
        "1x2_c_stairs".to_string()
    } else {
        alloc::format!("1x2_c{}", random.next_int_bound(4) + 1)
    }
}

fn get_1x2_front_entrance(
    floor: usize,
    random: &mut dyn RandomSource,
    is_stairs_room: bool,
) -> String {
    if floor == 0 {
        alloc::format!("1x2_b{}", random.next_int_bound(5) + 1)
    } else if is_stairs_room {
        "1x2_d_stairs".to_string()
    } else {
        alloc::format!("1x2_d{}", random.next_int_bound(5) + 1)
    }
}

fn get_1x2_secret(floor: usize, random: &mut dyn RandomSource) -> String {
    if floor == 0 {
        alloc::format!("1x2_s{}", random.next_int_bound(2) + 1)
    } else {
        alloc::format!("1x2_se{}", random.next_int_bound(1) + 1)
    }
}

fn get_2x2(floor: usize, random: &mut dyn RandomSource) -> String {
    if floor == 0 {
        alloc::format!("2x2_a{}", random.next_int_bound(4) + 1)
    } else {
        alloc::format!("2x2_b{}", random.next_int_bound(5) + 1)
    }
}

fn get_2x2_secret(_floor: usize, _random: &mut dyn RandomSource) -> String {
    "2x2_s1".to_string()
}

// ---------------------------------------------------------------------------
// Piece placer
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct MansionPieceDef {
    template_name: String,
    position: Pos,
    rotation: Rotation,
    mirror: Mirror,
}

struct PlacementData {
    rotation: Rotation,
    position: Pos,
    wall_type: &'static str,
}

struct Placer<'a> {
    pieces: Vec<MansionPieceDef>,
    random: &'a mut dyn RandomSource,
    start_x: i32,
    start_y: i32,
}

impl<'a> Placer<'a> {
    fn add(&mut self, name: &str, position: Pos, rotation: Rotation) {
        self.add_mirror(name, position, rotation, Mirror::None);
    }

    fn add_mirror(&mut self, name: &str, position: Pos, rotation: Rotation, mirror: Mirror) {
        self.pieces.push(MansionPieceDef {
            template_name: name.to_string(),
            position,
            rotation,
            mirror,
        });
    }

    fn entrance(&mut self, data: &mut PlacementData) {
        let west = data.rotation.rotate_direction(Direction::West);
        let pos = rel(data.position, west, 9);
        let rot = data.rotation;
        self.add("entrance", pos, rot);
        let south = data.rotation.rotate_direction(Direction::South);
        data.position = rel(data.position, south, 16);
    }

    fn traverse_wall_piece(&mut self, data: &mut PlacementData) {
        let east = data.rotation.rotate_direction(Direction::East);
        let pos = rel(data.position, east, 7);
        let wall = data.wall_type;
        let rot = data.rotation;
        self.add(wall, pos, rot);
        let south = data.rotation.rotate_direction(Direction::South);
        data.position = rel(data.position, south, 8);
    }

    fn traverse_turn(&mut self, data: &mut PlacementData) {
        let south = data.rotation.rotate_direction(Direction::South);
        data.position = rel(data.position, south, -1);
        let pos = data.position;
        let rot = data.rotation;
        self.add("wall_corner", pos, rot);
        let south = data.rotation.rotate_direction(Direction::South);
        data.position = rel(data.position, south, -7);
        let west = data.rotation.rotate_direction(Direction::West);
        data.position = rel(data.position, west, -6);
        data.rotation = data.rotation.get_rotated(Rotation::Clockwise90);
    }

    fn traverse_inner_turn(&mut self, data: &mut PlacementData) {
        let south = data.rotation.rotate_direction(Direction::South);
        data.position = rel(data.position, south, 6);
        let east = data.rotation.rotate_direction(Direction::East);
        data.position = rel(data.position, east, 8);
        data.rotation = data.rotation.get_rotated(Rotation::CounterClockwise90);
    }

    #[allow(clippy::too_many_arguments)]
    fn traverse_outer_walls(
        &mut self,
        data: &mut PlacementData,
        grid: &SimpleGrid,
        grid_direction: Direction,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
    ) {
        let mut grid_x = start_x;
        let mut grid_y = start_y;
        let mut grid_dir = grid_direction;
        let start_direction = grid_direction;
        loop {
            if !is_house(grid, grid_x + grid_dir.step_x(), grid_y + grid_dir.step_z()) {
                self.traverse_turn(data);
                grid_dir = grid_dir.clockwise();
                if grid_x != end_x || grid_y != end_y || start_direction != grid_dir {
                    self.traverse_wall_piece(data);
                }
            } else if is_house(grid, grid_x + grid_dir.step_x(), grid_y + grid_dir.step_z())
                && is_house(
                    grid,
                    grid_x + grid_dir.step_x() + grid_dir.counter_clockwise().step_x(),
                    grid_y + grid_dir.step_z() + grid_dir.counter_clockwise().step_z(),
                )
            {
                self.traverse_inner_turn(data);
                grid_x += grid_dir.step_x();
                grid_y += grid_dir.step_z();
                grid_dir = grid_dir.counter_clockwise();
            } else {
                grid_x += grid_dir.step_x();
                grid_y += grid_dir.step_z();
                if grid_x != end_x || grid_y != end_y || start_direction != grid_dir {
                    self.traverse_wall_piece(data);
                }
            }
            if grid_x == end_x && grid_y == end_y && start_direction == grid_dir {
                break;
            }
        }
    }

    fn cell_origin(&self, roof_origin: Pos, rotation: Rotation, x: i32, y: i32) -> Pos {
        let south = rotation.rotate_direction(Direction::South);
        let east = rotation.rotate_direction(Direction::East);
        let p = rel(roof_origin, south, 8 + (y - self.start_y) * 8);
        rel(p, east, (x - self.start_x) * 8)
    }

    fn create_roof(
        &mut self,
        roof_origin: Pos,
        rotation: Rotation,
        grid: &SimpleGrid,
        above_grid: Option<&SimpleGrid>,
    ) {
        let rot_s = rotation.rotate_direction(Direction::South);
        let rot_e = rotation.rotate_direction(Direction::East);
        let rot_w = rotation.rotate_direction(Direction::West);
        let rot_n = rotation.rotate_direction(Direction::North);
        for y in 0..grid.height {
            for x in 0..grid.width {
                let position = self.cell_origin(roof_origin, rotation, x, y);
                let is_above = above_grid.map(|ag| is_house(ag, x, y)).unwrap_or(false);
                if is_house(grid, x, y) && !is_above {
                    self.add("roof", position.above_n(3), rotation);
                    if !is_house(grid, x + 1, y) {
                        let p2 = rel(position, rot_e, 6);
                        self.add("roof_front", p2, rotation);
                    }
                    if !is_house(grid, x - 1, y) {
                        let p2 = rel(rel(position, rot_e, 0), rot_s, 7);
                        self.add(
                            "roof_front",
                            p2,
                            rotation.get_rotated(Rotation::Clockwise180),
                        );
                    }
                    if !is_house(grid, x, y - 1) {
                        let p2 = rel(position, rot_w, 1);
                        self.add(
                            "roof_front",
                            p2,
                            rotation.get_rotated(Rotation::CounterClockwise90),
                        );
                    }
                    if !is_house(grid, x, y + 1) {
                        let p2 = rel(rel(position, rot_e, 6), rot_s, 6);
                        self.add(
                            "roof_front",
                            p2,
                            rotation.get_rotated(Rotation::Clockwise90),
                        );
                    }
                }
            }
        }
        if let Some(above) = above_grid {
            for y in 0..grid.height {
                for xx in 0..grid.width {
                    let var17 = self.cell_origin(roof_origin, rotation, xx, y);
                    let is_above = is_house(above, xx, y);
                    if is_house(grid, xx, y) && is_above {
                        if !is_house(grid, xx + 1, y) {
                            let p2 = rel(var17, rot_e, 7);
                            self.add("small_wall", p2, rotation);
                        }
                        if !is_house(grid, xx - 1, y) {
                            let p2 = rel(rel(var17, rot_w, 1), rot_s, 6);
                            self.add(
                                "small_wall",
                                p2,
                                rotation.get_rotated(Rotation::Clockwise180),
                            );
                        }
                        if !is_house(grid, xx, y - 1) {
                            let p2 = rel(rel(var17, rot_w, 0), rot_n, 1);
                            self.add(
                                "small_wall",
                                p2,
                                rotation.get_rotated(Rotation::CounterClockwise90),
                            );
                        }
                        if !is_house(grid, xx, y + 1) {
                            let p2 = rel(rel(var17, rot_e, 6), rot_s, 7);
                            self.add(
                                "small_wall",
                                p2,
                                rotation.get_rotated(Rotation::Clockwise90),
                            );
                        }
                        if !is_house(grid, xx + 1, y) {
                            if !is_house(grid, xx, y - 1) {
                                let p2 = rel(rel(var17, rot_e, 7), rot_n, 2);
                                self.add("small_wall_corner", p2, rotation);
                            }
                            if !is_house(grid, xx, y + 1) {
                                let p2 = rel(rel(var17, rot_e, 8), rot_s, 7);
                                self.add(
                                    "small_wall_corner",
                                    p2,
                                    rotation.get_rotated(Rotation::Clockwise90),
                                );
                            }
                        }
                        if !is_house(grid, xx - 1, y) {
                            if !is_house(grid, xx, y - 1) {
                                let p2 = rel(rel(var17, rot_w, 2), rot_n, 1);
                                self.add(
                                    "small_wall_corner",
                                    p2,
                                    rotation.get_rotated(Rotation::CounterClockwise90),
                                );
                            }
                            if !is_house(grid, xx, y + 1) {
                                let p2 = rel(rel(var17, rot_w, 1), rot_s, 8);
                                self.add(
                                    "small_wall_corner",
                                    p2,
                                    rotation.get_rotated(Rotation::Clockwise180),
                                );
                            }
                        }
                    }
                }
            }
        }
        for y in 0..grid.height {
            for xxx in 0..grid.width {
                let var19 = self.cell_origin(roof_origin, rotation, xxx, y);
                let is_above = above_grid.map(|ag| is_house(ag, xxx, y)).unwrap_or(false);
                if is_house(grid, xxx, y) && !is_above {
                    if !is_house(grid, xxx + 1, y) {
                        let p2 = rel(var19, rot_e, 6);
                        if !is_house(grid, xxx, y + 1) {
                            let p3 = rel(p2, rot_s, 6);
                            self.add("roof_corner", p3, rotation);
                        } else if is_house(grid, xxx + 1, y + 1) {
                            let p3 = rel(p2, rot_s, 5);
                            self.add("roof_inner_corner", p3, rotation);
                        }
                        if !is_house(grid, xxx, y - 1) {
                            self.add(
                                "roof_corner",
                                p2,
                                rotation.get_rotated(Rotation::CounterClockwise90),
                            );
                        } else if is_house(grid, xxx + 1, y - 1) {
                            let p3 = rel(rel(var19, rot_e, 9), rot_n, 2);
                            self.add(
                                "roof_inner_corner",
                                p3,
                                rotation.get_rotated(Rotation::Clockwise90),
                            );
                        }
                    }
                    if !is_house(grid, xxx - 1, y) {
                        let p2x = rel(rel(var19, rot_e, 0), rot_s, 0);
                        if !is_house(grid, xxx, y + 1) {
                            let p3 = rel(p2x, rot_s, 6);
                            self.add(
                                "roof_corner",
                                p3,
                                rotation.get_rotated(Rotation::Clockwise90),
                            );
                        } else if is_house(grid, xxx - 1, y + 1) {
                            let p3 = rel(rel(p2x, rot_s, 8), rot_w, 3);
                            self.add(
                                "roof_inner_corner",
                                p3,
                                rotation.get_rotated(Rotation::CounterClockwise90),
                            );
                        }
                        if !is_house(grid, xxx, y - 1) {
                            self.add(
                                "roof_corner",
                                p2x,
                                rotation.get_rotated(Rotation::Clockwise180),
                            );
                        } else if is_house(grid, xxx - 1, y - 1) {
                            let p3 = rel(p2x, rot_s, 1);
                            self.add(
                                "roof_inner_corner",
                                p3,
                                rotation.get_rotated(Rotation::Clockwise180),
                            );
                        }
                    }
                }
            }
        }
    }

    fn add_room_1x1(
        &mut self,
        room_pos: Pos,
        rotation: Rotation,
        floor: usize,
        door_dir: Option<Direction>,
    ) {
        let mut piece_rot = Rotation::None;
        let mut room_type = get_1x1(floor, self.random);
        if door_dir != Some(Direction::East) {
            if door_dir == Some(Direction::North) {
                piece_rot = piece_rot.get_rotated(Rotation::CounterClockwise90);
            } else if door_dir == Some(Direction::West) {
                piece_rot = piece_rot.get_rotated(Rotation::Clockwise180);
            } else if door_dir == Some(Direction::South) {
                piece_rot = piece_rot.get_rotated(Rotation::Clockwise90);
            } else {
                room_type = get_1x1_secret(floor, self.random);
            }
        }
        let mut orientation =
            get_zero_position_with_transform(Pos::new(1, 0, 0), Mirror::None, piece_rot, 7, 7);
        piece_rot = piece_rot.get_rotated(rotation);
        orientation = rotate_pos(orientation, rotation);
        let pos = room_pos.offset(orientation.x, 0, orientation.z);
        self.add(&room_type, pos, piece_rot);
    }

    #[allow(clippy::too_many_arguments)]
    fn add_room_1x2(
        &mut self,
        room_pos: Pos,
        rotation: Rotation,
        floor: usize,
        room_dir: Option<Direction>,
        door_dir: Option<Direction>,
        is_stairs_room: bool,
    ) {
        let rot_e = rotation.rotate_direction(Direction::East);
        let rot_w = rotation.rotate_direction(Direction::West);
        let rot_s = rotation.rotate_direction(Direction::South);
        let rot_n = rotation.rotate_direction(Direction::North);
        if door_dir == Some(Direction::East) && room_dir == Some(Direction::South) {
            let pos = rel(room_pos, rot_e, 1);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add(&name, pos, rotation);
        } else if door_dir == Some(Direction::East) && room_dir == Some(Direction::North) {
            let pos = rel(rel(room_pos, rot_e, 1), rot_s, 6);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add_mirror(&name, pos, rotation, Mirror::LeftRight);
        } else if door_dir == Some(Direction::West) && room_dir == Some(Direction::North) {
            let pos = rel(rel(room_pos, rot_e, 7), rot_s, 6);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add(&name, pos, rotation.get_rotated(Rotation::Clockwise180));
        } else if door_dir == Some(Direction::West) && room_dir == Some(Direction::South) {
            let pos = rel(room_pos, rot_e, 7);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add_mirror(&name, pos, rotation, Mirror::FrontBack);
        } else if door_dir == Some(Direction::South) && room_dir == Some(Direction::East) {
            let pos = rel(room_pos, rot_e, 1);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add_mirror(
                &name,
                pos,
                rotation.get_rotated(Rotation::Clockwise90),
                Mirror::LeftRight,
            );
        } else if door_dir == Some(Direction::South) && room_dir == Some(Direction::West) {
            let pos = rel(room_pos, rot_e, 7);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add(&name, pos, rotation.get_rotated(Rotation::Clockwise90));
        } else if door_dir == Some(Direction::North) && room_dir == Some(Direction::West) {
            let pos = rel(rel(room_pos, rot_e, 7), rot_s, 6);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add_mirror(
                &name,
                pos,
                rotation.get_rotated(Rotation::Clockwise90),
                Mirror::FrontBack,
            );
        } else if door_dir == Some(Direction::North) && room_dir == Some(Direction::East) {
            let pos = rel(rel(room_pos, rot_e, 1), rot_s, 6);
            let name = get_1x2_side_entrance(floor, self.random, is_stairs_room);
            self.add(
                &name,
                pos,
                rotation.get_rotated(Rotation::CounterClockwise90),
            );
        } else if door_dir == Some(Direction::South) && room_dir == Some(Direction::North) {
            let pos = rel(rel(room_pos, rot_e, 1), rot_n, 8);
            let name = get_1x2_front_entrance(floor, self.random, is_stairs_room);
            self.add(&name, pos, rotation);
        } else if door_dir == Some(Direction::North) && room_dir == Some(Direction::South) {
            let pos = rel(rel(room_pos, rot_e, 7), rot_s, 14);
            let name = get_1x2_front_entrance(floor, self.random, is_stairs_room);
            self.add(&name, pos, rotation.get_rotated(Rotation::Clockwise180));
        } else if door_dir == Some(Direction::West) && room_dir == Some(Direction::East) {
            let pos = rel(room_pos, rot_e, 15);
            let name = get_1x2_front_entrance(floor, self.random, is_stairs_room);
            self.add(&name, pos, rotation.get_rotated(Rotation::Clockwise90));
        } else if door_dir == Some(Direction::East) && room_dir == Some(Direction::West) {
            let pos = rel(rel(room_pos, rot_w, 7), rot_s, 6);
            let name = get_1x2_front_entrance(floor, self.random, is_stairs_room);
            self.add(
                &name,
                pos,
                rotation.get_rotated(Rotation::CounterClockwise90),
            );
        } else if door_dir == Some(Direction::Up) && room_dir == Some(Direction::East) {
            let pos = rel(room_pos, rot_e, 15);
            let name = get_1x2_secret(floor, self.random);
            self.add(&name, pos, rotation.get_rotated(Rotation::Clockwise90));
        } else if door_dir == Some(Direction::Up) && room_dir == Some(Direction::South) {
            let pos = rel(rel(room_pos, rot_e, 1), rot_n, 0);
            let name = get_1x2_secret(floor, self.random);
            self.add(&name, pos, rotation);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_room_2x2(
        &mut self,
        room_pos: Pos,
        rotation: Rotation,
        floor: usize,
        room_dir: Option<Direction>,
        door_dir: Option<Direction>,
    ) {
        let mut east = 0;
        let mut south = 0;
        let mut rot = rotation;
        let mut mirror = Mirror::None;
        if door_dir == Some(Direction::East) && room_dir == Some(Direction::South) {
            east = -7;
        } else if door_dir == Some(Direction::East) && room_dir == Some(Direction::North) {
            east = -7;
            south = 6;
            mirror = Mirror::LeftRight;
        } else if door_dir == Some(Direction::North) && room_dir == Some(Direction::East) {
            east = 1;
            south = 14;
            rot = rotation.get_rotated(Rotation::CounterClockwise90);
        } else if door_dir == Some(Direction::North) && room_dir == Some(Direction::West) {
            east = 7;
            south = 14;
            rot = rotation.get_rotated(Rotation::CounterClockwise90);
            mirror = Mirror::LeftRight;
        } else if door_dir == Some(Direction::South) && room_dir == Some(Direction::West) {
            east = 7;
            south = -8;
            rot = rotation.get_rotated(Rotation::Clockwise90);
        } else if door_dir == Some(Direction::South) && room_dir == Some(Direction::East) {
            east = 1;
            south = -8;
            rot = rotation.get_rotated(Rotation::Clockwise90);
            mirror = Mirror::LeftRight;
        } else if door_dir == Some(Direction::West) && room_dir == Some(Direction::North) {
            east = 15;
            south = 6;
            rot = rotation.get_rotated(Rotation::Clockwise180);
        } else if door_dir == Some(Direction::West) && room_dir == Some(Direction::South) {
            east = 15;
            mirror = Mirror::FrontBack;
        }
        let rot_e = rotation.rotate_direction(Direction::East);
        let rot_s = rotation.rotate_direction(Direction::South);
        let pos = rel(rel(room_pos, rot_e, east), rot_s, south);
        let name = get_2x2(floor, self.random);
        self.add_mirror(&name, pos, rot, mirror);
    }

    fn add_room_2x2_secret(&mut self, room_pos: Pos, rotation: Rotation, floor: usize) {
        let rot_e = rotation.rotate_direction(Direction::East);
        let pos = rel(room_pos, rot_e, 1);
        let name = get_2x2_secret(floor, self.random);
        self.add_mirror(&name, pos, rotation, Mirror::None);
    }
}

fn generate_mansion_pieces(
    origin: Pos,
    rotation: Rotation,
    pieces: &mut Vec<MansionPieceDef>,
    random: &mut dyn RandomSource,
) -> MansionGrid {
    let mansion = MansionGrid::new(random);
    let mut placer = Placer {
        pieces: Vec::new(),
        random,
        start_x: mansion.entrance_x + 1,
        start_y: mansion.entrance_y + 1,
    };
    let mut data = PlacementData {
        rotation,
        position: origin,
        wall_type: "wall_flat",
    };
    placer.entrance(&mut data);
    let mut second_data = PlacementData {
        rotation: data.rotation,
        position: data.position.above_n(8),
        wall_type: "wall_window",
    };
    let start_x = mansion.entrance_x + 1;
    let start_y = mansion.entrance_y + 1;
    let end_x = mansion.entrance_x + 1;
    let end_y = mansion.entrance_y;
    placer.traverse_outer_walls(
        &mut data,
        &mansion.base_grid,
        Direction::South,
        start_x,
        start_y,
        end_x,
        end_y,
    );
    placer.traverse_outer_walls(
        &mut second_data,
        &mansion.base_grid,
        Direction::South,
        start_x,
        start_y,
        end_x,
        end_y,
    );
    let mut third_data = PlacementData {
        rotation: data.rotation,
        position: data.position.above_n(19),
        wall_type: "wall_window",
    };
    let mut done = false;
    for y in 0..mansion.third_floor_grid.height {
        if done {
            break;
        }
        let mut x = mansion.third_floor_grid.width - 1;
        while x >= 0 && !done {
            if is_house(&mansion.third_floor_grid, x, y) {
                let rs = rotation.rotate_direction(Direction::South);
                let re = rotation.rotate_direction(Direction::East);
                third_data.position = rel(third_data.position, rs, 8 + (y - start_y) * 8);
                third_data.position = rel(third_data.position, re, (x - start_x) * 8);
                placer.traverse_wall_piece(&mut third_data);
                placer.traverse_outer_walls(
                    &mut third_data,
                    &mansion.third_floor_grid,
                    Direction::South,
                    x,
                    y,
                    x,
                    y,
                );
                done = true;
            }
            x -= 1;
        }
    }
    placer.create_roof(
        origin.above_n(16),
        rotation,
        &mansion.base_grid,
        Some(&mansion.third_floor_grid),
    );
    placer.create_roof(
        origin.above_n(27),
        rotation,
        &mansion.third_floor_grid,
        None,
    );

    for floor_num in 0..3usize {
        let floor_origin =
            origin.above_n(8 * floor_num as i32 + if floor_num == 2 { 3 } else { 0 });
        let rooms = &mansion.floor_rooms[floor_num];
        let grid = if floor_num == 2 {
            &mansion.third_floor_grid
        } else {
            &mansion.base_grid
        };
        let south_piece = if floor_num == 0 {
            "carpet_south_1"
        } else {
            "carpet_south_2"
        };
        let west_piece = if floor_num == 0 {
            "carpet_west_1"
        } else {
            "carpet_west_2"
        };
        let rot_s = rotation.rotate_direction(Direction::South);
        let rot_e = rotation.rotate_direction(Direction::East);
        let rot_w = rotation.rotate_direction(Direction::West);
        let rot_n = rotation.rotate_direction(Direction::North);
        for y in 0..grid.height {
            for xx in 0..grid.width {
                if grid.get(xx, y) == 1 {
                    let pos = rel(floor_origin, rot_s, 8 + (y - start_y) * 8);
                    let pos = rel(pos, rot_e, (xx - start_x) * 8);
                    placer.add("corridor_floor", pos, rotation);
                    if grid.get(xx, y - 1) == 1
                        || (rooms.get(xx, y - 1) & ROOM_CORRIDOR_FLAG) == ROOM_CORRIDOR_FLAG
                    {
                        let p = rel(pos, rot_e, 1).above();
                        placer.add("carpet_north", p, rotation);
                    }
                    if grid.get(xx + 1, y) == 1
                        || (rooms.get(xx + 1, y) & ROOM_CORRIDOR_FLAG) == ROOM_CORRIDOR_FLAG
                    {
                        let p = rel(rel(pos, rot_s, 1), rot_e, 5).above();
                        placer.add("carpet_east", p, rotation);
                    }
                    if grid.get(xx, y + 1) == 1
                        || (rooms.get(xx, y + 1) & ROOM_CORRIDOR_FLAG) == ROOM_CORRIDOR_FLAG
                    {
                        let p = rel(rel(pos, rot_s, 5), rot_w, 1);
                        placer.add(south_piece, p, rotation);
                    }
                    if grid.get(xx - 1, y) == 1
                        || (rooms.get(xx - 1, y) & ROOM_CORRIDOR_FLAG) == ROOM_CORRIDOR_FLAG
                    {
                        let p = rel(rel(pos, rot_w, 1), rot_n, 1);
                        placer.add(west_piece, p, rotation);
                    }
                }
            }
        }
        let wall_piece = if floor_num == 0 {
            "indoors_wall_1"
        } else {
            "indoors_wall_2"
        };
        let door_piece = if floor_num == 0 {
            "indoors_door_1"
        } else {
            "indoors_door_2"
        };
        let mut door_dirs: Vec<Direction> = Vec::new();
        for y in 0..grid.height {
            for xxx in 0..grid.width {
                let mut third_floor_start_room = floor_num == 2 && grid.get(xxx, y) == 3;
                if grid.get(xxx, y) == 2 || third_floor_start_room {
                    let room_data = rooms.get(xxx, y);
                    let room_type = room_data & ROOM_TYPE_MASK;
                    let room_id = room_data & ROOM_ID_MASK;
                    third_floor_start_room = third_floor_start_room
                        && (room_data & ROOM_CORRIDOR_FLAG) == ROOM_CORRIDOR_FLAG;
                    door_dirs.clear();
                    if (room_data & ROOM_DOOR_FLAG) == ROOM_DOOR_FLAG {
                        for direction in Direction::HORIZONTAL {
                            if grid.get(xxx + direction.step_x(), y + direction.step_z()) == 1 {
                                door_dirs.push(direction);
                            }
                        }
                    }
                    let mut door_dir: Option<Direction> = None;
                    if !door_dirs.is_empty() {
                        door_dir = Some(
                            door_dirs
                                [placer.random.next_int_bound(door_dirs.len() as i32) as usize],
                        );
                    } else if (room_data & ROOM_ORIGIN_FLAG) == ROOM_ORIGIN_FLAG {
                        door_dir = Some(Direction::Up);
                    }
                    let mut room_pos = rel(floor_origin, rot_s, 8 + (y - start_y) * 8);
                    room_pos = rel(room_pos, rot_e, -1 + (xxx - start_x) * 8);
                    if is_house(grid, xxx - 1, y)
                        && !mansion.is_room_id(grid, xxx - 1, y, floor_num, room_id)
                    {
                        let name = if door_dir == Some(Direction::West) {
                            door_piece
                        } else {
                            wall_piece
                        };
                        placer.add(name, room_pos, rotation);
                    }
                    if grid.get(xxx + 1, y) == 1 && !third_floor_start_room {
                        let posx = rel(room_pos, rot_e, 8);
                        let name = if door_dir == Some(Direction::East) {
                            door_piece
                        } else {
                            wall_piece
                        };
                        placer.add(name, posx, rotation);
                    }
                    if is_house(grid, xxx, y + 1)
                        && !mansion.is_room_id(grid, xxx, y + 1, floor_num, room_id)
                    {
                        let posx = rel(rel(room_pos, rot_s, 7), rot_e, 7);
                        let name = if door_dir == Some(Direction::South) {
                            door_piece
                        } else {
                            wall_piece
                        };
                        placer.add(name, posx, rotation.get_rotated(Rotation::Clockwise90));
                    }
                    if grid.get(xxx, y - 1) == 1 && !third_floor_start_room {
                        let posx = rel(rel(room_pos, rot_n, 1), rot_e, 7);
                        let name = if door_dir == Some(Direction::North) {
                            door_piece
                        } else {
                            wall_piece
                        };
                        placer.add(name, posx, rotation.get_rotated(Rotation::Clockwise90));
                    }
                    if room_type == ROOM_1X1 {
                        placer.add_room_1x1(room_pos, rotation, floor_num, door_dir);
                    } else if room_type == ROOM_1X2 && door_dir.is_some() {
                        let room_dir =
                            mansion.get_1x2_room_direction(grid, xxx, y, floor_num, room_id);
                        let is_stairs_room = (room_data & ROOM_STAIRS_FLAG) == ROOM_STAIRS_FLAG;
                        placer.add_room_1x2(
                            room_pos,
                            rotation,
                            floor_num,
                            room_dir,
                            door_dir,
                            is_stairs_room,
                        );
                    } else if room_type == ROOM_2X2
                        && door_dir.is_some()
                        && door_dir != Some(Direction::Up)
                    {
                        if let Some(door) = door_dir {
                            let mut room_dir = door.clockwise();
                            if !mansion.is_room_id(
                                grid,
                                xxx + room_dir.step_x(),
                                y + room_dir.step_z(),
                                floor_num,
                                room_id,
                            ) {
                                room_dir = room_dir.opposite();
                            }
                            placer.add_room_2x2(
                                room_pos,
                                rotation,
                                floor_num,
                                Some(room_dir),
                                door_dir,
                            );
                        }
                    } else if room_type == ROOM_2X2 && door_dir == Some(Direction::Up) {
                        placer.add_room_2x2_secret(room_pos, rotation, floor_num);
                    }
                }
            }
        }
    }
    *pieces = placer.pieces;
    mansion
}

// ---------------------------------------------------------------------------
// Template pieces and structure hook
// ---------------------------------------------------------------------------

pub struct MansionTemplatePiece {
    pub(crate) base: PieceBase,
    template_name: String,
    template_position: Pos,
    rotation: Rotation,
    mirror: Mirror,
}

impl MansionTemplatePiece {
    fn new(
        registry: &StructureRegistry,
        template_name: &str,
        position: Pos,
        rotation: Rotation,
        mirror: Mirror,
    ) -> Self {
        let full_name = alloc::format!("woodland_mansion/{}", template_name);
        let template = registry.templates.get_or_empty(&full_name);
        let bbox = template.get_bounding_box(position, rotation, Pos::new(0, 0, 0), mirror);
        Self {
            base: PieceBase::new(bbox, None),
            template_name: full_name,
            template_position: position,
            rotation,
            mirror,
        }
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
        let rotation = self.rotation;
        let mut params = TemplatePieceParams {
            template_name: self.template_name.clone(),
            position: self.template_position,
            rotation,
            mirror: self.mirror,
            pivot: Pos::new(0, 0, 0),
            processors: alloc::vec![block_ignore_structure()],
            liquid_settings: LiquidSettings::ApplyWaterlogging,
            known_shape: false,
            bounding_box: self.base.bbox,
        };
        run_template_piece(
            &mut params,
            region,
            registry,
            random,
            chunk_bb,
            reference_pos,
            world_seed,
            |region, marker, pos, random| {
                if marker.starts_with("Chest") {
                    let mut chest_state = blocks::default_state("chest");
                    let face = if marker == "ChestWest" {
                        Some(rotation.rotate_direction(Direction::West))
                    } else if marker == "ChestEast" {
                        Some(rotation.rotate_direction(Direction::East))
                    } else if marker == "ChestSouth" {
                        Some(rotation.rotate_direction(Direction::South))
                    } else if marker == "ChestNorth" {
                        Some(rotation.rotate_direction(Direction::North))
                    } else {
                        None
                    };
                    if let Some(d) = face {
                        chest_state = blocks::with_property(
                            chest_state,
                            "facing",
                            super::piece_base::dir_name(d),
                        );
                    }
                    if chunk_bb.is_inside_pos(pos)
                        && blocks::block_name(region.get_block(pos.x, pos.y, pos.z)) != "chest"
                    {
                        region.set_block_with_flags(pos.x, pos.y, pos.z, chest_state, 2);
                        random.next_long();
                    }
                } else {
                    let count = match marker {
                        "Mage" | "Warrior" => 1,
                        "Group of Allays" => region.level_random.next_int_bound(3) + 1,
                        _ => return,
                    };
                    for _ in 0..count {
                        let _ = region.level_random.next_double();
                        let _ = region.level_random.next_double();
                        let _ = region.level_random.next_float();
                        region.set_block_with_flags(pos.x, pos.y, pos.z, 0, 2);
                    }
                }
            },
        );
        self.base.bbox = params.bounding_box;
    }
}

fn lowest_y(
    context: &mut StructureContext,
    min_x: i32,
    min_z: i32,
    size_x: i32,
    size_z: i32,
) -> i32 {
    let h00 = context.first_occupied_height(min_x, min_z, HeightmapType::WorldSurfaceWg);
    let h01 = context.first_occupied_height(min_x, min_z + size_z, HeightmapType::WorldSurfaceWg);
    let h10 = context.first_occupied_height(min_x + size_x, min_z, HeightmapType::WorldSurfaceWg);
    let h11 = context.first_occupied_height(
        min_x + size_x,
        min_z + size_z,
        HeightmapType::WorldSurfaceWg,
    );
    h00.min(h01).min(h10.min(h11))
}

pub(crate) fn find_mansion(context: &mut StructureContext) -> Option<GenerationStub> {
    let block_x = context.chunk_x * 16 + 7;
    let block_z = context.chunk_z * 16 + 7;
    if !context.could_valid_biome_exist_in_terrain_column(block_x, block_z) {
        return None;
    }
    let rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
    let mut offset_x = 5;
    let mut offset_z = 5;
    match rotation {
        Rotation::Clockwise90 => offset_x = -5,
        Rotation::Clockwise180 => {
            offset_x = -5;
            offset_z = -5;
        }
        Rotation::CounterClockwise90 => offset_z = -5,
        _ => {}
    }
    let y = lowest_y(context, block_x, block_z, offset_x, offset_z);
    if y < 60 {
        return None;
    }
    let start_pos = Pos::new(block_x, y, block_z);
    let mut defs = Vec::new();
    let _ = generate_mansion_pieces(start_pos, rotation, &mut defs, &mut context.random);
    let mut pieces = Vec::new();
    for def in defs {
        let piece = MansionTemplatePiece::new(
            context.registry,
            &def.template_name,
            def.position,
            def.rotation,
            def.mirror,
        );
        pieces.push(StructurePiece::WoodlandMansion(Rc::new(RefCell::new(
            piece,
        ))));
    }
    Some(GenerationStub::new(start_pos, pieces))
}
