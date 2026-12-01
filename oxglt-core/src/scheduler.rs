use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec::Vec,
};
use core::cmp::Ordering;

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

struct Scheduled<T> {
    priority: TickPriority,
    sub_tick_order: u64,
    trigger_tick: u64,
    pos: BlockPos,
    value: T,
}

/// A tick scheduler equivalent to the per-level `LevelTicks` used by
/// Minecraft. Ticks are allowed to have any delay; they are not restricted to
/// a fixed-size ring buffer.
pub struct TickScheduler<T> {
    current_tick: u64,
    next_sub_tick_order: u64,
    schedules: BTreeMap<u64, Vec<Scheduled<T>>>,
    /// Mirrors `LevelChunkTicks#ticksPerPosition`: a block/fluid type can only
    /// have one pending tick per position.
    scheduled: BTreeSet<(BlockPos, T)>,
}

impl<T> TickScheduler<T> {
    pub const fn new() -> Self {
        Self {
            current_tick: 0,
            next_sub_tick_order: 0,
            schedules: BTreeMap::new(),
            scheduled: BTreeSet::new(),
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

        let due_keys: Vec<u64> = self
            .schedules
            .range(..=self.current_tick)
            .map(|(&trigger_tick, _)| trigger_tick)
            .collect();

        let mut due = Vec::new();
        for trigger_tick in due_keys {
            if let Some(mut scheduled) = self.schedules.remove(&trigger_tick) {
                due.append(&mut scheduled);
            }
        }

        due.sort_unstable_by(|a, b| match a.trigger_tick.cmp(&b.trigger_tick) {
            Ordering::Equal => match a.priority.cmp(&b.priority) {
                Ordering::Equal => a.sub_tick_order.cmp(&b.sub_tick_order),
                ordering => ordering,
            },
            ordering => ordering,
        });

        if due.len() > max_ticks {
            for scheduled in due.split_off(max_ticks) {
                self.schedules
                    .entry(scheduled.trigger_tick)
                    .or_default()
                    .push(scheduled);
            }
        }

        let mut result = Vec::with_capacity(due.len());
        for scheduled in due {
            self.scheduled
                .remove(&(scheduled.pos, scheduled.value.clone()));
            result.push((scheduled.pos, scheduled.value));
        }

        // `Schedules` is a stack-based iterator; reverse the vector so that
        // popping from it yields the sorted order above.
        result.reverse();
        Schedules(result)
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
        if !self.scheduled.insert((pos, value.clone())) {
            return;
        }

        let trigger_tick = self
            .current_tick
            .saturating_add(u64::try_from(ticks_after).unwrap_or(u64::MAX));
        let sub_tick_order = self.next_sub_tick_order;
        self.next_sub_tick_order = self.next_sub_tick_order.wrapping_add(1);

        self.schedules
            .entry(trigger_tick)
            .or_default()
            .push(Scheduled {
                priority,
                sub_tick_order,
                trigger_tick,
                pos,
                value,
            });
    }

    pub fn has_scheduled_tick(&self, pos: BlockPos, value: &T) -> bool {
        self.scheduled.contains(&(pos, value.clone()))
    }
}

impl<T> Default for TickScheduler<T> {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Schedules<T>(Vec<(BlockPos, T)>);

impl<T> Schedules<T> {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl<T> Iterator for Schedules<T> {
    type Item = (BlockPos, T);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.pop()
    }
}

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
}
