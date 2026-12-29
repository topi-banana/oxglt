use oxglt_util::{
    blockstate::BlockState,
    direction::Direction,
    pos::BlockPos,
    shape::{CollisionContext, Shapes, VoxelShape},
};

use crate::cluster::Cluster;

/// `net.minecraft.world.level.block.state.properties.NoteBlockInstrument`,
/// in vanilla ordinal order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum NoteBlockInstrument {
    Harp = 0,
    Basedrum = 1,
    Snare = 2,
    Hat = 3,
    Bass = 4,
    Flute = 5,
    Bell = 6,
    Guitar = 7,
    Chime = 8,
    Xylophone = 9,
    IronXylophone = 10,
    CowBell = 11,
    Didgeridoo = 12,
    Bit = 13,
    Banjo = 14,
    Pling = 15,
    Trumpet = 16,
    TrumpetExposed = 17,
    TrumpetOxidized = 18,
    TrumpetWeathered = 19,
    Zombie = 20,
    Skeleton = 21,
    Creeper = 22,
    Dragon = 23,
    WitherSkeleton = 24,
    Piglin = 25,
    CustomHead = 26,
}

impl NoteBlockInstrument {
    pub const ALL: [NoteBlockInstrument; 27] = [
        Self::Harp,
        Self::Basedrum,
        Self::Snare,
        Self::Hat,
        Self::Bass,
        Self::Flute,
        Self::Bell,
        Self::Guitar,
        Self::Chime,
        Self::Xylophone,
        Self::IronXylophone,
        Self::CowBell,
        Self::Didgeridoo,
        Self::Bit,
        Self::Banjo,
        Self::Pling,
        Self::Trumpet,
        Self::TrumpetExposed,
        Self::TrumpetOxidized,
        Self::TrumpetWeathered,
        Self::Zombie,
        Self::Skeleton,
        Self::Creeper,
        Self::Dragon,
        Self::WitherSkeleton,
        Self::Piglin,
        Self::CustomHead,
    ];

    pub const fn index(self) -> u8 {
        self as u8
    }

    pub const fn from_index(index: u8) -> Self {
        match index {
            1 => Self::Basedrum,
            2 => Self::Snare,
            3 => Self::Hat,
            4 => Self::Bass,
            5 => Self::Flute,
            6 => Self::Bell,
            7 => Self::Guitar,
            8 => Self::Chime,
            9 => Self::Xylophone,
            10 => Self::IronXylophone,
            11 => Self::CowBell,
            12 => Self::Didgeridoo,
            13 => Self::Bit,
            14 => Self::Banjo,
            15 => Self::Pling,
            16 => Self::Trumpet,
            17 => Self::TrumpetExposed,
            18 => Self::TrumpetOxidized,
            19 => Self::TrumpetWeathered,
            20 => Self::Zombie,
            21 => Self::Skeleton,
            22 => Self::Creeper,
            23 => Self::Dragon,
            24 => Self::WitherSkeleton,
            25 => Self::Piglin,
            26 => Self::CustomHead,
            _ => Self::Harp,
        }
    }

    /// `NoteBlockInstrument#isTunable`: base-block instruments follow NOTE.
    pub const fn is_tunable(self) -> bool {
        (self as u8) <= (Self::TrumpetWeathered as u8)
    }

    /// `NoteBlockInstrument#hasCustomSound`: custom heads resolve a sound id
    /// from the skull block entity above the note block.
    pub const fn has_custom_sound(self) -> bool {
        matches!(self, Self::CustomHead)
    }

    /// `NoteBlockInstrument#worksAboveNoteBlock`: mob heads and custom heads
    /// override the note block's instrument from above.
    pub const fn works_above_note_block(self) -> bool {
        !self.is_tunable()
    }

    /// Parses a `NoteBlockInstrument#getSerializedName` value.
    pub fn from_serialized_name(name: &str) -> Option<Self> {
        Some(match name {
            "harp" => Self::Harp,
            "basedrum" => Self::Basedrum,
            "snare" => Self::Snare,
            "hat" => Self::Hat,
            "bass" => Self::Bass,
            "flute" => Self::Flute,
            "bell" => Self::Bell,
            "guitar" => Self::Guitar,
            "chime" => Self::Chime,
            "xylophone" => Self::Xylophone,
            "iron_xylophone" => Self::IronXylophone,
            "cow_bell" => Self::CowBell,
            "didgeridoo" => Self::Didgeridoo,
            "bit" => Self::Bit,
            "banjo" => Self::Banjo,
            "pling" => Self::Pling,
            "trumpet" => Self::Trumpet,
            "trumpet_exposed" => Self::TrumpetExposed,
            "trumpet_oxidized" => Self::TrumpetOxidized,
            "trumpet_weathered" => Self::TrumpetWeathered,
            "zombie" => Self::Zombie,
            "skeleton" => Self::Skeleton,
            "creeper" => Self::Creeper,
            "dragon" => Self::Dragon,
            "wither_skeleton" => Self::WitherSkeleton,
            "piglin" => Self::Piglin,
            "custom_head" => Self::CustomHead,
            _ => return None,
        })
    }

