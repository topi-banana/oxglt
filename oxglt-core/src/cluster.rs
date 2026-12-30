use alloc::{boxed::Box, collections::BTreeMap, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use oxglt_util::{
    AABB,
    blockstate::BlockState,
    direction::Direction,
    math::floor_i32,
    pos::{BlockPos, ChunkPos},
    random::RandomSource,
    shape::{BooleanOp, CollisionContext, Shapes, VoxelShape},
};
use uuid::Uuid;

use crate::{
    block::{
        BounceOnArgs, ConductorArgs, FaceSturdyArgs, NeighborChangedArgs, OnPlaceArgs,
        OnRemoveArgs, OnScheduledTickArgs, ShapeArgs, SignalArgs, TriggerEventArgs, UPDATE_CLIENTS,
        UPDATE_KNOWN_SHAPE, UPDATE_LIMIT, UPDATE_MOVE_BY_PISTON, UPDATE_NEIGHBORS,
        UPDATE_SKIP_BLOCK_ENTITY_SIDEEFFECTS, UPDATE_SKIP_ON_PLACE,
        UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE, UPDATE_SUPPRESS_DROPS, UpdateIndirectNeighbourShapesArgs,
        UpdateShapeArgs,
    },
    block_entity::{BlockEntity, BlockEntityTickArgs, PreRemoveSideEffectsArgs},
    chunk::Chunk,
    entity::{Entity, EntityTickArgs},
    palette::Palette,
    scheduler::{TickPriority, TickScheduler},
};

/// `ServerLevel#tick` passes 65536 as the per-tick limit to both
/// `LevelTicks#tick` calls.
const MAX_SCHEDULED_TICKS_PER_TICK: usize = 65_536;

/// `NeighborUpdater#MAX_UPDATE_DEPTH`: neighbor updates deeper than this are
/// dropped to bound redstone feedback loops.
const MAX_NEIGHBOR_UPDATE_DEPTH: usize = 512;

/// `BlockBehaviour.UPDATE_SHAPE_ORDER`: order in which a state change sends
/// shape updates to its six neighbours.
const UPDATE_SHAPE_ORDER: [Direction; 6] = [
    Direction::West,
    Direction::East,
    Direction::North,
    Direction::South,
    Direction::Down,
    Direction::Up,
];

/// `NeighborUpdater.UPDATE_ORDER`: order in which neighbor changes are sent.
const NEIGHBOR_UPDATE_ORDER: [Direction; 6] = [
    Direction::West,
    Direction::East,
    Direction::Down,
    Direction::Up,
    Direction::North,
    Direction::South,
];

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
    ShapeUpdate {
        pos: BlockPos,
        direction_to_neighbour: Direction,
        neighbor_pos: BlockPos,
        neighbor_state: BlockState,
        flags: u32,
        update_limit: u32,
    },
}

/// Ticking state of a loaded chunk, mirroring the observable split in vanilla's
/// `FullChunkStatus`. A [`ChunkTicking::Lazy`] chunk is loaded and its blocks and
/// block entities are accessible, but it runs no ticks — this is vanilla's
/// `FULL` status (called `BORDER` before 1.21.2), the classic "lazy chunk". A
/// [`ChunkTicking::Ticking`] chunk runs scheduled block ticks, entity ticks
/// and block-entity ticks — vanilla's `BLOCK_TICKING`/`ENTITY_TICKING`,
/// merged into one state here.
///
/// Vanilla derives this from ticket levels (`ChunkLevel#fullStatus`): a chunk
/// within simulation distance ticks, one merely loaded (e.g. by `setBlock`
/// reaching an unloaded chunk, which adds an `UNKNOWN` ticket at level 33) is
/// lazy. There is no ticket/distance system here yet, so the state is set
/// explicitly: the normal creation APIs load a ticking chunk and the `*_lazy`
/// APIs / [`Cluster::demote_chunk`] load a lazy one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkTicking {
    Lazy,
    Ticking,
}

/// A loaded chunk plus its ticking state. The chunk is stored once and the state
/// is a separate tag so promoting/demoting flips the tag in place rather than
/// moving the ~192 KiB `Chunk<N>` between collections. Benchmarks against a
/// two-map split and an `enum { Full(Chunk), Lazy(Chunk) }` showed the in-place
/// tag is orders of magnitude faster for status churn and fastest for block
/// lookups, since both alternatives copy the whole chunk on every transition.
struct LoadedChunk<const N: usize> {
    chunk: Chunk<N>,
    ticking: ChunkTicking,
}

impl<const N: usize> LoadedChunk<N> {
    fn new(chunk: Chunk<N>, ticking: ChunkTicking) -> Self {
        Self { chunk, ticking }
    }
}

/// Identity of a block implementation for scheduled-tick deduplication.
/// Vanilla keys block ticks by `(BlockPos, Block)` rather than by the full
/// `BlockState`, so a pending tick survives state changes (and even a
/// different block state at the same position sharing the same block type).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum BlockTypeKey {
    Registered(usize),
    Unregistered(u16),
}

/// `BlockEventData`: a block event queued through `Level#blockEvent` and run
/// by `ServerLevel#runBlockEvents` on a later tick. `block` is the state the
/// event was queued with; dispatch only checks the block type, like
/// `BlockState#is(Block)`.
#[derive(Clone, Copy)]
struct BlockEventData {
    pos: BlockPos,
    block: BlockState,
    id: i32,
    param: i32,
}

