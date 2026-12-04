use alloc::{boxed::Box, collections::BTreeMap, vec::Vec};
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
    block_entity::{BlockEntity, BlockEntityTickArgs},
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
    /// `Level#blockEntityTickers`: the registered block entities, iterated in
    /// registration order (vanilla appends to an `ArrayList`). This single
    /// list also plays the part of the chunks' block-entity maps: there is at
    /// most one live entity per position. A slot is `None` only while its
    /// entity is moved out for its own tick, so the rest of the list stays
    /// reachable through `&mut Cluster` during that tick.
    block_entities: Vec<Option<Box<dyn BlockEntity<N>>>>,
    /// `Level#pendingBlockEntityTickers`: entities registered while the
    /// block-entity pass is running, promoted at the start of the next pass.
    pending_block_entities: Vec<Box<dyn BlockEntity<N>>>,
    /// `Level#tickingBlockEntities`.
    ticking_block_entities: bool,
    /// Position of the entity currently moved out of its slot for its tick.
    /// Rust cannot alias it the way vanilla's chunk map does while it is
    /// mutably borrowed, so cluster lookups miss it for that window.
    ticking_pos: Option<BlockPos>,
    /// `remove_block_entity` hit [`Cluster::ticking_pos`]: mark the entity
    /// removed when its tick returns, like vanilla's `setRemoved` reaching
    /// the same object through the chunk map.
    ticking_removal: bool,
    // TODO:
    // fluid_ticks: TickScheduler<..>,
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
            block_entities: Vec::new(),
            pending_block_entities: Vec::new(),
            ticking_block_entities: false,
            ticking_pos: None,
            ticking_removal: false,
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
        // `ServerLevel#unload` runs `LevelChunk#clearAllBlockEntities`: every
        // block entity in the chunk is marked removed, and its ticker slot is
        // dropped on the next block-entity pass.
        for entity in self
            .block_entities
            .iter_mut()
            .filter_map(|slot| slot.as_deref_mut())
        {
            if entity.pos().chunk_pos() == pos {
                entity.set_removed();
            }
        }
        for entity in &mut self.pending_block_entities {
            if entity.pos().chunk_pos() == pos {
                entity.set_removed();
            }
        }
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

    /// `ServerLevel#shouldTickBlocksAt`: whether the chunk containing `pos`
    /// is loaded for block ticking. Every chunk in the cluster is a full
    /// ticking chunk (there is no ticket/distance system yet), so this is
    /// chunk presence.
    pub fn should_tick_blocks_at(&self, pos: BlockPos) -> bool {
        self.chunks.contains_key(&pos.chunk_pos())
    }

    /// Registers a block entity, combining `LevelChunk#addAndRegisterBlockEntity`
    /// and `Level#addBlockEntityTicker`.
    ///
    /// Like `LevelChunk#setBlockEntity`, the entity is cleared of its removed
    /// flag and replaces any live entity at its position; like
    /// `LevelChunk#updateBlockEntityTicker`, a replacement rebinds the
    /// existing slot in place, keeping its position in the iteration order.
    /// A genuinely new entity is appended to the list, or queued in
    /// `pendingBlockEntityTickers` when registered during the block-entity
    /// pass, so it first ticks on the next pass.
    pub fn add_block_entity(&mut self, mut entity: Box<dyn BlockEntity<N>>) {
        entity.clear_removed();
        let pos = entity.pos();

        if let Some(slot) = self.block_entities.iter_mut().find(|slot| {
            slot.as_ref()
                .is_some_and(|entity| !entity.is_removed() && entity.pos() == pos)
        }) {
            if let Some(mut old) = slot.take() {
                old.set_removed();
            }
            *slot = Some(entity);
            return;
        }
        if let Some(slot) = self
            .pending_block_entities
            .iter_mut()
            .find(|entity| !entity.is_removed() && entity.pos() == pos)
        {
            let mut old = core::mem::replace(slot, entity);
            old.set_removed();
            return;
        }

        if self.ticking_block_entities {
            self.pending_block_entities.push(entity);
        } else {
            self.block_entities.push(Some(entity));
        }
    }

    /// `LevelChunk#removeBlockEntity`: marks the entity at `pos` removed. It
    /// stops ticking immediately and its slot is dropped on the next
    /// block-entity pass, like a ticker rebound to `NULL_TICKER`.
    pub fn remove_block_entity(&mut self, pos: BlockPos) {
        if let Some(entity) = self.get_block_entity_mut(pos) {
            entity.set_removed();
        } else if self.ticking_pos == Some(pos) {
            // The entity is out of its slot for its own tick; vanilla's
            // `setRemoved` reaches the same object through the chunk map, so
            // mark it when the tick returns.
            self.ticking_removal = true;
        }
    }

    /// `LevelChunk#getBlockEntity` with `EntityCreationType.CHECK`: the live
    /// entity at `pos`, without creating one. Removed entities read as
    /// absent, like vanilla dropping them from the chunk map.
    pub fn get_block_entity(&self, pos: BlockPos) -> Option<&dyn BlockEntity<N>> {
        self.block_entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_block_entities.iter().map(|entity| &**entity))
            .find(|entity| !entity.is_removed() && entity.pos() == pos)
    }

    /// Mutable [`Cluster::get_block_entity`].
    pub fn get_block_entity_mut(
        &mut self,
        pos: BlockPos,
    ) -> Option<&mut (dyn BlockEntity<N> + '_)> {
        for slot in &mut self.block_entities {
            if let Some(entity) = slot.as_deref_mut()
                && !entity.is_removed()
                && entity.pos() == pos
            {
                return Some(entity);
            }
        }
        for entity in &mut self.pending_block_entities {
            if !entity.is_removed() && entity.pos() == pos {
                return Some(&mut **entity);
            }
        }
        None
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
        // `ServerLevel#tick` runs the chunk source, block events and entities
        // between the scheduled ticks and `Level#tickBlockEntities`; none of
        // those systems exist here yet, so the block-entity pass follows the
        // scheduled ticks directly.
        self.tick_block_entities();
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

    /// `Level#tickBlockEntities` (26.3): promote pending tickers, then walk
    /// the list in registration order, dropping removed entries and ticking
    /// the rest whose chunk is loaded for block ticking.
    fn tick_block_entities(&mut self) {
        self.ticking_block_entities = true;
        // 26.3 merges `pendingBlockEntityTickers` at the start of the pass
        // (older versions appended them at the end); either way an entity
        // registered during a pass first ticks on the next one.
        if !self.pending_block_entities.is_empty() {
            self.block_entities
                .extend(self.pending_block_entities.drain(..).map(Some));
        }

        let mut i = 0;
        while i < self.block_entities.len() {
            let Some((pos, removed)) = self.block_entities[i]
                .as_ref()
                .map(|entity| (entity.pos(), entity.is_removed()))
            else {
                // A slot is only empty while its entity is out for a tick,
                // and passes never run concurrently with themselves.
                i += 1;
                continue;
            };
            if removed {
                self.block_entities.remove(i);
                continue;
            }

            if self.should_tick_blocks_at(pos) {
                // Move the entity out of its slot so its tick can borrow the
                // whole cluster. The slot index stays valid: registrations
                // during the tick queue in `pending` (or rebind another slot
                // in place) and removals only mark.
                let mut entity = self.block_entities[i].take().unwrap();
                self.ticking_pos = Some(pos);
                // `BoundTickingBlockEntity#tick` re-reads the state from chunk
                // storage and skips entities whose type no longer matches it.
                if let Some(state) = self.get_block_state(pos)
                    && entity.is_valid_block_state(state)
                {
                    entity.tick(BlockEntityTickArgs {
                        cluster: self,
                        state: &state,
                        position: &pos,
                    });
                }
                self.ticking_pos = None;

                // Removals that could not reach the entity while it was out:
                // `remove_block_entity` at its position, or its chunk being
                // unloaded (`clearAllBlockEntities`).
                let deferred_removal =
                    self.ticking_removal || !self.chunks.contains_key(&pos.chunk_pos());
                self.ticking_removal = false;
                if deferred_removal {
                    entity.set_removed();
                    self.block_entities[i] = Some(entity);
                } else if let Some(pending) = self
                    .pending_block_entities
                    .iter()
                    .position(|entity| entity.pos() == pos)
                {
                    // A replacement registered while the entity was out
                    // rebinds this slot (`updateBlockEntityTicker`), keeping
                    // its position in the iteration order; the outgoing
                    // entity was marked removed by `setBlockEntity`.
                    entity.set_removed();
                    self.block_entities[i] = Some(self.pending_block_entities.remove(pending));
                } else {
                    self.block_entities[i] = Some(entity);
                }
            }
            i += 1;
        }
        self.ticking_block_entities = false;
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
    use alloc::rc::Rc;
    use core::cell::RefCell;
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

    /// `(id, tick count)` pairs recorded by [`TestEntity::tick`], proving both
    /// the iteration order and that ticks mutate the entity's own data.
    type TickLog = Rc<RefCell<Vec<(usize, usize)>>>;
    type OnTick<const N: usize> =
        Rc<RefCell<dyn for<'a, 'b> FnMut(&'a mut Cluster<'b, N>, BlockPos, BlockState)>>;

    struct TestEntity<const N: usize> {
        pos: BlockPos,
        removed: bool,
        id: usize,
        ticks: usize,
        log: TickLog,
        on_tick: Option<OnTick<N>>,
        valid_state: Option<BlockState>,
    }

    impl<const N: usize> TestEntity<N> {
        fn new(pos: BlockPos, id: usize, log: &TickLog) -> Self {
            Self {
                pos,
                removed: false,
                id,
                ticks: 0,
                log: log.clone(),
                on_tick: None,
                valid_state: None,
            }
        }

        fn boxed(pos: BlockPos, id: usize, log: &TickLog) -> Box<dyn BlockEntity<N>> {
            Box::new(Self::new(pos, id, log))
        }
    }

    impl<const N: usize> BlockEntity<N> for TestEntity<N> {
        fn pos(&self) -> BlockPos {
            self.pos
        }

        fn is_removed(&self) -> bool {
            self.removed
        }

        fn set_removed(&mut self) {
            self.removed = true;
        }

        fn clear_removed(&mut self) {
            self.removed = false;
        }

        fn is_valid_block_state(&self, state: BlockState) -> bool {
            self.valid_state.is_none_or(|valid| valid == state)
        }

        fn tick(&mut self, args: BlockEntityTickArgs<'_, '_, N>) {
            self.ticks += 1;
            self.log.borrow_mut().push((self.id, self.ticks));
            if let Some(on_tick) = self.on_tick.clone() {
                on_tick.borrow_mut()(args.cluster, *args.position, *args.state);
            }
        }
    }

    fn cluster_with_chunks<const N: usize>(positions: &[BlockPos]) -> Cluster<'static, N> {
        let mut cluster = Cluster::<N>::default();
        for &pos in positions {
            cluster.get_or_create_chunk(pos.chunk_pos());
        }
        cluster
    }

    #[test]
    fn ticks_block_entities_in_registration_order() {
        let log = TickLog::default();
        // Deliberately not in position order: vanilla iterates the ticker
        // list in the order tickers were added, not spatially.
        let positions = [
            BlockPos::new(5, 0, 0),
            BlockPos::new(1, 0, 0),
            BlockPos::new(3, 0, 0),
        ];
        let mut cluster = cluster_with_chunks::<24>(&positions);
        for (id, &pos) in positions.iter().enumerate() {
            cluster.add_block_entity(TestEntity::boxed(pos, id, &log));
        }

        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (1, 1), (2, 1)]);
        cluster.tick();
        assert_eq!(
            *log.borrow(),
            [(0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)]
        );
    }

    #[test]
    fn block_entities_registered_during_a_tick_first_tick_on_the_next_pass() {
        let log = TickLog::default();
        let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0));
        let mut cluster = cluster_with_chunks::<24>(&[a, b]);

        let mut first = TestEntity::new(a, 0, &log);
        let spawn_log = log.clone();
        let action: OnTick<24> =
            Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
                if cluster.get_block_entity(b).is_none() {
                    cluster.add_block_entity(TestEntity::boxed(b, 1, &spawn_log));
                }
            }));
        first.on_tick = Some(action);
        cluster.add_block_entity(Box::new(first));

        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1)]);
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (0, 2), (1, 1)]);
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (0, 2), (1, 1), (0, 3), (1, 2)]);
    }

    static SPAWNED_TICKS: AtomicUsize = AtomicUsize::new(0);

    struct SpawnedEntity {
        pos: BlockPos,
        removed: bool,
    }

    impl<const N: usize> BlockEntity<N> for SpawnedEntity {
        fn pos(&self) -> BlockPos {
            self.pos
        }

        fn is_removed(&self) -> bool {
            self.removed
        }

        fn set_removed(&mut self) {
            self.removed = true;
        }

        fn clear_removed(&mut self) {
            self.removed = false;
        }

        fn tick(&mut self, _args: BlockEntityTickArgs<'_, '_, N>) {
            SPAWNED_TICKS.fetch_add(1, Ordering::Relaxed);
        }
    }

    struct EntitySpawningBlock;

    impl<const N: usize> Block<N> for EntitySpawningBlock {
        fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
            args.cluster.add_block_entity(Box::new(SpawnedEntity {
                pos: *args.position,
                removed: false,
            }));
        }
    }

    #[test]
    fn block_entities_registered_by_a_scheduled_tick_tick_the_same_tick() {
        SPAWNED_TICKS.store(0, Ordering::Relaxed);
        let mut palette = Palette::new();
        palette.register(BlockState::new(3), &EntitySpawningBlock);
        let mut cluster = Cluster::<24>::new(palette);

        let pos = BlockPos::new(0, 0, 0);
        cluster.set_block_state(pos, BlockState::new(3)).unwrap();
        cluster.schedule_block_tick_normal(pos, BlockState::new(3), 1);

        // Scheduled block ticks run before the block-entity pass, while
        // `tickingBlockEntities` is false, so the new ticker joins the list
        // and ticks this same tick.
        cluster.tick();
        assert_eq!(SPAWNED_TICKS.load(Ordering::Relaxed), 1);
        cluster.tick();
        assert_eq!(SPAWNED_TICKS.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn removed_block_entities_never_tick_and_are_dropped() {
        let log = TickLog::default();
        let positions = [
            BlockPos::new(0, 0, 0),
            BlockPos::new(1, 0, 0),
            BlockPos::new(2, 0, 0),
        ];
        let mut cluster = cluster_with_chunks::<24>(&positions);
        for (id, &pos) in positions.iter().enumerate() {
            cluster.add_block_entity(TestEntity::boxed(pos, id, &log));
        }

        cluster.remove_block_entity(positions[1]);
        assert!(cluster.get_block_entity(positions[1]).is_none());

        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (2, 1)]);
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (2, 1), (0, 2), (2, 2)]);
    }

    #[test]
    fn removal_during_a_tick_skips_and_prunes_the_target() {
        let log = TickLog::default();
        let (a, b, c) = (
            BlockPos::new(0, 0, 0),
            BlockPos::new(1, 0, 0),
            BlockPos::new(2, 0, 0),
        );
        let mut cluster = cluster_with_chunks::<24>(&[a, b, c]);

        let mut first = TestEntity::new(a, 0, &log);
        let seen = Rc::new(RefCell::new(false));
        let action_seen = seen.clone();
        let action: OnTick<24> =
            Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
                // Other entities stay queryable while one is out for its tick.
                *action_seen.borrow_mut() = cluster.get_block_entity(c).is_some();
                cluster.remove_block_entity(c);
            }));
        first.on_tick = Some(action);
        cluster.add_block_entity(Box::new(first));
        cluster.add_block_entity(TestEntity::boxed(b, 1, &log));
        cluster.add_block_entity(TestEntity::boxed(c, 2, &log));

        cluster.tick();
        assert!(*seen.borrow());
        assert_eq!(*log.borrow(), [(0, 1), (1, 1)]);
        assert!(cluster.get_block_entity(c).is_none());
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (1, 1), (0, 2), (1, 2)]);
    }

    #[test]
    fn self_removal_during_a_tick_is_applied_when_the_tick_returns() {
        let log = TickLog::default();
        let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0));
        let mut cluster = cluster_with_chunks::<24>(&[a, b]);

        let mut first = TestEntity::new(a, 0, &log);
        let action: OnTick<24> =
            Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
                cluster.remove_block_entity(a);
            }));
        first.on_tick = Some(action);
        cluster.add_block_entity(Box::new(first));
        cluster.add_block_entity(TestEntity::boxed(b, 1, &log));

        // Vanilla yields the ticker before ticking it, so an entity removed
        // by its own tick still ran once and is dropped on the next pass.
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (1, 1)]);
        assert!(cluster.get_block_entity(a).is_none());
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (1, 1), (1, 2)]);
    }

    #[test]
    fn replacing_a_block_entity_keeps_its_iteration_slot() {
        let log = TickLog::default();
        let (a, b, c) = (
            BlockPos::new(0, 0, 0),
            BlockPos::new(1, 0, 0),
            BlockPos::new(2, 0, 0),
        );
        let mut cluster = cluster_with_chunks::<24>(&[a, b, c]);
        cluster.add_block_entity(TestEntity::boxed(a, 0, &log));
        cluster.add_block_entity(TestEntity::boxed(b, 1, &log));
        cluster.add_block_entity(TestEntity::boxed(c, 2, &log));

        // `updateBlockEntityTicker` rebinds the existing wrapper in place.
        cluster.add_block_entity(TestEntity::boxed(b, 3, &log));
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (3, 1), (2, 1)]);

        // A replacement registered during the pass rebinds a later slot, so
        // the new entity ticks this pass in the old one's place.
        let log = TickLog::default();
        let mut cluster = cluster_with_chunks::<24>(&[a, b, c]);
        let mut first = TestEntity::new(a, 0, &log);
        let replace_log = log.clone();
        let action: OnTick<24> =
            Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
                cluster.add_block_entity(TestEntity::boxed(c, 4, &replace_log));
            }));
        first.on_tick = Some(action);
        cluster.add_block_entity(Box::new(first));
        cluster.add_block_entity(TestEntity::boxed(b, 1, &log));
        cluster.add_block_entity(TestEntity::boxed(c, 2, &log));
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (1, 1), (4, 1)]);

        // Replacing the entity that is out for its own tick keeps the slot
        // for the replacement on the next pass.
        let log = TickLog::default();
        let mut cluster = cluster_with_chunks::<24>(&[a, b]);
        let mut first = TestEntity::new(a, 0, &log);
        let replace_log = log.clone();
        let action: OnTick<24> =
            Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
                cluster.add_block_entity(TestEntity::boxed(a, 5, &replace_log));
            }));
        first.on_tick = Some(action);
        cluster.add_block_entity(Box::new(first));
        cluster.add_block_entity(TestEntity::boxed(b, 1, &log));
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (1, 1)]);
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (1, 1), (5, 1), (1, 2)]);
    }

    #[test]
    fn block_entities_without_a_loaded_chunk_do_not_tick() {
        let log = TickLog::default();
        let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(16, 0, 0));
        let mut cluster = Cluster::<24>::default();
        cluster.get_or_create_chunk(a.chunk_pos());
        cluster.add_block_entity(TestEntity::boxed(a, 0, &log));
        cluster.add_block_entity(TestEntity::boxed(b, 1, &log));

        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1)]);
        assert!(cluster.get_block_entity(b).is_some());

        cluster.get_or_create_chunk(b.chunk_pos());
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (0, 2), (1, 1)]);
    }

    #[test]
    fn unloading_a_chunk_removes_its_block_entities() {
        let log = TickLog::default();
        let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(16, 0, 0));
        let mut cluster = cluster_with_chunks::<24>(&[a, b]);
        cluster.add_block_entity(TestEntity::boxed(a, 0, &log));
        cluster.add_block_entity(TestEntity::boxed(b, 1, &log));

        cluster.remove_chunk(b.chunk_pos());
        assert!(cluster.get_block_entity(b).is_none());
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1)]);
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1), (0, 2)]);
    }

    #[test]
    fn tick_receives_the_current_block_state_and_position() {
        let log = TickLog::default();
        let pos = BlockPos::new(0, 0, 0);
        let mut cluster = cluster_with_chunks::<24>(&[pos]);
        cluster.set_block_state(pos, BlockState::new(7)).unwrap();

        let seen = Rc::new(RefCell::new(Vec::new()));
        let action_seen = seen.clone();
        let mut entity = TestEntity::new(pos, 0, &log);
        let action: OnTick<24> =
            Rc::new(RefCell::new(move |_: &mut Cluster<'_, 24>, pos, state| {
                action_seen.borrow_mut().push((pos, state));
            }));
        entity.on_tick = Some(action);
        cluster.add_block_entity(Box::new(entity));

        // `BoundTickingBlockEntity` re-reads the state from chunk storage.
        cluster.set_block_state(pos, BlockState::new(9)).unwrap();
        cluster.tick();
        assert_eq!(*seen.borrow(), [(pos, BlockState::new(9))]);
    }

    #[test]
    fn an_invalid_block_state_skips_the_tick() {
        let log = TickLog::default();
        let pos = BlockPos::new(0, 0, 0);
        let mut cluster = cluster_with_chunks::<24>(&[pos]);
        cluster.set_block_state(pos, BlockState::new(9)).unwrap();

        let mut entity = TestEntity::new(pos, 0, &log);
        entity.valid_state = Some(BlockState::new(7));
        cluster.add_block_entity(Box::new(entity));

        cluster.tick();
        assert!(log.borrow().is_empty());
        assert!(cluster.get_block_entity(pos).is_some());

        cluster.set_block_state(pos, BlockState::new(7)).unwrap();
        cluster.tick();
        assert_eq!(*log.borrow(), [(0, 1)]);
    }
}