    /// `NoteBlockInstrument#getSerializedName`.
    pub const fn serialized_name(self) -> &'static str {
        match self {
            Self::Harp => "harp",
            Self::Basedrum => "basedrum",
            Self::Snare => "snare",
            Self::Hat => "hat",
            Self::Bass => "bass",
            Self::Flute => "flute",
            Self::Bell => "bell",
            Self::Guitar => "guitar",
            Self::Chime => "chime",
            Self::Xylophone => "xylophone",
            Self::IronXylophone => "iron_xylophone",
            Self::CowBell => "cow_bell",
            Self::Didgeridoo => "didgeridoo",
            Self::Bit => "bit",
            Self::Banjo => "banjo",
            Self::Pling => "pling",
            Self::Trumpet => "trumpet",
            Self::TrumpetExposed => "trumpet_exposed",
            Self::TrumpetOxidized => "trumpet_oxidized",
            Self::TrumpetWeathered => "trumpet_weathered",
            Self::Zombie => "zombie",
            Self::Skeleton => "skeleton",
            Self::Creeper => "creeper",
            Self::Dragon => "dragon",
            Self::WitherSkeleton => "wither_skeleton",
            Self::Piglin => "piglin",
            Self::CustomHead => "custom_head",
        }
    }
}

/// `Block.UPDATE_*` flags (26.3), passed to [`Cluster::set_block`].
pub const UPDATE_NEIGHBORS: u32 = 1;
pub const UPDATE_CLIENTS: u32 = 2;
pub const UPDATE_INVISIBLE: u32 = 4;
pub const UPDATE_IMMEDIATE: u32 = 8;
pub const UPDATE_KNOWN_SHAPE: u32 = 16;
pub const UPDATE_SUPPRESS_DROPS: u32 = 32;
pub const UPDATE_MOVE_BY_PISTON: u32 = 64;
pub const UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE: u32 = 128;
pub const UPDATE_SKIP_BLOCK_ENTITY_SIDEEFFECTS: u32 = 256;
pub const UPDATE_SKIP_ON_PLACE: u32 = 512;
/// `Block.UPDATE_LIMIT`: default `Level#setBlock` shape-update recursion cap.
pub const UPDATE_LIMIT: u32 = 512;

