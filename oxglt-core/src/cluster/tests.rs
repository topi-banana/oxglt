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

static MULTI_STATE_SEEN: AtomicUsize = AtomicUsize::new(usize::MAX);

struct MultiStateBlock;

impl<const N: usize> Block<N> for MultiStateBlock {
    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        MULTI_STATE_SEEN.store(args.state.raw() as usize, Ordering::Relaxed);
    }
}

#[test]
fn scheduled_ticks_are_keyed_by_block_type_not_block_state() {
    MULTI_STATE_SEEN.store(usize::MAX, Ordering::Relaxed);
    let mut palette = Palette::new();
    let state_a = BlockState::new(3);
    let state_b = BlockState::new(4);
    palette.register(state_a, &MultiStateBlock);
    palette.register(state_b, &MultiStateBlock);
    let mut cluster = Cluster::<24>::new(palette);

    let pos = BlockPos::new(0, 0, 0);
    // Vanilla's `LevelTicks` keys block ticks by block type. A tick scheduled
    // under one state stays pending and is visible under another state of the
    // same block type (and scheduling it again is a no-op).
    cluster.set_block_state(pos, state_b).unwrap();
    cluster.schedule_block_tick_normal(pos, state_a, 1);
    assert!(cluster.has_scheduled_block_tick(pos, state_a));
    assert!(cluster.has_scheduled_block_tick(pos, state_b));
    cluster.schedule_block_tick_normal(pos, state_b, 1);
    assert_eq!(cluster.pending_block_ticks(), 1);

    cluster.tick();
    assert_eq!(MULTI_STATE_SEEN.load(Ordering::Relaxed), 4);
    assert!(!cluster.has_scheduled_block_tick(pos, state_a));
    assert!(!cluster.has_scheduled_block_tick(pos, state_b));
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

    fn as_any(&self) -> &dyn core::any::Any {
        self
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
    let action: OnTick<24> = Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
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

    fn as_any(&self) -> &dyn core::any::Any {
        self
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
    let action: OnTick<24> = Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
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
    let action: OnTick<24> = Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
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
    let action: OnTick<24> = Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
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
    let action: OnTick<24> = Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _, _| {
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
    let action: OnTick<24> = Rc::new(RefCell::new(move |_: &mut Cluster<'_, 24>, pos, state| {
        action_seen.borrow_mut().push((pos, state));
    }));
    entity.on_tick = Some(action);
    cluster.add_block_entity(Box::new(entity));

    // `BoundTickingBlockEntity` re-reads the state from chunk storage.
    cluster.set_block_state(pos, BlockState::new(9)).unwrap();
    cluster.tick();
    assert_eq!(*seen.borrow(), [(pos, BlockState::new(9))]);
}

/// A block whose scheduled tick writes a marker block, so a test can observe
/// that the tick ran without a shared static counter (tests run in parallel).
struct MarkerTickBlock;
const MARKER: BlockState = BlockState::new(99);
const MARKER_POS: BlockPos = BlockPos::new(0, 64, 0);

impl<const N: usize> Block<N> for MarkerTickBlock {
    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        args.cluster.set_block_state(MARKER_POS, MARKER);
    }
}

fn marker_cluster<const N: usize>() -> Cluster<'static, N> {
    let mut palette = Palette::new();
    palette.register(BlockState::new(1), &MarkerTickBlock);
    Cluster::new(palette)
}

fn marker_ran<const N: usize>(cluster: &Cluster<'_, N>) -> bool {
    cluster.get_block_state(MARKER_POS) == Some(MARKER)
}

#[test]
fn lazy_chunks_defer_scheduled_ticks_until_promoted() {
    let mut cluster = marker_cluster::<24>();
    let chunk = ChunkPos::new(0, 0);
    let pos = BlockPos::new(0, 0, 0);
    cluster.get_or_create_lazy_chunk(chunk);
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();
    cluster.schedule_block_tick_normal(pos, BlockState::new(1), 1);

    // Writing a block into a lazy chunk does not promote it.
    assert_eq!(cluster.chunk_ticking(chunk), Some(ChunkTicking::Lazy));
    assert!(!cluster.should_tick_blocks_at(pos));

    // The tick is due but deferred: it stays pending and does not run.
    for _ in 0..3 {
        cluster.tick();
        assert!(!marker_ran(&cluster));
        assert!(cluster.has_scheduled_block_tick(pos, BlockState::new(1)));
    }

    // Promotion runs the deferred tick on the next tick.
    assert!(cluster.promote_chunk(chunk));
    assert!(cluster.should_tick_blocks_at(pos));
    cluster.tick();
    assert!(marker_ran(&cluster));
    assert!(!cluster.has_scheduled_block_tick(pos, BlockState::new(1)));
}

