//! First-person player: camera look, Minecraft-like movement with simple AABB
//! collision, creative flight, and DDA block raycasting.

use oxglt_core::cluster::Cluster;
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::{
    blocks::{SECTIONS, WORLD_HEIGHT, is_opaque_cube},
    render::math::{Camera, Vec3, nearest_direction},
};

pub const EYE_HEIGHT: f32 = 1.62;
pub const PLAYER_HALF_WIDTH: f32 = 0.3;
pub const PLAYER_HEIGHT: f32 = 1.8;
pub const REACH_DISTANCE: f32 = 5.5;

const GRAVITY: f32 = 32.0;
const JUMP_VELOCITY: f32 = 9.0;
const WALK_SPEED: f32 = 4.317;
const SPRINT_SPEED: f32 = 5.612;
const SNEAK_SPEED: f32 = 1.31;
const FLY_SPEED: f32 = 10.92;
const FLY_SPRINT_SPEED: f32 = 21.78;
const FLY_VERTICAL_SPEED: f32 = 8.0;
const TERMINAL_VELOCITY: f32 = 60.0;
const DEFAULT_FOV_Y: f32 = 70.0_f32.to_radians();

#[derive(Debug, Clone)]
pub struct Player {
    /// Feet center position.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Radians, 0 looks north (-Z), positive turns east (+X).
    pub yaw: f32,
    /// Radians, positive looks up.
    pub pitch: f32,
    pub on_ground: bool,
    pub flying: bool,
    pub sprinting: bool,
    spawn: Vec3,
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Player {
    pub fn new() -> Self {
        let spawn = Vec3::new(0.5, 1.0, 0.5);
        Self {
            pos: spawn,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: -0.35,
            on_ground: true,
            flying: false,
            sprinting: false,
            spawn,
        }
    }

    pub fn respawn(&mut self) {
        self.pos = self.spawn;
        self.vel = Vec3::ZERO;
        self.on_ground = true;
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, EYE_HEIGHT, 0.0)
    }

    pub fn camera(&self) -> Camera {
        Camera {
            pos: self.eye(),
            yaw: self.yaw,
            pitch: self.pitch,
            fov_y: DEFAULT_FOV_Y,
        }
    }

    pub fn look_dir(&self) -> Vec3 {
        self.camera().forward()
    }

    pub fn add_look(&mut self, dx: f32, dy: f32, sensitivity: f32) {
        self.yaw += dx * sensitivity;
        self.pitch =
            (self.pitch - dy * sensitivity).clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
        if self.yaw > std::f32::consts::PI {
            self.yaw -= std::f32::consts::TAU;
        } else if self.yaw < -std::f32::consts::PI {
            self.yaw += std::f32::consts::TAU;
        }
    }

    /// Advances player physics by `dt` seconds.
    pub fn update(&mut self, dt: f32, input: &MoveInput, cluster: &Cluster<'static, SECTIONS>) {
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return;
        }
        let steps = (dt / 0.012).ceil().clamp(1.0, 12.0) as u32;
        let step_dt = dt / steps as f32;
        let (sy, cy) = self.yaw.sin_cos();
        let forward = Vec3::new(sy, 0.0, -cy);
        let right = Vec3::new(cy, 0.0, sy);
        let mut wish = forward * input.forward + right * input.strafe;
        let wish_len = wish.length();
        if wish_len > 1.0 {
            wish = wish * (1.0 / wish_len);
        }
        self.sprinting = input.sprint && input.forward > 0.0;

        for _ in 0..steps {
            let speed = if self.flying {
                if self.sprinting {
                    FLY_SPRINT_SPEED
                } else {
                    FLY_SPEED
                }
            } else if input.sneak {
                SNEAK_SPEED
            } else if self.sprinting {
                SPRINT_SPEED
            } else {
                WALK_SPEED
            };
            let target_vel = wish * speed;
            let accel = if self.on_ground || self.flying {
                18.0
            } else {
                5.0
            };
            let blend = (accel * step_dt).min(1.0);
            self.vel.x += (target_vel.x - self.vel.x) * blend;
            self.vel.z += (target_vel.z - self.vel.z) * blend;

            if self.flying {
                let vertical =
                    if input.jump { 1.0 } else { 0.0 } - if input.sneak { 1.0 } else { 0.0 };
                let target_y = vertical * FLY_VERTICAL_SPEED;
                self.vel.y += (target_y - self.vel.y) * blend;
                self.on_ground = false;
            } else {
                if input.jump && self.on_ground {
                    self.vel.y = JUMP_VELOCITY;
                    self.on_ground = false;
                }
                self.vel.y = (self.vel.y - GRAVITY * step_dt).max(-TERMINAL_VELOCITY);
            }

            let dx = self.vel.x * step_dt;
            let dy = self.vel.y * step_dt;
            let dz = self.vel.z * step_dt;
            self.move_x(cluster, dx);
            self.move_z(cluster, dz);
            self.move_y(cluster, dy);
        }

