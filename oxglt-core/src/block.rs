use oxglt_util::{blockstate::BlockState, pos::BlockPos};

use crate::cluster::Cluster;

pub trait Block<const N: usize> {
    fn on_scheduled_tick(&self, _args: OnScheduledTickArgs<'_, N>) {}
}

pub struct OnScheduledTickArgs<'a, const N: usize> {
    pub cluster: &'a Cluster<'a, N>,
    pub block: &'a BlockState,
    pub position: &'a BlockPos,
}
