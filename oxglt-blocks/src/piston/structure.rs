//! `PistonStructureResolver`: computes the blocks a piston push or pull moves
//! (`toPush`) and breaks (`toDestroy`), including sticky slime/honey chains.

use alloc::vec::Vec;
use oxglt_core::{block::PushReaction, cluster::Cluster};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use super::{can_stick_to_each_other, is_pushable, is_sticky_block, push_reaction};

/// `PistonStructureResolver.MAX_PUSH_DEPTH`.
pub const MAX_PUSH_DEPTH: usize = 12;

pub struct PistonStructureResolver {
    piston_pos: BlockPos,
    extending: bool,
    start_pos: BlockPos,
    push_direction: Direction,
    piston_direction: Direction,
    to_push: Vec<BlockPos>,
    to_destroy: Vec<BlockPos>,
}

impl PistonStructureResolver {
    pub fn new(piston_pos: BlockPos, direction: Direction, extending: bool) -> Self {
        let (push_direction, start_pos) = if extending {
            (direction, piston_pos.relative(direction))
        } else {
            (
                direction.opposite(),
                piston_pos.relative(direction).relative(direction),
            )
        };
        Self {
            piston_pos,
            extending,
            start_pos,
            push_direction,
            piston_direction: direction,
            to_push: Vec::new(),
            to_destroy: Vec::new(),
        }
    }

    /// `PistonStructureResolver#resolve`.
    pub fn resolve<const N: usize>(&mut self, cluster: &Cluster<'_, N>) -> bool {
        self.to_push.clear();
        self.to_destroy.clear();
        let next_state = self.state(cluster, self.start_pos);
        if !is_pushable(
            cluster,
            next_state,
            self.start_pos,
            self.push_direction,
            false,
            self.piston_direction,
        ) {
            if self.extending && push_reaction(cluster, next_state) == PushReaction::Destroy {
                self.to_destroy.push(self.start_pos);
                return true;
            }
            return false;
        }

        if !self.add_block_line(cluster, self.start_pos, self.push_direction) {
            return false;
        }

        let mut i = 0;
        while i < self.to_push.len() {
            let pos = self.to_push[i];
            if is_sticky_block(self.state(cluster, pos)) && !self.add_branching_blocks(cluster, pos)
            {
                return false;
            }
            i += 1;
        }

        true
    }

    /// `PistonStructureResolver#addBlockLine`.
    fn add_block_line<const N: usize>(
        &mut self,
        cluster: &Cluster<'_, N>,
        start: BlockPos,
        direction: Direction,
    ) -> bool {
        let mut next_state = self.state(cluster, start);
        if next_state == BlockState::AIR {
            return true;
        }
        if !is_pushable(
            cluster,
            next_state,
            start,
            self.push_direction,
            false,
            direction,
        ) {
            return true;
        }
        if start == self.piston_pos {
            return true;
        }
        if self.to_push.contains(&start) {
            return true;
        }

        let mut block_count = 1;
        if block_count + self.to_push.len() > MAX_PUSH_DEPTH {
            return false;
        }

        // Collect the sticky chain trailing behind `start`.
        while is_sticky_block(next_state) {
            let (dx, dy, dz) = self.push_direction.opposite().normal();
            let pos = start.offset(
                dx * block_count as i32,
                dy * block_count as i32,
                dz * block_count as i32,
            );
            let previous_state = next_state;
            next_state = self.state(cluster, pos);
            if next_state == BlockState::AIR
                || !can_stick_to_each_other(previous_state, next_state)
                || !is_pushable(
                    cluster,
                    next_state,
                    pos,
                    self.push_direction,
                    false,
                    self.push_direction.opposite(),
                )
                || pos == self.piston_pos
            {
                break;
            }

            block_count += 1;
            if block_count + self.to_push.len() > MAX_PUSH_DEPTH {
                return false;
            }
        }

        let mut blocks_added = 0;
        for i in (0..block_count).rev() {
            let (dx, dy, dz) = self.push_direction.opposite().normal();
            self.to_push
                .push(start.offset(dx * i as i32, dy * i as i32, dz * i as i32));
            blocks_added += 1;
        }

        let mut i = 1;
        loop {
            let (dx, dy, dz) = self.push_direction.normal();
            let pos = start.offset(dx * i, dy * i, dz * i);
            if let Some(collision_pos) = self.to_push.iter().position(|&p| p == pos) {
                self.reorder_list_at_collision(blocks_added, collision_pos);

                for j in 0..=collision_pos + blocks_added {
                    let block_pos = self.to_push[j];
                    if is_sticky_block(self.state(cluster, block_pos))
                        && !self.add_branching_blocks(cluster, block_pos)
                    {
                        return false;
                    }
                }

                return true;
            }

            next_state = self.state(cluster, pos);
            if next_state == BlockState::AIR {
                return true;
            }

            if !is_pushable(
                cluster,
                next_state,
                pos,
                self.push_direction,
                true,
                self.push_direction,
            ) || pos == self.piston_pos
            {
                return false;
            }

            if push_reaction(cluster, next_state) == PushReaction::Destroy {
                self.to_destroy.push(pos);
                return true;
            }

            if self.to_push.len() >= MAX_PUSH_DEPTH {
                return false;
            }

            self.to_push.push(pos);
            blocks_added += 1;
            i += 1;
        }
    }

    /// `PistonStructureResolver#reorderListAtCollision`.
    fn reorder_list_at_collision(&mut self, blocks_added: usize, collision_pos: usize) {
        let len = self.to_push.len();
        let mut reordered = Vec::with_capacity(len);
        reordered.extend_from_slice(&self.to_push[..collision_pos]);
        reordered.extend_from_slice(&self.to_push[len - blocks_added..]);
        reordered.extend_from_slice(&self.to_push[collision_pos..len - blocks_added]);
        self.to_push = reordered;
    }

    /// `PistonStructureResolver#addBranchingBlocks`.
    fn add_branching_blocks<const N: usize>(
        &mut self,
        cluster: &Cluster<'_, N>,
        from_pos: BlockPos,
    ) -> bool {
        let from_state = self.state(cluster, from_pos);
        for direction in Direction::ALL {
            if direction.axis() != self.push_direction.axis() {
                let neighbour_pos = from_pos.relative(direction);
                let neighbour_state = self.state(cluster, neighbour_pos);
                if can_stick_to_each_other(neighbour_state, from_state)
                    && !self.add_block_line(cluster, neighbour_pos, direction)
                {
                    return false;
                }
            }
        }
        true
    }

    fn state<const N: usize>(&self, cluster: &Cluster<'_, N>, pos: BlockPos) -> BlockState {
        cluster.get_block_state(pos).unwrap_or(BlockState::AIR)
    }

    /// `PistonStructureResolver#getPushDirection`.
    pub fn push_direction(&self) -> Direction {
        self.push_direction
    }

    /// `PistonStructureResolver#getToPush`.
    pub fn to_push(&self) -> &[BlockPos] {
        &self.to_push
    }

    /// `PistonStructureResolver#getToDestroy`.
    pub fn to_destroy(&self) -> &[BlockPos] {
        &self.to_destroy
    }
}