#[test]
fn lazy_chunks_keep_every_deferred_tick() {
    let mut cluster = marker_cluster::<24>();
    let chunk = ChunkPos::new(0, 0);
    cluster.get_or_create_lazy_chunk(chunk);
    // Two scheduled ticks in the same lazy chunk, both deferred.
    let a = BlockPos::new(0, 0, 0);
    let b = BlockPos::new(1, 0, 0);
    cluster.set_block_state(a, BlockState::new(1)).unwrap();
    cluster.set_block_state(b, BlockState::new(1)).unwrap();
    cluster.schedule_block_tick_normal(a, BlockState::new(1), 1);
    cluster.schedule_block_tick_normal(b, BlockState::new(1), 2);

    cluster.tick();
    cluster.tick();
    assert!(cluster.has_scheduled_block_tick(a, BlockState::new(1)));
    assert!(cluster.has_scheduled_block_tick(b, BlockState::new(1)));
    assert!(!marker_ran(&cluster));

    cluster.promote_chunk(chunk);
    cluster.tick();
    cluster.tick();
    assert!(!cluster.has_scheduled_block_tick(a, BlockState::new(1)));
    assert!(!cluster.has_scheduled_block_tick(b, BlockState::new(1)));
    assert!(marker_ran(&cluster));
}

#[test]
fn lazy_chunks_do_not_tick_block_entities_but_keep_them() {
    let log = TickLog::default();
    let pos = BlockPos::new(0, 0, 0);
    let mut cluster = Cluster::<24>::default();
    cluster.get_or_create_lazy_chunk(pos.chunk_pos());
    cluster.add_block_entity(TestEntity::boxed(pos, 0, &log));

    // The entity is queryable in a lazy chunk but does not tick.
    cluster.tick();
    cluster.tick();
    assert!(log.borrow().is_empty());
    assert!(cluster.get_block_entity(pos).is_some());

    // Promotion resumes ticking on the next pass.
    cluster.promote_chunk(pos.chunk_pos());
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1)]);
}

#[test]
fn demoting_a_chunk_stops_and_defers_ticks_until_repromoted() {
    let log = TickLog::default();
    let pos = BlockPos::new(0, 0, 0);
    let mut cluster = marker_cluster::<24>();
    cluster.get_or_create_chunk(pos.chunk_pos());
    cluster.add_block_entity(TestEntity::boxed(pos, 0, &log));
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();
    cluster.schedule_block_tick_normal(pos, BlockState::new(1), 1);

    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1)]);
    assert!(marker_ran(&cluster));

    // Demote: block entities stop ticking and a newly scheduled tick is deferred.
    assert!(cluster.demote_chunk(pos.chunk_pos()));
    assert!(!cluster.should_tick_blocks_at(pos));
    cluster.schedule_block_tick_normal(BlockPos::new(2, 0, 0), BlockState::new(1), 1);
    cluster
        .set_block_state(BlockPos::new(2, 0, 0), BlockState::new(1))
        .unwrap();
    cluster.tick();
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1)]);
    assert!(cluster.has_scheduled_block_tick(BlockPos::new(2, 0, 0), BlockState::new(1)));

    // Re-promote: block entities and the deferred scheduled tick resume.
    assert!(cluster.promote_chunk(pos.chunk_pos()));
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (0, 2)]);
    assert!(!cluster.has_scheduled_block_tick(BlockPos::new(2, 0, 0), BlockState::new(1)));
}

#[test]
fn lazy_chunks_still_allow_block_access_and_signal_queries() {
    let mut cluster = Cluster::<24>::default();
    let chunk = ChunkPos::new(0, 0);
    let pos = BlockPos::new(0, 0, 0);
    cluster.get_or_create_lazy_chunk(chunk);

    // Blocks are readable and writable in a lazy chunk.
    assert_eq!(cluster.get_block_state(pos), Some(BlockState::AIR));
    cluster.set_block_state(pos, BlockState::new(7)).unwrap();
    assert_eq!(cluster.get_block_state(pos), Some(BlockState::new(7)));

    // Neighbor/signal queries work (they read storage, not ticking state).
    assert_eq!(cluster.get_best_neighbor_signal(pos), 0);
    assert!(!cluster.should_tick_blocks_at(pos));
    assert!(!cluster.is_chunk_ticking(chunk));
    assert_eq!(cluster.chunk_ticking(chunk), Some(ChunkTicking::Lazy));
}

#[test]
fn promote_and_demote_report_whether_they_changed_the_state() {
    let mut cluster = Cluster::<24>::default();
    let chunk = ChunkPos::new(3, -2);

    // Absent chunk: neither transition does anything.
    assert_eq!(cluster.chunk_ticking(chunk), None);
    assert!(!cluster.is_chunk_ticking(chunk));
    assert!(!cluster.promote_chunk(chunk));
    assert!(!cluster.demote_chunk(chunk));

    // Ticking chunk: promote is a no-op, demote flips it.
    cluster.get_or_create_chunk(chunk);
    assert_eq!(cluster.chunk_ticking(chunk), Some(ChunkTicking::Ticking));
    assert!(!cluster.promote_chunk(chunk));
    assert!(cluster.demote_chunk(chunk));
    assert_eq!(cluster.chunk_ticking(chunk), Some(ChunkTicking::Lazy));

    // Lazy chunk: demote is a no-op, promote flips it.
    assert!(!cluster.demote_chunk(chunk));
    assert!(cluster.promote_chunk(chunk));
    assert_eq!(cluster.chunk_ticking(chunk), Some(ChunkTicking::Ticking));

    // insert_lazy_chunk loads lazy; insert_chunk loads ticking.
    let lazy = ChunkPos::new(4, 4);
    cluster.insert_lazy_chunk(lazy, Chunk::new());
    assert_eq!(cluster.chunk_ticking(lazy), Some(ChunkTicking::Lazy));
    let full = ChunkPos::new(5, 5);
    cluster.insert_chunk(full, Chunk::new());
    assert_eq!(cluster.chunk_ticking(full), Some(ChunkTicking::Ticking));
}

