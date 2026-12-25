use oxglt_util::pos::BlockPos;

use crate::cluster::Cluster;

/// An entity: a movable object that lives in the world independently of the
/// block at its position, mirroring Minecraft's `Entity`. Unlike
/// [`crate::block::Block`], which is a singleton shared by every state of a
/// block type, each entity is a distinct object holding its own data, so its
/// hooks take `&mut self`.
///
/// Register entities with [`Cluster::add_entity`]; the cluster ticks them in
/// registration order, like `ServerLevel#entityTickList`.
pub trait Entity<const N: usize> {
    /// `Entity#blockPosition`.
    fn pos(&self) -> BlockPos;

    /// `Entity#isRemoved`. A removed entity never ticks again; the cluster
    /// drops it on its next entity pass.
    fn is_removed(&self) -> bool;

    /// `Entity#setRemoved`.
    fn set_removed(&mut self);

    /// `Entity#clearRemoved`.
    fn clear_removed(&mut self);

    /// Supports vanilla's `instanceof` checks on entities (e.g. renderers
    /// checking `entity instanceof PrimedTnt`): implementors return `self`,
    /// callers downcast to the concrete type.
    fn as_any(&self) -> &dyn core::any::Any;

    /// `Entity#tick`. The default is a no-op: the engine has no entity
    /// physics, AI or passenger system yet, so an entity that only needs to
    /// exist and render does not need to implement this.
    fn tick(&mut self, _args: EntityTickArgs<'_, '_, N>) {
        // TODO: entity physics, push reactions, passengers and chunk tracking.
    }
}

/// Arguments for [`Entity::tick`], mirroring `ServerLevel#tickNonPassenger`.
/// Like block entities, the position is re-read from the cluster at tick time
/// rather than cached on the entity.
pub struct EntityTickArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub position: &'a BlockPos,
}
