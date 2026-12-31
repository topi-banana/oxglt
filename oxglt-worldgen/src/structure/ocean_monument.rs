//! Ocean monument structure generation and pieces (vanilla 26.4.1).

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks;
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;
use super::piece::StructurePiece;
use super::piece_base::PieceBase;
use super::world::{GenerationStub, StructureContext};

fn s(name: &str) -> u16 {
    blocks::default_state(name)
}

fn prismarine() -> u16 {
    s("prismarine")
}
fn prismarine_bricks() -> u16 {
    s("prismarine_bricks")
}
fn dark_prismarine() -> u16 {
    s("dark_prismarine")
}
fn sea_lantern() -> u16 {
    s("sea_lantern")
}
fn water() -> u16 {
    s("water")
}
fn air() -> u16 {
    0
}

const DIR_INDEX_UP: usize = 1;
const DIR_INDEX_NORTH: usize = 2;
const DIR_INDEX_SOUTH: usize = 3;
const DIR_INDEX_WEST: usize = 4;
const DIR_INDEX_EAST: usize = 5;

fn opp_index(i: usize) -> usize {
    i ^ 1
}

const GRIDROOM_SOURCE_INDEX: usize = 2;
const GRIDROOM_TOP_CONNECT_INDEX: usize = 52;
const GRIDROOM_LEFTWING_CONNECT_INDEX: usize = 25;
const GRIDROOM_RIGHTWING_CONNECT_INDEX: usize = 29;

fn get_room_index(x: i32, y: i32, z: i32) -> usize {
    (y * 25 + z * 5 + x) as usize
}

#[derive(Clone)]
struct RoomNode {
    orig_index: i32,
    connections: [Option<usize>; 6],
    has_opening: [bool; 6],
    claimed: bool,
    is_source: bool,
    scan_index: i32,
}

impl RoomNode {
    fn new(orig_index: i32) -> Self {
        Self {
            orig_index,
            connections: [None; 6],
            has_opening: [false; 6],
            claimed: false,
            is_source: false,
            scan_index: 0,
        }
    }
    fn update_openings(&mut self) {
        for i in 0..6 {
            self.has_opening[i] = self.connections[i].is_some();
        }
    }
    fn count_openings(&self) -> i32 {
        self.has_opening.iter().filter(|&&b| b).count() as i32
    }
    fn is_special(&self) -> bool {
        self.orig_index >= 75
    }
}

struct MonumentGraph {
    nodes: Vec<RoomNode>,
}

impl MonumentGraph {
    fn has_opening(&self, idx: usize, dir: Direction) -> bool {
        self.nodes[idx].has_opening[dir.index()]
    }
    fn conn(&self, idx: usize, dir: Direction) -> Option<usize> {
        self.nodes[idx].connections[dir.index()]
    }
}

fn set_connection(nodes: &mut [RoomNode], a: usize, dir_idx: usize, b: usize) {
    nodes[a].connections[dir_idx] = Some(b);
    nodes[b].connections[opp_index(dir_idx)] = Some(a);
}

fn find_source(nodes: &mut [RoomNode], idx: usize, scan: i32) -> bool {
    if nodes[idx].is_source {
        return true;
    }
    nodes[idx].scan_index = scan;
    let conns = nodes[idx].connections;
    let opens = nodes[idx].has_opening;
    for i in 0..6 {
        if let Some(c) = conns[i] {
            if opens[i] && nodes[c].scan_index != scan && find_source(nodes, c, scan) {
                return true;
            }
        }
    }
    false
}

fn shuffle_indices(indices: &mut [usize], random: &mut dyn RandomSource) {
    let mut i = indices.len();
    while i > 1 {
        let j = random.next_int_bound(i as i32) as usize;
        indices.swap(i - 1, j);
        i -= 1;
    }
}

struct RoomGraphResult {
    nodes: Vec<RoomNode>,
    room_defs: Vec<usize>,
    source_node: usize,
    core_node: usize,
    roof_node: usize,
    left_wing_node: usize,
    right_wing_node: usize,
}

fn generate_room_graph(random: &mut dyn RandomSource) -> RoomGraphResult {
    let mut nodes: Vec<RoomNode> = Vec::new();
    let mut grid: [Option<usize>; 75] = [None; 75];
    for (pos, cell) in grid.iter_mut().enumerate() {
        let y = (pos / 25) as i32;
        let rem = pos % 25;
        let z = (rem / 5) as i32;
        let x = (rem % 5) as i32;
        let exists = match y {
            0 => x < 5 && z < 4,
            1 => x < 5 && z < 4,
            2 => (1..=3).contains(&x) && z < 2,
            _ => false,
        };
        if exists {
            let id = nodes.len();
            nodes.push(RoomNode::new(pos as i32));
            *cell = Some(id);
        }
    }
    for (pos, cell) in grid.iter().enumerate() {
        let Some(pos_node) = *cell else {
            continue;
        };
        let y = (pos / 25) as i32;
        let rem = pos % 25;
        let z = (rem / 5) as i32;
        let x = (rem % 5) as i32;
        for direction in Direction::VALUES {
            let nx = x + direction.step_x();
            let ny = y + direction.step_y();
            let nz = z + direction.step_z();
            if (0..5).contains(&nx) && (0..5).contains(&nz) && (0..3).contains(&ny) {
                let npos = get_room_index(nx, ny, nz);
                if let Some(neigh) = grid[npos] {
                    if nz == z {
                        set_connection(&mut nodes, pos_node, direction.index(), neigh);
                    } else {
                        set_connection(&mut nodes, pos_node, direction.opposite().index(), neigh);
                    }
                }
            }
        }
    }
    let roof_node = nodes.len();
    nodes.push(RoomNode::new(1003));
    let left_wing_node = nodes.len();
    nodes.push(RoomNode::new(1001));
    let right_wing_node = nodes.len();
    nodes.push(RoomNode::new(1002));
    let top_connect = grid[GRIDROOM_TOP_CONNECT_INDEX].unwrap();
    set_connection(&mut nodes, top_connect, DIR_INDEX_UP, roof_node);
    let left_connect = grid[GRIDROOM_LEFTWING_CONNECT_INDEX].unwrap();
    set_connection(&mut nodes, left_connect, DIR_INDEX_SOUTH, left_wing_node);
    let right_connect = grid[GRIDROOM_RIGHTWING_CONNECT_INDEX].unwrap();
    set_connection(&mut nodes, right_connect, DIR_INDEX_SOUTH, right_wing_node);
    nodes[roof_node].claimed = true;
    nodes[left_wing_node].claimed = true;
    nodes[right_wing_node].claimed = true;
    let source_node = grid[GRIDROOM_SOURCE_INDEX].unwrap();
    nodes[source_node].is_source = true;
    nodes[source_node].claimed = true;
    let core_x = random.next_int_bound(4);
    let core_node = grid[get_room_index(core_x, 0, 2)].unwrap();
    nodes[core_node].claimed = true;
    // Claim the connected core cluster (east, north, up and combinations).
    let core_east = nodes[core_node].connections[DIR_INDEX_EAST].unwrap();
    let core_north = nodes[core_node].connections[DIR_INDEX_NORTH].unwrap();
    let core_up = nodes[core_node].connections[DIR_INDEX_UP].unwrap();
    nodes[core_east].claimed = true;
    nodes[core_north].claimed = true;
    let east_north = nodes[core_east].connections[DIR_INDEX_NORTH].unwrap();
    nodes[east_north].claimed = true;
    nodes[core_up].claimed = true;
    let east_up = nodes[core_east].connections[DIR_INDEX_UP].unwrap();
    nodes[east_up].claimed = true;
    let north_up = nodes[core_north].connections[DIR_INDEX_UP].unwrap();
    nodes[north_up].claimed = true;
    let east_north_up = nodes[east_north].connections[DIR_INDEX_UP].unwrap();
    nodes[east_north_up].claimed = true;

    let mut room_defs: Vec<usize> = Vec::new();
    for &id in grid.iter().flatten() {
        nodes[id].update_openings();
        room_defs.push(id);
    }
    nodes[roof_node].update_openings();
    shuffle_indices(&mut room_defs, random);

    let mut scan_index = 1i32;
    for &defx in &room_defs {
        let mut close_count = 0;
        let mut attempts = 0;
        while close_count < 2 && attempts < 5 {
            attempts += 1;
            let f = random.next_int_bound(6) as usize;
            if nodes[defx].has_opening[f] {
                let conn = nodes[defx].connections[f].unwrap();
                let of = opp_index(f);
                nodes[defx].has_opening[f] = false;
                nodes[conn].has_opening[of] = false;
                let s1 = scan_index;
                scan_index += 1;
                let ok1 = find_source(&mut nodes, defx, s1);
                let ok2 = if ok1 {
                    let s2 = scan_index;
                    scan_index += 1;
                    find_source(&mut nodes, conn, s2)
                } else {
                    false
                };
                if ok1 && ok2 {
                    close_count += 1;
                } else {
                    nodes[defx].has_opening[f] = true;
                    nodes[conn].has_opening[of] = true;
                }
            }
        }
    }
    room_defs.push(roof_node);
    room_defs.push(left_wing_node);
    room_defs.push(right_wing_node);
    RoomGraphResult {
        nodes,
        room_defs,
        source_node,
        core_node,
        roof_node,
        left_wing_node,
        right_wing_node,
    }
}

// ---------------------------------------------------------------------------
// Piece definitions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum MonumentRoomKind {
    EntryRoom,
    CoreRoom,
    SimpleRoom { main_design: i32 },
    SimpleTopRoom,
    DoubleX,
    DoubleXY,
    DoubleY,
    DoubleYZ,
    DoubleZ,
    WingRoom { main_design: i32 },
    Penthouse,
}

enum MonumentKind {
    Building,
    Room(MonumentRoomKind),
}

pub struct OceanMonumentPiece {
    pub(crate) base: PieceBase,
    graph: Rc<MonumentGraph>,
    room_idx: Option<usize>,
    kind: MonumentKind,
    children: Vec<Rc<RefCell<OceanMonumentPiece>>>,
}

impl OceanMonumentPiece {
    pub(crate) fn bbox(&self) -> BBox {
        self.base.bbox
    }
}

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

fn room_bounding_box(
    orientation: Direction,
    room_index: i32,
    room_width: i32,
    room_height: i32,
    room_depth: i32,
) -> BBox {
    let room_x = room_index % 5;
    let room_z = room_index / 5 % 5;
    let room_y = room_index / 25;
    let mut bb = make_bounding_box(
        0,
        0,
        0,
        orientation,
        room_width * 8,
        room_height * 4,
        room_depth * 8,
    );
    match orientation {
        Direction::North => bb = bb.moved(room_x * 8, room_y * 4, -(room_z + room_depth) * 8 + 1),
        Direction::South => bb = bb.moved(room_x * 8, room_y * 4, room_z * 8),
        Direction::West => bb = bb.moved(-(room_z + room_depth) * 8 + 1, room_y * 4, room_x * 8),
        _ => bb = bb.moved(room_z * 8, room_y * 4, room_x * 8),
    }
    bb
}

struct PendingPiece {
    base: PieceBase,
    room_idx: Option<usize>,
    kind: MonumentRoomKind,
}

fn room_piece_mask(orientation: Direction, idx: i32, w: i32, h: i32, d: i32) -> PieceBase {
    PieceBase::new(
        room_bounding_box(orientation, idx, w, h, d),
        Some(orientation),
    )
}

