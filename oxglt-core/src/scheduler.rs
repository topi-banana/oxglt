use alloc::{boxed::Box, collections::BTreeMap, vec::Vec};

use oxglt_util::pos::BlockPos;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum TickPriority {
    ExtremelyHigh = -3,
    VeryHigh = -2,
    High = -1,
    Normal = 0,
    Low = 1,
    VeryLow = 2,
    ExtremelyLow = 3,
}

/// Number of slots in the rolling buffer. Delays below this live in the ring;
/// larger delays fall back to `far` until they come within range.
const RING_SIZE: usize = 1024;

struct Scheduled<T> {
    priority: TickPriority,
    sub_tick_order: u64,
    trigger_tick: u64,
    pos: BlockPos,
    value: T,
}

/// A tick scheduler equivalent to the per-level `LevelTicks` used by Minecraft.
///
/// Ticks are always scheduled at `current_tick` or later and time advances one
/// tick at a time, so pending ticks live in a rolling buffer of `RING_SIZE`
/// buckets indexed by `trigger_tick % RING_SIZE`. Each tick consumes exactly one
/// bucket, so the hot path does no allocation and only sorts the ticks that are
/// actually due. Delays beyond the ring are kept in `far` and promoted into the
/// ring as they come within range; ticks left over by the per-tick cap stay
/// sorted in `carry` and are processed first on the following tick.
pub struct TickScheduler<T> {
    current_tick: u64,
    next_sub_tick_order: u64,
    /// Rolling buffer of buckets for trigger ticks in
    /// `(current_tick, current_tick + RING_SIZE)`.
    ring: Box<[Vec<Scheduled<T>>]>,
    /// Ticks scheduled `RING_SIZE` or more ahead, keyed by trigger tick.
    far: BTreeMap<u64, Vec<Scheduled<T>>>,
    /// Sorted leftovers from the per-tick cap (and ticks scheduled for the
    /// current tick), processed before the ring on the next tick.
    carry: Vec<Scheduled<T>>,
    /// Mirrors `LevelChunkTicks#ticksPerPosition`: a block/fluid type can only
    /// have one pending tick per position. Maps to the trigger tick so
    /// `will_tick_this_tick` can tell whether a tick is due this tick.
    scheduled: BTreeMap<(BlockPos, T), u64>,
}

impl<T> TickScheduler<T> {
    pub fn new() -> Self {
        Self {
            current_tick: 0,
            next_sub_tick_order: 0,
            ring: core::iter::repeat_with(Vec::new)
                .take(RING_SIZE)
                .collect::<Vec<Vec<Scheduled<T>>>>()
                .into_boxed_slice(),
            far: BTreeMap::new(),
            carry: Vec::new(),
            scheduled: BTreeMap::new(),
        }
    }

    pub const fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn is_empty(&self) -> bool {
        self.scheduled.is_empty()
    }

    pub fn len(&self) -> usize {
        self.scheduled.len()
    }
}

impl<T: Ord + Clone> TickScheduler<T> {
    /// Advances the scheduler one game tick and returns every tick that is due.
    ///
    /// The returned iterator yields ticks in the same order as Minecraft:
    /// trigger tick first, then priority, then the order in which they were
    /// scheduled.
    pub fn tick(&mut self) -> Schedules<T> {
        self.tick_limited(usize::MAX)
    }

    /// Same as [`TickScheduler::tick`], but processes at most `max_ticks`
    /// ticks. Leftover ticks stay scheduled for the next tick, matching
    /// Minecraft's `LevelTicks#tick(currentTick, maxTicksToProcess, ...)`.
    pub fn tick_limited(&mut self, max_ticks: usize) -> Schedules<T> {
        self.current_tick = self.current_tick.saturating_add(1);
        let current = self.current_tick;

        // Promote far ticks that now fall within the ring window, refilling the
        // slots consumed on previous ticks.
        let window_end = current.saturating_add(RING_SIZE as u64);
        while let Some((&tick, _)) = self.far.first_key_value() {
            if tick >= window_end {
                break;
            }
            let (tick, mut entries) = self.far.pop_first().unwrap();
            self.ring[(tick % RING_SIZE as u64) as usize].append(&mut entries);
        }

        // Consume this tick's bucket. `carry` holds trigger ticks <= current and
        // the bucket holds trigger tick == current, so concatenating and sorting
        // yields Minecraft's order without touching any future bucket.
        let mut bucket = core::mem::take(&mut self.ring[(current % RING_SIZE as u64) as usize]);
        let mut due = if self.carry.is_empty() {
            bucket
        } else {
            let mut due = core::mem::take(&mut self.carry);
            due.append(&mut bucket);
            due
        };
        due.sort_unstable_by(|a, b| {
            a.trigger_tick
                .cmp(&b.trigger_tick)
                .then_with(|| a.priority.cmp(&b.priority))
                .then_with(|| a.sub_tick_order.cmp(&b.sub_tick_order))
        });

        // Keep only up to `max_ticks`; the sorted rest stays in `carry` for the
        // next tick instead of being re-inserted into a map.
        if due.len() > max_ticks {
            self.carry = due.split_off(max_ticks);
        }

        for scheduled in &due {
            self.scheduled
                .remove(&(scheduled.pos, scheduled.value.clone()));
        }

        Schedules {
            inner: due.into_iter(),
        }
    }

