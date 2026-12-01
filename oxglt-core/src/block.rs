use oxglt_util::{blockstate::BlockState, pos::BlockPos};

use crate::cluster::Cluster;

pub trait Block {
    fn on_scheduled_tick(&self, _args: OnScheduledTickArgs<'_>) {}
}

pub struct OnScheduledTickArgs<'a> {
    pub cluster: &'a Cluster,
    pub block: &'a BlockState,
    pub position: &'a BlockPos,
}