#[test]
fn unloading_a_lazy_chunk_removes_its_block_entities() {
    let log = TickLog::default();
    let pos = BlockPos::new(0, 0, 0);
    let mut cluster = Cluster::<24>::default();
    cluster.get_or_create_lazy_chunk(pos.chunk_pos());
    cluster.add_block_entity(TestEntity::boxed(pos, 0, &log));

    cluster.remove_chunk(pos.chunk_pos());
    assert!(cluster.get_block_entity(pos).is_none());
    cluster.tick();
    assert!(log.borrow().is_empty());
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

static EVENT_CALLS: AtomicUsize = AtomicUsize::new(0);
static EVENT_LAST: AtomicUsize = AtomicUsize::new(0);
static EVENT_HANDLING: AtomicUsize = AtomicUsize::new(0);

struct EventBlock;

impl<const N: usize> Block<N> for EventBlock {
    fn trigger_event(&self, args: crate::block::TriggerEventArgs<'_, '_, N>) -> bool {
        EVENT_CALLS.fetch_add(1, Ordering::Relaxed);
        EVENT_LAST.store((args.id * 100 + args.param) as usize, Ordering::Relaxed);
        EVENT_HANDLING.store(args.cluster.is_handling_tick() as usize, Ordering::Relaxed);
        // Queue a follow-up event once, to prove same-pass draining.
        if args.id == 0 {
            args.cluster
                .add_block_event(*args.position, *args.state, 1, args.param);
        }
        true
    }
}

#[test]
fn block_events_run_on_the_next_tick_and_deduplicate() {
    EVENT_CALLS.store(0, Ordering::Relaxed);
    let mut palette = Palette::new();
    palette.register(BlockState::new(1), &EventBlock);
    palette.register(BlockState::new(2), &EventBlock);
    let mut cluster = Cluster::<24>::new(palette);
    let pos = BlockPos::new(0, 0, 0);
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();

    cluster.add_block_event(pos, BlockState::new(1), 0, 3);
    cluster.add_block_event(pos, BlockState::new(1), 0, 3);
    assert_eq!(cluster.pending_block_events(), 1);
    assert_eq!(EVENT_CALLS.load(Ordering::Relaxed), 0);

    cluster.tick();
    // The id-0 event queues a follow-up id-1 event in the same pass.
    assert_eq!(EVENT_CALLS.load(Ordering::Relaxed), 2);
    assert_eq!(EVENT_LAST.load(Ordering::Relaxed), 103);
    assert_eq!(cluster.pending_block_events(), 0);
    // Block events run while `handlingTick` is set.
    assert_eq!(EVENT_HANDLING.load(Ordering::Relaxed), 1);
}

static TYPE_CALLS: AtomicUsize = AtomicUsize::new(0);

struct TypeEventBlock;

impl<const N: usize> Block<N> for TypeEventBlock {
    fn trigger_event(&self, _args: crate::block::TriggerEventArgs<'_, '_, N>) -> bool {
        TYPE_CALLS.fetch_add(1, Ordering::Relaxed);
        true
    }
}

#[test]
fn block_events_dispatch_by_block_type_not_state() {
    TYPE_CALLS.store(0, Ordering::Relaxed);
    let mut palette = Palette::new();
    palette.register(BlockState::new(1), &TypeEventBlock);
    palette.register(BlockState::new(2), &TypeEventBlock);
    palette.register(BlockState::new(3), &BlockA);
    let mut cluster = Cluster::<24>::new(palette);
    let pos = BlockPos::new(0, 0, 0);
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();
    cluster.add_block_event(pos, BlockState::new(1), 0, 0);
    // A different state of the same block still dispatches.
    cluster.set_block_state(pos, BlockState::new(2)).unwrap();
    cluster.tick();
    assert_eq!(TYPE_CALLS.load(Ordering::Relaxed), 1);

    // A different block drops the event.
    cluster.set_block_state(pos, BlockState::new(3)).unwrap();
    cluster.add_block_event(pos, BlockState::new(2), 0, 0);
    cluster.tick();
    assert_eq!(TYPE_CALLS.load(Ordering::Relaxed), 1);
}

static RESCHED_CALLS: AtomicUsize = AtomicUsize::new(0);

struct ReschedEventBlock;

impl<const N: usize> Block<N> for ReschedEventBlock {
    fn trigger_event(&self, _args: crate::block::TriggerEventArgs<'_, '_, N>) -> bool {
        RESCHED_CALLS.fetch_add(1, Ordering::Relaxed);
        true
    }
}

#[test]
fn block_events_in_unloaded_chunks_are_rescheduled() {
    RESCHED_CALLS.store(0, Ordering::Relaxed);
    let mut palette = Palette::new();
    palette.register(BlockState::new(1), &ReschedEventBlock);
    let mut cluster = Cluster::<24>::new(palette);
    let pos = BlockPos::new(16, 0, 0);
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();
    cluster.remove_chunk(pos.chunk_pos());
    cluster.add_block_event(pos, BlockState::new(1), 0, 0);

    cluster.tick();
    assert_eq!(RESCHED_CALLS.load(Ordering::Relaxed), 0);
    assert_eq!(cluster.pending_block_events(), 1);

    cluster.get_or_create_chunk(pos.chunk_pos());
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();
    cluster.tick();
    assert_eq!(RESCHED_CALLS.load(Ordering::Relaxed), 1);
}

static SCHED_HANDLING: AtomicUsize = AtomicUsize::new(0);

struct HandlingBlock;

impl<const N: usize> Block<N> for HandlingBlock {
    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        SCHED_HANDLING.store(
            1 + args.cluster.is_handling_tick() as usize,
            Ordering::Relaxed,
        );
    }
}