    /// Schedules `value` to tick after `ticks_after` game ticks.
    ///
    /// Like Minecraft, scheduling the same value at the same position while a
    /// tick is already pending is a no-op.
    pub fn schedule(
        &mut self,
        ticks_after: usize,
        priority: TickPriority,
        pos: BlockPos,
        value: T,
    ) {
        let trigger_tick = self
            .current_tick
            .saturating_add(u64::try_from(ticks_after).unwrap_or(u64::MAX));
        if self
            .scheduled
            .insert((pos, value.clone()), trigger_tick)
            .is_some()
        {
            return;
        }

        let sub_tick_order = self.next_sub_tick_order;
        self.next_sub_tick_order = self.next_sub_tick_order.wrapping_add(1);

        let scheduled = Scheduled {
            priority,
            sub_tick_order,
            trigger_tick,
            pos,
            value,
        };
        if trigger_tick <= self.current_tick {
            // Due immediately (`ticks_after == 0`); runs on the next tick.
            self.carry.push(scheduled);
        } else if trigger_tick < self.current_tick.saturating_add(RING_SIZE as u64) {
            self.ring[(trigger_tick % RING_SIZE as u64) as usize].push(scheduled);
        } else {
            self.far.entry(trigger_tick).or_default().push(scheduled);
        }
    }

    pub fn has_scheduled_tick(&self, pos: BlockPos, value: &T) -> bool {
        self.scheduled.contains_key(&(pos, value.clone()))
    }

    /// `LevelTicks#willTickThisTick`: whether a tick for `value` at `pos` is
    /// due to run on the current tick.
    pub fn will_tick_this_tick(&self, pos: BlockPos, value: &T) -> bool {
        self.scheduled
            .get(&(pos, value.clone()))
            .is_some_and(|&trigger_tick| trigger_tick <= self.current_tick)
    }
}

impl<T> Default for TickScheduler<T> {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Schedules<T> {
    inner: alloc::vec::IntoIter<Scheduled<T>>,
}

impl<T> Schedules<T> {
    pub fn is_empty(&self) -> bool {
        self.inner.len() == 0
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<T> Iterator for Schedules<T> {
    type Item = (BlockPos, T);

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next().map(|s| (s.pos, s.value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<T> ExactSizeIterator for Schedules<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_ticks_by_trigger_priority_and_sub_tick_order() {
        let mut scheduler = TickScheduler::new();
        let first = BlockPos::new(0, 0, 0);
        let second = BlockPos::new(1, 0, 0);
        let third = BlockPos::new(2, 0, 0);
        let fourth = BlockPos::new(3, 0, 0);

        scheduler.schedule(2, TickPriority::Normal, fourth, 4);
        scheduler.schedule(1, TickPriority::Low, third, 3);
        scheduler.schedule(1, TickPriority::High, second, 2);
        scheduler.schedule(1, TickPriority::High, first, 1);

        let due: Vec<_> = scheduler.tick().collect();
        assert_eq!(due.as_slice(), &[(second, 2), (first, 1), (third, 3),]);

        let due: Vec<_> = scheduler.tick().collect();
        assert_eq!(due.as_slice(), &[(fourth, 4)]);
    }

    #[test]
    fn leaves_overflow_scheduled_for_the_next_tick() {
        let mut scheduler = TickScheduler::new();
        let first = BlockPos::new(0, 0, 0);
        let second = BlockPos::new(1, 0, 0);
        let third = BlockPos::new(2, 0, 0);

        scheduler.schedule(1, TickPriority::Normal, first, 1);
        scheduler.schedule(1, TickPriority::Normal, second, 2);
        scheduler.schedule(1, TickPriority::Normal, third, 3);

        let due: Vec<_> = scheduler.tick_limited(2).collect();
        assert_eq!(due.as_slice(), &[(first, 1), (second, 2)]);

        let due: Vec<_> = scheduler.tick().collect();
        assert_eq!(due.as_slice(), &[(third, 3)]);
    }

    #[test]
    fn zero_delay_ticks_run_on_the_next_tick() {
        let mut scheduler = TickScheduler::new();
        let pos = BlockPos::new(0, 0, 0);

        scheduler.schedule(0, TickPriority::Normal, pos, 7);
        assert!(scheduler.has_scheduled_tick(pos, &7));

        let due: Vec<_> = scheduler.tick().collect();
        assert_eq!(due.as_slice(), &[(pos, 7)]);
        assert!(!scheduler.has_scheduled_tick(pos, &7));
    }

    #[test]
    fn far_future_ticks_are_promoted_into_the_ring() {
        let mut scheduler = TickScheduler::new();
        let pos = BlockPos::new(0, 0, 0);
        let delay = RING_SIZE + 2;

        scheduler.schedule(delay, TickPriority::Normal, pos, 1);
        for _ in 0..delay - 1 {
            assert!(scheduler.tick().is_empty());
        }

        let due: Vec<_> = scheduler.tick().collect();
        assert_eq!(due.as_slice(), &[(pos, 1)]);
        assert!(scheduler.is_empty());
    }

    #[test]
    fn sustained_overflow_drains_in_order() {
        let mut scheduler = TickScheduler::new();
        for i in 0..10i32 {
            scheduler.schedule(1, TickPriority::Normal, BlockPos::new(i, 0, 0), i);
        }

        let mut got = Vec::new();
        for _ in 0..4 {
            got.extend(scheduler.tick_limited(3));
        }
        let expected: Vec<_> = (0..10i32).map(|i| (BlockPos::new(i, 0, 0), i)).collect();
        assert_eq!(got, expected);
        assert!(scheduler.is_empty());
    }
}