/// `net.minecraft.world.level.material.PushReaction`: how a block reacts to
/// being pushed by a piston. The 26.3 release renames `NORMAL` to `PUSH_PULL`
/// and `BLOCK` to `IMMOVEABLE`; the behavior is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushReaction {
    /// Pushable (and pullable by sticky pistons).
    Normal,
    /// Broken when a piston pushes it.
    Destroy,
    /// Immovable: blocks the piston entirely.
    Block,
    /// Ignored by pistons (used by entities; blocks fall through to pushable).
    Ignore,
    /// Only pushable along its connection direction.
    PushOnly,
}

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

    /// `BlockBehaviour#updateShape`: recomputes this block's state after a
    /// neighbour's state changed. Vanilla runs this independently of
    /// `UPDATE_NEIGHBORS` unless `UPDATE_KNOWN_SHAPE` is set.
    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        *args.state
    }

    /// `BlockBehaviour#updateIndirectNeighbourShapes`: sends shape updates to
    /// blocks that are not face-adjacent (used by redstone wire and pistons).
    fn update_indirect_neighbour_shapes(
        &self,
        _args: UpdateIndirectNeighbourShapesArgs<'_, '_, N>,
    ) {
    }

    /// `BlockState#is(Blocks.REDSTONE_WIRE)`, used by
    /// `NeighborUpdater#executeShapeUpdate` to honor
    /// `UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE`.
    fn is_redstone_wire(&self, _state: BlockState) -> bool {
        false
    }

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

    /// `BlockBehaviour.Properties#hasCollision`: whether this block contributes
    /// a collision shape at all. Mirrors vanilla `noCollision()`.
    fn has_collision(&self, _state: BlockState) -> bool {
        true
    }

    /// `BlockBehaviour#getShape`: the visual/outline shape. The default is a
    /// full block, like `BlockBehaviour#getShape`.
    fn shape(&self, _args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        Shapes::block()
    }

    /// `BlockBehaviour#getCollisionShape`: defaults to `shape` unless
    /// `hasCollision` is false, exactly like `BlockBehaviour`.
    fn collision_shape(&self, args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        if self.has_collision(*args.state) {
            self.shape(args)
        } else {
            Shapes::empty()
        }
    }

    /// `BlockBehaviour.Properties#speedFactor` (used by entity movement).
    fn speed_factor(&self, _state: BlockState) -> f32 {
        1.0
    }

    /// `BlockBehaviour.Properties#jumpFactor`.
    fn jump_factor(&self, _state: BlockState) -> f32 {
        1.0
    }

    /// `BlockBehaviour.Properties#bounceRestitution`.
    fn bounce_restitution(&self, _state: BlockState) -> f32 {
        0.0
    }

    /// `BlockTags.SUPPRESSES_BOUNCE` / bounce suppression for this state.
    fn suppresses_bounce(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockTags.CLIMBABLE`.
    fn is_climbable(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockState#is(Blocks.WATER)`.
    fn is_water(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockState#is(Blocks.BUBBLE_COLUMN)`.
    fn is_bubble_column(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockState#is(Blocks.POWDER_SNOW)`.
    fn is_powder_snow(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockTags.FENCES`.
    fn is_fence(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockTags.WALLS`.
    fn is_wall(&self, _state: BlockState) -> bool {
        false
    }

    /// `FenceGateBlock` type check used by `Entity#getOnPos(float)`.
    fn is_fence_gate(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockBehaviour#bounceOn` (called by `Entity#restituteMovementAfterCollisions`).
    fn bounce_on(&self, _args: BounceOnArgs<'_, '_, N>) {}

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

    /// `BlockBehaviour#getPistonPushReaction`.
    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Normal
    }

    /// `BlockBehaviour.Properties#explosionResistance`, used by explosions.
    /// The engine has no full block-properties table yet, so blocks default to
    /// the vanilla zero resistance of the properties builder.
    fn explosion_resistance(&self, _state: BlockState) -> f32 {
        0.0
    }

    /// `BlockBehaviour#dropFromExplosion`: whether an explosion drops this
    /// block's loot. TNT overrides this to `false`; item drops are not
    /// simulated yet, but the hook lets explosion handlers query it.
    fn drop_from_explosion(&self, _state: BlockState) -> bool {
        true
    }

    /// `BlockBehaviour#hasBlockEntity`: whether states of this block own a
    /// block entity. Pistons cannot push such blocks.
    fn has_block_entity(&self, _state: BlockState) -> bool {
        false
    }

    /// `BlockBehaviour.BlockStateBase#instrument`: the note block instrument
    /// associated with this block's states (`Properties#instrument`).
    fn instrument(&self, _state: BlockState) -> NoteBlockInstrument {
        NoteBlockInstrument::Harp
    }

    /// `BlockBehaviour#triggerEvent`: a block event queued through
    /// [`Cluster::add_block_event`] fires here on a later tick. Returns
    /// whether the event ran (vanilla broadcasts it to clients on `true`).
    fn trigger_event(&self, _args: TriggerEventArgs<'_, '_, N>) -> bool {
        false
    }
}

pub struct OnPlaceArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub old_state: &'a BlockState,
    pub position: &'a BlockPos,
    pub moved_by_piston: bool,
    /// The raw `Level#setBlock` flags, for hooks that gate on them.
    pub flags: u32,
}

pub struct OnRemoveArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub new_state: &'a BlockState,
    pub position: &'a BlockPos,
    pub moved_by_piston: bool,
    /// The raw `Level#setBlock` flags, for hooks that gate on them.
    pub flags: u32,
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

/// Arguments for [`Block::update_shape`], mirroring
/// `BlockBehaviour#updateShape(BlockState, LevelReader, ..., BlockPos,
/// Direction, BlockPos, BlockState, RandomSource)`.
pub struct UpdateShapeArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    /// Direction from this block toward the neighbour whose state changed.
    pub direction_to_neighbour: Direction,
    pub neighbor_pos: &'a BlockPos,
    pub neighbor_state: &'a BlockState,
}

/// Arguments for [`Block::update_indirect_neighbour_shapes`], mirroring
/// `BlockBehaviour#updateIndirectNeighbourShapes(BlockState, LevelAccessor,
/// BlockPos, int, int)`.
pub struct UpdateIndirectNeighbourShapesArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub flags: u32,
    pub update_limit: u32,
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

/// Arguments for [`Block::shape`] and [`Block::collision_shape`], mirroring
/// `BlockBehaviour#getShape` / `getCollisionShape(BlockState, BlockGetter,
/// BlockPos, CollisionContext)`.
pub struct ShapeArgs<'a, 'block, const N: usize> {
    pub cluster: &'a Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub context: CollisionContext,
}

/// Arguments for [`Block::bounce_on`], mirroring
/// `BlockBehaviour#bounceOn(Level, BlockState, BlockPos, Entity, double)`.
pub struct BounceOnArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    pub fall_distance: f64,
}

/// Arguments for [`Block::trigger_event`], mirroring
/// `BlockBehaviour#triggerEvent(BlockState, Level, BlockPos, int, int)`.
pub struct TriggerEventArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
    /// The event id (`b0`, e.g. `PistonBaseBlock.TRIGGER_EXTEND`).
    pub id: i32,
    /// The event parameter (`b1`, e.g. the facing's 3D data value).
    pub param: i32,
}