fn fit_double_xy_fits(graph: &[RoomNode], def: usize) -> bool {
    if graph[def].has_opening[DIR_INDEX_EAST]
        && !graph[graph[def].connections[DIR_INDEX_EAST].unwrap()].claimed
        && graph[def].has_opening[DIR_INDEX_UP]
        && !graph[graph[def].connections[DIR_INDEX_UP].unwrap()].claimed
    {
        let east = graph[def].connections[DIR_INDEX_EAST].unwrap();
        return graph[east].has_opening[DIR_INDEX_UP]
            && !graph[graph[east].connections[DIR_INDEX_UP].unwrap()].claimed;
    }
    false
}

fn fit_double_yz_fits(graph: &[RoomNode], def: usize) -> bool {
    if graph[def].has_opening[DIR_INDEX_NORTH]
        && !graph[graph[def].connections[DIR_INDEX_NORTH].unwrap()].claimed
        && graph[def].has_opening[DIR_INDEX_UP]
        && !graph[graph[def].connections[DIR_INDEX_UP].unwrap()].claimed
    {
        let north = graph[def].connections[DIR_INDEX_NORTH].unwrap();
        return graph[north].has_opening[DIR_INDEX_UP]
            && !graph[graph[north].connections[DIR_INDEX_UP].unwrap()].claimed;
    }
    false
}

fn fit_double_z_fits(graph: &[RoomNode], def: usize) -> bool {
    graph[def].has_opening[DIR_INDEX_NORTH]
        && !graph[graph[def].connections[DIR_INDEX_NORTH].unwrap()].claimed
}

fn fit_double_x_fits(graph: &[RoomNode], def: usize) -> bool {
    graph[def].has_opening[DIR_INDEX_EAST]
        && !graph[graph[def].connections[DIR_INDEX_EAST].unwrap()].claimed
}

fn fit_double_y_fits(graph: &[RoomNode], def: usize) -> bool {
    graph[def].has_opening[DIR_INDEX_UP]
        && !graph[graph[def].connections[DIR_INDEX_UP].unwrap()].claimed
}

fn fit_simple_top_fits(graph: &[RoomNode], def: usize) -> bool {
    !graph[def].has_opening[DIR_INDEX_WEST]
        && !graph[def].has_opening[DIR_INDEX_EAST]
        && !graph[def].has_opening[DIR_INDEX_NORTH]
        && !graph[def].has_opening[DIR_INDEX_SOUTH]
        && !graph[def].has_opening[DIR_INDEX_UP]
}

fn create_monument(
    random: &mut dyn RandomSource,
    west: i32,
    north: i32,
    orientation: Direction,
) -> OceanMonumentPiece {
    let bbox = make_bounding_box(west, 39, north, orientation, 58, 23, 58);
    let building_base = PieceBase::new(bbox, Some(orientation));
    let mut result = generate_room_graph(random);
    result.nodes[result.source_node].claimed = true;
    let mut pending: Vec<PendingPiece> = Vec::new();
    // Entry and core rooms.
    let entry_idx = result.nodes[result.source_node].orig_index;
    pending.push(PendingPiece {
        base: room_piece_mask(orientation, entry_idx, 1, 1, 1),
        room_idx: Some(result.source_node),
        kind: MonumentRoomKind::EntryRoom,
    });
    let core_idx = result.nodes[result.core_node].orig_index;
    pending.push(PendingPiece {
        base: room_piece_mask(orientation, core_idx, 2, 2, 2),
        room_idx: Some(result.core_node),
        kind: MonumentRoomKind::CoreRoom,
    });
    let defs = result.room_defs.clone();
    for def in defs {
        if result.nodes[def].claimed || result.nodes[def].is_special() {
            continue;
        }
        if fit_double_xy_fits(&result.nodes, def) {
            result.nodes[def].claimed = true;
            let east = result.nodes[def].connections[DIR_INDEX_EAST].unwrap();
            let up = result.nodes[def].connections[DIR_INDEX_UP].unwrap();
            let east_up = result.nodes[east].connections[DIR_INDEX_UP].unwrap();
            result.nodes[east].claimed = true;
            result.nodes[up].claimed = true;
            result.nodes[east_up].claimed = true;
            let idx = result.nodes[def].orig_index;
            pending.push(PendingPiece {
                base: room_piece_mask(orientation, idx, 2, 2, 1),
                room_idx: Some(def),
                kind: MonumentRoomKind::DoubleXY,
            });
        } else if fit_double_yz_fits(&result.nodes, def) {
            result.nodes[def].claimed = true;
            let north_n = result.nodes[def].connections[DIR_INDEX_NORTH].unwrap();
            let up = result.nodes[def].connections[DIR_INDEX_UP].unwrap();
            let north_up = result.nodes[north_n].connections[DIR_INDEX_UP].unwrap();
            result.nodes[north_n].claimed = true;
            result.nodes[up].claimed = true;
            result.nodes[north_up].claimed = true;
            let idx = result.nodes[def].orig_index;
            pending.push(PendingPiece {
                base: room_piece_mask(orientation, idx, 1, 2, 2),
                room_idx: Some(def),
                kind: MonumentRoomKind::DoubleYZ,
            });
        } else if fit_double_z_fits(&result.nodes, def) {
            let mut source = def;
            if !result.nodes[def].has_opening[DIR_INDEX_NORTH]
                || result.nodes[result.nodes[def].connections[DIR_INDEX_NORTH].unwrap()].claimed
            {
                source = result.nodes[def].connections[DIR_INDEX_SOUTH].unwrap();
            }
            result.nodes[source].claimed = true;
            let north_n = result.nodes[source].connections[DIR_INDEX_NORTH].unwrap();
            result.nodes[north_n].claimed = true;
            let idx = result.nodes[source].orig_index;
            pending.push(PendingPiece {
                base: room_piece_mask(orientation, idx, 1, 1, 2),
                room_idx: Some(source),
                kind: MonumentRoomKind::DoubleZ,
            });
        } else if fit_double_x_fits(&result.nodes, def) {
            result.nodes[def].claimed = true;
            let east = result.nodes[def].connections[DIR_INDEX_EAST].unwrap();
            result.nodes[east].claimed = true;
            let idx = result.nodes[def].orig_index;
            pending.push(PendingPiece {
                base: room_piece_mask(orientation, idx, 2, 1, 1),
                room_idx: Some(def),
                kind: MonumentRoomKind::DoubleX,
            });
        } else if fit_double_y_fits(&result.nodes, def) {
            result.nodes[def].claimed = true;
            let up = result.nodes[def].connections[DIR_INDEX_UP].unwrap();
            result.nodes[up].claimed = true;
            let idx = result.nodes[def].orig_index;
            pending.push(PendingPiece {
                base: room_piece_mask(orientation, idx, 1, 2, 1),
                room_idx: Some(def),
                kind: MonumentRoomKind::DoubleY,
            });
        } else if fit_simple_top_fits(&result.nodes, def) {
            result.nodes[def].claimed = true;
            let idx = result.nodes[def].orig_index;
            pending.push(PendingPiece {
                base: room_piece_mask(orientation, idx, 1, 1, 1),
                room_idx: Some(def),
                kind: MonumentRoomKind::SimpleTopRoom,
            });
        } else {
            result.nodes[def].claimed = true;
            let main_design = random.next_int_bound(3);
            let idx = result.nodes[def].orig_index;
            pending.push(PendingPiece {
                base: room_piece_mask(orientation, idx, 1, 1, 1),
                room_idx: Some(def),
                kind: MonumentRoomKind::SimpleRoom { main_design },
            });
        }
    }
    let offset = building_base.world_pos(9, 0, 22);
    for child in &mut pending {
        child.base.move_by(offset.x, offset.y, offset.z);
    }
    let left_wing = BBox::from_corners(
        building_base.world_pos(1, 1, 1),
        building_base.world_pos(23, 8, 21),
    );
    let right_wing = BBox::from_corners(
        building_base.world_pos(34, 1, 1),
        building_base.world_pos(56, 8, 21),
    );
    let penthouse = BBox::from_corners(
        building_base.world_pos(22, 13, 22),
        building_base.world_pos(35, 17, 35),
    );
    let wing_random = random.next_int();
    pending.push(PendingPiece {
        base: PieceBase::new(left_wing, Some(orientation)),
        room_idx: None,
        kind: MonumentRoomKind::WingRoom {
            main_design: wing_random & 1,
        },
    });
    pending.push(PendingPiece {
        base: PieceBase::new(right_wing, Some(orientation)),
        room_idx: None,
        kind: MonumentRoomKind::WingRoom {
            main_design: wing_random.wrapping_add(1) & 1,
        },
    });
    pending.push(PendingPiece {
        base: PieceBase::new(penthouse, Some(orientation)),
        room_idx: None,
        kind: MonumentRoomKind::Penthouse,
    });
    let graph = Rc::new(MonumentGraph {
        nodes: result.nodes,
    });
    let _ = (
        result.roof_node,
        result.left_wing_node,
        result.right_wing_node,
    );
    let mut children = Vec::new();
    for p in pending {
        children.push(Rc::new(RefCell::new(OceanMonumentPiece {
            base: p.base,
            graph: graph.clone(),
            room_idx: p.room_idx,
            kind: MonumentKind::Room(p.kind),
            children: Vec::new(),
        })));
    }
    OceanMonumentPiece {
        base: building_base,
        graph,
        room_idx: None,
        kind: MonumentKind::Building,
        children,
    }
}

pub(crate) fn find_ocean_monument(context: &mut StructureContext) -> Option<GenerationStub> {
    let offset_x = context.chunk_x * 16 + 9;
    let offset_z = context.chunk_z * 16 + 9;
    let sea_level = context.sea_level();
    let allowed =
        crate::generated::structure_data::biome_tag_values("required_ocean_monument_surrounding")?;
    let biomes = context
        .world
        .biomes_within(offset_x, sea_level, offset_z, 29);
    for biome in biomes {
        if !allowed.contains(&biome) {
            return None;
        }
    }
    if !context.could_valid_biome_exist_on_top_of_chunk_center() {
        return None;
    }
    let bx = context.middle_block_x();
    let bz = context.middle_block_z();
    let by =
        context.first_occupied_height(bx, bz, crate::feature::region::HeightmapType::OceanFloorWg);
    let orientation = Direction::HORIZONTAL[context.random.next_int_bound(4) as usize];
    let west = context.chunk_x * 16 - 29;
    let north = context.chunk_z * 16 - 29;
    let piece = create_monument(&mut context.random, west, north, orientation);
    Some(GenerationStub::new(
        Pos::new(bx, by, bz),
        alloc::vec![StructurePiece::OceanMonument(Rc::new(RefCell::new(piece)))],
    ))
}

// ---------------------------------------------------------------------------
// Shared piece helpers
// ---------------------------------------------------------------------------

fn is_fill_keep(state: u16) -> bool {
    matches!(
        blocks::block_name(state),
        "ice" | "packed_ice" | "blue_ice" | "water"
    )
}

#[allow(clippy::too_many_arguments)]
fn generate_water_box<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
) {
    let sea_level = 63;
    let fill = water();
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in z0..=z1 {
                let block = base.get_block(region, x, y, z, chunk_bb);
                if !is_fill_keep(block) {
                    let world_y = base.world_pos(x, y, z).y;
                    if world_y >= sea_level && block != fill {
                        base.place_block(region, air(), x, y, z, chunk_bb);
                    } else {
                        base.place_block(region, fill, x, y, z, chunk_bb);
                    }
                }
            }
        }
    }
}

