use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::cluster::Cluster;

/// A block implementation, mirroring the server-side hooks of Minecraft's
/// `BlockBehaviour`. Every hook defaults to the vanilla no-op so blocks only
/// override what they need.
///
/// Hooks that can mutate the world receive `&mut Cluster`; read-only queries
/// (signals, conductor checks) receive `&Cluster`. The block implementation is
/// shared by every state of that block type, exactly like vanilla's singleton
/// `Block` instances.
pub trait Block<const N: usize> {
    /// `BlockBehaviour#onPlace`.
    fn on_place(&self, _args: OnPlaceArgs<'_, '_, N>) {}

    /// `BlockBehaviour#onRemove`.
    fn on_remove(&self, _args: OnRemoveArgs<'_, '_, N>) {}

    /// `BlockBehaviour#neighborChanged`.
    fn neighbor_changed(&self, _args: NeighborChangedArgs<'_, '_, N>) {}

    /// `BlockBehaviour#tick` (a scheduled block tick).
    fn on_scheduled_tick(&self, _args: OnScheduledTickArgs<'_, '_, N>) {}

    /// `BlockBehaviour#canSurvive`.
    fn can_survive(&self, _args: CanSurviveArgs<'_, N>) -> bool {
        true
    }

    /// `BlockBehaviour#isSignalSource`.
    fn is_signal_source(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockBehaviour#getSignal`.
    fn get_signal(&self, _args: SignalArgs<'_, N>) -> i32 {
        0
    }

    /// `BlockBehaviour#getDirectSignal`. Defaults to `getSignal`, like vanilla.
    fn get_direct_signal(&self, args: SignalArgs<'_, N>) -> i32 {
        self.get_signal(args)
    }

    /// `BlockBehaviour#isRedstoneConductor`. A full solid cube conducts
    /// redstone (weak power). There is no shape registry yet, so this defaults
    /// to `false` and solid blocks override it.
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        false
    }

    /// `BlockBehaviour#isFaceSturdy`. Whether the queried face is a full, sturdy
    /// face that can support blocks such as redstone dust. Placement support is
    /// distinct from signal conduction: glowstone and glass have sturdy faces but
    /// do not conduct redstone. There is no shape registry yet, so this defaults
    /// to `is_redstone_conductor`; blocks with a sturdy face that are not
    /// conductors override it.
    fn is_face_sturdy(&self, args: FaceSturdyArgs<'_, N>) -> bool {
        self.is_redstone_conductor(ConductorArgs {
            cluster: args.cluster,
            state: args.state,
            position: args.position,
        })
    }
}

pub struct OnPlaceArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub old_state: &'a BlockState,
    pub position: &'a BlockPos,
    pub moved_by_piston: bool,
}

pub struct OnRemoveArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub new_state: &'a BlockState,
    pub position: &'a BlockPos,
    pub moved_by_piston: bool,
}

pub struct NeighborChangedArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    /// The block state that caused the update (vanilla passes the source
    /// `Block`; a state carries the same type identity and works for air).
    pub source: BlockState,
    pub from_pos: &'a BlockPos,
}

pub struct OnScheduledTickArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
}

pub struct CanSurviveArgs<'a, const N: usize> {
    pub cluster: &'a Cluster<'a, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
}

pub struct ConductorArgs<'a, const N: usize> {
    pub cluster: &'a Cluster<'a, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
}

pub struct FaceSturdyArgs<'a, const N: usize> {
    pub cluster: &'a Cluster<'a, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    /// The face being queried, from the block's own perspective (e.g. `Up` for
    /// the top face a component would sit on).
    pub direction: Direction,
}

pub struct SignalArgs<'a, const N: usize> {
    pub cluster: &'a Cluster<'a, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    /// The direction from the querying position toward this source block,
    /// matching vanilla's `getSignal`/`getDirectSignal` `Direction` argument
    /// (the same value `getBestNeighborSignal` passes for each neighbor).
    pub direction: Direction,
}
