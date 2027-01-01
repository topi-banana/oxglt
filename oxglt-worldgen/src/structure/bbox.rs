//! Inclusive integer bounding boxes used by structure pieces.

use crate::feature::region::Pos;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BBox {
    pub(crate) min_x: i32,
    pub(crate) min_y: i32,
    pub(crate) min_z: i32,
    pub(crate) max_x: i32,
    pub(crate) max_y: i32,
    pub(crate) max_z: i32,
}

#[allow(dead_code)]
impl BBox {
    pub(crate) const fn new(
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> Self {
        Self {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
        }
    }

    pub(crate) fn from_corners(a: Pos, b: Pos) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            a.z.min(b.z),
            a.x.max(b.x),
            a.y.max(b.y),
            a.z.max(b.z),
        )
    }

    pub(crate) fn moved(self, dx: i32, dy: i32, dz: i32) -> Self {
        Self::new(
            self.min_x + dx,
            self.min_y + dy,
            self.min_z + dz,
            self.max_x + dx,
            self.max_y + dy,
            self.max_z + dz,
        )
    }

    pub(crate) fn inflated_by(self, amount: i32) -> Self {
        self.inflated_by_xyz(amount, amount, amount)
    }

    fn inflated_by_xyz(self, x: i32, y: i32, z: i32) -> Self {
        Self::new(
            self.min_x - x,
            self.min_y - y,
            self.min_z - z,
            self.max_x + x,
            self.max_y + y,
            self.max_z + z,
        )
    }

    pub(crate) fn is_inside(&self, x: i32, y: i32, z: i32) -> bool {
        x >= self.min_x
            && x <= self.max_x
            && z >= self.min_z
            && z <= self.max_z
            && y >= self.min_y
            && y <= self.max_y
    }

    pub(crate) fn is_inside_pos(&self, p: Pos) -> bool {
        self.is_inside(p.x, p.y, p.z)
    }

    pub(crate) fn intersects(&self, other: &BBox) -> bool {
        self.max_x >= other.min_x
            && self.min_x <= other.max_x
            && self.max_z >= other.min_z
            && self.min_z <= other.max_z
            && self.max_y >= other.min_y
            && self.min_y <= other.max_y
    }

    pub(crate) fn intersects_xz(&self, min_x: i32, min_z: i32, max_x: i32, max_z: i32) -> bool {
        self.max_x >= min_x && self.min_x <= max_x && self.max_z >= min_z && self.min_z <= max_z
    }

    pub(crate) fn encapsulate(&mut self, other: &BBox) {
        self.min_x = self.min_x.min(other.min_x);
        self.min_y = self.min_y.min(other.min_y);
        self.min_z = self.min_z.min(other.min_z);
        self.max_x = self.max_x.max(other.max_x);
        self.max_y = self.max_y.max(other.max_y);
        self.max_z = self.max_z.max(other.max_z);
    }

    pub(crate) fn encapsulate_pos(&mut self, p: Pos) {
        self.min_x = self.min_x.min(p.x);
        self.min_y = self.min_y.min(p.y);
        self.min_z = self.min_z.min(p.z);
        self.max_x = self.max_x.max(p.x);
        self.max_y = self.max_y.max(p.y);
        self.max_z = self.max_z.max(p.z);
    }

    pub(crate) fn encapsulating(a: BBox, b: BBox) -> BBox {
        let mut r = a;
        r.encapsulate(&b);
        r
    }

    pub(crate) fn y_span(&self) -> i32 {
        self.max_y - self.min_y + 1
    }

    pub(crate) fn x_span(&self) -> i32 {
        self.max_x - self.min_x + 1
    }

    pub(crate) fn z_span(&self) -> i32 {
        self.max_z - self.min_z + 1
    }

    pub(crate) fn center(&self) -> Pos {
        Pos::new(
            self.min_x + (self.max_x - self.min_x + 1) / 2,
            self.min_y + (self.max_y - self.min_y + 1) / 2,
            self.min_z + (self.max_z - self.min_z + 1) / 2,
        )
    }

    /// `StructurePiece.isCloseToChunk`.
    pub(crate) fn is_close_to_chunk(&self, cx: i32, cz: i32, distance: i32) -> bool {
        let x = cx * 16;
        let z = cz * 16;
        self.intersects_xz(
            x - distance,
            z - distance,
            x + 15 + distance,
            z + 15 + distance,
        )
    }
    /// `BoundingBox.orientBox`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn orient_box(
        foot_x: i32,
        foot_y: i32,
        foot_z: i32,
        off_x: i32,
        off_y: i32,
        off_z: i32,
        width: i32,
        height: i32,
        depth: i32,
        direction: crate::math::Direction,
    ) -> Self {
        use crate::math::Direction;
        match direction {
            Direction::North => Self::new(
                foot_x + off_x,
                foot_y + off_y,
                foot_z - depth + 1 + off_z,
                foot_x + width - 1 + off_x,
                foot_y + height - 1 + off_y,
                foot_z + off_z,
            ),
            Direction::West => Self::new(
                foot_x - depth + 1 + off_z,
                foot_y + off_y,
                foot_z + off_x,
                foot_x + off_z,
                foot_y + height - 1 + off_y,
                foot_z + width - 1 + off_x,
            ),
            Direction::East => Self::new(
                foot_x + off_z,
                foot_y + off_y,
                foot_z + off_x,
                foot_x + depth - 1 + off_z,
                foot_y + height - 1 + off_y,
                foot_z + width - 1 + off_x,
            ),
            _ => Self::new(
                foot_x + off_x,
                foot_y + off_y,
                foot_z + off_z,
                foot_x + width - 1 + off_x,
                foot_y + height - 1 + off_y,
                foot_z + depth - 1 + off_z,
            ),
        }
    }
}