fn generate_default_floor<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x_off: i32,
    z_off: i32,
    down_opening: bool,
) {
    let gray = prismarine();
    let light = prismarine_bricks();
    if down_opening {
        gb(
            base,
            region,
            chunk_bb,
            x_off,
            0,
            z_off,
            x_off + 2,
            0,
            z_off + 7,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            x_off + 5,
            0,
            z_off,
            x_off + 7,
            0,
            z_off + 7,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            x_off + 3,
            0,
            z_off,
            x_off + 4,
            0,
            z_off + 2,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            x_off + 3,
            0,
            z_off + 5,
            x_off + 4,
            0,
            z_off + 7,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            x_off + 3,
            0,
            z_off + 2,
            x_off + 4,
            0,
            z_off + 2,
            light,
        );
        gb(
            base,
            region,
            chunk_bb,
            x_off + 3,
            0,
            z_off + 5,
            x_off + 4,
            0,
            z_off + 5,
            light,
        );
        gb(
            base,
            region,
            chunk_bb,
            x_off + 2,
            0,
            z_off + 3,
            x_off + 2,
            0,
            z_off + 4,
            light,
        );
        gb(
            base,
            region,
            chunk_bb,
            x_off + 5,
            0,
            z_off + 3,
            x_off + 5,
            0,
            z_off + 4,
            light,
        );
    } else {
        gb(
            base,
            region,
            chunk_bb,
            x_off,
            0,
            z_off,
            x_off + 7,
            0,
            z_off + 7,
            gray,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn gb<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
    state: u16,
) {
    base.generate_box(
        region, chunk_bb, x0, y0, z0, x1, y1, z1, state, state, false,
    );
}

#[allow(clippy::too_many_arguments)]
fn generate_box_on_fill_only<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
    target: u16,
) {
    let fill = water();
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in z0..=z1 {
                if base.get_block(region, x, y, z, chunk_bb) == fill {
                    base.place_block(region, target, x, y, z, chunk_bb);
                }
            }
        }
    }
}

fn chunk_intersects(base: &PieceBase, chunk_bb: &BBox, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
    let p0 = base.world_pos(x0, 0, z0);
    let p1 = base.world_pos(x1, 0, z1);
    let min_x = p0.x.min(p1.x);
    let min_z = p0.z.min(p1.z);
    let max_x = p0.x.max(p1.x);
    let max_z = p0.z.max(p1.z);
    chunk_bb.intersects_xz(min_x, min_z, max_x, max_z)
}

fn spawn_elder<const N: usize>(
    base: &PieceBase,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    x: i32,
    y: i32,
    z: i32,
) {
    let pos = base.world_pos(x, y, z);
    if chunk_bb.is_inside_pos(pos) {
        // ElderGuardian.finalizeSpawn consumes two doubles (triangle) and a float.
        let _ = region.level_random.next_double();
        let _ = region.level_random.next_double();
        let _ = region.level_random.next_float();
    }
}

// ---------------------------------------------------------------------------
// MonumentBuilding
// ---------------------------------------------------------------------------

struct BuildingCtx<'a, const N: usize> {
    base: &'a PieceBase,
    region: &'a mut FeatureRegion<N>,
    chunk_bb: &'a BBox,
}

impl<'a, const N: usize> BuildingCtx<'a, N> {
    fn wing(&mut self, is_flipped: bool, xoff: i32) {
        let base = self.base;
        let region = &mut *self.region;
        let chunk_bb = self.chunk_bb;
        let gray = prismarine();
        let light = prismarine_bricks();
        if !chunk_intersects(base, chunk_bb, xoff, 0, xoff + 23, 20) {
            return;
        }
        gb(base, region, chunk_bb, xoff, 0, 0, xoff + 24, 0, 20, gray);
        generate_water_box(base, region, chunk_bb, xoff, 1, 0, xoff + 24, 10, 20);
        for i in 0..4 {
            gb(
                base,
                region,
                chunk_bb,
                xoff + i,
                i + 1,
                i,
                xoff + i,
                i + 1,
                20,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                xoff + i + 7,
                i + 5,
                i + 7,
                xoff + i + 7,
                i + 5,
                20,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                xoff + 17 - i,
                i + 5,
                i + 7,
                xoff + 17 - i,
                i + 5,
                20,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                xoff + 24 - i,
                i + 1,
                i,
                xoff + 24 - i,
                i + 1,
                20,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                xoff + i + 1,
                i + 1,
                i,
                xoff + 23 - i,
                i + 1,
                i,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                xoff + i + 8,
                i + 5,
                i + 7,
                xoff + 16 - i,
                i + 5,
                i + 7,
                light,
            );
        }
        gb(
            base,
            region,
            chunk_bb,
            xoff + 4,
            4,
            4,
            xoff + 6,
            4,
            20,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            xoff + 7,
            4,
            4,
            xoff + 17,
            4,
            6,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            xoff + 18,
            4,
            4,
            xoff + 20,
            4,
            20,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            xoff + 11,
            8,
            11,
            xoff + 13,
            8,
            20,
            gray,
        );
        base.place_block(region, light, xoff + 12, 9, 12, chunk_bb);
        base.place_block(region, light, xoff + 12, 9, 15, chunk_bb);
        base.place_block(region, light, xoff + 12, 9, 18, chunk_bb);
        let left_pos = xoff + if is_flipped { 19 } else { 5 };
        let right_pos = xoff + if is_flipped { 5 } else { 19 };
        let mut z = 20;
        while z >= 5 {
            base.place_block(region, light, left_pos, 5, z, chunk_bb);
            z -= 3;
        }
        let mut z = 19;
        while z >= 7 {
            base.place_block(region, light, right_pos, 5, z, chunk_bb);
            z -= 3;
        }
        for i in 0..4 {
            let pos = if is_flipped {
                xoff + 24 - (17 - i * 3)
            } else {
                xoff + 17 - i * 3
            };
            base.place_block(region, light, pos, 5, 5, chunk_bb);
        }
        base.place_block(region, light, right_pos, 5, 5, chunk_bb);
        gb(
            base,
            region,
            chunk_bb,
            xoff + 11,
            1,
            12,
            xoff + 13,
            7,
            12,
            gray,
        );
        gb(
            base,
            region,
            chunk_bb,
            xoff + 12,
            1,
            11,
            xoff + 12,
            7,
            13,
            gray,
        );
    }

    fn entrance_archs(&mut self) {
        let base = self.base;
        let region = &mut *self.region;
        let chunk_bb = self.chunk_bb;
        let gray = prismarine();
        let light = prismarine_bricks();
        let lamp = sea_lantern();
        if !chunk_intersects(base, chunk_bb, 22, 5, 35, 17) {
            return;
        }
        generate_water_box(base, region, chunk_bb, 25, 0, 0, 32, 8, 20);
        for i in 0..4 {
            let y = 5 + i * 4;
            gb(base, region, chunk_bb, 24, 2, y, 24, 4, y, light);
            gb(base, region, chunk_bb, 22, 4, y, 23, 4, y, light);
            base.place_block(region, light, 25, 5, y, chunk_bb);
            base.place_block(region, light, 26, 6, y, chunk_bb);
            base.place_block(region, lamp, 26, 5, y, chunk_bb);
            gb(base, region, chunk_bb, 33, 2, y, 33, 4, y, light);
            gb(base, region, chunk_bb, 34, 4, y, 35, 4, y, light);
            base.place_block(region, light, 32, 5, y, chunk_bb);
            base.place_block(region, light, 31, 6, y, chunk_bb);
            base.place_block(region, lamp, 31, 5, y, chunk_bb);
            gb(base, region, chunk_bb, 27, 6, y, 30, 6, y, gray);
        }
    }

    fn entrance_wall(&mut self) {
        let base = self.base;
        let region = &mut *self.region;
        let chunk_bb = self.chunk_bb;
        let gray = prismarine();
        let light = prismarine_bricks();
        let black = dark_prismarine();
        if !chunk_intersects(base, chunk_bb, 15, 20, 42, 21) {
            return;
        }
        gb(base, region, chunk_bb, 15, 0, 21, 42, 0, 21, gray);
        generate_water_box(base, region, chunk_bb, 26, 1, 21, 31, 3, 21);
        gb(base, region, chunk_bb, 21, 12, 21, 36, 12, 21, gray);
        gb(base, region, chunk_bb, 17, 11, 21, 40, 11, 21, gray);
        gb(base, region, chunk_bb, 16, 10, 21, 41, 10, 21, gray);
        gb(base, region, chunk_bb, 15, 7, 21, 42, 9, 21, gray);
        gb(base, region, chunk_bb, 16, 6, 21, 41, 6, 21, gray);
        gb(base, region, chunk_bb, 17, 5, 21, 40, 5, 21, gray);
        gb(base, region, chunk_bb, 21, 4, 21, 36, 4, 21, gray);
        gb(base, region, chunk_bb, 22, 3, 21, 26, 3, 21, gray);
        gb(base, region, chunk_bb, 31, 3, 21, 35, 3, 21, gray);
        gb(base, region, chunk_bb, 23, 2, 21, 25, 2, 21, gray);
        gb(base, region, chunk_bb, 32, 2, 21, 34, 2, 21, gray);
        gb(base, region, chunk_bb, 28, 4, 20, 29, 4, 21, light);
        base.place_block(region, light, 27, 3, 21, chunk_bb);
        base.place_block(region, light, 30, 3, 21, chunk_bb);
        base.place_block(region, light, 26, 2, 21, chunk_bb);
        base.place_block(region, light, 31, 2, 21, chunk_bb);
        base.place_block(region, light, 25, 1, 21, chunk_bb);
        base.place_block(region, light, 32, 1, 21, chunk_bb);
        for i in 0..7 {
            base.place_block(region, black, 28 - i, 6 + i, 21, chunk_bb);
            base.place_block(region, black, 29 + i, 6 + i, 21, chunk_bb);
        }
        for i in 0..4 {
            base.place_block(region, black, 28 - i, 9 + i, 21, chunk_bb);
            base.place_block(region, black, 29 + i, 9 + i, 21, chunk_bb);
        }
        base.place_block(region, black, 28, 12, 21, chunk_bb);
        base.place_block(region, black, 29, 12, 21, chunk_bb);
        for i in 0..3 {
            base.place_block(region, black, 22 - i * 2, 8, 21, chunk_bb);
            base.place_block(region, black, 22 - i * 2, 9, 21, chunk_bb);
            base.place_block(region, black, 35 + i * 2, 8, 21, chunk_bb);
            base.place_block(region, black, 35 + i * 2, 9, 21, chunk_bb);
        }
        generate_water_box(base, region, chunk_bb, 15, 13, 21, 42, 15, 21);
        generate_water_box(base, region, chunk_bb, 15, 1, 21, 15, 6, 21);
        generate_water_box(base, region, chunk_bb, 16, 1, 21, 16, 5, 21);
        generate_water_box(base, region, chunk_bb, 17, 1, 21, 20, 4, 21);
        generate_water_box(base, region, chunk_bb, 21, 1, 21, 21, 3, 21);
        generate_water_box(base, region, chunk_bb, 22, 1, 21, 22, 2, 21);
        generate_water_box(base, region, chunk_bb, 23, 1, 21, 24, 1, 21);
        generate_water_box(base, region, chunk_bb, 42, 1, 21, 42, 6, 21);
        generate_water_box(base, region, chunk_bb, 41, 1, 21, 41, 5, 21);
        generate_water_box(base, region, chunk_bb, 37, 1, 21, 40, 4, 21);
        generate_water_box(base, region, chunk_bb, 36, 1, 21, 36, 3, 21);
        generate_water_box(base, region, chunk_bb, 33, 1, 21, 34, 1, 21);
        generate_water_box(base, region, chunk_bb, 35, 1, 21, 35, 2, 21);
    }