#[test]
fn handling_tick_is_false_for_the_block_entity_pass() {
    SCHED_HANDLING.store(0, Ordering::Relaxed);
    let log = TickLog::default();
    let mut palette = Palette::new();
    palette.register(BlockState::new(1), &HandlingBlock);
    let mut cluster = Cluster::<24>::new(palette);
    let pos = BlockPos::new(0, 0, 0);
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();

    let seen = Rc::new(RefCell::new(None));
    let action_seen = seen.clone();
    let mut entity = TestEntity::new(pos, 0, &log);
    entity.on_tick = Some(Rc::new(RefCell::new(
        move |cluster: &mut Cluster<'_, 24>, _, _| {
            *action_seen.borrow_mut() = Some(cluster.is_handling_tick());
        },
    )));
    cluster.add_block_entity(Box::new(entity));

    // A scheduled tick runs while handlingTick is set...
    cluster.schedule_block_tick_normal(pos, BlockState::new(1), 1);
    cluster.tick();
    assert_eq!(SCHED_HANDLING.load(Ordering::Relaxed), 2);
    // ...but the block-entity pass runs after it clears.
    assert_eq!(*seen.borrow(), Some(false));
}

static SIDE_EFFECTS: AtomicUsize = AtomicUsize::new(0);

struct SideEffectEntity {
    pos: BlockPos,
    removed: bool,
}

impl<const N: usize> BlockEntity<N> for SideEffectEntity {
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

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }

    fn pre_remove_side_effects(&mut self, _args: PreRemoveSideEffectsArgs<'_, '_, N>) {
        SIDE_EFFECTS.fetch_add(1, Ordering::Relaxed);
    }
}

struct EntityOwningBlock;

impl<const N: usize> Block<N> for EntityOwningBlock {
    fn has_block_entity(&self, _state: BlockState) -> bool {
        true
    }
}

#[test]
fn set_block_runs_side_effects_and_removes_the_old_entity() {
    SIDE_EFFECTS.store(0, Ordering::Relaxed);
    let mut palette = Palette::new();
    palette.register(BlockState::new(1), &EntityOwningBlock);
    palette.register(BlockState::new(2), &EntityOwningBlock);
    palette.register(BlockState::new(3), &BlockA);
    let mut cluster = Cluster::<24>::new(palette);
    let pos = BlockPos::new(0, 0, 0);
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();
    cluster.add_block_entity(Box::new(SideEffectEntity {
        pos,
        removed: false,
    }));

    // Same-block state change keeps the entity.
    cluster.set_block(pos, BlockState::new(2), 3);
    assert_eq!(SIDE_EFFECTS.load(Ordering::Relaxed), 0);
    assert!(cluster.get_block_entity(pos).is_some());

    // A block-type change runs the side effects and removes the entity.
    cluster.set_block(pos, BlockState::new(3), 3);
    assert_eq!(SIDE_EFFECTS.load(Ordering::Relaxed), 1);
    assert!(cluster.get_block_entity(pos).is_none());

    // Flag 256 skips the side effects but still removes the entity.
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();
    cluster.add_block_entity(Box::new(SideEffectEntity {
        pos,
        removed: false,
    }));
    cluster.set_block(pos, BlockState::new(3), 3 | 256);
    assert_eq!(SIDE_EFFECTS.load(Ordering::Relaxed), 1);
    assert!(cluster.get_block_entity(pos).is_none());
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ShapeEvent {
    Shape(BlockPos, Direction, BlockPos),
    Indirect(BlockPos, BlockState),
    NeighborChanged(BlockPos, BlockState),
}

struct ShapeLogBlock {
    log: Rc<RefCell<Vec<ShapeEvent>>>,
}

impl<const N: usize> Block<N> for ShapeLogBlock {
    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        self.log
            .borrow_mut()
            .push(ShapeEvent::NeighborChanged(*args.position, args.source));
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        self.log.borrow_mut().push(ShapeEvent::Shape(
            *args.position,
            args.direction_to_neighbour,
            *args.neighbor_pos,
        ));
        *args.state
    }

    fn update_indirect_neighbour_shapes(&self, args: UpdateIndirectNeighbourShapesArgs<'_, '_, N>) {
        self.log
            .borrow_mut()
            .push(ShapeEvent::Indirect(*args.position, *args.state));
    }
}

