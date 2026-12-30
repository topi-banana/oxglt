//! Voxel shapes mirroring `net.minecraft.world.phys.shapes` and the
//! collision helpers used by entity movement.

use alloc::{vec, vec::Vec};
use core::cmp::Ordering;

use crate::{
    direction::{Axis, Direction},
    math::{AABB, Vec3},
    pos::BlockPos,
};

/// `Shapes.EPSILON`.
pub const EPSILON: f64 = 1.0e-7;
/// `Shapes.BIG_EPSILON`.
pub const BIG_EPSILON: f64 = 1.0e-6;

/// The small Boolean operation set used by `Shapes.join` and
/// `Shapes.joinIsNotEmpty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp {
    And,
    Or,
    OnlyFirst,
    OnlySecond,
    NotSame,
}

impl BooleanOp {
    pub const fn apply(self, first: bool, second: bool) -> bool {
        match self {
            Self::And => first && second,
            Self::Or => first || second,
            Self::OnlyFirst => first && !second,
            Self::OnlySecond => second && !first,
            Self::NotSame => first != second,
        }
    }
}

/// `net.minecraft.world.phys.shapes.CollisionContext`.
///
/// The block shape hooks in this crate only query the entity's Y position and
/// descent state, so the context is a small copyable value. `CollisionContext`
/// values created by [`CollisionContext::empty`] return the caller's default
/// from `is_above`, matching `EntityCollisionContext.Empty`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionContext {
    descending: bool,
    entity_bottom: f64,
    placement: bool,
    always_collide_with_fluid: bool,
    empty_context: bool,
}

impl CollisionContext {
    pub const fn empty() -> Self {
        Self {
            descending: false,
            entity_bottom: f64::NEG_INFINITY,
            placement: false,
            always_collide_with_fluid: false,
            empty_context: true,
        }
    }

    pub const fn empty_with_fluid_collisions() -> Self {
        Self {
            descending: false,
            entity_bottom: f64::NEG_INFINITY,
            placement: false,
            always_collide_with_fluid: true,
            empty_context: true,
        }
    }

    /// `CollisionContext.of(entity)`.
    pub const fn of_entity(entity_bottom: f64, descending: bool) -> Self {
        Self {
            descending,
            entity_bottom,
            placement: false,
            always_collide_with_fluid: false,
            empty_context: false,
        }
    }

    /// `CollisionContext.of(entity, alwaysCollideWithFluid)`.
    pub const fn of_entity_with_fluid(
        entity_bottom: f64,
        descending: bool,
        always_collide_with_fluid: bool,
    ) -> Self {
        Self {
            descending,
            entity_bottom,
            placement: false,
            always_collide_with_fluid,
            empty_context: false,
        }
    }

    pub const fn is_descending(self) -> bool {
        self.descending
    }

    pub const fn always_collide_with_fluid(self) -> bool {
        self.always_collide_with_fluid
    }

    pub const fn is_placement(self) -> bool {
        self.placement
    }

    /// `CollisionContext#isAbove(VoxelShape, BlockPos, boolean)`.
    pub fn is_above(self, shape: &VoxelShape, pos: BlockPos, default_value: bool) -> bool {
        if self.empty_context {
            default_value
        } else {
            self.entity_bottom > pos.y() as f64 + shape.max(Axis::Y) - 1.0e-5_f32 as f64
        }
    }
}

/// `net.minecraft.core.AxisCycle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AxisCycle {
    None,
    Forward,
    Backward,
}

impl AxisCycle {
    const fn between(from: Axis, to: Axis) -> Self {
        let ord = (axis_index(to) - axis_index(from)).rem_euclid(3);
        match ord {
            0 => Self::None,
            1 => Self::Forward,
            _ => Self::Backward,
        }
    }