    fn roof_piece(&mut self) {
        let base = self.base;
        let region = &mut *self.region;
        let chunk_bb = self.chunk_bb;
        let gray = prismarine();
        let light = prismarine_bricks();
        let lamp = sea_lantern();
        if !chunk_intersects(base, chunk_bb, 21, 21, 36, 36) {
            return;
        }
        gb(base, region, chunk_bb, 21, 0, 22, 36, 0, 36, gray);
        generate_water_box(base, region, chunk_bb, 21, 1, 22, 36, 23, 36);
        for i in 0..4 {
            gb(
                base,
                region,
                chunk_bb,
                21 + i,
                13 + i,
                21 + i,
                36 - i,
                13 + i,
                21 + i,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                21 + i,
                13 + i,
                36 - i,
                36 - i,
                13 + i,
                36 - i,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                21 + i,
                13 + i,
                22 + i,
                21 + i,
                13 + i,
                35 - i,
                light,
            );
            gb(
                base,
                region,
                chunk_bb,
                36 - i,
                13 + i,
                22 + i,
                36 - i,
                13 + i,
                35 - i,
                light,
            );
        }
        gb(base, region, chunk_bb, 25, 16, 25, 32, 16, 32, gray);
        gb(base, region, chunk_bb, 25, 17, 25, 25, 19, 25, light);
        gb(base, region, chunk_bb, 32, 17, 25, 32, 19, 25, light);
        gb(base, region, chunk_bb, 25, 17, 32, 25, 19, 32, light);
        gb(base, region, chunk_bb, 32, 17, 32, 32, 19, 32, light);
        base.place_block(region, light, 26, 20, 26, chunk_bb);
        base.place_block(region, light, 27, 21, 27, chunk_bb);
        base.place_block(region, lamp, 27, 20, 27, chunk_bb);
        base.place_block(region, light, 26, 20, 31, chunk_bb);
        base.place_block(region, light, 27, 21, 30, chunk_bb);
        base.place_block(region, lamp, 27, 20, 30, chunk_bb);
        base.place_block(region, light, 31, 20, 31, chunk_bb);
        base.place_block(region, light, 30, 21, 30, chunk_bb);
        base.place_block(region, lamp, 30, 20, 30, chunk_bb);
        base.place_block(region, light, 31, 20, 26, chunk_bb);
        base.place_block(region, light, 30, 21, 27, chunk_bb);
        base.place_block(region, lamp, 30, 20, 27, chunk_bb);
        gb(base, region, chunk_bb, 28, 21, 27, 29, 21, 27, gray);
        gb(base, region, chunk_bb, 27, 21, 28, 27, 21, 29, gray);
        gb(base, region, chunk_bb, 28, 21, 30, 29, 21, 30, gray);
        gb(base, region, chunk_bb, 30, 21, 28, 30, 21, 29, gray);
    }

    fn lower_wall(&mut self) {
        let base = self.base;
        let region = &mut *self.region;
        let chunk_bb = self.chunk_bb;
        let gray = prismarine();
        let light = prismarine_bricks();
        if chunk_intersects(base, chunk_bb, 0, 21, 6, 58) {
            gb(base, region, chunk_bb, 0, 0, 21, 6, 0, 57, gray);
            generate_water_box(base, region, chunk_bb, 0, 1, 21, 6, 7, 57);
            gb(base, region, chunk_bb, 4, 4, 21, 6, 4, 53, gray);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    i,
                    i + 1,
                    21,
                    i,
                    i + 1,
                    57 - i,
                    light,
                );
            }
            let mut z = 23;
            while z < 53 {
                base.place_block(region, light, 5, 5, z, chunk_bb);
                z += 3;
            }
            base.place_block(region, light, 5, 5, 52, chunk_bb);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    i,
                    i + 1,
                    21,
                    i,
                    i + 1,
                    57 - i,
                    light,
                );
            }
            gb(base, region, chunk_bb, 4, 1, 52, 6, 3, 52, gray);
            gb(base, region, chunk_bb, 5, 1, 51, 5, 3, 53, gray);
        }
        if chunk_intersects(base, chunk_bb, 51, 21, 58, 58) {
            gb(base, region, chunk_bb, 51, 0, 21, 57, 0, 57, gray);
            generate_water_box(base, region, chunk_bb, 51, 1, 21, 57, 7, 57);
            gb(base, region, chunk_bb, 51, 4, 21, 53, 4, 53, gray);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    57 - i,
                    i + 1,
                    21,
                    57 - i,
                    i + 1,
                    57 - i,
                    light,
                );
            }
            let mut z = 23;
            while z < 53 {
                base.place_block(region, light, 52, 5, z, chunk_bb);
                z += 3;
            }
            base.place_block(region, light, 52, 5, 52, chunk_bb);
            gb(base, region, chunk_bb, 51, 1, 52, 53, 3, 52, gray);
            gb(base, region, chunk_bb, 52, 1, 51, 52, 3, 53, gray);
        }
        if chunk_intersects(base, chunk_bb, 0, 51, 57, 57) {
            gb(base, region, chunk_bb, 7, 0, 51, 50, 0, 57, gray);
            generate_water_box(base, region, chunk_bb, 7, 1, 51, 50, 10, 57);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    i + 1,
                    i + 1,
                    57 - i,
                    56 - i,
                    i + 1,
                    57 - i,
                    light,
                );
            }
        }
    }

    fn middle_wall(&mut self) {
        let base = self.base;
        let region = &mut *self.region;
        let chunk_bb = self.chunk_bb;
        let gray = prismarine();
        let light = prismarine_bricks();
        if chunk_intersects(base, chunk_bb, 7, 21, 13, 50) {
            gb(base, region, chunk_bb, 7, 0, 21, 13, 0, 50, gray);
            generate_water_box(base, region, chunk_bb, 7, 1, 21, 13, 10, 50);
            gb(base, region, chunk_bb, 11, 8, 21, 13, 8, 53, gray);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    i + 7,
                    i + 5,
                    21,
                    i + 7,
                    i + 5,
                    54,
                    light,
                );
            }
            let mut z = 21;
            while z <= 45 {
                base.place_block(region, light, 12, 9, z, chunk_bb);
                z += 3;
            }
        }
        if chunk_intersects(base, chunk_bb, 44, 21, 50, 54) {
            gb(base, region, chunk_bb, 44, 0, 21, 50, 0, 50, gray);
            generate_water_box(base, region, chunk_bb, 44, 1, 21, 50, 10, 50);
            gb(base, region, chunk_bb, 44, 8, 21, 46, 8, 53, gray);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    50 - i,
                    i + 5,
                    21,
                    50 - i,
                    i + 5,
                    54,
                    light,
                );
            }
            let mut z = 21;
            while z <= 45 {
                base.place_block(region, light, 45, 9, z, chunk_bb);
                z += 3;
            }
        }
        if chunk_intersects(base, chunk_bb, 8, 44, 49, 54) {
            gb(base, region, chunk_bb, 14, 0, 44, 43, 0, 50, gray);
            generate_water_box(base, region, chunk_bb, 14, 1, 44, 43, 10, 50);
            let mut x = 12;
            while x <= 45 {
                base.place_block(region, light, x, 9, 45, chunk_bb);
                base.place_block(region, light, x, 9, 52, chunk_bb);
                if x == 12 || x == 18 || x == 24 || x == 33 || x == 39 || x == 45 {
                    base.place_block(region, light, x, 9, 47, chunk_bb);
                    base.place_block(region, light, x, 9, 50, chunk_bb);
                    base.place_block(region, light, x, 10, 45, chunk_bb);
                    base.place_block(region, light, x, 10, 46, chunk_bb);
                    base.place_block(region, light, x, 10, 51, chunk_bb);
                    base.place_block(region, light, x, 10, 52, chunk_bb);
                    base.place_block(region, light, x, 11, 47, chunk_bb);
                    base.place_block(region, light, x, 11, 50, chunk_bb);
                    base.place_block(region, light, x, 12, 48, chunk_bb);
                    base.place_block(region, light, x, 12, 49, chunk_bb);
                }
                x += 3;
            }
            for i in 0..3 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    8 + i,
                    5 + i,
                    54,
                    49 - i,
                    5 + i,
                    54,
                    gray,
                );
            }
            gb(base, region, chunk_bb, 11, 8, 54, 46, 8, 54, light);
            gb(base, region, chunk_bb, 14, 8, 44, 43, 8, 53, gray);
        }
    }

    fn upper_wall(&mut self) {
        let base = self.base;
        let region = &mut *self.region;
        let chunk_bb = self.chunk_bb;
        let gray = prismarine();
        let light = prismarine_bricks();
        if chunk_intersects(base, chunk_bb, 14, 21, 20, 43) {
            gb(base, region, chunk_bb, 14, 0, 21, 20, 0, 43, gray);
            generate_water_box(base, region, chunk_bb, 14, 1, 22, 20, 14, 43);
            gb(base, region, chunk_bb, 18, 12, 22, 20, 12, 39, gray);
            gb(base, region, chunk_bb, 18, 12, 21, 20, 12, 21, light);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    i + 14,
                    i + 9,
                    21,
                    i + 14,
                    i + 9,
                    43 - i,
                    light,
                );
            }
            let mut z = 23;
            while z <= 39 {
                base.place_block(region, light, 19, 13, z, chunk_bb);
                z += 3;
            }
        }
        if chunk_intersects(base, chunk_bb, 37, 21, 43, 43) {
            gb(base, region, chunk_bb, 37, 0, 21, 43, 0, 43, gray);
            generate_water_box(base, region, chunk_bb, 37, 1, 22, 43, 14, 43);
            gb(base, region, chunk_bb, 37, 12, 22, 39, 12, 39, gray);
            gb(base, region, chunk_bb, 37, 12, 21, 39, 12, 21, light);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    43 - i,
                    i + 9,
                    21,
                    43 - i,
                    i + 9,
                    43 - i,
                    light,
                );
            }
            let mut z = 23;
            while z <= 39 {
                base.place_block(region, light, 38, 13, z, chunk_bb);
                z += 3;
            }
        }
        if chunk_intersects(base, chunk_bb, 15, 37, 42, 43) {
            gb(base, region, chunk_bb, 21, 0, 37, 36, 0, 43, gray);
            generate_water_box(base, region, chunk_bb, 21, 1, 37, 36, 14, 43);
            gb(base, region, chunk_bb, 21, 12, 37, 36, 12, 39, gray);
            for i in 0..4 {
                gb(
                    base,
                    region,
                    chunk_bb,
                    15 + i,
                    i + 9,
                    43 - i,
                    42 - i,
                    i + 9,
                    43 - i,
                    light,
                );
            }
            let mut x = 21;
            while x <= 36 {
                base.place_block(region, light, x, 13, 38, chunk_bb);
                x += 3;
            }
        }
    }
}

fn post_process_building<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let light = prismarine_bricks();
    let water_height = 64i32 - base.bbox.min_y;
    generate_water_box(&base, region, chunk_bb, 0, 0, 0, 58, water_height, 58);
    {
        let mut ctx = BuildingCtx {
            base: &base,
            region,
            chunk_bb,
        };
        ctx.wing(false, 0);
        ctx.wing(true, 33);
        ctx.entrance_archs();
        ctx.entrance_wall();
        ctx.roof_piece();
        ctx.lower_wall();
        ctx.middle_wall();
        ctx.upper_wall();
    }
    for pillar_x in 0..7 {
        let mut pillar_z = 0;
        while pillar_z < 7 {
            if pillar_z == 0 && pillar_x == 3 {
                pillar_z = 6;
            }
            let bx = pillar_x * 9;
            let bz = pillar_z * 9;
            for w in 0..4 {
                for d in 0..4 {
                    base.place_block(region, light, bx + w, 0, bz + d, chunk_bb);
                    base.fill_column_down(region, light, bx + w, -1, bz + d, chunk_bb);
                }
            }
            if pillar_x != 0 && pillar_x != 6 {
                pillar_z += 6;
            } else {
                pillar_z += 1;
            }
        }
    }
    for i in 0..5 {
        generate_water_box(
            &base,
            region,
            chunk_bb,
            -1 - i,
            i * 2,
            -1 - i,
            -1 - i,
            23,
            58 + i,
        );
        generate_water_box(
            &base,
            region,
            chunk_bb,
            58 + i,
            i * 2,
            -1 - i,
            58 + i,
            23,
            58 + i,
        );
        generate_water_box(
            &base,
            region,
            chunk_bb,
            0 - i,
            i * 2,
            -1 - i,
            57 + i,
            23,
            -1 - i,
        );
        generate_water_box(
            &base,
            region,
            chunk_bb,
            0 - i,
            i * 2,
            58 + i,
            57 + i,
            23,
            58 + i,
        );
    }
    for child in &p.children {
        let child_ref = child.borrow();
        if child_ref.base.bbox.intersects(chunk_bb) {
            post_process_ocean_piece(&child_ref, region, random, chunk_bb);
        }
    }
}