struct WireLogBlock {
    log: Rc<RefCell<Vec<ShapeEvent>>>,
}

impl<const N: usize> Block<N> for WireLogBlock {
    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        self.log.borrow_mut().push(ShapeEvent::Shape(
            *args.position,
            args.direction_to_neighbour,
            *args.neighbor_pos,
        ));
        *args.state
    }

    fn is_redstone_wire(&self, _state: BlockState) -> bool {
        true
    }
}

const SHAPE_OLD: BlockState = BlockState::new(10);
const SHAPE_NEW: BlockState = BlockState::new(11);
const SHAPE_NEIGHBOR: BlockState = BlockState::new(12);
const SHAPE_WIRE: BlockState = BlockState::new(13);

fn shape_log_cluster() -> (Cluster<'static, 24>, Rc<RefCell<Vec<ShapeEvent>>>) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let block: &'static ShapeLogBlock = Box::leak(Box::new(ShapeLogBlock { log: log.clone() }));
    let wire: &'static WireLogBlock = Box::leak(Box::new(WireLogBlock { log: log.clone() }));
    let mut palette = Palette::new();
    palette.register(SHAPE_OLD, block);
    palette.register(SHAPE_NEW, block);
    palette.register(SHAPE_NEIGHBOR, block);
    palette.register(SHAPE_WIRE, wire);
    (Cluster::new(palette), log)
}

fn neighbor_positions(center: BlockPos) -> [BlockPos; 6] {
    [
        center.relative(Direction::West),
        center.relative(Direction::East),
        center.relative(Direction::North),
        center.relative(Direction::South),
        center.relative(Direction::Down),
        center.relative(Direction::Up),
    ]
}

fn neighbor_update_positions(center: BlockPos) -> [BlockPos; 6] {
    [
        center.relative(Direction::West),
        center.relative(Direction::East),
        center.relative(Direction::Down),
        center.relative(Direction::Up),
        center.relative(Direction::North),
        center.relative(Direction::South),
    ]
}

fn neighbor_directions(center: BlockPos) -> [(BlockPos, Direction); 6] {
    [
        (center.relative(Direction::West), Direction::East),
        (center.relative(Direction::East), Direction::West),
        (center.relative(Direction::North), Direction::South),
        (center.relative(Direction::South), Direction::North),
        (center.relative(Direction::Down), Direction::Up),
        (center.relative(Direction::Up), Direction::Down),
    ]
}

#[test]
fn set_block_runs_shape_updates_in_update_shape_order_unless_known_shape() {
    let (mut cluster, log) = shape_log_cluster();
    let center = BlockPos::new(0, 5, 0);
    for pos in neighbor_positions(center) {
        cluster.set_block_state(pos, SHAPE_NEIGHBOR).unwrap();
    }
    cluster.set_block_state(center, SHAPE_OLD).unwrap();

    assert!(cluster.set_block(center, SHAPE_NEW, 2));
    let events = log.borrow().clone();
    let expected: Vec<ShapeEvent> = neighbor_directions(center)
        .into_iter()
        .map(|(pos, direction)| ShapeEvent::Shape(pos, direction, center))
        .collect();
    let shape_events: Vec<ShapeEvent> = events
        .into_iter()
        .filter(|event| matches!(event, ShapeEvent::Shape(..)))
        .collect();
    assert_eq!(shape_events, expected);

    log.borrow_mut().clear();
    assert!(cluster.set_block(center, SHAPE_OLD, 2 | UPDATE_KNOWN_SHAPE));
    assert!(log.borrow().is_empty());
}

#[test]
fn set_block_runs_old_indirect_direct_new_indirect_shapes() {
    let (mut cluster, log) = shape_log_cluster();
    let center = BlockPos::new(0, 5, 0);
    for pos in neighbor_positions(center) {
        cluster.set_block_state(pos, SHAPE_NEIGHBOR).unwrap();
    }
    cluster.set_block_state(center, SHAPE_OLD).unwrap();

    assert!(cluster.set_block(center, SHAPE_NEW, 2));
    let events = log.borrow().clone();
    assert_eq!(events[0], ShapeEvent::Indirect(center, SHAPE_OLD));
    let shape_events = &events[1..7];
    assert_eq!(
        shape_events,
        neighbor_directions(center)
            .into_iter()
            .map(|(pos, direction)| ShapeEvent::Shape(pos, direction, center))
            .collect::<Vec<_>>()
    );
    assert_eq!(events[7], ShapeEvent::Indirect(center, SHAPE_NEW));
}