        if self.pos.y < -40.0 {
            self.respawn();
        }
    }

    fn move_x(&mut self, cluster: &Cluster<'static, SECTIONS>, dx: f32) {
        if dx == 0.0 {
            return;
        }
        let old_x = self.pos.x;
        self.pos.x += dx;
        let Some((min_limit, max_limit)) = collision_limits(cluster, self.pos, 0) else {
            return;
        };
        self.pos.x = if dx > 0.0 {
            old_x.min(min_limit)
        } else {
            old_x.max(max_limit)
        };
        if (self.pos.x - old_x).abs() < dx.abs() {
            self.vel.x = 0.0;
        }
    }

    fn move_z(&mut self, cluster: &Cluster<'static, SECTIONS>, dz: f32) {
        if dz == 0.0 {
            return;
        }
        let old_z = self.pos.z;
        self.pos.z += dz;
        let Some((min_limit, max_limit)) = collision_limits(cluster, self.pos, 2) else {
            return;
        };
        self.pos.z = if dz > 0.0 {
            old_z.min(min_limit)
        } else {
            old_z.max(max_limit)
        };
        if (self.pos.z - old_z).abs() < dz.abs() {
            self.vel.z = 0.0;
        }
    }

    fn move_y(&mut self, cluster: &Cluster<'static, SECTIONS>, dy: f32) {
        if dy == 0.0 {
            return;
        }
        let old_y = self.pos.y;
        self.pos.y += dy;
        if let Some((min_limit, max_limit)) = collision_limits(cluster, self.pos, 1) {
            if dy > 0.0 {
                self.pos.y = old_y.min(min_limit);
            } else {
                self.pos.y = old_y.max(max_limit);
                self.on_ground = true;
            }
            if (self.pos.y - old_y).abs() < dy.abs() {
                self.vel.y = 0.0;
            }
        } else if dy < 0.0 {
            self.on_ground = false;
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MoveInput {
    pub forward: f32,
    pub strafe: f32,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
}

/// Returns the `(min_side, max_side)` coordinate limits along `axis`
/// (0=x, 1=y, 2=z) when the player's AABB at `pos` intersects any collidable
/// block, or `None` if clear.
fn collision_limits(
    cluster: &Cluster<'static, SECTIONS>,
    pos: Vec3,
    axis: usize,
) -> Option<(f32, f32)> {
    let min_x = (pos.x - PLAYER_HALF_WIDTH).floor() as i32;
    let max_x = (pos.x + PLAYER_HALF_WIDTH).floor() as i32;
    let min_y = pos.y.floor() as i32;
    let max_y = (pos.y + PLAYER_HEIGHT).floor() as i32;
    let min_z = (pos.z - PLAYER_HALF_WIDTH).floor() as i32;
    let max_z = (pos.z + PLAYER_HALF_WIDTH).floor() as i32;
    let eps = 1e-4;
    let mut found = false;
    let mut min_limit = f32::INFINITY;
    let mut max_limit = f32::NEG_INFINITY;
    for y in min_y..=max_y {
        for z in min_z..=max_z {
            for x in min_x..=max_x {
                let block = BlockPos::new(x, y, z);
                if block.y() < 0 || block.y() >= WORLD_HEIGHT {
                    continue;
                }
                let state = cluster.get_block_state(block).unwrap_or(BlockState::AIR);
                if !is_opaque_cube(state) {
                    continue;
                }
                let bx = x as f32;
                let by = y as f32;
                let bz = z as f32;
                let overlaps = bx + 1.0 > pos.x - PLAYER_HALF_WIDTH + eps
                    && bx < pos.x + PLAYER_HALF_WIDTH - eps
                    && by + 1.0 > pos.y + eps
                    && by < pos.y + PLAYER_HEIGHT - eps
                    && bz + 1.0 > pos.z - PLAYER_HALF_WIDTH + eps
                    && bz < pos.z + PLAYER_HALF_WIDTH - eps;
                if !overlaps {
                    continue;
                }
                found = true;
                match axis {
                    0 => {
                        min_limit = min_limit.min(bx - PLAYER_HALF_WIDTH);
                        max_limit = max_limit.max(bx + 1.0 + PLAYER_HALF_WIDTH);
                    }
                    1 => {
                        min_limit = min_limit.min(by - PLAYER_HEIGHT);
                        max_limit = max_limit.max(by + 1.0);
                    }
                    _ => {
                        min_limit = min_limit.min(bz - PLAYER_HALF_WIDTH);
                        max_limit = max_limit.max(bz + 1.0 + PLAYER_HALF_WIDTH);
                    }
                }
            }
        }
    }
    if found {
        Some((min_limit, max_limit))
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    pub pos: BlockPos,
    /// Face normal pointing out of the hit block toward the ray origin.
    pub face: Direction,
    pub distance: f32,
}

/// Voxel traversal (Amanatides & Woo) returning the first non-air block.
pub fn raycast(
    cluster: &Cluster<'static, SECTIONS>,
    origin: Vec3,
    direction: Vec3,
    max_distance: f32,
) -> Option<RayHit> {
    let dir = direction.normalized();
    if dir.length() < 0.5 || max_distance <= 0.0 {
        return None;
    }
    let mut block = BlockPos::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );
    let start_state = cluster.get_block_state(block).unwrap_or(BlockState::AIR);
    if start_state != BlockState::AIR {
        return Some(RayHit {
            pos: block,
            face: nearest_direction(-dir),
            distance: 0.0,
        });
    }

    let step_x = if dir.x > 1e-7 {
        1
    } else if dir.x < -1e-7 {
        -1
    } else {
        0
    };
    let step_y = if dir.y > 1e-7 {
        1
    } else if dir.y < -1e-7 {
        -1
    } else {
        0
    };
    let step_z = if dir.z > 1e-7 {
        1
    } else if dir.z < -1e-7 {
        -1
    } else {
        0
    };

    let t_delta_x = if step_x != 0 {
        (1.0 / dir.x).abs()
    } else {
        f32::INFINITY
    };
    let t_delta_y = if step_y != 0 {
        (1.0 / dir.y).abs()
    } else {
        f32::INFINITY
    };
    let t_delta_z = if step_z != 0 {
        (1.0 / dir.z).abs()
    } else {
        f32::INFINITY
    };

    let mut t_max_x = if step_x > 0 {
        ((block.x() + 1) as f32 - origin.x) / dir.x
    } else if step_x < 0 {
        (block.x() as f32 - origin.x) / dir.x
    } else {
        f32::INFINITY
    };
    let mut t_max_y = if step_y > 0 {
        ((block.y() + 1) as f32 - origin.y) / dir.y
    } else if step_y < 0 {
        (block.y() as f32 - origin.y) / dir.y
    } else {
        f32::INFINITY
    };
    let mut t_max_z = if step_z > 0 {
        ((block.z() + 1) as f32 - origin.z) / dir.z
    } else if step_z < 0 {
        (block.z() as f32 - origin.z) / dir.z
    } else {
        f32::INFINITY
    };

    for _ in 0..512 {
        let (face, distance) = if t_max_x <= t_max_y && t_max_x <= t_max_z {
            let distance = t_max_x;
            if distance > max_distance {
                break;
            }
            block = BlockPos::new(block.x() + step_x, block.y(), block.z());
            t_max_x += t_delta_x;
            let face = if step_x > 0 {
                Direction::West
            } else {
                Direction::East
            };
            (face, distance)
        } else if t_max_y <= t_max_z {
            let distance = t_max_y;
            if distance > max_distance {
                break;
            }
            block = BlockPos::new(block.x(), block.y() + step_y, block.z());
            t_max_y += t_delta_y;
            let face = if step_y > 0 {
                Direction::Down
            } else {
                Direction::Up
            };
            (face, distance)
        } else {
            let distance = t_max_z;
            if distance > max_distance {
                break;
            }
            block = BlockPos::new(block.x(), block.y(), block.z() + step_z);
            t_max_z += t_delta_z;
            let face = if step_z > 0 {
                Direction::North
            } else {
                Direction::South
            };
            (face, distance)
        };
        if block.y() < 0 || block.y() >= WORLD_HEIGHT {
            continue;
        }
        let state = cluster.get_block_state(block).unwrap_or(BlockState::AIR);
        if state != BlockState::AIR {
            return Some(RayHit {
                pos: block,
                face,
                distance,
            });
        }
    }
    None
}

/// Direction a player faces when placing a repeater/comparator (FACING is the
/// opposite of the player's horizontal look direction, like vanilla).
pub fn component_facing(yaw: f32) -> Direction {
    crate::render::math::horizontal_facing(yaw).opposite()
}

#[cfg(test)]
mod tests;