fn post_process_double_x<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let graph = &p.graph;
    let gray = prismarine();
    let light = prismarine_bricks();
    let lamp = sea_lantern();
    let ri = p.room_idx.unwrap();
    let east = graph.conn(ri, Direction::East).unwrap();
    let west = ri;
    if graph.nodes[ri].orig_index / 25 > 0 {
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            8,
            0,
            graph.has_opening(east, Direction::Down),
        );
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            0,
            graph.has_opening(west, Direction::Down),
        );
    }
    if graph.conn(west, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 4, 1, 7, 4, 6, gray);
    }
    if graph.conn(east, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 8, 4, 1, 14, 4, 6, gray);
    }
    gb(&base, region, chunk_bb, 0, 3, 0, 0, 3, 7, light);
    gb(&base, region, chunk_bb, 15, 3, 0, 15, 3, 7, light);
    gb(&base, region, chunk_bb, 1, 3, 0, 15, 3, 0, light);
    gb(&base, region, chunk_bb, 1, 3, 7, 14, 3, 7, light);
    gb(&base, region, chunk_bb, 0, 2, 0, 0, 2, 7, gray);
    gb(&base, region, chunk_bb, 15, 2, 0, 15, 2, 7, gray);
    gb(&base, region, chunk_bb, 1, 2, 0, 15, 2, 0, gray);
    gb(&base, region, chunk_bb, 1, 2, 7, 14, 2, 7, gray);
    gb(&base, region, chunk_bb, 0, 1, 0, 0, 1, 7, light);
    gb(&base, region, chunk_bb, 15, 1, 0, 15, 1, 7, light);
    gb(&base, region, chunk_bb, 1, 1, 0, 15, 1, 0, light);
    gb(&base, region, chunk_bb, 1, 1, 7, 14, 1, 7, light);
    gb(&base, region, chunk_bb, 5, 1, 0, 10, 1, 4, light);
    gb(&base, region, chunk_bb, 6, 2, 0, 9, 2, 3, gray);
    gb(&base, region, chunk_bb, 5, 3, 0, 10, 3, 4, light);
    base.place_block(region, lamp, 6, 2, 3, chunk_bb);
    base.place_block(region, lamp, 9, 2, 3, chunk_bb);
    if graph.has_opening(west, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0);
    }
    if graph.has_opening(west, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 7, 4, 2, 7);
    }
    if graph.has_opening(west, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 1, 3, 0, 2, 4);
    }
    if graph.has_opening(east, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 11, 1, 0, 12, 2, 0);
    }
    if graph.has_opening(east, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 11, 1, 7, 12, 2, 7);
    }
    if graph.has_opening(east, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 15, 1, 3, 15, 2, 4);
    }
}

fn post_process_double_xy<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let graph = &p.graph;
    let gray = prismarine();
    let light = prismarine_bricks();
    let lamp = sea_lantern();
    let ri = p.room_idx.unwrap();
    let east = graph.conn(ri, Direction::East).unwrap();
    let west = ri;
    let west_up = graph.conn(west, Direction::Up).unwrap();
    let east_up = graph.conn(east, Direction::Up).unwrap();
    if graph.nodes[ri].orig_index / 25 > 0 {
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            8,
            0,
            graph.has_opening(east, Direction::Down),
        );
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            0,
            graph.has_opening(west, Direction::Down),
        );
    }
    if graph.conn(west_up, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 8, 1, 7, 8, 6, gray);
    }
    if graph.conn(east_up, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 8, 8, 1, 14, 8, 6, gray);
    }
    for y in 1..=7 {
        let block = if y == 2 || y == 6 { gray } else { light };
        gb(&base, region, chunk_bb, 0, y, 0, 0, y, 7, block);
        gb(&base, region, chunk_bb, 15, y, 0, 15, y, 7, block);
        gb(&base, region, chunk_bb, 1, y, 0, 15, y, 0, block);
        gb(&base, region, chunk_bb, 1, y, 7, 14, y, 7, block);
    }
    gb(&base, region, chunk_bb, 2, 1, 3, 2, 7, 4, light);
    gb(&base, region, chunk_bb, 3, 1, 2, 4, 7, 2, light);
    gb(&base, region, chunk_bb, 3, 1, 5, 4, 7, 5, light);
    gb(&base, region, chunk_bb, 13, 1, 3, 13, 7, 4, light);
    gb(&base, region, chunk_bb, 11, 1, 2, 12, 7, 2, light);
    gb(&base, region, chunk_bb, 11, 1, 5, 12, 7, 5, light);
    gb(&base, region, chunk_bb, 5, 1, 3, 5, 3, 4, light);
    gb(&base, region, chunk_bb, 10, 1, 3, 10, 3, 4, light);
    gb(&base, region, chunk_bb, 5, 7, 2, 10, 7, 5, light);
    gb(&base, region, chunk_bb, 5, 5, 2, 5, 7, 2, light);
    gb(&base, region, chunk_bb, 10, 5, 2, 10, 7, 2, light);
    gb(&base, region, chunk_bb, 5, 5, 5, 5, 7, 5, light);
    gb(&base, region, chunk_bb, 10, 5, 5, 10, 7, 5, light);
    base.place_block(region, light, 6, 6, 2, chunk_bb);
    base.place_block(region, light, 9, 6, 2, chunk_bb);
    base.place_block(region, light, 6, 6, 5, chunk_bb);
    base.place_block(region, light, 9, 6, 5, chunk_bb);
    gb(&base, region, chunk_bb, 5, 4, 3, 6, 4, 4, light);
    gb(&base, region, chunk_bb, 9, 4, 3, 10, 4, 4, light);
    base.place_block(region, lamp, 5, 4, 2, chunk_bb);
    base.place_block(region, lamp, 5, 4, 5, chunk_bb);
    base.place_block(region, lamp, 10, 4, 2, chunk_bb);
    base.place_block(region, lamp, 10, 4, 5, chunk_bb);
    if graph.has_opening(west, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0);
    }
    if graph.has_opening(west, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 7, 4, 2, 7);
    }
    if graph.has_opening(west, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 1, 3, 0, 2, 4);
    }
    if graph.has_opening(east, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 11, 1, 0, 12, 2, 0);
    }
    if graph.has_opening(east, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 11, 1, 7, 12, 2, 7);
    }
    if graph.has_opening(east, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 15, 1, 3, 15, 2, 4);
    }
    if graph.has_opening(west_up, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 3, 5, 0, 4, 6, 0);
    }
    if graph.has_opening(west_up, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 3, 5, 7, 4, 6, 7);
    }
    if graph.has_opening(west_up, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 5, 3, 0, 6, 4);
    }
    if graph.has_opening(east_up, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 11, 5, 0, 12, 6, 0);
    }
    if graph.has_opening(east_up, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 11, 5, 7, 12, 6, 7);
    }
    if graph.has_opening(east_up, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 15, 5, 3, 15, 6, 4);
    }
}

fn post_process_double_y<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let graph = &p.graph;
    let gray = prismarine();
    let light = prismarine_bricks();
    let ri = p.room_idx.unwrap();
    if graph.nodes[ri].orig_index / 25 > 0 {
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            0,
            graph.has_opening(ri, Direction::Down),
        );
    }
    let above = graph.conn(ri, Direction::Up).unwrap();
    if graph.conn(above, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 8, 1, 6, 8, 6, gray);
    }
    gb(&base, region, chunk_bb, 0, 4, 0, 0, 4, 7, light);
    gb(&base, region, chunk_bb, 7, 4, 0, 7, 4, 7, light);
    gb(&base, region, chunk_bb, 1, 4, 0, 6, 4, 0, light);
    gb(&base, region, chunk_bb, 1, 4, 7, 6, 4, 7, light);
    gb(&base, region, chunk_bb, 2, 4, 1, 2, 4, 2, light);
    gb(&base, region, chunk_bb, 1, 4, 2, 1, 4, 2, light);
    gb(&base, region, chunk_bb, 5, 4, 1, 5, 4, 2, light);
    gb(&base, region, chunk_bb, 6, 4, 2, 6, 4, 2, light);
    gb(&base, region, chunk_bb, 2, 4, 5, 2, 4, 6, light);
    gb(&base, region, chunk_bb, 1, 4, 5, 1, 4, 5, light);
    gb(&base, region, chunk_bb, 5, 4, 5, 5, 4, 6, light);
    gb(&base, region, chunk_bb, 6, 4, 5, 6, 4, 5, light);
    let mut definition = ri;
    for y in [1, 5] {
        let z = 0;
        if graph.has_opening(definition, Direction::South) {
            gb(&base, region, chunk_bb, 2, y, z, 2, y + 2, z, light);
            gb(&base, region, chunk_bb, 5, y, z, 5, y + 2, z, light);
            gb(&base, region, chunk_bb, 3, y + 2, z, 4, y + 2, z, light);
        } else {
            gb(&base, region, chunk_bb, 0, y, z, 7, y + 2, z, light);
            gb(&base, region, chunk_bb, 0, y + 1, z, 7, y + 1, z, gray);
        }
        let z2 = 7;
        if graph.has_opening(definition, Direction::North) {
            gb(&base, region, chunk_bb, 2, y, z2, 2, y + 2, z2, light);
            gb(&base, region, chunk_bb, 5, y, z2, 5, y + 2, z2, light);
            gb(&base, region, chunk_bb, 3, y + 2, z2, 4, y + 2, z2, light);
        } else {
            gb(&base, region, chunk_bb, 0, y, z2, 7, y + 2, z2, light);
            gb(&base, region, chunk_bb, 0, y + 1, z2, 7, y + 1, z2, gray);
        }
        let x = 0;
        if graph.has_opening(definition, Direction::West) {
            gb(&base, region, chunk_bb, x, y, 2, x, y + 2, 2, light);
            gb(&base, region, chunk_bb, x, y, 5, x, y + 2, 5, light);
            gb(&base, region, chunk_bb, x, y + 2, 3, x, y + 2, 4, light);
        } else {
            gb(&base, region, chunk_bb, x, y, 0, x, y + 2, 7, light);
            gb(&base, region, chunk_bb, x, y + 1, 0, x, y + 1, 7, gray);
        }
        let x2 = 7;
        if graph.has_opening(definition, Direction::East) {
            gb(&base, region, chunk_bb, x2, y, 2, x2, y + 2, 2, light);
            gb(&base, region, chunk_bb, x2, y, 5, x2, y + 2, 5, light);
            gb(&base, region, chunk_bb, x2, y + 2, 3, x2, y + 2, 4, light);
        } else {
            gb(&base, region, chunk_bb, x2, y, 0, x2, y + 2, 7, light);
            gb(&base, region, chunk_bb, x2, y + 1, 0, x2, y + 1, 7, gray);
        }
        definition = above;
    }
}

