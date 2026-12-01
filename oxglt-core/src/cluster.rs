use alloc::collections::BTreeMap;
use oxglt_util::{blockstate::BlockState, pos::ChunkPos};

use crate::{chunk::Chunk, palette::Palette, scheduler::TickScheduler};

pub struct Cluster<'block> {
    palette: Palette<'block>,
    chunks: BTreeMap<ChunkPos, Chunk>,
    block_ticks: TickScheduler<BlockState>,
    // TODO:
    // fluid_ticks: TickScheduler<..>,
    // block_entities: ..
}

impl<'block> Cluster<'block> {
    pub fn tick(&mut self) {
        let schedules = self.block_ticks.tick();
        for (pos, block_state) in schedules {
            todo!()
        }

        todo!()
    }
}
