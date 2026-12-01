use alloc::{collections::BTreeMap, vec::Vec};
use core::sync::atomic::{AtomicBool, Ordering};
use oxglt_util::{
    blockstate::BlockState,
    direction::Direction,
    pos::{BlockPos, ChunkPos},
};

use crate::{
    block::{
        ConductorArgs, FaceSturdyArgs, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs,
        OnScheduledTickArgs, SignalArgs,
    },
    chunk::Chunk,
    palette::Palette,
    scheduler::{TickPriority, TickScheduler},
};

/// `ServerLevel#tick` passes 65536 as the per-tick limit to both
/// `LevelTicks#tick` calls.
const MAX_SCHEDULED_TICKS_PER_TICK: usize = 65_536;

/// `NeighborUpdater#MAX_UPDATE_DEPTH`: neighbor updates deeper than this are
/// dropped to bound redstone feedback loops.
const MAX_NEIGHBOR_UPDATE_DEPTH: usize = 512;

/// `RedstoneTorchBlock#RECENT_TOGGLE_TIMER` / `MAX_RECENT_TOGGLES`.
const RECENT_TOGGLE_TIMER: u64 = 60;
const MAX_RECENT_TOGGLES: usize = 8;

/// `RedstoneTorchBlock.Toggle`: a torch position and the game time it toggled.
struct TorchToggle {
    pos: BlockPos,
    when: u64,
}

/// A queued neighbor update, mirroring `CollectingNeighborUpdater.NeighborUpdate`.
enum NeighborUpdate {
    Neighbors {
        pos: BlockPos,
        source: BlockState,
    },
    Changed {
        pos: BlockPos,
        source: BlockState,
        from_pos: BlockPos,
    },
}