fn post_process_double_yz<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let graph = &p.graph;
    let gray = prismarine();
    let light = prismarine_bricks();
    let black = dark_prismarine();
    let lamp = sea_lantern();
    let ri = p.room_idx.unwrap();
    let north = graph.conn(ri, Direction::North).unwrap();
    let south = ri;
    let north_up = graph.conn(north, Direction::Up).unwrap();
    let south_up = graph.conn(south, Direction::Up).unwrap();
    if graph.nodes[ri].orig_index / 25 > 0 {
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            8,
            graph.has_opening(north, Direction::Down),
        );
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            0,
            graph.has_opening(south, Direction::Down),
        );
    }
    if graph.conn(south_up, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 8, 1, 6, 8, 7, gray);
    }
    if graph.conn(north_up, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 8, 8, 6, 8, 14, gray);
    }
    for y in 1..=7 {
        let block = if y == 2 || y == 6 { gray } else { light };
        gb(&base, region, chunk_bb, 0, y, 0, 0, y, 15, block);
        gb(&base, region, chunk_bb, 7, y, 0, 7, y, 15, block);
        gb(&base, region, chunk_bb, 1, y, 0, 6, y, 0, block);
        gb(&base, region, chunk_bb, 1, y, 15, 6, y, 15, block);
    }
    for y in 1..=7 {
        let block = if y == 2 || y == 6 { lamp } else { black };
        gb(&base, region, chunk_bb, 3, y, 7, 4, y, 8, block);
    }
    if graph.has_opening(south, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0);
    }
    if graph.has_opening(south, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 7, 1, 3, 7, 2, 4);
    }
    if graph.has_opening(south, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 1, 3, 0, 2, 4);
    }
    if graph.has_opening(north, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 15, 4, 2, 15);
    }
    if graph.has_opening(north, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 1, 11, 0, 2, 12);
    }
    if graph.has_opening(north, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 7, 1, 11, 7, 2, 12);
    }
    if graph.has_opening(south_up, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 3, 5, 0, 4, 6, 0);
    }
    if graph.has_opening(south_up, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 7, 5, 3, 7, 6, 4);
        gb(&base, region, chunk_bb, 5, 4, 2, 6, 4, 5, light);
        gb(&base, region, chunk_bb, 6, 1, 2, 6, 3, 2, light);
        gb(&base, region, chunk_bb, 6, 1, 5, 6, 3, 5, light);
    }
    if graph.has_opening(south_up, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 5, 3, 0, 6, 4);
        gb(&base, region, chunk_bb, 1, 4, 2, 2, 4, 5, light);
        gb(&base, region, chunk_bb, 1, 1, 2, 1, 3, 2, light);
        gb(&base, region, chunk_bb, 1, 1, 5, 1, 3, 5, light);
    }
    if graph.has_opening(north_up, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 3, 5, 15, 4, 6, 15);
    }
    if graph.has_opening(north_up, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 5, 11, 0, 6, 12);
        gb(&base, region, chunk_bb, 1, 4, 10, 2, 4, 13, light);
        gb(&base, region, chunk_bb, 1, 1, 10, 1, 3, 10, light);
        gb(&base, region, chunk_bb, 1, 1, 13, 1, 3, 13, light);
    }
    if graph.has_opening(north_up, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 7, 5, 11, 7, 6, 12);
        gb(&base, region, chunk_bb, 5, 4, 10, 6, 4, 13, light);
        gb(&base, region, chunk_bb, 6, 1, 10, 6, 3, 10, light);
        gb(&base, region, chunk_bb, 6, 1, 13, 6, 3, 13, light);
    }
}

fn post_process_double_z<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let graph = &p.graph;
    let gray = prismarine();
    let light = prismarine_bricks();
    let lamp = sea_lantern();
    let ri = p.room_idx.unwrap();
    let north = graph.conn(ri, Direction::North).unwrap();
    let south = ri;
    if graph.nodes[ri].orig_index / 25 > 0 {
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            8,
            graph.has_opening(north, Direction::Down),
        );
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            0,
            graph.has_opening(south, Direction::Down),
        );
    }
    if graph.conn(south, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 4, 1, 6, 4, 7, gray);
    }
    if graph.conn(north, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 4, 8, 6, 4, 14, gray);
    }
    gb(&base, region, chunk_bb, 0, 3, 0, 0, 3, 15, light);
    gb(&base, region, chunk_bb, 7, 3, 0, 7, 3, 15, light);
    gb(&base, region, chunk_bb, 1, 3, 0, 7, 3, 0, light);
    gb(&base, region, chunk_bb, 1, 3, 15, 6, 3, 15, light);
    gb(&base, region, chunk_bb, 0, 2, 0, 0, 2, 15, gray);
    gb(&base, region, chunk_bb, 7, 2, 0, 7, 2, 15, gray);
    gb(&base, region, chunk_bb, 1, 2, 0, 7, 2, 0, gray);
    gb(&base, region, chunk_bb, 1, 2, 15, 6, 2, 15, gray);
    gb(&base, region, chunk_bb, 0, 1, 0, 0, 1, 15, light);
    gb(&base, region, chunk_bb, 7, 1, 0, 7, 1, 15, light);
    gb(&base, region, chunk_bb, 1, 1, 0, 7, 1, 0, light);
    gb(&base, region, chunk_bb, 1, 1, 15, 6, 1, 15, light);
    gb(&base, region, chunk_bb, 1, 1, 1, 1, 1, 2, light);
    gb(&base, region, chunk_bb, 6, 1, 1, 6, 1, 2, light);
    gb(&base, region, chunk_bb, 1, 3, 1, 1, 3, 2, light);
    gb(&base, region, chunk_bb, 6, 3, 1, 6, 3, 2, light);
    gb(&base, region, chunk_bb, 1, 1, 13, 1, 1, 14, light);
    gb(&base, region, chunk_bb, 6, 1, 13, 6, 1, 14, light);
    gb(&base, region, chunk_bb, 1, 3, 13, 1, 3, 14, light);
    gb(&base, region, chunk_bb, 6, 3, 13, 6, 3, 14, light);
    gb(&base, region, chunk_bb, 2, 1, 6, 2, 3, 6, light);
    gb(&base, region, chunk_bb, 5, 1, 6, 5, 3, 6, light);
    gb(&base, region, chunk_bb, 2, 1, 9, 2, 3, 9, light);
    gb(&base, region, chunk_bb, 5, 1, 9, 5, 3, 9, light);
    gb(&base, region, chunk_bb, 3, 2, 6, 4, 2, 6, light);
    gb(&base, region, chunk_bb, 3, 2, 9, 4, 2, 9, light);
    gb(&base, region, chunk_bb, 2, 2, 7, 2, 2, 8, light);
    gb(&base, region, chunk_bb, 5, 2, 7, 5, 2, 8, light);
    base.place_block(region, lamp, 2, 2, 5, chunk_bb);
    base.place_block(region, lamp, 5, 2, 5, chunk_bb);
    base.place_block(region, lamp, 2, 2, 10, chunk_bb);
    base.place_block(region, lamp, 5, 2, 10, chunk_bb);
    base.place_block(region, light, 2, 3, 5, chunk_bb);
    base.place_block(region, light, 5, 3, 5, chunk_bb);
    base.place_block(region, light, 2, 3, 10, chunk_bb);
    base.place_block(region, light, 5, 3, 10, chunk_bb);
    if graph.has_opening(south, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0);
    }
    if graph.has_opening(south, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 7, 1, 3, 7, 2, 4);
    }
    if graph.has_opening(south, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 1, 3, 0, 2, 4);
    }
    if graph.has_opening(north, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 15, 4, 2, 15);
    }
    if graph.has_opening(north, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 1, 11, 0, 2, 12);
    }
    if graph.has_opening(north, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 7, 1, 11, 7, 2, 12);
    }
}

fn post_process_entry_room<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let graph = &p.graph;
    let light = prismarine_bricks();
    let ri = p.room_idx.unwrap();
    gb(&base, region, chunk_bb, 0, 3, 0, 2, 3, 7, light);
    gb(&base, region, chunk_bb, 5, 3, 0, 7, 3, 7, light);
    gb(&base, region, chunk_bb, 0, 2, 0, 1, 2, 7, light);
    gb(&base, region, chunk_bb, 6, 2, 0, 7, 2, 7, light);
    gb(&base, region, chunk_bb, 0, 1, 0, 0, 1, 7, light);
    gb(&base, region, chunk_bb, 7, 1, 0, 7, 1, 7, light);
    gb(&base, region, chunk_bb, 0, 1, 7, 7, 3, 7, light);
    gb(&base, region, chunk_bb, 1, 1, 0, 2, 3, 0, light);
    gb(&base, region, chunk_bb, 5, 1, 0, 6, 3, 0, light);
    if graph.has_opening(ri, Direction::North) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 7, 4, 2, 7);
    }
    if graph.has_opening(ri, Direction::West) {
        generate_water_box(&base, region, chunk_bb, 0, 1, 3, 1, 2, 4);
    }
    if graph.has_opening(ri, Direction::East) {
        generate_water_box(&base, region, chunk_bb, 6, 1, 3, 7, 2, 4);
    }
}

fn post_process_core_room<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let gray = prismarine();
    let light = prismarine_bricks();
    let black = dark_prismarine();
    let lamp = sea_lantern();
    let gold = s("gold_block");
    generate_box_on_fill_only(&base, region, chunk_bb, 1, 8, 0, 14, 8, 14, gray);
    gb(&base, region, chunk_bb, 0, 7, 0, 0, 7, 15, light);
    gb(&base, region, chunk_bb, 15, 7, 0, 15, 7, 15, light);
    gb(&base, region, chunk_bb, 1, 7, 0, 15, 7, 0, light);
    gb(&base, region, chunk_bb, 1, 7, 15, 14, 7, 15, light);
    for yx in 1..=6 {
        let block = if yx == 2 || yx == 6 { gray } else { light };
        for x in [0, 15] {
            gb(&base, region, chunk_bb, x, yx, 0, x, yx, 1, block);
            gb(&base, region, chunk_bb, x, yx, 6, x, yx, 9, block);
            gb(&base, region, chunk_bb, x, yx, 14, x, yx, 15, block);
        }
        gb(&base, region, chunk_bb, 1, yx, 0, 1, yx, 0, block);
        gb(&base, region, chunk_bb, 6, yx, 0, 9, yx, 0, block);
        gb(&base, region, chunk_bb, 14, yx, 0, 14, yx, 0, block);
        gb(&base, region, chunk_bb, 1, yx, 15, 14, yx, 15, block);
    }
    gb(&base, region, chunk_bb, 6, 3, 6, 9, 6, 9, black);
    gb(&base, region, chunk_bb, 7, 4, 7, 8, 5, 8, gold);
    for yx in [3, 6] {
        for x in [6, 9] {
            base.place_block(region, lamp, x, yx, 6, chunk_bb);
            base.place_block(region, lamp, x, yx, 9, chunk_bb);
        }
    }
    gb(&base, region, chunk_bb, 5, 1, 6, 5, 2, 6, light);
    gb(&base, region, chunk_bb, 5, 1, 9, 5, 2, 9, light);
    gb(&base, region, chunk_bb, 10, 1, 6, 10, 2, 6, light);
    gb(&base, region, chunk_bb, 10, 1, 9, 10, 2, 9, light);
    gb(&base, region, chunk_bb, 6, 1, 5, 6, 2, 5, light);
    gb(&base, region, chunk_bb, 9, 1, 5, 9, 2, 5, light);
    gb(&base, region, chunk_bb, 6, 1, 10, 6, 2, 10, light);
    gb(&base, region, chunk_bb, 9, 1, 10, 9, 2, 10, light);
    gb(&base, region, chunk_bb, 5, 2, 5, 5, 6, 5, light);
    gb(&base, region, chunk_bb, 5, 2, 10, 5, 6, 10, light);
    gb(&base, region, chunk_bb, 10, 2, 5, 10, 6, 5, light);
    gb(&base, region, chunk_bb, 10, 2, 10, 10, 6, 10, light);
    gb(&base, region, chunk_bb, 5, 7, 1, 5, 7, 6, light);
    gb(&base, region, chunk_bb, 10, 7, 1, 10, 7, 6, light);
    gb(&base, region, chunk_bb, 5, 7, 9, 5, 7, 14, light);
    gb(&base, region, chunk_bb, 10, 7, 9, 10, 7, 14, light);
    gb(&base, region, chunk_bb, 1, 7, 5, 6, 7, 5, light);
    gb(&base, region, chunk_bb, 1, 7, 10, 6, 7, 10, light);
    gb(&base, region, chunk_bb, 9, 7, 5, 14, 7, 5, light);
    gb(&base, region, chunk_bb, 9, 7, 10, 14, 7, 10, light);
    gb(&base, region, chunk_bb, 2, 1, 2, 2, 1, 3, light);
    gb(&base, region, chunk_bb, 3, 1, 2, 3, 1, 2, light);
    gb(&base, region, chunk_bb, 13, 1, 2, 13, 1, 3, light);
    gb(&base, region, chunk_bb, 12, 1, 2, 12, 1, 2, light);
    gb(&base, region, chunk_bb, 2, 1, 12, 2, 1, 13, light);
    gb(&base, region, chunk_bb, 3, 1, 13, 3, 1, 13, light);
    gb(&base, region, chunk_bb, 13, 1, 12, 13, 1, 13, light);
    gb(&base, region, chunk_bb, 12, 1, 13, 12, 1, 13, light);
}