#[test]
fn skip_shape_update_on_wire_flag_skips_only_redstone_wire() {
    let (mut cluster, log) = shape_log_cluster();
    let center = BlockPos::new(0, 5, 0);
    let wire_pos = center.relative(Direction::West);
    cluster.set_block_state(wire_pos, SHAPE_WIRE).unwrap();
    for pos in neighbor_positions(center).into_iter().skip(1) {
        cluster.set_block_state(pos, SHAPE_NEIGHBOR).unwrap();
    }
    cluster.set_block_state(center, SHAPE_OLD).unwrap();

    assert!(cluster.set_block(center, SHAPE_NEW, 2 | UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE));
    let events = log.borrow().clone();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ShapeEvent::Shape(pos, ..) if *pos == wire_pos))
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, ShapeEvent::Shape(..)))
            .count(),
        5
    );
}

#[test]
fn neighbor_updates_use_vanilla_update_order() {
    let (mut cluster, log) = shape_log_cluster();
    let center = BlockPos::new(0, 5, 0);
    for pos in neighbor_positions(center) {
        cluster.set_block_state(pos, SHAPE_NEIGHBOR).unwrap();
    }
    cluster.set_block_state(center, SHAPE_OLD).unwrap();

    // Suppress shape updates so only neighborChanged calls are logged.
    assert!(cluster.set_block(center, SHAPE_NEW, UPDATE_NEIGHBORS | UPDATE_KNOWN_SHAPE));
    let events = log.borrow().clone();
    let expected: Vec<ShapeEvent> = neighbor_update_positions(center)
        .into_iter()
        .map(|pos| ShapeEvent::NeighborChanged(pos, SHAPE_OLD))
        .collect();
    assert_eq!(events, expected);
}

#[test]
fn update_from_neighbour_shapes_folds_directions_in_order() {
    let (mut cluster, log) = shape_log_cluster();
    let center = BlockPos::new(0, 5, 0);
    for pos in neighbor_positions(center) {
        cluster.set_block_state(pos, SHAPE_NEIGHBOR).unwrap();
    }

    let state = cluster.update_from_neighbour_shapes(center, SHAPE_OLD);
    assert_eq!(state, SHAPE_OLD);
    let events = log.borrow().clone();
    let expected: Vec<ShapeEvent> = [
        (Direction::West, center.relative(Direction::West)),
        (Direction::East, center.relative(Direction::East)),
        (Direction::North, center.relative(Direction::North)),
        (Direction::South, center.relative(Direction::South)),
        (Direction::Down, center.relative(Direction::Down)),
        (Direction::Up, center.relative(Direction::Up)),
    ]
    .into_iter()
    .map(|(direction, neighbor_pos)| ShapeEvent::Shape(center, direction, neighbor_pos))
    .collect();
    assert_eq!(events, expected);
}

/// `(id, tick count)` pairs recorded by [`TickEntity::tick`], proving both
/// the iteration order and that ticks mutate the entity's own data.
type EntityTickLog = Rc<RefCell<Vec<(usize, usize)>>>;
type OnEntityTick<const N: usize> =
    Rc<RefCell<dyn for<'a, 'b> FnMut(&'a mut Cluster<'b, N>, BlockPos)>>;

struct TickEntity<const N: usize> {
    pos: BlockPos,
    removed: bool,
    id: usize,
    ticks: usize,
    log: EntityTickLog,
    on_tick: Option<OnEntityTick<N>>,
}

impl<const N: usize> TickEntity<N> {
    fn new(pos: BlockPos, id: usize, log: &EntityTickLog) -> Self {
        Self {
            pos,
            removed: false,
            id,
            ticks: 0,
            log: log.clone(),
            on_tick: None,
        }
    }

    fn boxed(pos: BlockPos, id: usize, log: &EntityTickLog) -> Box<dyn Entity<N>> {
        Box::new(Self::new(pos, id, log))
    }
}

impl<const N: usize> Entity<N> for TickEntity<N> {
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

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }

    fn tick(&mut self, args: EntityTickArgs<'_, '_, N>) {
        self.ticks += 1;
        self.log.borrow_mut().push((self.id, self.ticks));
        if let Some(on_tick) = self.on_tick.clone() {
            on_tick.borrow_mut()(args.cluster, *args.position);
        }
    }
}