    const fn inverse(self) -> Self {
        match self {
            Self::None => Self::None,
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }

    const fn cycle_axis(self, axis: Axis) -> Axis {
        let index = match self {
            Self::None => axis_index(axis),
            Self::Forward => (axis_index(axis) + 1) % 3,
            Self::Backward => (axis_index(axis) + 2) % 3,
        };
        match index {
            0 => Axis::X,
            1 => Axis::Y,
            _ => Axis::Z,
        }
    }

    const fn cycle_int(self, x: i32, y: i32, z: i32, axis: Axis) -> i32 {
        let (a, b, c) = match self {
            Self::None => (x, y, z),
            Self::Forward => (z, x, y),
            Self::Backward => (y, z, x),
        };
        choose_axis(axis, a, b, c)
    }
}

const fn axis_index(axis: Axis) -> i32 {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

const fn choose_axis(axis: Axis, x: i32, y: i32, z: i32) -> i32 {
    match axis {
        Axis::X => x,
        Axis::Y => y,
        Axis::Z => z,
    }
}

/// A discrete voxel shape backed by a compressed coordinate grid, matching
/// vanilla's `ArrayVoxelShape`/`BitSetDiscreteVoxelShape` model closely enough
/// to reproduce its exact collision resolution and box decomposition.
#[derive(Debug, Clone, PartialEq)]
pub struct VoxelShape {
    x_size: usize,
    y_size: usize,
    z_size: usize,
    xs: Vec<f64>,
    ys: Vec<f64>,
    zs: Vec<f64>,
    full: Vec<bool>,
}

impl VoxelShape {
    fn empty_shape() -> Self {
        Self {
            x_size: 0,
            y_size: 0,
            z_size: 0,
            xs: vec![0.0],
            ys: vec![0.0],
            zs: vec![0.0],
            full: Vec::new(),
        }
    }

    fn block_shape() -> Self {
        Self {
            x_size: 1,
            y_size: 1,
            z_size: 1,
            xs: vec![0.0, 1.0],
            ys: vec![0.0, 1.0],
            zs: vec![0.0, 1.0],
            full: vec![true],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.x_size == 0
            || self.y_size == 0
            || self.z_size == 0
            || !self.full.iter().any(|&full| full)
    }

    pub fn size(&self, axis: Axis) -> usize {
        match axis {
            Axis::X => self.x_size,
            Axis::Y => self.y_size,
            Axis::Z => self.z_size,
        }
    }

    pub fn get_coords(&self, axis: Axis) -> &[f64] {
        match axis {
            Axis::X => &self.xs,
            Axis::Y => &self.ys,
            Axis::Z => &self.zs,
        }
    }

    fn coord(&self, axis: Axis, index: i32) -> f64 {
        match axis {
            Axis::X => self.xs[index as usize],
            Axis::Y => self.ys[index as usize],
            Axis::Z => self.zs[index as usize],
        }
    }

    fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.y_size + y) * self.z_size + z
    }

    pub fn is_full(&self, x: usize, y: usize, z: usize) -> bool {
        x < self.x_size && y < self.y_size && z < self.z_size && self.full[self.index(x, y, z)]
    }

    fn is_full_wide(&self, x: i32, y: i32, z: i32) -> bool {
        x >= 0
            && y >= 0
            && z >= 0
            && (x as usize) < self.x_size
            && (y as usize) < self.y_size
            && (z as usize) < self.z_size
            && self.full[self.index(x as usize, y as usize, z as usize)]
    }

    fn is_full_wide_transformed(&self, transform: AxisCycle, x: i32, y: i32, z: i32) -> bool {
        self.is_full_wide(
            transform.cycle_int(x, y, z, Axis::X),
            transform.cycle_int(x, y, z, Axis::Y),
            transform.cycle_int(x, y, z, Axis::Z),
        )
    }

    fn first_full(&self, axis: Axis) -> usize {
        let size = self.size(axis);
        for index in 0..size {
            if self.axis_slice_has_full(axis, index) {
                return index;
            }
        }
        size
    }

    fn last_full(&self, axis: Axis) -> usize {
        let size = self.size(axis);
        for index in (0..size).rev() {
            if self.axis_slice_has_full(axis, index) {
                return index + 1;
            }
        }
        0
    }

    fn axis_slice_has_full(&self, axis: Axis, index: usize) -> bool {
        match axis {
            Axis::X => {
                for y in 0..self.y_size {
                    for z in 0..self.z_size {
                        if self.is_full(index, y, z) {
                            return true;
                        }
                    }
                }
            }
            Axis::Y => {
                for x in 0..self.x_size {
                    for z in 0..self.z_size {
                        if self.is_full(x, index, z) {
                            return true;
                        }
                    }
                }
            }
            Axis::Z => {
                for x in 0..self.x_size {
                    for y in 0..self.y_size {
                        if self.is_full(x, y, index) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// `VoxelShape#min(Axis)`.
    pub fn min(&self, axis: Axis) -> f64 {
        let index = self.first_full(axis);
        if index >= self.size(axis) {
            f64::INFINITY
        } else {
            self.coord(axis, index as i32)
        }
    }

    /// `VoxelShape#max(Axis)`.
    pub fn max(&self, axis: Axis) -> f64 {
        let index = self.last_full(axis);
        if index == 0 {
            f64::NEG_INFINITY
        } else {
            self.coord(axis, index as i32)
        }
    }

    /// `VoxelShape#bounds()`.
    pub fn bounds(&self) -> AABB {
        assert!(!self.is_empty(), "No bounds for empty shape.");
        AABB::new(
            self.min(Axis::X),
            self.min(Axis::Y),
            self.min(Axis::Z),
            self.max(Axis::X),
            self.max(Axis::Y),
            self.max(Axis::Z),
        )
    }

    /// `VoxelShape#move(double, double, double)`.
    pub fn move_voxel(&self, dx: f64, dy: f64, dz: f64) -> Self {
        if self.is_empty() {
            return Self::empty_shape();
        }
        let mut moved = self.clone();
        for value in &mut moved.xs {
            *value += dx;
        }
        for value in &mut moved.ys {
            *value += dy;
        }
        for value in &mut moved.zs {
            *value += dz;
        }
        moved
    }

    /// `VoxelShape#move(Vec3)`.
    pub fn move_vec(&self, delta: Vec3) -> Self {
        self.move_voxel(delta.x, delta.y, delta.z)
    }

    /// `VoxelShape#move(Vec3i)` (used for block-local shapes).
    pub fn move_block_pos(&self, pos: BlockPos) -> Self {
        self.move_voxel(pos.x() as f64, pos.y() as f64, pos.z() as f64)
    }

    /// `VoxelShape#findIndex(Axis, double)`. This is the generic
    /// `ArrayVoxelShape` implementation (`Mth.binarySearch` over the coordinate
    /// list); for our shapes it matches `CubeVoxelShape#findIndex` as well.
    fn find_index(&self, axis: Axis, coord: f64) -> i32 {
        let coords = self.get_coords(axis);
        let size = coords.len() as i32 - 1;
        let mut from: i32 = 0;
        let mut to: i32 = size + 1;
        while to - from > 0 {
            let half = (to - from) / 2;
            let middle = from + half;
            if coord < coords[middle as usize] {
                to = middle;
            } else {
                from = middle + 1;
            }
        }
        from - 1
    }

    /// `VoxelShape#collide(Axis, AABB, double)`.
    pub fn collide(&self, axis: Axis, moving: AABB, distance: f64) -> f64 {
        let transform = AxisCycle::between(axis, Axis::X);
        self.collide_x(transform, moving, distance)
    }

    fn collide_x(&self, transform: AxisCycle, moving: AABB, mut distance: f64) -> f64 {
        if self.is_empty() {
            return distance;
        }
        if distance.abs() < 1.0e-7 {
            return 0.0;
        }
        let inverse = transform.inverse();
        let a_axis = inverse.cycle_axis(Axis::X);
        let b_axis = inverse.cycle_axis(Axis::Y);
        let c_axis = inverse.cycle_axis(Axis::Z);
        let max_a = moving.max(a_axis);
        let min_a = moving.min(a_axis);
        let a_min = self.find_index(a_axis, min_a + 1.0e-7);
        let a_max = self.find_index(a_axis, max_a - 1.0e-7);
        let b_min = self.find_index(b_axis, moving.min(b_axis) + 1.0e-7).max(0);
        let b_max = (self.find_index(b_axis, moving.max(b_axis) - 1.0e-7) + 1)
            .min(self.size(b_axis) as i32);
        let c_min = self.find_index(c_axis, moving.min(c_axis) + 1.0e-7).max(0);
        let c_max = (self.find_index(c_axis, moving.max(c_axis) - 1.0e-7) + 1)
            .min(self.size(c_axis) as i32);
        let a_size = self.size(a_axis) as i32;

        if distance > 0.0 {
            for a in (a_max + 1)..a_size {
                for b in b_min..b_max {
                    for c in c_min..c_max {
                        if self.is_full_wide_transformed(inverse, a, b, c) {
                            let new_distance = self.coord(a_axis, a) - max_a;
                            if new_distance >= -1.0e-7 {
                                distance = distance.min(new_distance);
                            }
                            return distance;
                        }
                    }
                }
            }
        } else if distance < 0.0 {
            let mut a = a_min - 1;
            while a >= 0 {
                for b in b_min..b_max {
                    for c in c_min..c_max {
                        if self.is_full_wide_transformed(inverse, a, b, c) {
                            let new_distance = self.coord(a_axis, a + 1) - min_a;
                            if new_distance <= 1.0e-7 {
                                distance = distance.max(new_distance);
                            }
                            return distance;
                        }
                    }
                }
                a -= 1;
            }
        }

        distance
    }

    /// `VoxelShape#toAabbs()`, using the same box-merging order as vanilla's
    /// `BitSetDiscreteVoxelShape#forAllBoxes`.
    pub fn to_aabbs(&self) -> Vec<AABB> {
        let mut aabbs = Vec::new();
        if self.is_empty() {
            return aabbs;
        }
        let mut remaining = self.full.clone();
        let clear_z_strip =
            |remaining: &mut Vec<bool>, start_z: usize, end_z: usize, x: usize, y: usize| {
                for z in start_z..end_z {
                    remaining[(x * self.y_size + y) * self.z_size + z] = false;
                }
            };
        let is_full_wide = |remaining: &Vec<bool>, x: usize, y: usize, z: usize| {
            x < self.x_size
                && y < self.y_size
                && z < self.z_size
                && remaining[(x * self.y_size + y) * self.z_size + z]
        };
        let is_z_strip_full =
            |remaining: &Vec<bool>, start_z: usize, end_z: usize, x: usize, y: usize| {
                x < self.x_size
                    && y < self.y_size
                    && (start_z..end_z).all(|z| remaining[(x * self.y_size + y) * self.z_size + z])
            };

        for y in 0..self.y_size {
            for x in 0..self.x_size {
                let mut last_start_z: Option<usize> = None;
                for z in 0..=self.z_size {
                    if is_full_wide(&remaining, x, y, z) {
                        if last_start_z.is_none() {
                            last_start_z = Some(z);
                        }
                    } else if let Some(start_z) = last_start_z {
                        let mut end_x = x;
                        clear_z_strip(&mut remaining, start_z, z, x, y);
                        while is_z_strip_full(&remaining, start_z, z, end_x + 1, y) {
                            clear_z_strip(&mut remaining, start_z, z, end_x + 1, y);
                            end_x += 1;
                        }
                        let mut end_y = y;
                        while y + 1 < self.y_size
                            && (x..=end_x)
                                .all(|cx| is_z_strip_full(&remaining, start_z, z, cx, end_y + 1))
                        {
                            for cx in x..=end_x {
                                clear_z_strip(&mut remaining, start_z, z, cx, end_y + 1);
                            }
                            end_y += 1;
                        }
                        aabbs.push(AABB::new(
                            self.xs[x],
                            self.ys[y],
                            self.zs[start_z],
                            self.xs[end_x + 1],
                            self.ys[end_y + 1],
                            self.zs[z],
                        ));
                        last_start_z = None;
                    }
                }
            }
        }
        aabbs
    }

    fn is_full_block_geometry(&self) -> bool {
        !self.is_empty()
            && self.bounds() == AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
            && self.full.iter().all(|&full| full)
    }

    /// Rotate this shape around the block center `(0.5, 0.5, 0.5)` using the
    /// same discrete grid and coordinate transform as vanilla `Shapes.rotate`.
    pub fn rotate(&self, rotation: ShapeRotation) -> Self {
        if rotation == ShapeRotation::Identity || self.is_empty() {
            return self.clone();
        }
        let (source_x, flip_x, source_y, flip_y, source_z, flip_z) = rotation.axes();
        let old_sizes = [self.x_size, self.y_size, self.z_size];
        let new_x_size = old_sizes[source_x];
        let new_y_size = old_sizes[source_y];
        let new_z_size = old_sizes[source_z];
        let mut full = vec![false; new_x_size * new_y_size * new_z_size];
        for x in 0..self.x_size {
            for y in 0..self.y_size {
                for z in 0..self.z_size {
                    if !self.full[(x * self.y_size + y) * self.z_size + z] {
                        continue;
                    }
                    let old = [x, y, z];
                    let new_x = transform_cell_index(old[source_x], old_sizes[source_x], flip_x);
                    let new_y = transform_cell_index(old[source_y], old_sizes[source_y], flip_y);
                    let new_z = transform_cell_index(old[source_z], old_sizes[source_z], flip_z);
                    full[(new_x * new_y_size + new_y) * new_z_size + new_z] = true;
                }
            }
        }
        let transform_coords = |source: &[f64], flip: bool| -> Vec<f64> {
            if flip {
                source.iter().rev().map(|&value| 1.0 - value).collect()
            } else {
                source.to_vec()
            }
        };
        let old_coords = [&self.xs, &self.ys, &self.zs];
        let xs = transform_coords(old_coords[source_x], flip_x);
        let ys = transform_coords(old_coords[source_y], flip_y);
        let zs = transform_coords(old_coords[source_z], flip_z);
        Self {
            x_size: new_x_size,
            y_size: new_y_size,
            z_size: new_z_size,
            xs,
            ys,
            zs,
            full,
        }
    }
}

fn transform_cell_index(index: usize, size: usize, flip: bool) -> usize {
    if flip { size - 1 - index } else { index }
}

/// The block-local rotations used by vanilla's `Shapes.rotate*` helpers.
///
/// `Y90`/`Y180`/`Y270` are the horizontal clockwise rotations (north -> east
/// -> south -> west). `XUp` maps the north-facing shape onto the `UP` facing,
/// and `XDown` maps it onto `DOWN`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeRotation {
    Identity,
    Y90,
    Y180,
    Y270,
    XUp,
    XDown,
}

impl ShapeRotation {
    /// Returns `(source_axis_for_x, flip_x, source_axis_for_y, flip_y,
    /// source_axis_for_z, flip_z)` for the output axes. Axes are numbered
    /// X=0, Y=1, Z=2. A flip maps coordinate `v` to `1.0 - v`.
    const fn axes(self) -> (usize, bool, usize, bool, usize, bool) {
        match self {
            Self::Identity => (0, false, 1, false, 2, false),
            // x' = 1 - z, y' = y, z' = x
            Self::Y90 => (2, true, 1, false, 0, false),
            // x' = 1 - x, y' = y, z' = 1 - z
            Self::Y180 => (0, true, 1, false, 2, true),
            // x' = z, y' = y, z' = 1 - x
            Self::Y270 => (2, false, 1, false, 0, true),
            // x' = x, y' = 1 - z, z' = y
            Self::XUp => (0, false, 2, true, 1, false),
            // x' = x, y' = z, z' = 1 - y
            Self::XDown => (0, false, 2, false, 1, true),
        }
    }
}

/// `net.minecraft.world.phys.shapes.Shapes`.
pub struct Shapes;

impl Shapes {
    pub fn empty() -> VoxelShape {
        VoxelShape::empty_shape()
    }

    pub fn block() -> VoxelShape {
        VoxelShape::block_shape()
    }

    /// `Shapes.box(minX, minY, minZ, maxX, maxY, maxZ)` in block-local units.
    pub fn box_shape(
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    ) -> VoxelShape {
        assert!(
            min_x <= max_x && min_y <= max_y && min_z <= max_z,
            "The min values need to be smaller or equals to the max values"
        );
        if max_x - min_x < 1.0e-7 || max_y - min_y < 1.0e-7 || max_z - min_z < 1.0e-7 {
            return Self::empty();
        }
        let x_bits = find_bits(min_x, max_x);
        let y_bits = find_bits(min_y, max_y);
        let z_bits = find_bits(min_z, max_z);
        if x_bits < 0 || y_bits < 0 || z_bits < 0 {
            return VoxelShape {
                x_size: 1,
                y_size: 1,
                z_size: 1,
                xs: vec![min_x, max_x],
                ys: vec![min_y, max_y],
                zs: vec![min_z, max_z],
                full: vec![true],
            };
        }
        let x_size = 1usize << x_bits;
        let y_size = 1usize << y_bits;
        let z_size = 1usize << z_bits;
        let x_min = round_cell(min_x, x_size).clamp(0, x_size as i64) as usize;
        let y_min = round_cell(min_y, y_size).clamp(0, y_size as i64) as usize;
        let z_min = round_cell(min_z, z_size).clamp(0, z_size as i64) as usize;
        let x_max = round_cell(max_x, x_size).clamp(0, x_size as i64) as usize;
        let y_max = round_cell(max_y, y_size).clamp(0, y_size as i64) as usize;
        let z_max = round_cell(max_z, z_size).clamp(0, z_size as i64) as usize;
        let mut full = vec![false; x_size * y_size * z_size];
        let mut any = false;
        for x in x_min..x_max {
            for y in y_min..y_max {
                for z in z_min..z_max {
                    full[(x * y_size + y) * z_size + z] = true;
                    any = true;
                }
            }
        }
        if !any {
            return Self::empty();
        }
        let xs = cube_point_range(x_size);
        let ys = cube_point_range(y_size);
        let zs = cube_point_range(z_size);
        VoxelShape {
            x_size,
            y_size,
            z_size,
            xs,
            ys,
            zs,
            full,
        }
    }

    /// `Shapes.create(AABB)`.
    pub fn create_from_aabb(bbox: AABB) -> VoxelShape {
        Self::box_shape(
            bbox.min_x, bbox.min_y, bbox.min_z, bbox.max_x, bbox.max_y, bbox.max_z,
        )
    }

    /// `Block.box(minX, minY, minZ, maxX, maxY, maxZ)` (pixel units).
    pub fn box_px(
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    ) -> VoxelShape {
        Self::box_shape(
            min_x / 16.0,
            min_y / 16.0,
            min_z / 16.0,
            max_x / 16.0,
            max_y / 16.0,
            max_z / 16.0,
        )
    }

    /// `Block.column(sizeXZ, minY, maxY)` (pixel units).
    pub fn column_px(size_xz: f64, min_y: f64, max_y: f64) -> VoxelShape {
        Self::column_px_xy(size_xz, size_xz, min_y, max_y)
    }

    /// `Block.column(sizeX, sizeZ, minY, maxY)` (pixel units).
    pub fn column_px_xy(size_x: f64, size_z: f64, min_y: f64, max_y: f64) -> VoxelShape {
        let half_x = size_x / 2.0;
        let half_z = size_z / 2.0;
        Self::box_px(
            8.0 - half_x,
            min_y,
            8.0 - half_z,
            8.0 + half_x,
            max_y,
            8.0 + half_z,
        )
    }

    /// `Block.boxZ(sizeXY, minZ, maxZ)` (pixel units).
    pub fn box_z_px(size_xy: f64, min_z: f64, max_z: f64) -> VoxelShape {
        let half_y = size_xy / 2.0;
        Self::box_z_px_xy_y(size_xy, 8.0 - half_y, 8.0 + half_y, min_z, max_z)
    }

    /// `Block.boxZ(sizeX, sizeY, minZ, maxZ)` (pixel units).
    pub fn box_z_px_xy(size_x: f64, size_y: f64, min_z: f64, max_z: f64) -> VoxelShape {
        let half_y = size_y / 2.0;
        Self::box_z_px_xy_y(size_x, 8.0 - half_y, 8.0 + half_y, min_z, max_z)
    }

    /// `Block.boxZ(sizeX, minY, maxY, minZ, maxZ)` (pixel units).
    pub fn box_z_px_xy_y(
        size_x: f64,
        min_y: f64,
        max_y: f64,
        min_z: f64,
        max_z: f64,
    ) -> VoxelShape {
        let half_x = size_x / 2.0;
        Self::box_px(8.0 - half_x, min_y, min_z, 8.0 + half_x, max_y, max_z)
    }

    /// Build a shape from a list of block-local boxes. Boxes may overlap; the
    /// result is their union using vanilla box construction and grid merging.
    pub fn from_boxes(boxes: &[AABB]) -> VoxelShape {
        let mut shape = Self::empty();
        for bbox in boxes {
            if bbox.max_x - bbox.min_x < 1.0e-7
                || bbox.max_y - bbox.min_y < 1.0e-7
                || bbox.max_z - bbox.min_z < 1.0e-7
            {
                continue;
            }
            let box_shape = Self::box_shape(
                bbox.min_x, bbox.min_y, bbox.min_z, bbox.max_x, bbox.max_y, bbox.max_z,
            );
            shape = Self::or(&shape, &box_shape);
        }
        shape
    }

    /// `Shapes.or(first, second)`.
    pub fn or(first: &VoxelShape, second: &VoxelShape) -> VoxelShape {
        if first.is_empty() {
            return second.clone();
        }
        if second.is_empty() {
            return first.clone();
        }
        if first == second {
            return first.clone();
        }
        Self::combine(first, second, BooleanOp::Or)
    }

    fn combine(first: &VoxelShape, second: &VoxelShape, op: BooleanOp) -> VoxelShape {
        let xs = merge_coords(&first.xs, &second.xs);
        let ys = merge_coords(&first.ys, &second.ys);
        let zs = merge_coords(&first.zs, &second.zs);
        if xs.len() < 2 || ys.len() < 2 || zs.len() < 2 {
            return Self::empty();
        }
        let x_size = xs.len() - 1;
        let y_size = ys.len() - 1;
        let z_size = zs.len() - 1;
        let first_x = map_intervals(&xs, &first.xs);
        let first_y = map_intervals(&ys, &first.ys);
        let first_z = map_intervals(&zs, &first.zs);
        let second_x = map_intervals(&xs, &second.xs);
        let second_y = map_intervals(&ys, &second.ys);
        let second_z = map_intervals(&zs, &second.zs);
        let mut full = vec![false; x_size * y_size * z_size];
        let mut any = false;
        for x in 0..x_size {
            for y in 0..y_size {
                for z in 0..z_size {
                    let first_full = matches!(
                        (first_x[x], first_y[y], first_z[z]),
                        (Some(fx), Some(fy), Some(fz))
                            if first.full[(fx * first.y_size + fy) * first.z_size + fz]
                    );
                    let second_full = matches!(
                        (second_x[x], second_y[y], second_z[z]),
                        (Some(sx), Some(sy), Some(sz))
                            if second.full[(sx * second.y_size + sy) * second.z_size + sz]
                    );
                    let value = op.apply(first_full, second_full);
                    if value {
                        any = true;
                        full[(x * y_size + y) * z_size + z] = true;
                    }
                }
            }
        }
        if !any {
            return Self::empty();
        }
        VoxelShape {
            x_size,
            y_size,
            z_size,
            xs,
            ys,
            zs,
            full,
        }
    }

    /// `Shapes.joinIsNotEmpty(first, second, op)`.
    pub fn join_is_not_empty(first: &VoxelShape, second: &VoxelShape, op: BooleanOp) -> bool {
        if op.apply(false, false) {
            panic!("BooleanOp must not be true for (false, false)");
        }
        let first_empty = first.is_empty();
        let second_empty = second.is_empty();
        if first_empty || second_empty {
            return op.apply(!first_empty, !second_empty);
        }
        if first == second {
            return op.apply(true, true);
        }
        let first_only = op.apply(true, false);
        let second_only = op.apply(false, true);
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            if first.max(axis) < second.min(axis) - 1.0e-7 {
                return first_only || second_only;
            }
            if second.max(axis) < first.min(axis) - 1.0e-7 {
                return first_only || second_only;
            }
        }
        let xs = merge_coords(&first.xs, &second.xs);
        let ys = merge_coords(&first.ys, &second.ys);
        let zs = merge_coords(&first.zs, &second.zs);
        if xs.len() < 2 || ys.len() < 2 || zs.len() < 2 {
            return op.apply(true, true);
        }
        let x_size = xs.len() - 1;
        let y_size = ys.len() - 1;
        let z_size = zs.len() - 1;
        let first_x = map_intervals(&xs, &first.xs);
        let first_y = map_intervals(&ys, &first.ys);
        let first_z = map_intervals(&zs, &first.zs);
        let second_x = map_intervals(&xs, &second.xs);
        let second_y = map_intervals(&ys, &second.ys);
        let second_z = map_intervals(&zs, &second.zs);
        for x in 0..x_size {
            for y in 0..y_size {
                for z in 0..z_size {
                    let first_full = matches!(
                        (first_x[x], first_y[y], first_z[z]),
                        (Some(fx), Some(fy), Some(fz))
                            if first.full[(fx * first.y_size + fy) * first.z_size + fz]
                    );
                    let second_full = matches!(
                        (second_x[x], second_y[y], second_z[z]),
                        (Some(sx), Some(sy), Some(sz))
                            if second.full[(sx * second.y_size + sy) * second.z_size + sz]
                    );
                    if op.apply(first_full, second_full) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `Shapes.collide(Axis, AABB, Iterable<VoxelShape>, double)`.
    pub fn collide(axis: Axis, moving: AABB, shapes: &[VoxelShape], mut distance: f64) -> f64 {
        for shape in shapes {
            if distance.abs() < 1.0e-7 {
                return 0.0;
            }
            distance = shape.collide(axis, moving, distance);
        }
        distance
    }

    /// `Shapes.rotate` for the rotations used by block shape tables.
    pub fn rotate(shape: &VoxelShape, rotation: ShapeRotation) -> VoxelShape {
        shape.rotate(rotation)
    }

    pub fn rotate_horizontal(north: &VoxelShape, direction: Direction) -> VoxelShape {
        let rotation = match direction {
            Direction::North => ShapeRotation::Identity,
            Direction::East => ShapeRotation::Y90,
            Direction::South => ShapeRotation::Y180,
            Direction::West => ShapeRotation::Y270,
            _ => ShapeRotation::Identity,
        };
        Self::rotate(north, rotation)
    }

    pub fn rotate_all(north: &VoxelShape, direction: Direction) -> VoxelShape {
        let rotation = match direction {
            Direction::North => ShapeRotation::Identity,
            Direction::East => ShapeRotation::Y90,
            Direction::South => ShapeRotation::Y180,
            Direction::West => ShapeRotation::Y270,
            Direction::Up => ShapeRotation::XUp,
            Direction::Down => ShapeRotation::XDown,
        };
        Self::rotate(north, rotation)
    }

    pub fn is_shape_full_block(shape: &VoxelShape) -> bool {
        shape.is_full_block_geometry()
    }

    /// `Shapes.create(entity.getBoundingBox())` convenience.
    pub fn create(bbox: AABB) -> VoxelShape {
        Self::create_from_aabb(bbox)
    }
}

/// `Shapes.findBits(double, double)`.
fn find_bits(min: f64, max: f64) -> i32 {
    if min >= -1.0e-7 && max <= 1.0000001 {
        for bits in 0..=3 {
            let intervals = (1usize << bits) as f64;
            let sh_min = min * intervals;
            let sh_max = max * intervals;
            let found_min = (sh_min - libm::round(sh_min)).abs() < 1.0e-7 * intervals;
            let found_max = (sh_max - libm::round(sh_max)).abs() < 1.0e-7 * intervals;
            if found_min && found_max {
                return bits;
            }
        }
        -1
    } else {
        -1
    }
}

fn round_cell(value: f64, size: usize) -> i64 {
    libm::round(value * size as f64) as i64
}

fn cube_point_range(size: usize) -> Vec<f64> {
    (0..=size).map(|index| index as f64 / size as f64).collect()
}

fn sorted_unique_coords(values: &mut [f64]) -> Vec<f64> {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let mut result: Vec<f64> = Vec::with_capacity(values.len());
    for &value in values.iter() {
        if result
            .last()
            .is_none_or(|&last| (value - last).abs() >= 1.0e-7)
        {
            result.push(value);
        }
    }
    result
}

fn merge_coords(first: &[f64], second: &[f64]) -> Vec<f64> {
    let mut values = Vec::with_capacity(first.len() + second.len());
    values.extend_from_slice(first);
    values.extend_from_slice(second);
    sorted_unique_coords(&mut values)
}

fn find_index_coords(coords: &[f64], coord: f64) -> i32 {
    let size = coords.len() as i32 - 1;
    let mut from: i32 = 0;
    let mut to: i32 = size + 1;
    while to - from > 0 {
        let half = (to - from) / 2;
        let middle = from + half;
        if coord < coords[middle as usize] {
            to = middle;
        } else {
            from = middle + 1;
        }
    }
    from - 1
}

fn map_intervals(merged: &[f64], source: &[f64]) -> Vec<Option<usize>> {
    let mut result = Vec::with_capacity(merged.len().saturating_sub(1));
    if merged.len() < 2 || source.len() < 2 {
        return result;
    }
    let source_size = source.len() - 1;
    for i in 0..merged.len() - 1 {
        let mid = (merged[i] + merged[i + 1]) * 0.5;
        let index = find_index_coords(source, mid);
        if index >= 0 && (index as usize) < source_size {
            result.push(Some(index as usize));
        } else {
            result.push(None);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_aabb(actual: AABB, expected: AABB) {
        assert!(
            actual == expected
                || (actual.min_x - expected.min_x).abs() < 1.0e-7
                    && (actual.min_y - expected.min_y).abs() < 1.0e-7
                    && (actual.min_z - expected.min_z).abs() < 1.0e-7
                    && (actual.max_x - expected.max_x).abs() < 1.0e-7
                    && (actual.max_y - expected.max_y).abs() < 1.0e-7
                    && (actual.max_z - expected.max_z).abs() < 1.0e-7,
            "actual={actual:?} expected={expected:?}"
        );
    }

    #[test]
    fn primitive_shapes_match_vanilla_bounds() {
        let platform = Shapes::box_z_px(16.0, 0.0, 4.0);
        assert_aabb(platform.bounds(), AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 0.25));
        let head_north = Shapes::or(&platform, &Shapes::box_z_px(4.0, 4.0, 20.0));
        assert_aabb(
            Shapes::rotate_all(&head_north, Direction::North).bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.25),
        );
        assert_aabb(
            Shapes::rotate_all(&head_north, Direction::East).bounds(),
            AABB::new(-0.25, 0.0, 0.0, 1.0, 1.0, 1.0),
        );
        assert_aabb(
            Shapes::rotate_all(&head_north, Direction::South).bounds(),
            AABB::new(0.0, 0.0, -0.25, 1.0, 1.0, 1.0),
        );
        assert_aabb(
            Shapes::rotate_all(&head_north, Direction::West).bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.25, 1.0, 1.0),
        );
        assert_aabb(
            Shapes::rotate_all(&head_north, Direction::Up).bounds(),
            AABB::new(0.0, -0.25, 0.0, 1.0, 1.0, 1.0),
        );
        assert_aabb(
            Shapes::rotate_all(&head_north, Direction::Down).bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.25, 1.0),
        );

        let arm = Shapes::box_z_px_xy_y(2.0, 0.0, 16.0, 0.0, 8.0);
        assert_aabb(
            Shapes::rotate_horizontal(&arm, Direction::North).bounds(),
            AABB::new(0.4375, 0.0, 0.0, 0.5625, 1.0, 0.5),
        );
        assert_aabb(
            Shapes::rotate_horizontal(&arm, Direction::East).bounds(),
            AABB::new(0.5, 0.0, 0.4375, 1.0, 1.0, 0.5625),
        );
        assert_aabb(
            Shapes::rotate_horizontal(&arm, Direction::South).bounds(),
            AABB::new(0.4375, 0.0, 0.5, 0.5625, 1.0, 1.0),
        );
        assert_aabb(
            Shapes::rotate_horizontal(&arm, Direction::West).bounds(),
            AABB::new(0.0, 0.0, 0.4375, 0.5, 1.0, 0.5625),
        );

        let piston_base_north = Shapes::box_z_px(16.0, 4.0, 16.0);
        assert_aabb(
            Shapes::rotate_all(&piston_base_north, Direction::North).bounds(),
            AABB::new(0.0, 0.0, 0.25, 1.0, 1.0, 1.0),
        );
        assert_aabb(
            Shapes::rotate_all(&piston_base_north, Direction::East).bounds(),
            AABB::new(0.0, 0.0, 0.0, 0.75, 1.0, 1.0),
        );
        assert_aabb(
            Shapes::rotate_all(&piston_base_north, Direction::Up).bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 0.75, 1.0),
        );
        assert_aabb(
            Shapes::rotate_all(&piston_base_north, Direction::Down).bounds(),
            AABB::new(0.0, 0.25, 0.0, 1.0, 1.0, 1.0),
        );
    }

    #[test]
    fn collide_matches_vanilla_probe_cases() {
        let block = Shapes::block();
        let pane_post = Shapes::column_px(2.0, 0.0, 16.0);
        let honey = Shapes::column_px(14.0, 0.0, 15.0);

        let left = AABB::new(-1.2, 0.2, 0.2, -0.2, 0.8, 0.8);
        let right_thin = AABB::new(0.9, 0.2, 0.4375, 1.5, 0.8, 0.5625);
        let above = AABB::new(0.0, 1.0, 0.0, 1.0, 2.0, 1.0);

        assert_eq!(block.collide(Axis::X, left, 1.0), 0.2);
        assert_eq!(block.collide(Axis::X, left, 0.5), 0.2);
        assert_eq!(block.collide(Axis::Y, above, -1.0), 0.0);
        assert_eq!(block.collide(Axis::Y, above, -0.5), 0.0);

        assert_eq!(pane_post.collide(Axis::X, left, 1.0), 0.6375);
        assert_eq!(pane_post.collide(Axis::X, right_thin, -1.0), -0.3375);
        assert_eq!(pane_post.collide(Axis::X, right_thin, -0.5), -0.3375);
        assert_eq!(pane_post.collide(Axis::Y, above, -1.0), 0.0);

        assert_eq!(honey.collide(Axis::X, left, 1.0), 0.2625);
        assert_eq!(honey.collide(Axis::X, left, 0.5), 0.2625);
        assert_eq!(honey.collide(Axis::Y, above, -1.0), -0.0625);
    }

    #[test]
    fn collide_matches_vanilla_pane_and_piston_head_probe_cases() {
        let pane = Shapes::or(
            &Shapes::column_px(2.0, 0.0, 16.0),
            &Shapes::box_px(7.0, 0.0, 0.0, 9.0, 16.0, 8.0),
        );
        let head_north = Shapes::or(
            &Shapes::box_z_px(16.0, 0.0, 4.0),
            &Shapes::box_z_px(4.0, 4.0, 20.0),
        );
        let head_east = Shapes::rotate_all(&head_north, Direction::East);
        let m0 = AABB::new(0.2, 0.2, 0.2, 0.8, 0.8, 0.8);
        let m1 = AABB::new(-1.2, 0.2, 0.2, -0.2, 0.8, 0.8);
        let m2 = AABB::new(0.2, 0.2, -1.2, 0.8, 0.8, -0.2);

        assert_eq!(pane.collide(Axis::X, m1, 1.0), 0.6375);
        assert_eq!(pane.collide(Axis::Z, m2, 1.0), 0.2);
        assert_eq!(pane.collide(Axis::Z, m2, 0.5), 0.2);

        assert_eq!(head_east.collide(Axis::X, m0, -1.0), -0.2);
        assert_eq!(head_east.collide(Axis::X, m0, -0.5), -0.2);
        assert_eq!(head_east.collide(Axis::X, m1, 1.0), 0.2);
        assert_eq!(head_east.collide(Axis::X, m1, 0.5), 0.2);
        assert_eq!(head_east.collide(Axis::Z, m2, 1.0), 0.2);
        assert_eq!(head_east.collide(Axis::Z, m2, 0.5), 0.2);
    }

    #[test]
    fn shape_union_and_intersection_follow_vanilla_grid() {
        let a = Shapes::or(
            &Shapes::column_px(2.0, 0.0, 16.0),
            &Shapes::box_px(7.0, 0.0, 0.0, 9.0, 16.0, 8.0),
        );
        assert!(!a.is_empty());
        assert_eq!(a.bounds(), AABB::new(0.4375, 0.0, 0.0, 0.5625, 1.0, 0.5625));
        let entity = Shapes::create_from_aabb(AABB::new(0.4, 0.2, 0.4, 0.6, 0.8, 0.6));
        assert!(Shapes::join_is_not_empty(&a, &entity, BooleanOp::And));
        let miss = Shapes::create_from_aabb(AABB::new(0.6, 0.2, 0.4, 0.9, 0.8, 0.6));
        assert!(!Shapes::join_is_not_empty(&a, &miss, BooleanOp::And));
    }
}