fn post_process_simple_room<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    main_design: i32,
) {
    let base = p.base;
    let graph = &p.graph;
    let gray = prismarine();
    let light = prismarine_bricks();
    let black = dark_prismarine();
    let lamp = sea_lantern();
    let ri = p.room_idx.unwrap();
    if graph.nodes[ri].orig_index / 25 > 0 {
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            0,
            graph.has_opening(ri, Direction::Down),
        );
    }
    if graph.conn(ri, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 4, 1, 6, 4, 6, gray);
    }
    let center_pillar = main_design != 0
        && random.next_bool()
        && !graph.has_opening(ri, Direction::Down)
        && !graph.has_opening(ri, Direction::Up)
        && graph.nodes[ri].count_openings() > 1;
    if main_design == 0 {
        gb(&base, region, chunk_bb, 0, 1, 0, 2, 1, 2, light);
        gb(&base, region, chunk_bb, 0, 3, 0, 2, 3, 2, light);
        gb(&base, region, chunk_bb, 0, 2, 0, 0, 2, 2, gray);
        gb(&base, region, chunk_bb, 1, 2, 0, 2, 2, 0, gray);
        base.place_block(region, lamp, 1, 2, 1, chunk_bb);
        gb(&base, region, chunk_bb, 5, 1, 0, 7, 1, 2, light);
        gb(&base, region, chunk_bb, 5, 3, 0, 7, 3, 2, light);
        gb(&base, region, chunk_bb, 7, 2, 0, 7, 2, 2, gray);
        gb(&base, region, chunk_bb, 5, 2, 0, 6, 2, 0, gray);
        base.place_block(region, lamp, 6, 2, 1, chunk_bb);
        gb(&base, region, chunk_bb, 0, 1, 5, 2, 1, 7, light);
        gb(&base, region, chunk_bb, 0, 3, 5, 2, 3, 7, light);
        gb(&base, region, chunk_bb, 0, 2, 5, 0, 2, 7, gray);
        gb(&base, region, chunk_bb, 1, 2, 7, 2, 2, 7, gray);
        base.place_block(region, lamp, 1, 2, 6, chunk_bb);
        gb(&base, region, chunk_bb, 5, 1, 5, 7, 1, 7, light);
        gb(&base, region, chunk_bb, 5, 3, 5, 7, 3, 7, light);
        gb(&base, region, chunk_bb, 7, 2, 5, 7, 2, 7, gray);
        gb(&base, region, chunk_bb, 5, 2, 7, 6, 2, 7, gray);
        base.place_block(region, lamp, 6, 2, 6, chunk_bb);
        if graph.has_opening(ri, Direction::South) {
            gb(&base, region, chunk_bb, 3, 3, 0, 4, 3, 0, light);
        } else {
            gb(&base, region, chunk_bb, 3, 3, 0, 4, 3, 1, light);
            gb(&base, region, chunk_bb, 3, 2, 0, 4, 2, 0, gray);
            gb(&base, region, chunk_bb, 3, 1, 0, 4, 1, 1, light);
        }
        if graph.has_opening(ri, Direction::North) {
            gb(&base, region, chunk_bb, 3, 3, 7, 4, 3, 7, light);
        } else {
            gb(&base, region, chunk_bb, 3, 3, 6, 4, 3, 7, light);
            gb(&base, region, chunk_bb, 3, 2, 7, 4, 2, 7, gray);
            gb(&base, region, chunk_bb, 3, 1, 6, 4, 1, 7, light);
        }
        if graph.has_opening(ri, Direction::West) {
            gb(&base, region, chunk_bb, 0, 3, 3, 0, 3, 4, light);
        } else {
            gb(&base, region, chunk_bb, 0, 3, 3, 1, 3, 4, light);
            gb(&base, region, chunk_bb, 0, 2, 3, 0, 2, 4, gray);
            gb(&base, region, chunk_bb, 0, 1, 3, 1, 1, 4, light);
        }
        if graph.has_opening(ri, Direction::East) {
            gb(&base, region, chunk_bb, 7, 3, 3, 7, 3, 4, light);
        } else {
            gb(&base, region, chunk_bb, 6, 3, 3, 7, 3, 4, light);
            gb(&base, region, chunk_bb, 7, 2, 3, 7, 2, 4, gray);
            gb(&base, region, chunk_bb, 6, 1, 3, 7, 1, 4, light);
        }
    } else if main_design == 1 {
        gb(&base, region, chunk_bb, 2, 1, 2, 2, 3, 2, light);
        gb(&base, region, chunk_bb, 2, 1, 5, 2, 3, 5, light);
        gb(&base, region, chunk_bb, 5, 1, 5, 5, 3, 5, light);
        gb(&base, region, chunk_bb, 5, 1, 2, 5, 3, 2, light);
        base.place_block(region, lamp, 2, 2, 2, chunk_bb);
        base.place_block(region, lamp, 2, 2, 5, chunk_bb);
        base.place_block(region, lamp, 5, 2, 5, chunk_bb);
        base.place_block(region, lamp, 5, 2, 2, chunk_bb);
        gb(&base, region, chunk_bb, 0, 1, 0, 1, 3, 0, light);
        gb(&base, region, chunk_bb, 0, 1, 1, 0, 3, 1, light);
        gb(&base, region, chunk_bb, 0, 1, 7, 1, 3, 7, light);
        gb(&base, region, chunk_bb, 0, 1, 6, 0, 3, 6, light);
        gb(&base, region, chunk_bb, 6, 1, 7, 7, 3, 7, light);
        gb(&base, region, chunk_bb, 7, 1, 6, 7, 3, 6, light);
        gb(&base, region, chunk_bb, 6, 1, 0, 7, 3, 0, light);
        gb(&base, region, chunk_bb, 7, 1, 1, 7, 3, 1, light);
        base.place_block(region, gray, 1, 2, 0, chunk_bb);
        base.place_block(region, gray, 0, 2, 1, chunk_bb);
        base.place_block(region, gray, 1, 2, 7, chunk_bb);
        base.place_block(region, gray, 0, 2, 6, chunk_bb);
        base.place_block(region, gray, 6, 2, 7, chunk_bb);
        base.place_block(region, gray, 7, 2, 6, chunk_bb);
        base.place_block(region, gray, 6, 2, 0, chunk_bb);
        base.place_block(region, gray, 7, 2, 1, chunk_bb);
        if !graph.has_opening(ri, Direction::South) {
            gb(&base, region, chunk_bb, 1, 3, 0, 6, 3, 0, light);
            gb(&base, region, chunk_bb, 1, 2, 0, 6, 2, 0, gray);
            gb(&base, region, chunk_bb, 1, 1, 0, 6, 1, 0, light);
        }
        if !graph.has_opening(ri, Direction::North) {
            gb(&base, region, chunk_bb, 1, 3, 7, 6, 3, 7, light);
            gb(&base, region, chunk_bb, 1, 2, 7, 6, 2, 7, gray);
            gb(&base, region, chunk_bb, 1, 1, 7, 6, 1, 7, light);
        }
        if !graph.has_opening(ri, Direction::West) {
            gb(&base, region, chunk_bb, 0, 3, 1, 0, 3, 6, light);
            gb(&base, region, chunk_bb, 0, 2, 1, 0, 2, 6, gray);
            gb(&base, region, chunk_bb, 0, 1, 1, 0, 1, 6, light);
        }
        if !graph.has_opening(ri, Direction::East) {
            gb(&base, region, chunk_bb, 7, 3, 1, 7, 3, 6, light);
            gb(&base, region, chunk_bb, 7, 2, 1, 7, 2, 6, gray);
            gb(&base, region, chunk_bb, 7, 1, 1, 7, 1, 6, light);
        }
    } else if main_design == 2 {
        gb(&base, region, chunk_bb, 0, 1, 0, 0, 1, 7, light);
        gb(&base, region, chunk_bb, 7, 1, 0, 7, 1, 7, light);
        gb(&base, region, chunk_bb, 1, 1, 0, 6, 1, 0, light);
        gb(&base, region, chunk_bb, 1, 1, 7, 6, 1, 7, light);
        gb(&base, region, chunk_bb, 0, 2, 0, 0, 2, 7, black);
        gb(&base, region, chunk_bb, 7, 2, 0, 7, 2, 7, black);
        gb(&base, region, chunk_bb, 1, 2, 0, 6, 2, 0, black);
        gb(&base, region, chunk_bb, 1, 2, 7, 6, 2, 7, black);
        gb(&base, region, chunk_bb, 0, 3, 0, 0, 3, 7, light);
        gb(&base, region, chunk_bb, 7, 3, 0, 7, 3, 7, light);
        gb(&base, region, chunk_bb, 1, 3, 0, 6, 3, 0, light);
        gb(&base, region, chunk_bb, 1, 3, 7, 6, 3, 7, light);
        gb(&base, region, chunk_bb, 0, 1, 3, 0, 2, 4, black);
        gb(&base, region, chunk_bb, 7, 1, 3, 7, 2, 4, black);
        gb(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0, black);
        gb(&base, region, chunk_bb, 3, 1, 7, 4, 2, 7, black);
        if graph.has_opening(ri, Direction::South) {
            generate_water_box(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0);
        }
        if graph.has_opening(ri, Direction::North) {
            generate_water_box(&base, region, chunk_bb, 3, 1, 7, 4, 2, 7);
        }
        if graph.has_opening(ri, Direction::West) {
            generate_water_box(&base, region, chunk_bb, 0, 1, 3, 0, 2, 4);
        }
        if graph.has_opening(ri, Direction::East) {
            generate_water_box(&base, region, chunk_bb, 7, 1, 3, 7, 2, 4);
        }
    }
    if center_pillar {
        gb(&base, region, chunk_bb, 3, 1, 3, 4, 1, 4, light);
        gb(&base, region, chunk_bb, 3, 2, 3, 4, 2, 4, gray);
        gb(&base, region, chunk_bb, 3, 3, 3, 4, 3, 4, light);
    }
}