#[test]
fn ticks_entities_in_registration_order() {
    let log = EntityTickLog::default();
    // Deliberately not in position order; unlike block entities, multiple
    // entities may share a position and each ticks in registration order.
    let positions = [
        BlockPos::new(5, 0, 0),
        BlockPos::new(1, 0, 0),
        BlockPos::new(5, 0, 0),
    ];
    let mut cluster = cluster_with_chunks::<24>(&positions);
    for (id, &pos) in positions.iter().enumerate() {
        cluster.add_entity(TickEntity::boxed(pos, id, &log));
    }
    assert_eq!(cluster.entity_count(), 3);
    assert_eq!(cluster.entities().count(), 3);
    assert!(cluster.get_entity(positions[0]).is_some());
    assert!(cluster.get_entity_mut(positions[0]).is_some());

    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (1, 1), (2, 1)]);
    cluster.tick();
    assert_eq!(
        *log.borrow(),
        [(0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)]
    );
}

#[test]
fn entities_registered_during_a_tick_first_tick_on_the_next_pass() {
    let log = EntityTickLog::default();
    let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0));
    let mut cluster = cluster_with_chunks::<24>(&[a, b]);

    let mut first = TickEntity::new(a, 0, &log);
    let spawn_log = log.clone();
    let action: OnEntityTick<24> =
        Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _| {
            if cluster.get_entity(b).is_none() {
                cluster.add_entity(TickEntity::boxed(b, 1, &spawn_log));
            }
        }));
    first.on_tick = Some(action);
    cluster.add_entity(Box::new(first));

    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1)]);
    assert!(cluster.get_entity(b).is_some());
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (0, 2), (1, 1)]);
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (0, 2), (1, 1), (0, 3), (1, 2)]);
}

static ENTITY_SPAWNS: AtomicUsize = AtomicUsize::new(0);

struct CountedEntity {
    pos: BlockPos,
    removed: bool,
}

impl<const N: usize> Entity<N> for CountedEntity {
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

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }

    fn tick(&mut self, _args: EntityTickArgs<'_, '_, N>) {
        ENTITY_SPAWNS.fetch_add(1, Ordering::Relaxed);
    }
}

struct EntitySpawningTickBlock;

impl<const N: usize> Block<N> for EntitySpawningTickBlock {
    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        args.cluster.add_entity(Box::new(CountedEntity {
            pos: *args.position,
            removed: false,
        }));
    }
}

#[test]
fn entities_registered_by_a_scheduled_tick_tick_the_same_tick() {
    ENTITY_SPAWNS.store(0, Ordering::Relaxed);
    let mut palette = Palette::new();
    palette.register(BlockState::new(4), &EntitySpawningTickBlock);
    let mut cluster = Cluster::<24>::new(palette);

    let pos = BlockPos::new(0, 0, 0);
    cluster.set_block_state(pos, BlockState::new(4)).unwrap();
    cluster.schedule_block_tick_normal(pos, BlockState::new(4), 1);

    // Scheduled block ticks run before the entity pass, while
    // `tickingEntities` is false, so the new entity ticks this same tick.
    cluster.tick();
    assert_eq!(ENTITY_SPAWNS.load(Ordering::Relaxed), 1);
    cluster.tick();
    assert_eq!(ENTITY_SPAWNS.load(Ordering::Relaxed), 2);
}

#[test]
fn removed_entities_never_tick_and_are_dropped() {
    let log = EntityTickLog::default();
    let positions = [
        BlockPos::new(0, 0, 0),
        BlockPos::new(1, 0, 0),
        BlockPos::new(2, 0, 0),
    ];
    let mut cluster = cluster_with_chunks::<24>(&positions);
    for (id, &pos) in positions.iter().enumerate() {
        cluster.add_entity(TickEntity::boxed(pos, id, &log));
    }

    cluster.remove_entity(positions[1]);
    assert!(cluster.get_entity(positions[1]).is_none());
    assert_eq!(cluster.entity_count(), 2);

    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (2, 1)]);
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (2, 1), (0, 2), (2, 2)]);
}

#[test]
fn removing_an_entity_position_marks_every_entity_there() {
    let log = EntityTickLog::default();
    let pos = BlockPos::new(0, 0, 0);
    let mut cluster = cluster_with_chunks::<24>(&[pos]);
    cluster.add_entity(TickEntity::boxed(pos, 0, &log));
    cluster.add_entity(TickEntity::boxed(pos, 1, &log));

    cluster.remove_entity(pos);
    assert!(cluster.get_entity(pos).is_none());
    assert_eq!(cluster.entity_count(), 0);
    cluster.tick();
    assert!(log.borrow().is_empty());
}

#[test]
fn entity_removal_during_a_tick_skips_and_prunes_the_target() {
    let log = EntityTickLog::default();
    let (a, b, c) = (
        BlockPos::new(0, 0, 0),
        BlockPos::new(1, 0, 0),
        BlockPos::new(2, 0, 0),
    );
    let mut cluster = cluster_with_chunks::<24>(&[a, b, c]);

    let mut first = TickEntity::new(a, 0, &log);
    let seen = Rc::new(RefCell::new(false));
    let action_seen = seen.clone();
    let action: OnEntityTick<24> =
        Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _| {
            // Other entities stay queryable while one is out for its tick.
            *action_seen.borrow_mut() = cluster.get_entity(c).is_some();
            cluster.remove_entity(c);
        }));
    first.on_tick = Some(action);
    cluster.add_entity(Box::new(first));
    cluster.add_entity(TickEntity::boxed(b, 1, &log));
    cluster.add_entity(TickEntity::boxed(c, 2, &log));

    cluster.tick();
    assert!(*seen.borrow());
    assert_eq!(*log.borrow(), [(0, 1), (1, 1)]);
    assert!(cluster.get_entity(c).is_none());
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (1, 1), (0, 2), (1, 2)]);
}

