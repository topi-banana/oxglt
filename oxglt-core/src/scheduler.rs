use alloc::vec::Vec;
use oxglt_util::pos::BlockPos;

#[derive(Clone, Copy, PartialEq, PartialOrd, Eq, Ord)]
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

pub struct TickScheduler<T> {
    offset: usize,
    counter: usize,
    schedules: [Vec<(TickPriority, usize, BlockPos, T)>; 256],
}

pub struct Schedules<T>(Vec<(BlockPos, T)>);

impl<T> TickScheduler<T> {
    pub fn tick(&mut self) -> Schedules<T> {
        self.offset += 1;
        self.offset %= 256;

        let schedule = &mut self.schedules[self.offset];
        schedule.sort_unstable_by_key(|(priority, count, _, _)| (*priority, *count));
        let mut result = Vec::with_capacity(schedule.len());
        while let Some((_, _, pos, x)) = schedule.pop() {
            result.push((pos, x));
        }
        Schedules(result)
    }
    pub fn schedule(&mut self, ticks_after: usize, priority: TickPriority, pos: BlockPos, x: T) {
        assert!(ticks_after < 256);
        self.schedules[(self.offset + ticks_after) % 256].push((priority, self.counter, pos, x));
        self.counter += 1;
    }
}

impl<T> Iterator for Schedules<T> {
    type Item = (BlockPos, T);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.pop()
    }
}
