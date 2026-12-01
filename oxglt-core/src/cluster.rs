use alloc::collections::BTreeMap;
use oxglt_util::{
    blockstate::BlockState,
    pos::{BlockPos, ChunkPos},
};

use crate::{
    block::OnScheduledTickArgs,
    chunk::Chunk,
    palette::Palette,
    scheduler::{TickPriority, TickScheduler},
};

/// `ServerLevel#tick` passes 65536 as the per-tick limit to both
/// `LevelTicks#tick` calls.
const MAX_SCHEDULED_TICKS_PER_TICK: usize = 65_536;

pub struct Cluster<'block, const N: usize> {
    palette: Palette<'block, N>,
    chunks: BTreeMap<ChunkPos, Chunk<N>>,
    block_ticks: TickScheduler<BlockState>,
    // TODO:
    // fluid_ticks: TickScheduler<..>,
    // block_entities: ..
}

impl<'block, const N: usize> Cluster<'block, N> {
    pub fn new(palette: Palette<'block, N>) -> Self {
        Self {
            palette,
            chunks: BTreeMap::new(),
            block_ticks: TickScheduler::new(),
        }
    }

    pub fn palette(&self) -> &Palette<'block, N> {
        &self.palette
    }

    pub fn palette_mut(&mut self) -> &mut Palette<'block, N> {
        &mut self.palette
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk<N>> {
        self.chunks.get(&pos)
    }

    pub fn chunk_mut(&mut self, pos: ChunkPos) -> Option<&mut Chunk<N>> {
        self.chunks.get_mut(&pos)
    }

    pub fn get_or_create_chunk(&mut self, pos: ChunkPos) -> &mut Chunk<N> {
        self.chunks.entry(pos).or_default()
    }

    pub fn insert_chunk(&mut self, pos: ChunkPos, chunk: Chunk<N>) -> Option<Chunk<N>> {
        self.chunks.insert(pos, chunk)
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk<N>> {
        self.chunks.remove(&pos)
    }

    pub fn get_block_state(&self, pos: BlockPos) -> Option<BlockState> {
        self.chunks.get(&pos.chunk_pos())?.get_block_state(pos)
    }

    /// Sets the block state and returns the previous state, or `None` when
    /// `pos.y()` is outside the chunk's vertical range. The containing chunk
    /// is created on demand, like `Level#setBlock` loading its chunk.
    pub fn set_block_state(&mut self, pos: BlockPos, state: BlockState) -> Option<BlockState> {
        Chunk::<N>::section_index(pos.y())?;

        self.get_or_create_chunk(pos.chunk_pos())
            .set_block_state(pos, state)
    }

    pub fn schedule_block_tick(
        &mut self,
        pos: BlockPos,
        block_state: BlockState,
        ticks_after: usize,
        priority: TickPriority,
    ) {
        self.block_ticks
            .schedule(ticks_after, priority, pos, block_state);
    }

    pub fn schedule_block_tick_normal(
        &mut self,
        pos: BlockPos,
        block_state: BlockState,
        ticks_after: usize,
    ) {
        self.schedule_block_tick(pos, block_state, ticks_after, TickPriority::Normal);
    }

    pub fn tick(&mut self) {
        // `ServerLevel#tick` handles pending ticks before ticking the chunk
        // source, block events, entities and block entities.
        let schedules = self.block_ticks.tick_limited(MAX_SCHEDULED_TICKS_PER_TICK);
        for (pos, scheduled_state) in schedules {
            self.tick_block(pos, scheduled_state);
        }

        // Fluid ticks run directly after block ticks in Minecraft:
        //
        //     this.blockTicks.tick(tick, 65536, this::tickBlock);
        //     this.fluidTicks.tick(tick, 65536, this::tickFluid);
        //
        // There is no fluid state/registry in this crate yet, so there is
        // nothing to dispatch here.
        //
        // Block entities are ticked later in `ServerLevel#tick`, after the
        // chunk source and entities. `block_entities` does not exist yet.
    }

    fn tick_block(&self, pos: BlockPos, scheduled_state: BlockState) {
        // `ServerLevel#tickBlock` re-reads the current state and only calls
        // the block if it is still the scheduled block type. This also drops
        // stale ticks whose chunk has been unloaded.
        let Some(current_state) = self.get_block_state(pos) else {
            return;
        };
        let Some(block) = self.palette.get(current_state) else {
            return;
        };

        let same_block_type = match self.palette.get(scheduled_state) {
            // Compare the trait-object metadata/data pointers to approximate
            // `BlockState#is(Block)`: different states of the same block
            // implementation must still tick.
            Some(scheduled_block) => core::ptr::eq(scheduled_block, block),
            None => scheduled_state == current_state,
        };
        if !same_block_type {
            return;
        }

        block.on_scheduled_tick(OnScheduledTickArgs {
            cluster: self,
            block: &current_state,
            position: &pos,
        });
    }
}

impl<'block, const N: usize> Default for Cluster<'block, N> {
    fn default() -> Self {
        Self::new(Palette::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;
    use core::sync::atomic::{AtomicUsize, Ordering};

    static BLOCK_A_CALLS: AtomicUsize = AtomicUsize::new(0);
    static BLOCK_B_CALLS: AtomicUsize = AtomicUsize::new(0);

    struct BlockA;
    struct BlockB;

    impl<const N: usize> Block<N> for BlockA {
        fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, N>) {
            assert_eq!(args.block.raw(), 1);
            BLOCK_A_CALLS.fetch_add(1, Ordering::Relaxed);
        }
    }

    impl<const N: usize> Block<N> for BlockB {
        fn on_scheduled_tick(&self, _args: OnScheduledTickArgs<'_, N>) {
            BLOCK_B_CALLS.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn dispatches_due_block_ticks_and_drops_stale_ones() {
        BLOCK_A_CALLS.store(0, Ordering::Relaxed);
        BLOCK_B_CALLS.store(0, Ordering::Relaxed);

        let mut palette = Palette::new();
        palette.register(BlockState::new(1), &BlockA);
        palette.register(BlockState::new(2), &BlockB);
        let mut cluster = Cluster::<24>::new(palette);

        let pos = BlockPos::new(0, 0, 0);
        cluster.set_block_state(pos, BlockState::new(1)).unwrap();
        cluster.schedule_block_tick_normal(pos, BlockState::new(1), 1);
        // Scheduling the same block state at the same position is a no-op.
        cluster.schedule_block_tick_normal(pos, BlockState::new(1), 1);

        cluster.tick();
        assert_eq!(BLOCK_A_CALLS.load(Ordering::Relaxed), 1);
        cluster.tick();
        assert_eq!(BLOCK_A_CALLS.load(Ordering::Relaxed), 1);

        // The block changed before its scheduled tick, so Minecraft's
        // `state.is(type)` check rejects it.
        let stale_pos = BlockPos::new(1, 0, 0);
        cluster
            .set_block_state(stale_pos, BlockState::new(1))
            .unwrap();
        cluster.schedule_block_tick_normal(stale_pos, BlockState::new(1), 1);
        cluster
            .set_block_state(stale_pos, BlockState::new(2))
            .unwrap();

        cluster.tick();
        assert_eq!(BLOCK_A_CALLS.load(Ordering::Relaxed), 1);
        assert_eq!(BLOCK_B_CALLS.load(Ordering::Relaxed), 0);
    }
}