#[test]
fn self_removal_during_an_entity_tick_is_applied_when_the_tick_returns() {
    let log = EntityTickLog::default();
    let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0));
    let mut cluster = cluster_with_chunks::<24>(&[a, b]);

    let mut first = TickEntity::new(a, 0, &log);
    let action: OnEntityTick<24> =
        Rc::new(RefCell::new(move |cluster: &mut Cluster<'_, 24>, _| {
            cluster.remove_entity(a);
        }));
    first.on_tick = Some(action);
    cluster.add_entity(Box::new(first));
    cluster.add_entity(TickEntity::boxed(b, 1, &log));

    // The entity is already out of its slot for its own tick, so the removal
    // is applied when the tick returns and it drops on the next pass.
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (1, 1)]);
    assert!(cluster.get_entity(a).is_none());
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (1, 1), (1, 2)]);
}

#[test]
fn entities_without_a_loaded_chunk_do_not_tick() {
    let log = EntityTickLog::default();
    let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(16, 0, 0));
    let mut cluster = Cluster::<24>::default();
    cluster.get_or_create_chunk(a.chunk_pos());
    cluster.add_entity(TickEntity::boxed(a, 0, &log));
    cluster.add_entity(TickEntity::boxed(b, 1, &log));

    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1)]);
    assert!(cluster.get_entity(b).is_some());

    cluster.get_or_create_chunk(b.chunk_pos());
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (0, 2), (1, 1)]);
}

#[test]
fn unloading_a_chunk_removes_its_entities() {
    let log = EntityTickLog::default();
    let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(16, 0, 0));
    let mut cluster = cluster_with_chunks::<24>(&[a, b]);
    cluster.add_entity(TickEntity::boxed(a, 0, &log));
    cluster.add_entity(TickEntity::boxed(b, 1, &log));

    cluster.remove_chunk(b.chunk_pos());
    assert!(cluster.get_entity(b).is_none());
    assert_eq!(cluster.entity_count(), 1);
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1)]);
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1), (0, 2)]);
}

#[test]
fn lazy_chunks_do_not_tick_entities_but_keep_them() {
    let log = EntityTickLog::default();
    let pos = BlockPos::new(0, 0, 0);
    let mut cluster = Cluster::<24>::default();
    cluster.get_or_create_lazy_chunk(pos.chunk_pos());
    cluster.add_entity(TickEntity::boxed(pos, 0, &log));

    // The entity is queryable in a lazy chunk but does not tick.
    cluster.tick();
    cluster.tick();
    assert!(log.borrow().is_empty());
    assert!(cluster.get_entity(pos).is_some());

    // Promotion resumes ticking on the next pass.
    cluster.promote_chunk(pos.chunk_pos());
    cluster.tick();
    assert_eq!(*log.borrow(), [(0, 1)]);
}

static ENTITY_SCHED_HANDLING: AtomicUsize = AtomicUsize::new(0);

struct EntityHandlingBlock;

impl<const N: usize> Block<N> for EntityHandlingBlock {
    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        ENTITY_SCHED_HANDLING.store(
            1 + args.cluster.is_handling_tick() as usize,
            Ordering::Relaxed,
        );
    }
}

#[test]
fn handling_tick_is_false_for_the_entity_pass() {
    ENTITY_SCHED_HANDLING.store(0, Ordering::Relaxed);
    let log = EntityTickLog::default();
    let mut palette = Palette::new();
    palette.register(BlockState::new(1), &EntityHandlingBlock);
    let mut cluster = Cluster::<24>::new(palette);
    let pos = BlockPos::new(0, 0, 0);
    cluster.set_block_state(pos, BlockState::new(1)).unwrap();

    let seen = Rc::new(RefCell::new(None));
    let action_seen = seen.clone();
    let mut entity = TickEntity::new(pos, 0, &log);
    entity.on_tick = Some(Rc::new(RefCell::new(
        move |cluster: &mut Cluster<'_, 24>, _| {
            *action_seen.borrow_mut() = Some(cluster.is_handling_tick());
        },
    )));
    cluster.add_entity(Box::new(entity));

    // A scheduled tick runs while handlingTick is set...
    cluster.schedule_block_tick_normal(pos, BlockState::new(1), 1);
    cluster.tick();
    assert_eq!(ENTITY_SCHED_HANDLING.load(Ordering::Relaxed), 2);
    // ...but the entity pass runs after it clears.
    assert_eq!(*seen.borrow(), Some(false));
}