pub struct Cluster<'block, const N: usize> {
    palette: Palette<'block, N>,
    chunks: BTreeMap<ChunkPos, LoadedChunk<N>>,
    block_ticks: TickScheduler<BlockState, BlockTypeKey>,
    /// `ServerLevelData#getGameTime`, advanced once per tick.
    game_time: u64,
    /// `Level#random`: the level's `LegacyRandomSource`. Seeded with 0 by
    /// default so clusters stay deterministic; call [`Cluster::set_random_seed`]
    /// to choose a world seed.
    random: RandomSource,
    /// Current depth of the neighbor-update recursion (`NeighborUpdater`).
    neighbor_depth: usize,
    /// Whether neighbor updates are already being drained. Reentrant updates
    /// queue here instead of recursing, like `CollectingNeighborUpdater`.
    neighbor_running: bool,
    neighbor_pending: Vec<(NeighborUpdate, usize)>,
    /// Updates queued while another update is running; committed to
    /// `neighbor_pending` in call order, like `addedThisLayer`.
    neighbor_added: Vec<(NeighborUpdate, usize)>,
    /// `RedstoneTorchBlock#RECENT_TOGGLES`, keyed per level in vanilla; a
    /// `Cluster` is a single level so it lives here.
    recent_torch_toggles: Vec<TorchToggle>,
    /// `RedStoneWireBlock#shouldSignal`. Vanilla keeps it on the wire singleton,
    /// but it is transient measurement state, so it lives per level here to keep
    /// concurrent levels (e.g. parallel tests) from racing on it. It is cleared
    /// only while measuring the best non-wire neighbor signal.
    should_signal: AtomicBool,
    /// `ServerLevel#blockEvents`: pending block events in queue order. Vanilla
    /// uses an `ObjectLinkedOpenHashSet`, so identical events are queued once;
    /// [`Cluster::add_block_event`] deduplicates by block type, not state.
    block_events: Vec<BlockEventData>,
    /// `ServerLevel#handlingTick`: true from the start of `tick` until the
    /// block-event pass finishes; entities and block entities tick after it.
    handling_tick: bool,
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
    /// `ServerLevel#ENTITY_COUNTER` for this level: entity ids start at 0 and
    /// [`Cluster::get_next_entity_id`] increments before use, skipping 0 and
    /// ids currently in use. Kept per cluster so independent levels/tests do
    /// not share process-wide numbering state.
    entity_id_counter: AtomicI32,
    /// `ServerLevel#entityTickList`: registered entities, iterated in
    /// registration order. Unlike block entities, multiple entities may share
    /// a position. A slot is `None` only while its entity is moved out for
    /// its own tick, so the rest of the list stays reachable through
    /// `&mut Cluster` during that tick.
    entities: Vec<Option<Box<dyn Entity<N>>>>,
    /// Entities registered while the entity pass is running, promoted at the
    /// start of the next pass.
    pending_entities: Vec<Box<dyn Entity<N>>>,
    /// Whether the entity pass is currently running.
    ticking_entities: bool,
    /// Position of the entity currently out of its slot for its tick.
    ticking_entity_pos: Option<BlockPos>,
    /// UUID of the entity currently out of its slot for its tick; used for
    /// duplicate-UUID checks while the entity is ticked.
    ticking_entity_uuid: Option<Uuid>,
    /// Integer entity id of the entity currently out for its tick; used for
    /// `remove_entity_by_id` and id reservation while the entity is ticked.
    ticking_entity_id: Option<i32>,
    /// `remove_entity` hit [`Cluster::ticking_entity_pos`]: mark the entity
    /// removed when its tick returns.
    ticking_entity_removal: bool,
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
            random: RandomSource::new(0),
            neighbor_depth: 0,
            neighbor_running: false,
            neighbor_pending: Vec::new(),
            neighbor_added: Vec::new(),
            recent_torch_toggles: Vec::new(),
            should_signal: AtomicBool::new(true),
            block_events: Vec::new(),
            handling_tick: false,
            block_entities: Vec::new(),
            pending_block_entities: Vec::new(),
            ticking_block_entities: false,
            ticking_pos: None,
            ticking_removal: false,
            entity_id_counter: AtomicI32::new(0),
            entities: Vec::new(),
            pending_entities: Vec::new(),
            ticking_entities: false,
            ticking_entity_pos: None,
            ticking_entity_uuid: None,
            ticking_entity_id: None,
            ticking_entity_removal: false,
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

    /// The level's `RandomSource` (`Level#random`).
    pub fn random_mut(&mut self) -> &mut RandomSource {
        &mut self.random
    }

    /// Seeds the level random source like `ServerLevel` construction with a
    /// world seed.
    pub fn set_random_seed(&mut self, seed: i64) {
        self.random.set_seed(seed);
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
        self.chunks.get(&pos).map(|loaded| &loaded.chunk)
    }

    pub fn chunk_mut(&mut self, pos: ChunkPos) -> Option<&mut Chunk<N>> {
        self.chunks.get_mut(&pos).map(|loaded| &mut loaded.chunk)
    }

    /// Loads a chunk for full simulation (block and block-entity ticks run),
    /// creating it empty if absent. Equivalent to a chunk covered by a player
    /// simulation-distance ticket in vanilla.
    pub fn get_or_create_chunk(&mut self, pos: ChunkPos) -> &mut Chunk<N> {
        self.get_or_create(pos, ChunkTicking::Ticking)
    }

    /// Loads a lazy chunk: its blocks and block entities are accessible, but no
    /// ticks run until it is promoted with [`Cluster::promote_chunk`]. This is
    /// vanilla's `FullChunkStatus::FULL` ("border"/lazy) state.
    pub fn get_or_create_lazy_chunk(&mut self, pos: ChunkPos) -> &mut Chunk<N> {
        self.get_or_create(pos, ChunkTicking::Lazy)
    }

    fn get_or_create(&mut self, pos: ChunkPos, ticking: ChunkTicking) -> &mut Chunk<N> {
        &mut self
            .chunks
            .entry(pos)
            .or_insert_with(|| LoadedChunk::new(Chunk::new(), ticking))
            .chunk
    }

    pub fn insert_chunk(&mut self, pos: ChunkPos, chunk: Chunk<N>) -> Option<Chunk<N>> {
        self.chunks
            .insert(pos, LoadedChunk::new(chunk, ChunkTicking::Ticking))
            .map(|loaded| loaded.chunk)
    }

    /// Inserts a chunk as lazy; see [`Cluster::get_or_create_lazy_chunk`].
    pub fn insert_lazy_chunk(&mut self, pos: ChunkPos, chunk: Chunk<N>) -> Option<Chunk<N>> {
        self.chunks
            .insert(pos, LoadedChunk::new(chunk, ChunkTicking::Lazy))
            .map(|loaded| loaded.chunk)
    }

    /// The ticking state of the chunk at `pos`, or `None` when it is not loaded.
    pub fn chunk_ticking(&self, pos: ChunkPos) -> Option<ChunkTicking> {
        self.chunks.get(&pos).map(|loaded| loaded.ticking)
    }

    /// Whether the chunk at `pos` is loaded and ticking.
    pub fn is_chunk_ticking(&self, pos: ChunkPos) -> bool {
        self.chunk_ticking(pos) == Some(ChunkTicking::Ticking)
    }

    /// Promotes a lazy chunk to ticking, like a player moving into simulation
    /// range. Returns `true` if the chunk was lazy and is now ticking. Pending
    /// scheduled ticks that were deferred while it was lazy run on the next
    /// tick, and its block entities resume ticking.
    pub fn promote_chunk(&mut self, pos: ChunkPos) -> bool {
        self.set_ticking(pos, ChunkTicking::Lazy, ChunkTicking::Ticking)
    }

    /// Demotes a ticking chunk to lazy, like a player leaving simulation range
    /// while the chunk stays loaded. Returns `true` if the chunk was ticking and
    /// is now lazy. Its blocks and block entities remain accessible; scheduled
    /// ticks are deferred (not dropped) and block entities stop ticking until it
    /// is promoted again.
    pub fn demote_chunk(&mut self, pos: ChunkPos) -> bool {
        self.set_ticking(pos, ChunkTicking::Ticking, ChunkTicking::Lazy)
    }

    fn set_ticking(&mut self, pos: ChunkPos, from: ChunkTicking, to: ChunkTicking) -> bool {
        if let Some(loaded) = self.chunks.get_mut(&pos)
            && loaded.ticking == from
        {
            loaded.ticking = to;
            true
        } else {
            false
        }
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
        // `ServerLevel#unload` also drops entities in the chunk's entity
        // slices; they are marked removed and pruned on the next entity pass.
        for entity in self
            .entities
            .iter_mut()
            .filter_map(|slot| slot.as_deref_mut())
        {
            if entity.chunk_position() == pos {
                entity.set_removed();
            }
        }
        for entity in &mut self.pending_entities {
            if entity.chunk_position() == pos {
                entity.set_removed();
            }
        }
        self.chunks.remove(&pos).map(|loaded| loaded.chunk)
    }

    /// Number of loaded chunks (ticking and lazy).
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// Iterates over all loaded chunks together with their positions. Used by
    /// read-only clients such as the software renderer.
    pub fn chunks(&self) -> impl Iterator<Item = (ChunkPos, &Chunk<N>)> {
        self.chunks
            .iter()
            .map(|(pos, loaded)| (*pos, &loaded.chunk))
    }

    pub fn get_block_state(&self, pos: BlockPos) -> Option<BlockState> {
        self.chunks
            .get(&pos.chunk_pos())?
            .chunk
            .get_block_state(pos)
    }

    /// `LevelHeightAccessor#getHeight`: chunks in this cluster span N sections
    /// starting at Y=0.
    pub fn height(&self) -> i32 {
        16 * N as i32
    }

    /// `LevelHeightAccessor#getMinY`.
    pub fn min_y(&self) -> i32 {
        0
    }

    /// `LevelHeightAccessor#getMaxY`.
    pub fn max_y(&self) -> i32 {
        self.height() - 1
    }

    /// `LevelHeightAccessor#isInsideBuildHeight(int)`.
    pub fn is_inside_build_height(&self, block_y: i32) -> bool {
        block_y >= self.min_y() && block_y <= self.max_y()
    }

    /// `LevelHeightAccessor#isInsideBuildHeight(BlockPos)`.
    pub fn is_inside_build_height_pos(&self, pos: BlockPos) -> bool {
        self.is_inside_build_height(pos.y())
    }

    /// `LevelHeightAccessor#isOutsideBuildHeight(int)`.
    pub fn is_outside_build_height(&self, block_y: i32) -> bool {
        block_y < self.min_y() || block_y > self.max_y()
    }

    /// `LevelHeightAccessor#isOutsideBuildHeight(BlockPos)`.
    pub fn is_outside_build_height_pos(&self, pos: BlockPos) -> bool {
        self.is_outside_build_height(pos.y())
    }

    /// `Level.MAX_LEVEL_SIZE`: the horizontal world bound used by
    /// `Level#isInWorldBounds`.
    pub const MAX_LEVEL_SIZE: i32 = 30_000_000;

    /// `Level#isInWorldBounds(BlockPos)`.
    pub fn is_in_world_bounds(&self, pos: BlockPos) -> bool {
        self.is_inside_build_height_pos(pos)
            && pos.x() >= -Self::MAX_LEVEL_SIZE
            && pos.z() >= -Self::MAX_LEVEL_SIZE
            && pos.x() < Self::MAX_LEVEL_SIZE
            && pos.z() < Self::MAX_LEVEL_SIZE
    }

    /// `Level#isInValidBounds(BlockPos)`: build height plus valid chunk
    /// coordinates. ChunkPos validity uses the standard ±30M block bound here.
    pub fn is_in_valid_bounds(&self, pos: BlockPos) -> bool {
        self.is_in_world_bounds(pos)
    }

    /// `BlockState#getCollisionShape` for an explicit state at `pos`.
    pub fn get_block_collision_shape(
        &self,
        state: BlockState,
        pos: BlockPos,
        context: CollisionContext,
    ) -> VoxelShape {
        if state == BlockState::AIR {
            return Shapes::empty();
        }
        let Some(block) = self.palette.get(state) else {
            return Shapes::empty();
        };
        block.collision_shape(ShapeArgs {
            cluster: self,
            state: &state,
            position: &pos,
            context,
        })
    }

    /// `BlockState#getShape` for an explicit state at `pos`.
    pub fn get_block_shape(
        &self,
        state: BlockState,
        pos: BlockPos,
        context: CollisionContext,
    ) -> VoxelShape {
        if state == BlockState::AIR {
            return Shapes::empty();
        }
        let Some(block) = self.palette.get(state) else {
            return Shapes::empty();
        };
        block.shape(ShapeArgs {
            cluster: self,
            state: &state,
            position: &pos,
            context,
        })
    }

    /// `BlockState#getCollisionShape` at `pos` using the state stored there.
    pub fn get_collision_shape(&self, pos: BlockPos, context: CollisionContext) -> VoxelShape {
        let Some(state) = self.get_block_state(pos) else {
            return Shapes::empty();
        };
        self.get_block_collision_shape(state, pos, context)
    }

    pub fn block_speed_factor(&self, state: BlockState) -> f32 {
        self.palette
            .get(state)
            .map_or(1.0, |block| block.speed_factor(state))
    }

    pub fn block_jump_factor(&self, state: BlockState) -> f32 {
        self.palette
            .get(state)
            .map_or(1.0, |block| block.jump_factor(state))
    }

    pub fn block_bounce_restitution(&self, state: BlockState) -> f32 {
        self.palette
            .get(state)
            .map_or(0.0, |block| block.bounce_restitution(state))
    }

    pub fn block_suppresses_bounce(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.suppresses_bounce(state))
    }

    pub fn is_climbable(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.is_climbable(state))
    }

    pub fn is_powder_snow(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.is_powder_snow(state))
    }

    pub fn is_state_climbable(&self, state: BlockState) -> bool {
        self.is_climbable(state) || self.is_powder_snow(state)
    }

    pub fn is_water(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.is_water(state))
    }

    pub fn is_bubble_column(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.is_bubble_column(state))
    }

    pub fn block_is_fence(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.is_fence(state))
    }

    pub fn block_is_wall(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.is_wall(state))
    }

    pub fn block_is_fence_gate(&self, state: BlockState) -> bool {
        self.palette
            .get(state)
            .is_some_and(|block| block.is_fence_gate(state))
    }

    /// `BlockBehaviour#bounceOn` for a block state.
    pub fn bounce_on(&mut self, state: BlockState, pos: BlockPos, fall_distance: f64) {
        let Some(block) = self.palette.get(state) else {
            return;
        };
        block.bounce_on(BounceOnArgs {
            cluster: self,
            state: &state,
            position: &pos,
            fall_distance,
        });
    }

    fn for_each_block_collision(
        &self,
        context: CollisionContext,
        box_aabb: AABB,
        mut visitor: impl FnMut(BlockPos, VoxelShape),
    ) {
        let entity_shape = Shapes::create_from_aabb(box_aabb);
        if entity_shape.is_empty() {
            return;
        }
        let x0 = floor_i32(box_aabb.min_x - 1.0e-7) - 1;
        let x1 = floor_i32(box_aabb.max_x + 1.0e-7) + 1;
        let y0 = floor_i32(box_aabb.min_y - 1.0e-7) - 1;
        let y1 = floor_i32(box_aabb.max_y + 1.0e-7) + 1;
        let z0 = floor_i32(box_aabb.min_z - 1.0e-7) - 1;
        let z1 = floor_i32(box_aabb.max_z + 1.0e-7) + 1;
        // Cursor3D order: x varies fastest, then y, then z.
        for z in z0..=z1 {
            for y in y0..=y1 {
                if !self.is_inside_build_height(y) {
                    continue;
                }
                for x in x0..=x1 {
                    if !(-Self::MAX_LEVEL_SIZE..Self::MAX_LEVEL_SIZE).contains(&x)
                        || !(-Self::MAX_LEVEL_SIZE..Self::MAX_LEVEL_SIZE).contains(&z)
                    {
                        continue;
                    }
                    let pos = BlockPos::new(x, y, z);
                    let Some(state) = self.get_block_state(pos) else {
                        continue;
                    };
                    if state == BlockState::AIR {
                        continue;
                    }
                    let shape = self.get_block_collision_shape(state, pos, context);
                    if shape.is_empty() {
                        continue;
                    }
                    let moved = shape.move_block_pos(pos);
                    if Shapes::is_shape_full_block(&shape) {
                        if box_aabb.intersects_xyz(
                            pos.x() as f64,
                            pos.y() as f64,
                            pos.z() as f64,
                            pos.x() as f64 + 1.0,
                            pos.y() as f64 + 1.0,
                            pos.z() as f64 + 1.0,
                        ) {
                            visitor(pos, moved);
                        }
                    } else if Shapes::join_is_not_empty(&moved, &entity_shape, BooleanOp::And) {
                        visitor(pos, moved);
                    }
                }
            }
        }
    }

    /// `CollisionGetter#getBlockCollisionsFromContext`: every moved block
    /// collision shape intersecting `box_aabb`, in the same shape model as
    /// vanilla's `BlockCollisions`.
    pub fn get_block_collisions(
        &self,
        context: CollisionContext,
        box_aabb: AABB,
    ) -> Vec<VoxelShape> {
        let mut shapes = Vec::new();
        self.for_each_block_collision(context, box_aabb, |_, shape| shapes.push(shape));
        shapes
    }

    /// Alias matching `CollisionGetter#getBlockCollisions(Entity, AABB)`.
    pub fn get_block_collisions_for_box(
        &self,
        context: CollisionContext,
        box_aabb: AABB,
    ) -> Vec<VoxelShape> {
        self.get_block_collisions(context, box_aabb)
    }

    /// `CollisionGetter#findSupportingBlock(Entity, AABB)`: finds the closest
    /// block center beneath the entity box. Ties use vanilla's `Vec3i`
    /// ordering (Y, then Z, then X) and keep the larger position.
    pub fn find_supporting_block(
        &self,
        source_position: oxglt_util::math::Vec3,
        box_aabb: AABB,
    ) -> Option<BlockPos> {
        self.find_supporting_block_with_context(
            CollisionContext::empty(),
            source_position,
            box_aabb,
        )
    }

    /// Context-aware form of [`Cluster::find_supporting_block`].
    pub fn find_supporting_block_with_context(
        &self,
        context: CollisionContext,
        source_position: oxglt_util::math::Vec3,
        box_aabb: AABB,
    ) -> Option<BlockPos> {
        let mut main_support: Option<BlockPos> = None;
        let mut main_support_distance = f64::MAX;
        self.for_each_block_collision(context, box_aabb, |pos, _| {
            let distance =
                pos.dist_to_center_sqr(source_position.x, source_position.y, source_position.z);
            if distance < main_support_distance
                || (distance == main_support_distance
                    && main_support
                        .is_none_or(|main| main.compare_yzx(&pos) == core::cmp::Ordering::Less))
            {
                main_support = Some(pos);
                main_support_distance = distance;
            }
        });
        main_support
    }

    /// `Level#getEntityCollisions`: bounding-box shapes of collidable entities
    /// intersecting `test_area`.
    pub fn get_entity_collisions<E: Entity<N> + ?Sized>(
        &self,
        source: &E,
        test_area: AABB,
    ) -> Vec<VoxelShape> {
        if test_area.size() < 1.0e-7 {
            return Vec::new();
        }
        let test_area = test_area.inflate_all(1.0e-7);
        let source_id = source.raw_id();
        let source_uuid = source.get_uuid();
        let mut shapes = Vec::new();
        for entity in self.entities() {
            if (source_id != 0 && entity.raw_id() == source_id)
                || (!source_uuid.is_nil() && entity.get_uuid() == source_uuid)
            {
                continue;
            }
            if !source.can_collide_with(entity) {
                continue;
            }
            let bbox = entity.bounding_box();
            if test_area.intersects(bbox) {
                shapes.push(Shapes::create_from_aabb(bbox));
            }
        }
        shapes
    }

    /// `CollisionGetter#noBlockCollision`.
    pub fn no_block_collision(&self, context: CollisionContext, box_aabb: AABB) -> bool {
        self.get_block_collisions(context, box_aabb).is_empty()
    }

    /// Sets the block state and returns the previous state, or `None` when
    /// `pos.y()` is outside the chunk's vertical range. The containing chunk
    /// is created on demand as a ticking chunk. (Vanilla's `Level#setBlock`
    /// loads an unloaded chunk as *lazy* via an `UNKNOWN` ticket at level 33;
    /// with no ticket system here, on-demand creation defaults to ticking so
    /// edits simulate immediately. Use [`Cluster::get_or_create_lazy_chunk`] or
    /// [`Cluster::demote_chunk`] to model a lazy chunk explicitly.)
    ///
    /// This is the raw storage write; it does not run block hooks or notify
    /// neighbors. Use [`Cluster::set_block`] for `Level#setBlock` semantics.
    pub fn set_block_state(&mut self, pos: BlockPos, state: BlockState) -> Option<BlockState> {
        Chunk::<N>::section_index(pos.y())?;

        self.get_or_create_chunk(pos.chunk_pos())
            .set_block_state(pos, state)
    }

    /// `Level#setBlock(pos, state, flags)`. Runs the block-entity removal
    /// side effects, `onRemove`/`onPlace`, neighbor updates when flag `1` is
    /// set, and neighbor shape updates unless flag `16` is set. Flag `64`
    /// marks piston moves. Returns `false` when the position is out of range
    /// or the state is unchanged, matching vanilla.
    pub fn set_block(&mut self, pos: BlockPos, state: BlockState, flags: u32) -> bool {
        self.set_block_with_limit(pos, state, flags, UPDATE_LIMIT)
    }

    /// `Level#setBlock(pos, state, flags, updateLimit)`.
    fn set_block_with_limit(
        &mut self,
        pos: BlockPos,
        state: BlockState,
        flags: u32,
        update_limit: u32,
    ) -> bool {
        let Some(old_state) = self.set_block_state(pos, state) else {
            return false;
        };
        if old_state == state {
            return false;
        }

        let moved_by_piston = (flags & UPDATE_MOVE_BY_PISTON) != 0;
        let block_changed = !self.same_block(old_state, state);

        // `LevelChunk#setBlockState`: when the block type changes and the old
        // block owned a block entity, run its `preRemoveSideEffects` (unless
        // the write skips side effects), then remove the entity.
        if block_changed
            && self
                .palette
                .get(old_state)
                .is_some_and(|block| block.has_block_entity(old_state))
        {
            if (flags & UPDATE_SKIP_BLOCK_ENTITY_SIDEEFFECTS) == 0 {
                self.pre_remove_block_entity(pos, &old_state);
            }
            self.remove_block_entity(pos);
        }

        // `LevelChunk#setBlockState`: `affectNeighborsAfterRemoval` only runs
        // when the block type changes with neighbor updates or a piston move.
        if block_changed
            && ((flags & UPDATE_NEIGHBORS) != 0 || moved_by_piston)
            && let Some(old_block) = self.palette.get(old_state)
        {
            old_block.on_remove(OnRemoveArgs {
                cluster: self,
                state: &old_state,
                new_state: &state,
                position: &pos,
                moved_by_piston,
                flags,
            });
        }

        // `LevelChunk#setBlockState`: if the removal hook changed the block at
        // this position, the write is dropped before `onPlace`.
        let current_block_state = self.get_block_state(pos);
        if !current_block_state.is_some_and(|current| self.same_block(current, state)) {
            return false;
        }

        if (flags & UPDATE_SKIP_ON_PLACE) == 0
            && let Some(new_block) = self.palette.get(state)
        {
            new_block.on_place(OnPlaceArgs {
                cluster: self,
                state: &state,
                old_state: &old_state,
                position: &pos,
                moved_by_piston,
                flags,
            });
        }

        // `Level#setBlock` re-reads the state after `onPlace`; if the hook
        // replaced it again (e.g. an observer clearing POWERED, or TNT priming
        // itself), the outer call skips all neighbor and shape updates.
        if self.get_block_state(pos) != Some(state) {
            return true;
        }

        if (flags & UPDATE_NEIGHBORS) != 0 {
            self.update_neighbors_at(pos, old_state);
        }

        // `Level#setBlock`: shape updates run unless `UPDATE_KNOWN_SHAPE` is
        // set. The flags passed on clear both `UPDATE_NEIGHBORS` and
        // `UPDATE_SUPPRESS_DROPS` (`flags & -34`).
        if (flags & UPDATE_KNOWN_SHAPE) == 0 && update_limit > 0 {
            let shape_flags = flags & !(UPDATE_NEIGHBORS | UPDATE_SUPPRESS_DROPS);
            let shape_limit = update_limit - 1;
            self.update_indirect_neighbour_shapes_with_limit(
                pos,
                old_state,
                shape_flags,
                shape_limit,
            );
            self.update_neighbour_shapes_with_limit(pos, state, shape_flags, shape_limit);
            self.update_indirect_neighbour_shapes_with_limit(pos, state, shape_flags, shape_limit);
        }

        true
    }

    /// `BlockState#updateNeighbourShapes(LevelAccessor, BlockPos, int)`.
    pub fn update_neighbour_shapes(&mut self, pos: BlockPos, state: BlockState, flags: u32) {
        self.update_neighbour_shapes_with_limit(pos, state, flags, UPDATE_LIMIT);
    }

    /// `BlockState#updateNeighbourShapes(..., int updateLimit)`: sends a shape
    /// update from `pos` to each of its six neighbours in `UPDATE_SHAPE_ORDER`.
    fn update_neighbour_shapes_with_limit(
        &mut self,
        pos: BlockPos,
        state: BlockState,
        flags: u32,
        update_limit: u32,
    ) {
        for direction in UPDATE_SHAPE_ORDER {
            self.neighbor_shape_changed(
                direction.opposite(),
                pos.relative(direction),
                pos,
                state,
                flags,
                update_limit,
            );
        }
    }

    /// `LevelAccessor#neighborShapeChanged`: queues a shape update for `pos`.
    pub fn neighbor_shape_changed(
        &mut self,
        direction_to_neighbour: Direction,
        pos: BlockPos,
        neighbor_pos: BlockPos,
        neighbor_state: BlockState,
        flags: u32,
        update_limit: u32,
    ) {
        self.add_and_run_neighbor_update(NeighborUpdate::ShapeUpdate {
            pos,
            direction_to_neighbour,
            neighbor_pos,
            neighbor_state,
            flags,
            update_limit,
        });
    }

    /// `BlockState#updateIndirectNeighbourShapes(LevelAccessor, BlockPos, int)`.
    pub fn update_indirect_neighbour_shapes(
        &mut self,
        pos: BlockPos,
        state: BlockState,
        flags: u32,
    ) {
        self.update_indirect_neighbour_shapes_with_limit(pos, state, flags, UPDATE_LIMIT);
    }

    /// `BlockState#updateIndirectNeighbourShapes(..., int updateLimit)`.
    fn update_indirect_neighbour_shapes_with_limit(
        &mut self,
        pos: BlockPos,
        state: BlockState,
        flags: u32,
        update_limit: u32,
    ) {
        if let Some(block) = self.palette.get(state) {
            block.update_indirect_neighbour_shapes(UpdateIndirectNeighbourShapesArgs {
                cluster: self,
                state: &state,
                position: &pos,
                flags,
                update_limit,
            });
        }
    }

    /// `Block#updateFromNeighbourShapes`: folds `updateShape` over the six
    /// neighbours in `UPDATE_SHAPE_ORDER` without writing to the world.
    pub fn update_from_neighbour_shapes(&mut self, pos: BlockPos, state: BlockState) -> BlockState {
        let mut new_state = state;
        for direction in UPDATE_SHAPE_ORDER {
            let neighbor_pos = pos.relative(direction);
            let neighbor_state = self
                .get_block_state(neighbor_pos)
                .unwrap_or(BlockState::AIR);
            let Some(block) = self.palette.get(new_state) else {
                continue;
            };
            new_state = block.update_shape(UpdateShapeArgs {
                cluster: self,
                state: &new_state,
                position: &pos,
                direction_to_neighbour: direction,
                neighbor_pos: &neighbor_pos,
                neighbor_state: &neighbor_state,
            });
        }
        new_state
    }

    /// `BlockState#is(Block)`: whether two states share a block implementation.
    /// Compares the trait-object pointers like `Cluster::tick_block`'s
    /// scheduled-tick check; unregistered states only match themselves.
    pub fn same_block(&self, a: BlockState, b: BlockState) -> bool {
        if a == b {
            return true;
        }
        match (self.palette.get(a), self.palette.get(b)) {
            (Some(a), Some(b)) => core::ptr::eq(a, b),
            _ => false,
        }
    }

    /// Runs the entity's `preRemoveSideEffects` with the entity moved out of
    /// its slot, then marks it removed and puts it back for the next pass to
    /// drop. Slot indices stay valid across the call: only the block-entity
    /// pass removes slots, and it never runs reentrantly.
    fn pre_remove_block_entity(&mut self, pos: BlockPos, old_state: &BlockState) {
        for i in 0..self.block_entities.len() {
            let Some(entity) = self.block_entities[i].as_ref() else {
                continue;
            };
            if entity.is_removed() || entity.pos() != pos {
                continue;
            }
            let mut entity = self.block_entities[i].take().unwrap();
            entity.pre_remove_side_effects(PreRemoveSideEffectsArgs {
                cluster: self,
                state: old_state,
                position: &pos,
            });
            entity.set_removed();
            self.block_entities[i] = Some(entity);
            return;
        }
        if let Some(index) = self
            .pending_block_entities
            .iter()
            .position(|entity| !entity.is_removed() && entity.pos() == pos)
        {
            let mut entity = self.pending_block_entities.remove(index);
            entity.pre_remove_side_effects(PreRemoveSideEffectsArgs {
                cluster: self,
                state: old_state,
                position: &pos,
            });
            entity.set_removed();
            self.pending_block_entities.push(entity);
        }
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
        for direction in NEIGHBOR_UPDATE_ORDER {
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
            self.neighbor_added.push((update, self.neighbor_depth));
            return;
        }
        self.neighbor_running = true;
        self.neighbor_pending.push((update, 0));
        self.run_neighbor_updates();
        self.neighbor_running = false;
    }

    fn run_neighbor_updates(&mut self) {
        loop {
            // `CollectingNeighborUpdater#runUpdates`: commit updates queued
            // during the previous operation in call order.
            if !self.neighbor_added.is_empty() {
                let added = core::mem::take(&mut self.neighbor_added);
                for update in added.into_iter().rev() {
                    self.neighbor_pending.push(update);
                }
            }
            let Some((update, depth)) = self.neighbor_pending.pop() else {
                break;
            };
            if depth >= MAX_NEIGHBOR_UPDATE_DEPTH {
                continue;
            }
            self.neighbor_depth = depth + 1;

            match update {
                NeighborUpdate::Neighbors { pos, source } => {
                    // Push reversed so neighbors pop in
                    // `NeighborUpdater.UPDATE_ORDER`.
                    for direction in NEIGHBOR_UPDATE_ORDER.iter().rev() {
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
                NeighborUpdate::ShapeUpdate {
                    pos,
                    direction_to_neighbour,
                    neighbor_pos,
                    neighbor_state,
                    flags,
                    update_limit,
                } => {
                    let Some(current_state) = self.get_block_state(pos) else {
                        continue;
                    };
                    let Some(block) = self.palette.get(current_state) else {
                        continue;
                    };
                    // `NeighborUpdater#executeShapeUpdate`: flag 128 skips
                    // shape updates to redstone wire.
                    if (flags & UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE) != 0
                        && block.is_redstone_wire(current_state)
                    {
                        continue;
                    }
                    let new_state = block.update_shape(UpdateShapeArgs {
                        cluster: self,
                        state: &current_state,
                        position: &pos,
                        direction_to_neighbour,
                        neighbor_pos: &neighbor_pos,
                        neighbor_state: &neighbor_state,
                    });
                    if new_state != current_state {
                        if new_state == BlockState::AIR {
                            // `Block.updateOrDestroy` -> `destroyBlock`, which
                            // replaces the block with flag 3.
                            self.set_block_with_limit(
                                pos,
                                BlockState::AIR,
                                UPDATE_NEIGHBORS | UPDATE_CLIENTS,
                                update_limit,
                            );
                        } else {
                            self.set_block_with_limit(
                                pos,
                                new_state,
                                flags & !UPDATE_SUPPRESS_DROPS,
                                update_limit,
                            );
                        }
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

    /// `LevelReader#getBlockState(pos).instrument()`: the note block instrument
    /// declared by the block at `pos` via `Properties#instrument`. Air and
    /// unregistered states use the default HARP instrument.
    pub fn instrument_at(&self, pos: BlockPos) -> crate::block::NoteBlockInstrument {
        let Some(state) = self.get_block_state(pos) else {
            return crate::block::NoteBlockInstrument::Harp;
        };
        self.palette
            .get(state)
            .map_or(crate::block::NoteBlockInstrument::Harp, |block| {
                block.instrument(state)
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
        let key = self.block_type_key(block_state);
        self.block_ticks
            .schedule_keyed(ticks_after, priority, pos, key, block_state);
    }

    fn block_type_key(&self, block_state: BlockState) -> BlockTypeKey {
        match self.palette.block_type_id(block_state) {
            Some(id) => BlockTypeKey::Registered(id),
            None => BlockTypeKey::Unregistered(block_state.raw()),
        }
    }

    pub fn schedule_block_tick_normal(
        &mut self,
        pos: BlockPos,
        block_state: BlockState,
        ticks_after: usize,
    ) {
        self.schedule_block_tick(pos, block_state, ticks_after, TickPriority::Normal);
    }

    /// `LevelTicks#willTickThisTick`: whether a tick for the block type of
    /// `block_state` at `pos` is due to run on the current tick.
    pub fn will_tick_this_tick(&self, pos: BlockPos, block_state: BlockState) -> bool {
        let key = self.block_type_key(block_state);
        self.block_ticks.will_tick_keyed(pos, &key)
    }

    /// Whether a block tick for the block type of `block_state` at `pos` is
    /// still pending. Like vanilla's `LevelTicks#hasScheduledTick(pos, block)`,
    /// the key is the block implementation, not the full block state.
    pub fn has_scheduled_block_tick(&self, pos: BlockPos, block_state: BlockState) -> bool {
        let key = self.block_type_key(block_state);
        self.block_ticks.has_scheduled_keyed(pos, &key)
    }

    /// Number of pending block ticks across all positions.
    pub fn pending_block_ticks(&self) -> usize {
        self.block_ticks.len()
    }

    /// `Level#blockEvent` / `ServerLevel#blockEvent`: queue a block event to
    /// run on a later tick. Identical events (same position, block type and
    /// parameters) are queued once, like vanilla's `ObjectLinkedOpenHashSet`.
    pub fn add_block_event(&mut self, pos: BlockPos, block: BlockState, id: i32, param: i32) {
        let duplicate = self.block_events.iter().any(|event| {
            event.pos == pos
                && event.id == id
                && event.param == param
                && self.same_block(event.block, block)
        });
        if !duplicate {
            self.block_events.push(BlockEventData {
                pos,
                block,
                id,
                param,
            });
        }
    }

    /// Number of pending block events.
    pub fn pending_block_events(&self) -> usize {
        self.block_events.len()
    }

    /// Number of live block entities (registered and pending), for callers
    /// that settle the world until every transient entity finishes.
    pub fn block_entity_count(&self) -> usize {
        self.block_entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .filter(|entity| !entity.is_removed())
            .count()
            + self
                .pending_block_entities
                .iter()
                .filter(|entity| !entity.is_removed())
                .count()
    }

    /// `ServerLevel#isHandlingTick`: true while the scheduled-tick and
    /// block-event passes run, false for the entity/block-entity passes and
    /// outside `tick`.
    pub fn is_handling_tick(&self) -> bool {
        self.handling_tick
    }

    /// `ServerLevel#runBlockEvents`: drain the queue, running events queued
    /// during the pass in the same pass. Events whose chunk is not loaded for
    /// block ticking are rescheduled for the next tick.
    fn run_block_events(&mut self) {
        let mut reschedule = Vec::new();
        while !self.block_events.is_empty() {
            let event = self.block_events.remove(0);
            if self.should_tick_blocks_at(event.pos) {
                self.do_block_event(event);
            } else {
                reschedule.push(event);
            }
        }
        self.block_events.extend(reschedule);
    }

    /// `ServerLevel#doBlockEvent`: re-read the state and only dispatch when it
    /// still belongs to the event's block, like `BlockState#is(Block)`.
    fn do_block_event(&mut self, event: BlockEventData) {
        let Some(state) = self.get_block_state(event.pos) else {
            return;
        };
        if !self.same_block(state, event.block) {
            return;
        }
        let Some(block) = self.palette.get(state) else {
            return;
        };
        block.trigger_event(TriggerEventArgs {
            cluster: self,
            state: &state,
            position: &event.pos,
            id: event.id,
            param: event.param,
        });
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

    /// `ServerLevel#shouldTickBlocksAt`: whether the chunk containing `pos` is
    /// loaded and ticking. In 26.3 this is `DistanceManager#inBlockTickingRange`
    /// (a simulation-distance ticket check); with no ticket system here it is
    /// the chunk's explicit ticking state, so a lazy chunk does not tick.
    pub fn should_tick_blocks_at(&self, pos: BlockPos) -> bool {
        self.is_chunk_ticking(pos.chunk_pos())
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
            // The block entity is out of its slot for its own tick; vanilla's
            // `setRemoved` reaches the same object through the chunk map, so
            // mark it when the tick returns.
            self.ticking_removal = true;
        }
    }

    /// `LevelChunk#getBlockEntity` with `EntityCreationType.CHECK`: the live
    /// block entity at `pos`, without creating one. Removed entities read as
    /// absent, like vanilla dropping them from the chunk map.
    pub fn get_block_entity(&self, pos: BlockPos) -> Option<&dyn BlockEntity<N>> {
        self.block_entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_block_entities.iter().map(|entity| &**entity))
            .find(|entity| !entity.is_removed() && entity.pos() == pos)
    }

    /// Finds a live entity at `pos` by concrete type across both block
    /// entities and regular entities.
    pub fn find_entity_at<T: 'static>(&self, pos: BlockPos) -> Option<&T> {
        self.block_entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_block_entities.iter().map(|entity| &**entity))
            .filter(|entity| !entity.is_removed() && entity.pos() == pos)
            .find_map(|entity| entity.as_any().downcast_ref::<T>())
            .or_else(|| {
                self.entities()
                    .filter(|entity| entity.pos() == pos)
                    .find_map(|entity| entity.as_any().downcast_ref::<T>())
            })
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

    /// `ServerLevel#getNextEntityId`: returns the next non-zero integer entity
    /// id (eid), skipping ids currently in use and wrapping like
    /// `AtomicInteger#incrementAndGet`.
    pub fn get_next_entity_id(&self) -> i32 {
        let mut id = 0;
        while id == 0 || self.has_entity_with_id(id) {
            id = self
                .entity_id_counter
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_add(1);
        }
        id
    }

    /// Whether a live entity with the given integer entity id is registered
    /// (including entities queued during the entity pass and the entity moved
    /// out for its own tick).
    pub fn has_entity_with_id(&self, id: i32) -> bool {
        if id == 0 {
            return false;
        }
        if self.ticking_entity_id == Some(id) {
            return true;
        }
        self.entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_entities.iter().map(|entity| &**entity))
            .any(|entity| !entity.is_removed() && entity.raw_id() == id)
    }

    /// Registers an entity, like `ServerLevel#addFreshEntity`. Multiple
    /// entities may share a position; each is ticked once per tick in
    /// registration order. Entities registered during the entity pass are
    /// queued and first tick on the next pass.
    ///
    /// Loading/registration assigns the integer entity id via
    /// [`Cluster::get_next_entity_id`] if it is still `0`, matching vanilla's
    /// `Entity` constructor calling `Level#getNextEntityId`. Like vanilla, an
    /// entity whose UUID is already registered is rejected and returns
    /// `false`. Minimal entities without
    /// [`EntityData`](crate::entity::EntityData) report the nil UUID and are
    /// not subject to the UUID duplicate check.
    pub fn add_entity(&mut self, mut entity: Box<dyn Entity<N>>) -> bool {
        if entity.raw_id() == 0 {
            let id = self.get_next_entity_id();
            entity.set_id(id);
        } else if self.has_entity_with_id(entity.raw_id()) {
            return false;
        }
        let uuid = entity.get_uuid();
        if !uuid.is_nil() && self.is_entity_uuid_registered(uuid) {
            return false;
        }
        entity.clear_removed();
        if self.ticking_entities {
            self.pending_entities.push(entity);
        } else {
            self.entities.push(Some(entity));
        }
        true
    }

    fn is_entity_uuid_registered(&self, uuid: Uuid) -> bool {
        if self.ticking_entity_uuid == Some(uuid) {
            return true;
        }
        self.entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_entities.iter().map(|entity| &**entity))
            .any(|entity| !entity.is_removed() && entity.get_uuid() == uuid)
    }

    /// Marks the entity or entities at `pos` removed, like
    /// `Entity#discard`. They stop ticking immediately and are dropped on the
    /// next entity pass.
    pub fn remove_entity(&mut self, pos: BlockPos) {
        for slot in &mut self.entities {
            if let Some(entity) = slot.as_deref_mut()
                && !entity.is_removed()
                && entity.pos() == pos
            {
                entity.set_removed();
            }
        }
        for entity in &mut self.pending_entities {
            if !entity.is_removed() && entity.pos() == pos {
                entity.set_removed();
            }
        }
        if self.ticking_entity_pos == Some(pos) {
            // The entity is out of its slot for its own tick; vanilla's
            // `setRemoved` reaches the same object through the entity list.
            self.ticking_entity_removal = true;
        }
    }

    /// Marks the entity with `uuid` removed, like `Entity#discard`. Returns
    /// whether a live entity matched.
    pub fn remove_entity_by_uuid(&mut self, uuid: Uuid) -> bool {
        let mut removed = false;
        for slot in &mut self.entities {
            if let Some(entity) = slot.as_deref_mut()
                && !entity.is_removed()
                && entity.get_uuid() == uuid
            {
                entity.set_removed();
                removed = true;
            }
        }
        for entity in &mut self.pending_entities {
            if !entity.is_removed() && entity.get_uuid() == uuid {
                entity.set_removed();
                removed = true;
            }
        }
        if self.ticking_entity_uuid == Some(uuid) {
            // The entity is out of its slot for its own tick; vanilla's
            // `setRemoved` reaches the same object through the entity map.
            self.ticking_entity_removal = true;
            removed = true;
        }
        removed
    }

    /// `ServerLevel#getEntity(UUID)` for live entities (registered and
    /// pending). Removed entities read as absent.
    pub fn get_entity_by_uuid(&self, uuid: Uuid) -> Option<&dyn Entity<N>> {
        self.entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_entities.iter().map(|entity| &**entity))
            .find(|entity| !entity.is_removed() && entity.get_uuid() == uuid)
    }

    /// Alias for [`Cluster::get_entity_by_uuid`].
    pub fn entity_by_uuid(&self, uuid: Uuid) -> Option<&dyn Entity<N>> {
        self.get_entity_by_uuid(uuid)
    }

    /// Alias for [`Cluster::get_entity_by_uuid`].
    pub fn find_entity_by_uuid(&self, uuid: Uuid) -> Option<&dyn Entity<N>> {
        self.get_entity_by_uuid(uuid)
    }

    /// `ServerLevel#getEntity(int)`: looks up a live entity by its integer
    /// entity id (eid).
    pub fn get_entity_by_id(&self, id: i32) -> Option<&dyn Entity<N>> {
        if id == 0 {
            return None;
        }
        self.entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_entities.iter().map(|entity| &**entity))
            .find(|entity| !entity.is_removed() && entity.raw_id() == id)
    }

    /// Alias for [`Cluster::get_entity_by_id`].
    pub fn entity_by_id(&self, id: i32) -> Option<&dyn Entity<N>> {
        self.get_entity_by_id(id)
    }

    /// Alias for [`Cluster::get_entity_by_id`].
    pub fn find_entity_by_id(&self, id: i32) -> Option<&dyn Entity<N>> {
        self.get_entity_by_id(id)
    }

    /// Mutable [`Cluster::get_entity_by_uuid`].
    pub fn get_entity_mut_by_uuid(&mut self, uuid: Uuid) -> Option<&mut (dyn Entity<N> + '_)> {
        for slot in &mut self.entities {
            if let Some(entity) = slot.as_deref_mut()
                && !entity.is_removed()
                && entity.get_uuid() == uuid
            {
                return Some(entity);
            }
        }
        for entity in &mut self.pending_entities {
            if !entity.is_removed() && entity.get_uuid() == uuid {
                return Some(&mut **entity);
            }
        }
        None
    }

    /// Alias for [`Cluster::get_entity_mut_by_uuid`].
    pub fn entity_by_uuid_mut(&mut self, uuid: Uuid) -> Option<&mut (dyn Entity<N> + '_)> {
        self.get_entity_mut_by_uuid(uuid)
    }

    /// Mutable [`Cluster::get_entity_by_id`].
    pub fn get_entity_mut_by_id(&mut self, id: i32) -> Option<&mut (dyn Entity<N> + '_)> {
        if id == 0 {
            return None;
        }
        for slot in &mut self.entities {
            if let Some(entity) = slot.as_deref_mut()
                && !entity.is_removed()
                && entity.raw_id() == id
            {
                return Some(entity);
            }
        }
        for entity in &mut self.pending_entities {
            if !entity.is_removed() && entity.raw_id() == id {
                return Some(&mut **entity);
            }
        }
        None
    }

    /// Alias for [`Cluster::get_entity_mut_by_id`].
    pub fn entity_by_id_mut(&mut self, id: i32) -> Option<&mut (dyn Entity<N> + '_)> {
        self.get_entity_mut_by_id(id)
    }

    /// Marks the entity with integer entity id `id` removed, like
    /// `Entity#discard`. Returns whether a live entity matched.
    pub fn remove_entity_by_id(&mut self, id: i32) -> bool {
        if id == 0 {
            return false;
        }
        let mut removed = false;
        for slot in &mut self.entities {
            if let Some(entity) = slot.as_deref_mut()
                && !entity.is_removed()
                && entity.raw_id() == id
            {
                entity.set_removed();
                removed = true;
            }
        }
        for entity in &mut self.pending_entities {
            if !entity.is_removed() && entity.raw_id() == id {
                entity.set_removed();
                removed = true;
            }
        }
        if self.ticking_entity_id == Some(id) {
            self.ticking_entity_removal = true;
            removed = true;
        }
        removed
    }

    /// The live entity at `pos`, without creating one. Removed entities read
    /// as absent.
    pub fn get_entity(&self, pos: BlockPos) -> Option<&dyn Entity<N>> {
        self.entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_entities.iter().map(|entity| &**entity))
            .find(|entity| !entity.is_removed() && entity.pos() == pos)
    }

    /// Mutable [`Cluster::get_entity`].
    pub fn get_entity_mut(&mut self, pos: BlockPos) -> Option<&mut (dyn Entity<N> + '_)> {
        for slot in &mut self.entities {
            if let Some(entity) = slot.as_deref_mut()
                && !entity.is_removed()
                && entity.pos() == pos
            {
                return Some(entity);
            }
        }
        for entity in &mut self.pending_entities {
            if !entity.is_removed() && entity.pos() == pos {
                return Some(&mut **entity);
            }
        }
        None
    }

    /// Iterates over all live entities (registered and pending) in
    /// registration order. Used by read-only clients such as the renderer.
    pub fn entities(&self) -> impl Iterator<Item = &dyn Entity<N>> {
        self.entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .chain(self.pending_entities.iter().map(|entity| &**entity))
            .filter(|entity| !entity.is_removed())
    }

    /// Number of live entities (registered and pending), for callers that
    /// settle the world until every transient entity finishes.
    pub fn entity_count(&self) -> usize {
        self.entities
            .iter()
            .filter_map(|slot| slot.as_deref())
            .filter(|entity| !entity.is_removed())
            .count()
            + self
                .pending_entities
                .iter()
                .filter(|entity| !entity.is_removed())
                .count()
    }

    pub fn tick(&mut self) {
        // `ServerLevel#tick` advances the game time, then handles pending ticks
        // before ticking the chunk source, block events, entities and block
        // entities. `handlingTick` stays true through the block-event pass.
        self.game_time = self.game_time.saturating_add(1);
        self.handling_tick = true;
        // `LevelTicks` gates collection on its `tickCheck`
        // (`ServerLevel#isPositionTickingWithEntitiesLoaded`): a scheduled tick
        // in a loaded-but-lazy chunk is not collected and stays pending, with
        // its original trigger tick and order, until the chunk ticks. Defer
        // exactly those ticks. Ticks in ticking chunks run; ticks whose chunk
        // has been unloaded fall through to `tick_block`, which drops them as
        // stale (vanilla unregisters the chunk's tick container on unload).
        let chunks = &self.chunks;
        let schedules =
            self.block_ticks
                .tick_limited_deferring(MAX_SCHEDULED_TICKS_PER_TICK, |pos| {
                    chunks
                        .get(&pos.chunk_pos())
                        .is_some_and(|loaded| loaded.ticking == ChunkTicking::Lazy)
                });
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
        // `ServerLevel#tick` runs the chunk source and entities between the
        // block events and `Level#tickBlockEntities`; the chunk source system
        // does not exist here yet, so entities tick before block entities.
        self.run_block_events();
        self.handling_tick = false;
        self.tick_entities();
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

    /// `ServerLevel#tickNonPassenger` over the registered entity list: promote
    /// pending entities, then walk in registration order, dropping removed
    /// entries and ticking the rest whose chunk is loaded for ticking.
    fn tick_entities(&mut self) {
        self.ticking_entities = true;
        if !self.pending_entities.is_empty() {
            self.entities
                .extend(self.pending_entities.drain(..).map(Some));
        }

        let mut i = 0;
        while i < self.entities.len() {
            let Some((pos, removed)) = self.entities[i]
                .as_ref()
                .map(|entity| (entity.pos(), entity.is_removed()))
            else {
                i += 1;
                continue;
            };
            if removed {
                self.entities.remove(i);
                continue;
            }

            if self.should_tick_blocks_at(pos) {
                // Move the entity out of its slot so its tick can borrow the
                // whole cluster while the rest of the list stays reachable.
                let mut entity = self.entities[i].take().unwrap();
                self.ticking_entity_pos = Some(pos);
                self.ticking_entity_uuid = Some(entity.get_uuid());
                self.ticking_entity_id = Some(entity.raw_id());
                entity.common_tick();
                entity.tick(EntityTickArgs {
                    cluster: self,
                    position: &pos,
                });
                self.ticking_entity_pos = None;
                self.ticking_entity_uuid = None;
                self.ticking_entity_id = None;

                // Removals that could not reach the entity while it was out:
                // `remove_entity` at its position, or its chunk being unloaded.
                let deferred_removal = self.ticking_entity_removal
                    || !self.chunks.contains_key(&entity.chunk_position());
                self.ticking_entity_removal = false;
                if deferred_removal {
                    entity.set_removed();
                }
                self.entities[i] = Some(entity);
            }
            i += 1;
        }
        self.ticking_entities = false;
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
mod tests;