fn post_process_simple_top<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let graph = &p.graph;
    let gray = prismarine();
    let light = prismarine_bricks();
    let black = dark_prismarine();
    let ri = p.room_idx.unwrap();
    if graph.nodes[ri].orig_index / 25 > 0 {
        generate_default_floor(
            &base,
            region,
            chunk_bb,
            0,
            0,
            graph.has_opening(ri, Direction::Down),
        );
    }
    if graph.conn(ri, Direction::Up).is_none() {
        generate_box_on_fill_only(&base, region, chunk_bb, 1, 4, 1, 6, 4, 6, gray);
    }
    for x in 1..=6 {
        for z in 1..=6 {
            if random.next_int_bound(3) != 0 {
                let y0 = 2 + if random.next_int_bound(4) == 0 { 0 } else { 1 };
                let wet = s("wet_sponge");
                gb(&base, region, chunk_bb, x, y0, z, x, 3, z, wet);
            }
        }
    }
    gb(&base, region, chunk_bb, 0, 1, 0, 0, 1, 7, light);
    gb(&base, region, chunk_bb, 7, 1, 0, 7, 1, 7, light);
    gb(&base, region, chunk_bb, 1, 1, 0, 6, 1, 0, light);
    gb(&base, region, chunk_bb, 1, 1, 7, 6, 1, 7, light);
    gb(&base, region, chunk_bb, 0, 2, 0, 0, 2, 7, black);
    gb(&base, region, chunk_bb, 7, 2, 0, 7, 2, 7, black);
    gb(&base, region, chunk_bb, 1, 2, 0, 6, 2, 0, black);
    gb(&base, region, chunk_bb, 1, 2, 7, 6, 2, 7, black);
    gb(&base, region, chunk_bb, 0, 3, 0, 0, 3, 7, light);
    gb(&base, region, chunk_bb, 7, 3, 0, 7, 3, 7, light);
    gb(&base, region, chunk_bb, 1, 3, 0, 6, 3, 0, light);
    gb(&base, region, chunk_bb, 1, 3, 7, 6, 3, 7, light);
    gb(&base, region, chunk_bb, 0, 1, 3, 0, 2, 4, black);
    gb(&base, region, chunk_bb, 7, 1, 3, 7, 2, 4, black);
    gb(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0, black);
    gb(&base, region, chunk_bb, 3, 1, 7, 4, 2, 7, black);
    if graph.has_opening(ri, Direction::South) {
        generate_water_box(&base, region, chunk_bb, 3, 1, 0, 4, 2, 0);
    }
}

fn post_process_wing<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
    main_design: i32,
) {
    let base = p.base;
    let light = prismarine_bricks();
    let black = dark_prismarine();
    let lamp = sea_lantern();
    if main_design == 0 {
        for i in 0..4 {
            gb(
                &base,
                region,
                chunk_bb,
                10 - i,
                3 - i,
                20 - i,
                12 + i,
                3 - i,
                20,
                light,
            );
        }
        gb(&base, region, chunk_bb, 7, 0, 6, 15, 0, 16, light);
        gb(&base, region, chunk_bb, 6, 0, 6, 6, 3, 20, light);
        gb(&base, region, chunk_bb, 16, 0, 6, 16, 3, 20, light);
        gb(&base, region, chunk_bb, 7, 1, 7, 7, 1, 20, light);
        gb(&base, region, chunk_bb, 15, 1, 7, 15, 1, 20, light);
        gb(&base, region, chunk_bb, 7, 1, 6, 9, 3, 6, light);
        gb(&base, region, chunk_bb, 13, 1, 6, 15, 3, 6, light);
        gb(&base, region, chunk_bb, 8, 1, 7, 9, 1, 7, light);
        gb(&base, region, chunk_bb, 13, 1, 7, 14, 1, 7, light);
        gb(&base, region, chunk_bb, 9, 0, 5, 13, 0, 5, light);
        gb(&base, region, chunk_bb, 10, 0, 7, 12, 0, 7, black);
        gb(&base, region, chunk_bb, 8, 0, 10, 8, 0, 12, black);
        gb(&base, region, chunk_bb, 14, 0, 10, 14, 0, 12, black);
        let mut z = 18;
        while z >= 7 {
            base.place_block(region, lamp, 6, 3, z, chunk_bb);
            base.place_block(region, lamp, 16, 3, z, chunk_bb);
            z -= 3;
        }
        base.place_block(region, lamp, 10, 0, 10, chunk_bb);
        base.place_block(region, lamp, 12, 0, 10, chunk_bb);
        base.place_block(region, lamp, 10, 0, 12, chunk_bb);
        base.place_block(region, lamp, 12, 0, 12, chunk_bb);
        base.place_block(region, lamp, 8, 3, 6, chunk_bb);
        base.place_block(region, lamp, 14, 3, 6, chunk_bb);
        for (x, z) in [(4, 4), (18, 4), (4, 18), (18, 18)] {
            base.place_block(region, light, x, 2, z, chunk_bb);
            base.place_block(region, lamp, x, 1, z, chunk_bb);
            base.place_block(region, light, x, 0, z, chunk_bb);
        }
        base.place_block(region, light, 9, 7, 20, chunk_bb);
        base.place_block(region, light, 13, 7, 20, chunk_bb);
        gb(&base, region, chunk_bb, 6, 0, 21, 7, 4, 21, light);
        gb(&base, region, chunk_bb, 15, 0, 21, 16, 4, 21, light);
        spawn_elder(&base, region, chunk_bb, 11, 2, 16);
    } else if main_design == 1 {
        gb(&base, region, chunk_bb, 9, 3, 18, 13, 3, 20, light);
        gb(&base, region, chunk_bb, 9, 0, 18, 9, 2, 18, light);
        gb(&base, region, chunk_bb, 13, 0, 18, 13, 2, 18, light);
        for x in [9, 13] {
            base.place_block(region, light, x, 6, 20, chunk_bb);
            base.place_block(region, lamp, x, 5, 20, chunk_bb);
            base.place_block(region, light, x, 4, 20, chunk_bb);
        }
        gb(&base, region, chunk_bb, 7, 3, 7, 15, 3, 14, light);
        for var14 in [10, 12] {
            gb(&base, region, chunk_bb, var14, 0, 10, var14, 6, 10, light);
            gb(&base, region, chunk_bb, var14, 0, 12, var14, 6, 12, light);
            base.place_block(region, lamp, var14, 0, 10, chunk_bb);
            base.place_block(region, lamp, var14, 0, 12, chunk_bb);
            base.place_block(region, lamp, var14, 4, 10, chunk_bb);
            base.place_block(region, lamp, var14, 4, 12, chunk_bb);
        }
        for var14 in [8, 14] {
            gb(&base, region, chunk_bb, var14, 0, 7, var14, 2, 7, light);
            gb(&base, region, chunk_bb, var14, 0, 14, var14, 2, 14, light);
        }
        gb(&base, region, chunk_bb, 8, 3, 8, 8, 3, 13, black);
        gb(&base, region, chunk_bb, 14, 3, 8, 14, 3, 13, black);
        spawn_elder(&base, region, chunk_bb, 11, 5, 13);
    }
}

fn post_process_penthouse<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    chunk_bb: &BBox,
) {
    let base = p.base;
    let gray = prismarine();
    let light = prismarine_bricks();
    let black = dark_prismarine();
    let lamp = sea_lantern();
    gb(&base, region, chunk_bb, 2, -1, 2, 11, -1, 11, light);
    gb(&base, region, chunk_bb, 0, -1, 0, 1, -1, 11, gray);
    gb(&base, region, chunk_bb, 12, -1, 0, 13, -1, 11, gray);
    gb(&base, region, chunk_bb, 2, -1, 0, 11, -1, 1, gray);
    gb(&base, region, chunk_bb, 2, -1, 12, 11, -1, 13, gray);
    gb(&base, region, chunk_bb, 0, 0, 0, 0, 0, 13, light);
    gb(&base, region, chunk_bb, 13, 0, 0, 13, 0, 13, light);
    gb(&base, region, chunk_bb, 1, 0, 0, 12, 0, 0, light);
    gb(&base, region, chunk_bb, 1, 0, 13, 12, 0, 13, light);
    let mut i = 2;
    while i <= 11 {
        base.place_block(region, lamp, 0, 0, i, chunk_bb);
        base.place_block(region, lamp, 13, 0, i, chunk_bb);
        base.place_block(region, lamp, i, 0, 0, chunk_bb);
        i += 3;
    }
    gb(&base, region, chunk_bb, 2, 0, 3, 4, 0, 9, light);
    gb(&base, region, chunk_bb, 9, 0, 3, 11, 0, 9, light);
    gb(&base, region, chunk_bb, 4, 0, 9, 9, 0, 11, light);
    base.place_block(region, light, 5, 0, 8, chunk_bb);
    base.place_block(region, light, 8, 0, 8, chunk_bb);
    base.place_block(region, light, 10, 0, 10, chunk_bb);
    base.place_block(region, light, 3, 0, 10, chunk_bb);
    gb(&base, region, chunk_bb, 3, 0, 3, 3, 0, 7, black);
    gb(&base, region, chunk_bb, 10, 0, 3, 10, 0, 7, black);
    gb(&base, region, chunk_bb, 6, 0, 10, 7, 0, 10, black);
    for x in [3, 10] {
        let mut z = 2;
        while z <= 8 {
            gb(&base, region, chunk_bb, x, 0, z, x, 2, z, light);
            z += 3;
        }
    }
    gb(&base, region, chunk_bb, 5, 0, 10, 5, 2, 10, light);
    gb(&base, region, chunk_bb, 8, 0, 10, 8, 2, 10, light);
    gb(&base, region, chunk_bb, 6, -1, 7, 7, -1, 8, black);
    generate_water_box(&base, region, chunk_bb, 6, -1, 3, 7, -1, 4);
    spawn_elder(&base, region, chunk_bb, 6, 1, 6);
}

fn post_process_ocean_piece<const N: usize>(
    p: &OceanMonumentPiece,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
) {
    match p.kind {
        MonumentKind::Building => post_process_building(p, region, random, chunk_bb),
        MonumentKind::Room(kind) => match kind {
            MonumentRoomKind::EntryRoom => post_process_entry_room(p, region, chunk_bb),
            MonumentRoomKind::CoreRoom => post_process_core_room(p, region, chunk_bb),
            MonumentRoomKind::SimpleRoom { main_design } => {
                post_process_simple_room(p, region, random, chunk_bb, main_design)
            }
            MonumentRoomKind::SimpleTopRoom => post_process_simple_top(p, region, random, chunk_bb),
            MonumentRoomKind::DoubleX => post_process_double_x(p, region, chunk_bb),
            MonumentRoomKind::DoubleXY => post_process_double_xy(p, region, chunk_bb),
            MonumentRoomKind::DoubleY => post_process_double_y(p, region, chunk_bb),
            MonumentRoomKind::DoubleYZ => post_process_double_yz(p, region, chunk_bb),
            MonumentRoomKind::DoubleZ => post_process_double_z(p, region, chunk_bb),
            MonumentRoomKind::WingRoom { main_design } => {
                post_process_wing(p, region, chunk_bb, main_design)
            }
            MonumentRoomKind::Penthouse => post_process_penthouse(p, region, chunk_bb),
        },
    }
}

pub(crate) fn post_process_piece<const N: usize>(
    piece: &Rc<RefCell<OceanMonumentPiece>>,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
) {
    let p = piece.borrow();
    post_process_ocean_piece(&p, region, random, chunk_bb);
}