pub struct Cluster<'block, const N: usize> {
    palette: Palette<'block, N>,
    chunks: BTreeMap<ChunkPos, Chunk<N>>,
    block_ticks: TickScheduler<BlockState>,
    /// `ServerLevelData#getGameTime`, advanced once per tick.
    game_time: u64,
    /// Current depth of the neighbor-update recursion (`NeighborUpdater`).
    neighbor_depth: usize,
    /// Whether neighbor updates are already being drained. Reentrant updates
    /// queue here instead of recursing, like `CollectingNeighborUpdater`.
    neighbor_running: bool,
    neighbor_pending: Vec<(NeighborUpdate, usize)>,
    /// `RedstoneTorchBlock#RECENT_TOGGLES`, keyed per level in vanilla; a
    /// `Cluster` is a single level so it lives here.
    recent_torch_toggles: Vec<TorchToggle>,
    /// `RedStoneWireBlock#shouldSignal`. Vanilla keeps it on the wire singleton,
    /// but it is transient measurement state, so it lives per level here to keep
    /// concurrent levels (e.g. parallel tests) from racing on it. It is cleared
    /// only while measuring the best non-wire neighbor signal.
    should_signal: AtomicBool,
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
            game_time: 0,
            neighbor_depth: 0,
            neighbor_running: false,
            neighbor_pending: Vec::new(),
            recent_torch_toggles: Vec::new(),
            should_signal: AtomicBool::new(true),
        }
    }

    pub fn palette(&self) -> &Palette<'block, N> {
        &self.palette
    }

    pub fn palette_mut(&mut self) -> &mut Palette<'block, N> {
        &mut self.palette
    }

    pub const fn game_time(&self) -> u64 {
        self.game_time
    }

    /// Whether wires currently emit signal (`RedStoneWireBlock#shouldSignal`).
    pub fn should_signal(&self) -> bool {
        self.should_signal.load(Ordering::Relaxed)
    }

    /// Sets the wire signal-emission flag; see [`Cluster::should_signal`].
    pub fn set_should_signal(&self, value: bool) {
        self.should_signal.store(value, Ordering::Relaxed);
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

    /// Number of loaded chunks.
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn get_block_state(&self, pos: BlockPos) -> Option<BlockState> {
        self.chunks.get(&pos.chunk_pos())?.get_block_state(pos)
    }

    /// Sets the block state and returns the previous state, or `None` when
    /// `pos.y()` is outside the chunk's vertical range. The containing chunk
    /// is created on demand, like `Level#setBlock` loading its chunk.
    ///
    /// This is the raw storage write; it does not run block hooks or notify
    /// neighbors. Use [`Cluster::set_block`] for `Level#setBlock` semantics.
    pub fn set_block_state(&mut self, pos: BlockPos, state: BlockState) -> Option<BlockState> {
        Chunk::<N>::section_index(pos.y())?;

        self.get_or_create_chunk(pos.chunk_pos())
            .set_block_state(pos, state)
    }

    /// `Level#setBlock(pos, state, flags)`. Runs `onRemove`/`onPlace` and, when
    /// flag `1` is set, notifies neighbors. Flag `64` marks piston moves.
    /// Returns `false` when the position is out of range or the state is
    /// unchanged, matching vanilla.
    pub fn set_block(&mut self, pos: BlockPos, state: BlockState, flags: u32) -> bool {
        let Some(old_state) = self.set_block_state(pos, state) else {
            return false;
        };
        if old_state == state {
            return false;
        }

        let moved_by_piston = (flags & 64) != 0;

        // `LevelChunk#setBlockState` runs the old block's `onRemove` then the
        // new block's `onPlace` before `markAndNotifyBlock` notifies neighbors.
        if let Some(old_block) = self.palette.get(old_state) {
            old_block.on_remove(OnRemoveArgs {
                cluster: self,
                state: &old_state,
                new_state: &state,
                position: &pos,
                moved_by_piston,
            });
        }
        if let Some(new_block) = self.palette.get(state) {
            new_block.on_place(OnPlaceArgs {
                cluster: self,
                state: &state,
                old_state: &old_state,
                position: &pos,
                moved_by_piston,
            });
        }

        if (flags & 1) != 0 {
            self.update_neighbors_at(pos, state);
        }

        true
    }

    /// `Level#removeBlock`.
    pub fn remove_block(&mut self, pos: BlockPos, moved_by_piston: bool) -> bool {
        self.set_block(pos, BlockState::AIR, if moved_by_piston { 64 } else { 3 })
    }

    /// `Level#updateNeighborsAt`: notifies all six neighbors of `pos`.
    pub fn update_neighbors_at(&mut self, pos: BlockPos, source: BlockState) {
        self.add_and_run_neighbor_update(NeighborUpdate::Neighbors { pos, source });
    }

    /// `Level#neighborChanged`: notifies the single block at `pos` that the
    /// block at `from_pos` changed.
    pub fn neighbor_changed_at(&mut self, pos: BlockPos, source: BlockState, from_pos: BlockPos) {
        self.add_and_run_neighbor_update(NeighborUpdate::Changed {
            pos,
            source,
            from_pos,
        });
    }

    /// `Level#updateNeighborsAtExceptFromFacing`: notifies every neighbor of
    /// `pos` except the one toward `skip_facing`.
    pub fn update_neighbors_at_except_from_facing(
        &mut self,
        pos: BlockPos,
        source: BlockState,
        skip_facing: Direction,
    ) {
        for direction in Direction::ALL {
            if direction != skip_facing {
                self.neighbor_changed_at(pos.relative(direction), source, pos);
            }
        }
    }

    /// `CollectingNeighborUpdater#addAndRun`: queue reentrant updates, otherwise
    /// drain the queue. Updates are processed iteratively (LIFO) so deep
    /// redstone feedback does not overflow the call stack, and each carries its
    /// depth so the `MAX_NEIGHBOR_UPDATE_DEPTH` cap matches recursive vanilla.
    fn add_and_run_neighbor_update(&mut self, update: NeighborUpdate) {
        if self.neighbor_running {
            self.neighbor_pending.push((update, self.neighbor_depth));
            return;
        }
        self.neighbor_running = true;
        self.neighbor_pending.push((update, 0));
        self.run_neighbor_updates();
        self.neighbor_running = false;
    }

    fn run_neighbor_updates(&mut self) {
        while let Some((update, depth)) = self.neighbor_pending.pop() {
            if depth >= MAX_NEIGHBOR_UPDATE_DEPTH {
                continue;
            }
            self.neighbor_depth = depth + 1;

            match update {
                NeighborUpdate::Neighbors { pos, source } => {
                    // Push reversed so neighbors pop in `Direction.values()`
                    // order, matching the recursive walk.
                    for direction in Direction::ALL.iter().rev() {
                        self.neighbor_pending.push((
                            NeighborUpdate::Changed {
                                pos: pos.relative(*direction),
                                source,
                                from_pos: pos,
                            },
                            depth + 1,
                        ));
                    }
                }
                NeighborUpdate::Changed {
                    pos,
                    source,
                    from_pos,
                } => {
                    if let Some(state) = self.get_block_state(pos)
                        && let Some(block) = self.palette.get(state)
                    {
                        block.neighbor_changed(NeighborChangedArgs {
                            cluster: self,
                            state: &state,
                            position: &pos,
                            source,
                            from_pos: &from_pos,
                        });
                    }
                }
            }
        }
        self.neighbor_depth = 0;
    }

    /// `BlockGetter#isRedstoneConductor` for the block at `pos`.
    pub fn is_redstone_conductor(&self, pos: BlockPos, state: BlockState) -> bool {
        self.palette.get(state).is_some_and(|block| {
            block.is_redstone_conductor(ConductorArgs {
                cluster: self,
                state: &state,
                position: &pos,
            })
        })
    }

    /// `BlockState#isFaceSturdy` for the block at `pos`.
    pub fn is_face_sturdy(&self, pos: BlockPos, state: BlockState, direction: Direction) -> bool {
        self.palette.get(state).is_some_and(|block| {
            block.is_face_sturdy(FaceSturdyArgs {
                cluster: self,
                state: &state,
                position: &pos,
                direction,
            })
        })
    }

    /// `Level#getSignal`: strong signal plus weak power through a conductor.
    pub fn get_signal(&self, pos: BlockPos, direction: Direction) -> i32 {
        let Some(state) = self.get_block_state(pos) else {
            return 0;
        };
        let Some(block) = self.palette.get(state) else {
            return 0;
        };
        let strong = block.get_signal(SignalArgs {
            cluster: self,
            state: &state,
            position: &pos,
            direction,
        });
        if block.is_redstone_conductor(ConductorArgs {
            cluster: self,
            state: &state,
            position: &pos,
        }) {
            strong.max(self.get_direct_signal_to(pos))
        } else {
            strong
        }
    }

    /// `Level#getDirectSignal`.
    pub fn get_direct_signal(&self, pos: BlockPos, direction: Direction) -> i32 {
        let Some(state) = self.get_block_state(pos) else {
            return 0;
        };
        let Some(block) = self.palette.get(state) else {
            return 0;
        };
        block.get_direct_signal(SignalArgs {
            cluster: self,
            state: &state,
            position: &pos,
            direction,
        })
    }

    /// `Level#getDirectSignalTo`: strongest direct signal into `pos`.
    pub fn get_direct_signal_to(&self, pos: BlockPos) -> i32 {
        let mut best = 0;
        for direction in Direction::ALL {
            best = best.max(self.get_direct_signal(pos.relative(direction), direction));
            if best >= 15 {
                return best;
            }
        }
        best
    }

    /// `Level#getBestNeighborSignal`: strongest signal from any neighbor.
    pub fn get_best_neighbor_signal(&self, pos: BlockPos) -> i32 {
        let mut best = 0;
        for direction in Direction::ALL {
            let signal = self.get_signal(pos.relative(direction), direction);
            if signal >= 15 {
                return signal;
            }
            best = best.max(signal);
        }
        best
    }

    /// `Level#hasNeighborSignal`.
    pub fn has_neighbor_signal(&self, pos: BlockPos) -> bool {
        self.get_best_neighbor_signal(pos) > 0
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

    /// `LevelTicks#willTickThisTick`.
    pub fn will_tick_this_tick(&self, pos: BlockPos, block_state: BlockState) -> bool {
        self.block_ticks.will_tick_this_tick(pos, &block_state)
    }

    /// Whether a block tick for `block_state` at `pos` is still pending.
    pub fn has_scheduled_block_tick(&self, pos: BlockPos, block_state: BlockState) -> bool {
        self.block_ticks.has_scheduled_tick(pos, &block_state)
    }

    /// Number of pending block ticks across all positions.
    pub fn pending_block_ticks(&self) -> usize {
        self.block_ticks.len()
    }

    /// Drops torch toggles older than `RECENT_TOGGLE_TIMER`, like the prune
    /// loop at the top of `RedstoneTorchBlock#tick`.
    pub fn prune_torch_toggles(&mut self) {
        while let Some(front) = self.recent_torch_toggles.first() {
            if self.game_time.saturating_sub(front.when) > RECENT_TOGGLE_TIMER {
                self.recent_torch_toggles.remove(0);
            } else {
                break;
            }
        }
    }

    /// `RedstoneTorchBlock#isToggledTooFrequently`.
    pub fn is_torch_toggled_too_frequently(&mut self, pos: BlockPos, self_toggle: bool) -> bool {
        if self_toggle {
            self.recent_torch_toggles.push(TorchToggle {
                pos,
                when: self.game_time,
            });
        }

        let mut count = 0;
        for toggle in &self.recent_torch_toggles {
            if toggle.pos == pos {
                count += 1;
                if count >= MAX_RECENT_TOGGLES {
                    return true;
                }
            }
        }
        false
    }

    pub fn tick(&mut self) {
        // `ServerLevel#tick` advances the game time, then handles pending ticks
        // before ticking the chunk source, block events, entities and block
        // entities.
        self.game_time = self.game_time.saturating_add(1);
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

    fn tick_block(&mut self, pos: BlockPos, scheduled_state: BlockState) {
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
            state: &current_state,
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
        fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
            assert_eq!(args.state.raw(), 1);
            BLOCK_A_CALLS.fetch_add(1, Ordering::Relaxed);
        }
    }

    impl<const N: usize> Block<N> for BlockB {
        fn on_scheduled_tick(&self, _args: OnScheduledTickArgs<'_, '_, N>) {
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
