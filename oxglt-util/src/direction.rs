/// The six cardinal directions, declared in the same order as Minecraft's
/// `Direction` enum (`DOWN, UP, NORTH, SOUTH, WEST, EAST`). Iteration order
/// matters: neighbor updates and signal queries walk `Direction.values()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

/// `Direction.Axis`, ordered `X, Y, Z` like vanilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Direction {
    /// `Direction.values()`.
    pub const ALL: [Direction; 6] = [
        Direction::Down,
        Direction::Up,
        Direction::North,
        Direction::South,
        Direction::West,
        Direction::East,
    ];

    /// `Direction#get3DDataValue`: the index in `Direction.values()` order.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// `Direction#from3DDataValue`: `BY_3D_DATA[Math.abs(id % 6)]`.
    pub const fn from_3d_data_value(id: i32) -> Direction {
        match (id % 6).abs() {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            _ => Direction::East,
        }
    }

    /// `Direction.Plane.HORIZONTAL` (`NORTH, SOUTH, WEST, EAST`).
    pub const HORIZONTAL: [Direction; 4] = [
        Direction::North,
        Direction::South,
        Direction::West,
        Direction::East,
    ];

    /// `Direction.Plane.VERTICAL` (`DOWN, UP`).
    pub const VERTICAL: [Direction; 2] = [Direction::Down, Direction::Up];

    /// The unit vector `(stepX, stepY, stepZ)` of this direction.
    pub const fn normal(self) -> (i32, i32, i32) {
        match self {
            Direction::Down => (0, -1, 0),
            Direction::Up => (0, 1, 0),
            Direction::North => (0, 0, -1),
            Direction::South => (0, 0, 1),
            Direction::West => (-1, 0, 0),
            Direction::East => (1, 0, 0),
        }
    }

    pub const fn opposite(self) -> Direction {
        match self {
            Direction::Down => Direction::Up,
            Direction::Up => Direction::Down,
            Direction::North => Direction::South,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
            Direction::East => Direction::West,
        }
    }

    pub const fn axis(self) -> Axis {
        match self {
            Direction::Down | Direction::Up => Axis::Y,
            Direction::North | Direction::South => Axis::Z,
            Direction::West | Direction::East => Axis::X,
        }
    }

    pub const fn is_horizontal(self) -> bool {
        matches!(
            self,
            Direction::North | Direction::South | Direction::West | Direction::East
        )
    }

    pub const fn is_vertical(self) -> bool {
        matches!(self, Direction::Down | Direction::Up)
    }
}
