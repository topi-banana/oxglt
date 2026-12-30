use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use oxglt_util::{
    blockstate::BlockState,
    direction::Axis,
    math::floor_i32,
    pos::{BlockPos, ChunkPos},
    shape::{CollisionContext, Shapes, VoxelShape},
};
pub use uuid::Uuid;

use crate::cluster::Cluster;

pub use oxglt_util::math::{AABB, Aabb, BoundingBox, Vec3};

/// `Mth.createInsecureUUID(RandomSource)`: a random RFC 4122 version 4 UUID.
/// Vanilla generates it from the entity's `RandomSource`; this crate does not
/// model `RandomSource` yet, so it uses the platform RNG through the `uuid`
/// crate while preserving the same version and variant bits.
pub fn create_insecure_uuid() -> Uuid {
    Uuid::new_v4()
}

/// `Entity.MoveSimulationType` (26.4.1): which logical sides simulate an
/// entity's movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MoveSimulationType {
    /// Both the server and every client simulate movement.
    ServerAndClient,
    /// Only the authoritative side (the server, or the controlling client for
    /// client-authoritative entities) simulates movement.
    #[default]
    AuthoritativeSide,
    /// The authoritative side and the server simulate movement.
    AuthoritativeSideAndServer,
}

impl MoveSimulationType {
    pub const SERVER_AND_CLIENT: Self = Self::ServerAndClient;
    pub const AUTHORITATIVE_SIDE: Self = Self::AuthoritativeSide;
    pub const AUTHORITATIVE_SIDE_AND_SERVER: Self = Self::AuthoritativeSideAndServer;
}

/// `Entity.MoverType` (26.4.1): the source of an entity movement step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoverType {
    Self_,
    Player,
    Piston,
    ShulkerBox,
    Shulker,
}

impl MoverType {
    pub const SELF: Self = Self::Self_;
    pub const PLAYER: Self = Self::Player;
    pub const PISTON: Self = Self::Piston;
    pub const SHULKER_BOX: Self = Self::ShulkerBox;
    pub const SHULKER: Self = Self::Shulker;

    /// `MoverType#isServerAndClientSimulated`.
    pub const fn is_server_and_client_simulated(self) -> bool {
        !matches!(self, Self::Self_)
    }
}

/// `Entity.MovementEmission`: whether movement emits sounds and/or game events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementEmission {
    None,
    Sounds,
    Events,
    All,
}

impl MovementEmission {
    pub const fn emits_anything(self) -> bool {
        self.emits_sounds() || self.emits_events()
    }

    pub const fn emits_sounds(self) -> bool {
        matches!(self, Self::Sounds | Self::All)
    }

    pub const fn emits_events(self) -> bool {
        matches!(self, Self::Events | Self::All)
    }
}

/// `EntityDimensions`: entity width, height and eye height. The attachment
/// table from vanilla is not needed by this crate yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityDimensions {
    pub width: f32,
    pub height: f32,
    pub eye_height: f32,
    pub fixed: bool,
}

impl EntityDimensions {
    /// `EntityDimensions.scalable(width, height)`.
    pub fn scalable(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            eye_height: default_eye_height(height),
            fixed: false,
        }
    }

    /// `EntityDimensions.fixed(width, height)`.
    pub fn fixed(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            eye_height: default_eye_height(height),
            fixed: true,
        }
    }

    pub fn with_eye_height(mut self, eye_height: f32) -> Self {
        self.eye_height = eye_height;
        self
    }

    pub fn width(self) -> f32 {
        self.width
    }

    pub fn height(self) -> f32 {
        self.height
    }

    pub fn eye_height(self) -> f32 {
        self.eye_height
    }

    pub fn scale(self, scale_factor: f32) -> Self {
        self.scale_xy(scale_factor, scale_factor)
    }

    pub fn scale_xy(self, width_scale: f32, height_scale: f32) -> Self {
        if !self.fixed && (width_scale != 1.0 || height_scale != 1.0) {
            Self {
                width: self.width * width_scale,
                height: self.height * height_scale,
                eye_height: self.eye_height * height_scale,
                fixed: false,
            }
        } else {
            self
        }
    }

    /// `EntityDimensions#makeBoundingBox(Vec3)`.
    pub fn make_bounding_box(self, pos: Vec3) -> AABB {
        self.make_bounding_box_xyz(pos.x, pos.y, pos.z)
    }

    /// `EntityDimensions#makeBoundingBox(double, double, double)`.
    pub fn make_bounding_box_xyz(self, x: f64, y: f64, z: f64) -> AABB {
        let w = (self.width / 2.0) as f64;
        let h = self.height as f64;
        AABB::new(x - w, y, z - w, x + w, y + h, z + w)
    }
}

fn default_eye_height(height: f32) -> f32 {
    height * 0.85
}

impl Default for EntityDimensions {
    fn default() -> Self {
        Self::scalable(0.6, 1.8)
    }
}

/// The spatial and movement state of vanilla's `Entity` base class. Entities
/// embed this (or expose an equivalent through [`Entity::entity_state`]) and
/// can delegate directly to its methods. It is `Copy` so concrete entities can
/// remain cheaply cloneable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityData {
    /// `Entity#id`: the integer entity id (eid). Vanilla assigns it from the
    /// level when the entity is constructed/loaded; `0` means unassigned, and
    /// [`EntityData::get_id`] rejects it like vanilla's `IllegalStateException`.
    pub id: i32,
    /// `Entity#uuid`: the entity's unique identifier. Vanilla initializes it
    /// to a random version 4 UUID (`Mth.createInsecureUUID`).
    pub uuid: Uuid,
    /// `Entity#position`: double-precision entity position.
    pub position: Vec3,
    /// `Entity#blockPosition`: cached floor of `position`.
    pub block_position: BlockPos,
    /// `Entity#chunkPosition`: cached chunk containing `block_position`.
    pub chunk_position: ChunkPos,
    /// `Entity#xo`: position at the start of the current tick.
    pub xo: f64,
    /// `Entity#yo`.
    pub yo: f64,
    /// `Entity#zo`.
    pub zo: f64,
    /// `Entity#xOld`: same as `xo`, used by interpolated bounding boxes.
    pub x_old: f64,
    /// `Entity#yOld`.
    pub y_old: f64,
    /// `Entity#zOld`.
    pub z_old: f64,
    /// `Entity#bb`: current axis-aligned bounding box.
    pub bb: AABB,
    /// `Entity#deltaMovement`.
    pub delta_movement: Vec3,
    /// `Entity#onGround`.
    pub on_ground: bool,
    /// `Entity#horizontalCollision`.
    pub horizontal_collision: bool,
    /// `Entity#verticalCollision`.
    pub vertical_collision: bool,
    /// `Entity#verticalCollisionBelow`.
    pub vertical_collision_below: bool,
    /// `Entity#minorHorizontalCollision`.
    pub minor_horizontal_collision: bool,
    /// `Entity#requiresPrecisePosition`.
    pub requires_precise_position: bool,
    /// `Entity#dimensions`.
    pub dimensions: EntityDimensions,
    /// `Entity#eyeHeight`.
    pub eye_height: f32,
    /// `Entity#tickCount`.
    pub tick_count: i32,
    /// `Entity#onGroundNoBlocks`.
    pub on_ground_no_blocks: bool,
    /// `Entity#stuckSpeedMultiplier`.
    pub stuck_speed_multiplier: Vec3,
    /// `Entity#noPhysics`.
    pub no_physics: bool,
    /// `Entity#moveDist`.
    pub move_dist: f32,
    /// `Entity#flyDist`.
    pub fly_dist: f32,
    /// `Entity#fallDistance`.
    pub fall_distance: f64,
    /// `Entity#nextStep`.
    pub next_step: f32,
    /// `Entity#mainSupportingBlockPos`.
    pub main_supporting_block_pos: Option<BlockPos>,
    /// `Entity#pistonDeltas`.
    pub piston_deltas: [f64; 3],
    /// `Entity#pistonDeltasGameTime`.
    pub piston_deltas_game_time: u64,
}

impl EntityData {
    /// Creates the base state like `Entity(EntityType, Level)`: a fresh
    /// version 4 UUID, zero position, zero block/chunk position and a bounding
    /// box built at the origin.
    pub fn new(dimensions: EntityDimensions) -> Self {
        Self::new_with_uuid(dimensions, create_insecure_uuid())
    }

    /// Creates the base state with an explicit UUID, for loading an entity or
    /// deterministic tests. Vanilla reaches the same state by calling
    /// [`EntityData::set_uuid`] after construction.
    pub fn new_with_uuid(dimensions: EntityDimensions, uuid: Uuid) -> Self {
        let mut data = Self {
            id: 0,
            uuid,
            position: Vec3::ZERO,
            block_position: BlockPos::new(0, 0, 0),
            chunk_position: ChunkPos::new(0, 0),
            xo: 0.0,
            yo: 0.0,
            zo: 0.0,
            x_old: 0.0,
            y_old: 0.0,
            z_old: 0.0,
            bb: AABB::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            delta_movement: Vec3::ZERO,
            on_ground: false,
            horizontal_collision: false,
            vertical_collision: false,
            vertical_collision_below: false,
            minor_horizontal_collision: false,
            requires_precise_position: false,
            dimensions,
            eye_height: dimensions.eye_height,
            tick_count: 0,
            on_ground_no_blocks: false,
            stuck_speed_multiplier: Vec3::ZERO,
            no_physics: false,
            move_dist: 0.0,
            fly_dist: 0.0,
            fall_distance: 0.0,
            next_step: 1.0,
            main_supporting_block_pos: None,
            piston_deltas: [0.0; 3],
            piston_deltas_game_time: 0,
        };
        data.set_pos_xyz(0.0, 0.0, 0.0);
        data
    }

    pub fn with_position(dimensions: EntityDimensions, position: Vec3) -> Self {
        let mut data = Self::new(dimensions);
        data.set_position(position);
        data
    }

    /// Alias for [`EntityData::new_with_uuid`].
    pub fn with_uuid(dimensions: EntityDimensions, uuid: Uuid) -> Self {
        Self::new_with_uuid(dimensions, uuid)
    }

    /// Creates the base state with an explicit UUID and integer entity id,
    /// matching an entity loaded into a level.
    pub fn new_with_uuid_and_id(dimensions: EntityDimensions, uuid: Uuid, id: i32) -> Self {
        let mut data = Self::new_with_uuid(dimensions, uuid);
        data.set_id(id);
        data
    }

    /// `Entity#move(MoverType, Vec3)` using the base entity defaults (no
    /// subclass overrides). Entities embedding this state should call
    /// [`Entity::move_entity`] instead so their overrides are honored.
    pub fn move_entity<const N: usize>(
        &mut self,
        cluster: &mut Cluster<'_, N>,
        mover_type: MoverType,
        delta: Vec3,
    ) {
        move_entity_impl(&BaseEntityHooks, self, cluster, mover_type, delta);
    }

    /// `Entity#getId`: returns the assigned entity id (eid), panicking when
    /// no id has been assigned yet (`id == 0`) like vanilla's
    /// `IllegalStateException`.
    pub fn get_id(&self) -> i32 {
        if self.id == 0 {
            panic!("Tried to access entity ID before ID assignment");
        }
        self.id
    }

    /// Alias for [`EntityData::get_id`].
    pub fn id(&self) -> i32 {
        self.get_id()
    }

    /// `Entity#setId`.
    pub fn set_id(&mut self, id: i32) {
        self.id = id;
    }

    /// Raw backing field: `0` means no id has been assigned.
    pub fn raw_id(&self) -> i32 {
        self.id
    }

    /// Whether an entity id other than the unassigned sentinel `0` is set.
    pub fn has_assigned_id(&self) -> bool {
        self.id != 0
    }

    /// Alias for [`EntityData::get_id`] using the eid name.
    pub fn get_eid(&self) -> i32 {
        self.get_id()
    }

    /// Alias for [`EntityData::get_id`].
    pub fn eid(&self) -> i32 {
        self.get_id()
    }

    /// Alias for [`EntityData::set_id`].
    pub fn set_eid(&mut self, id: i32) {
        self.set_id(id);
    }

    /// `Entity#getUUID`.
    pub fn get_uuid(&self) -> Uuid {
        self.uuid
    }

    /// Alias for [`EntityData::get_uuid`].
    pub fn uuid(&self) -> Uuid {
        self.uuid
    }

    /// `Entity#getStringUUID`: the canonical lowercase hyphenated form.
    pub fn get_string_uuid(&self) -> String {
        self.uuid.to_string()
    }

    /// `Entity#setUUID`.
    pub fn set_uuid(&mut self, uuid: Uuid) {
        self.uuid = uuid;
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }

    pub fn pos(&self) -> BlockPos {
        self.block_position
    }

    pub fn block_position(&self) -> BlockPos {
        self.block_position
    }

    pub fn chunk_position(&self) -> ChunkPos {
        self.chunk_position
    }

    pub fn xo(&self) -> f64 {
        self.xo
    }

    pub fn yo(&self) -> f64 {
        self.yo
    }

    pub fn zo(&self) -> f64 {
        self.zo
    }

    pub fn get_x(&self) -> f64 {
        self.position.x
    }

    pub fn get_y(&self) -> f64 {
        self.position.y
    }

    pub fn get_z(&self) -> f64 {
        self.position.z
    }

    pub fn get_block_x(&self) -> i32 {
        self.block_position.x()
    }

    pub fn get_block_y(&self) -> i32 {
        self.block_position.y()
    }

    pub fn get_block_z(&self) -> i32 {
        self.block_position.z()
    }

    /// `Entity#getX(double progress)`: position plus width * progress.
    pub fn get_x_progress(&self, progress: f64) -> f64 {
        self.position.x + self.bb_width() as f64 * progress
    }

    /// `Entity#getY(double progress)`: position plus height * progress.
    pub fn get_y_progress(&self, progress: f64) -> f64 {
        self.position.y + self.bb_height() as f64 * progress
    }

    /// `Entity#getZ(double progress)`.
    pub fn get_z_progress(&self, progress: f64) -> f64 {
        self.position.z + self.bb_width() as f64 * progress
    }

    pub fn get_eye_y(&self) -> f64 {
        self.position.y + self.eye_height as f64
    }

    pub fn get_eye_position(&self) -> Vec3 {
        Vec3::new(self.get_x(), self.get_eye_y(), self.get_z())
    }

    pub fn get_eye_position_partial(&self, partial_tick: f32) -> Vec3 {
        let alpha = partial_tick as f64;
        Vec3::new(
            lerp(alpha, self.xo, self.get_x()),
            lerp(alpha, self.yo, self.get_y()) + self.eye_height as f64,
            lerp(alpha, self.zo, self.get_z()),
        )
    }

    pub fn get_position_partial(&self, partial_tick: f32) -> Vec3 {
        let alpha = partial_tick as f64;
        Vec3::new(
            lerp(alpha, self.xo, self.get_x()),
            lerp(alpha, self.yo, self.get_y()),
            lerp(alpha, self.zo, self.get_z()),
        )
    }

    /// `Entity#getPosition(float partialTickTime)`.
    pub fn get_position(&self, partial_tick: f32) -> Vec3 {
        self.get_position_partial(partial_tick)
    }

    /// `Entity#setPos(Vec3)`.
    pub fn set_position(&mut self, position: Vec3) {
        self.set_pos_xyz(position.x, position.y, position.z);
    }

    /// Alias for [`EntityData::set_position`].
    pub fn set_pos(&mut self, position: Vec3) {
        self.set_position(position);
    }

    /// `Entity#setPos(double, double, double)`.
    pub fn set_pos_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.set_pos_raw(x, y, z);
        self.set_bounding_box(self.make_bounding_box());
    }

    /// Alias for [`EntityData::set_pos_xyz`].
    pub fn set_position_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.set_pos_xyz(x, y, z);
    }

    /// `Entity#setPosRaw(double, double, double)`: updates the double position,
    /// and lazily refreshes the cached block and chunk positions only when
    /// their floors/section coordinates actually change.
    pub fn set_pos_raw(&mut self, x: f64, y: f64, z: f64) {
        if self.position.x != x || self.position.y != y || self.position.z != z {
            self.position = Vec3::new(x, y, z);
            let fx = floor_i32(x);
            let fy = floor_i32(y);
            let fz = floor_i32(z);
            if fx != self.block_position.x()
                || fy != self.block_position.y()
                || fz != self.block_position.z()
            {
                self.block_position = BlockPos::new(fx, fy, fz);
                if (fx >> 4) != self.chunk_position.x || (fz >> 4) != self.chunk_position.z {
                    self.chunk_position = ChunkPos::new(fx >> 4, fz >> 4);
                }
            }
        }
    }

    pub fn set_position_raw(&mut self, x: f64, y: f64, z: f64) {
        self.set_pos_raw(x, y, z);
    }

    pub fn set_pos_raw_vec(&mut self, position: Vec3) {
        self.set_pos_raw(position.x, position.y, position.z);
    }

    /// `Entity#reapplyPosition`.
    pub fn reapply_position(&mut self) {
        let position = self.position;
        self.set_pos_xyz(position.x, position.y, position.z);
    }

    pub fn make_bounding_box(&self) -> AABB {
        self.make_bounding_box_at(self.position)
    }

    pub fn make_bounding_box_at(&self, position: Vec3) -> AABB {
        self.dimensions.make_bounding_box(position)
    }

    pub fn bounding_box(&self) -> AABB {
        self.bb
    }

    pub fn get_bounding_box(&self) -> AABB {
        self.bb
    }

    pub fn bb(&self) -> AABB {
        self.bb
    }

    pub fn set_bounding_box(&mut self, bb: AABB) {
        self.bb = bb;
    }

    /// `Entity#getInterpolatedBoundingBox(float)`.
    pub fn get_interpolated_bounding_box(&self, partial_ticks: f32) -> AABB {
        if self.x_old == self.get_x() && self.y_old == self.get_y() && self.z_old == self.get_z() {
            self.bb
        } else {
            let alpha = partial_ticks as f64;
            self.bb.move_xyz(
                lerp(alpha, self.x_old, self.get_x()) - self.get_x(),
                lerp(alpha, self.y_old, self.get_y()) - self.get_y(),
                lerp(alpha, self.z_old, self.get_z()) - self.get_z(),
            )
        }
    }

    pub fn bb_width(&self) -> f32 {
        self.dimensions.width
    }

    pub fn bb_height(&self) -> f32 {
        self.dimensions.height
    }

    pub fn get_bb_width(&self) -> f32 {
        self.dimensions.width
    }

    pub fn get_bb_height(&self) -> f32 {
        self.dimensions.height
    }

    pub fn get_dimensions(&self) -> EntityDimensions {
        self.dimensions
    }

    pub fn get_eye_height(&self) -> f32 {
        self.eye_height
    }

    pub fn set_eye_height(&mut self, eye_height: f32) {
        self.eye_height = eye_height;
    }

    pub fn set_dimensions(&mut self, dimensions: EntityDimensions) {
        self.dimensions = dimensions;
        self.eye_height = dimensions.eye_height;
    }

    /// `Entity#getDeltaMovement`.
    pub fn get_delta_movement(&self) -> Vec3 {
        self.delta_movement
    }

    /// Alias for [`EntityData::get_delta_movement`].
    pub fn delta_movement(&self) -> Vec3 {
        self.delta_movement
    }

    /// `Entity#setDeltaMovement(Vec3)`: non-finite values are ignored.
    pub fn set_delta_movement(&mut self, delta_movement: Vec3) {
        if delta_movement.is_finite() {
            self.delta_movement = delta_movement;
        }
    }

    /// `Entity#setDeltaMovement(double, double, double)`.
    pub fn set_delta_movement_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.set_delta_movement(Vec3::new(x, y, z));
    }

    /// `Entity#addDeltaMovement(Vec3)`: non-finite increments are ignored; the
    /// resulting vector is also checked for finiteness.
    pub fn add_delta_movement(&mut self, momentum: Vec3) {
        if momentum.is_finite() {
            self.set_delta_movement(self.get_delta_movement().add(momentum));
        }
    }

    /// `Entity#addDeltaMovement(double, double, double)`.
    pub fn add_delta_movement_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.add_delta_movement(Vec3::new(x, y, z));
    }

    /// `Entity#push(Vec3)` (the part that changes movement).
    pub fn push(&mut self, impulse: Vec3) {
        if impulse.is_finite() {
            self.add_delta_movement_xyz(impulse.x, impulse.y, impulse.z);
        }
    }

    pub fn set_on_ground(&mut self, on_ground: bool) {
        self.on_ground = on_ground;
        if !on_ground {
            self.on_ground_no_blocks = false;
            if self.main_supporting_block_pos.is_some() {
                self.main_supporting_block_pos = None;
            }
        }
    }

    pub fn set_on_ground_with_movement(&mut self, on_ground: bool, movement: Vec3) {
        self.set_on_ground_with_movement_and_collision(
            on_ground,
            self.horizontal_collision,
            movement,
        );
    }

    pub fn set_on_ground_with_movement_and_collision(
        &mut self,
        on_ground: bool,
        horizontal_collision: bool,
        _movement: Vec3,
    ) {
        self.on_ground = on_ground;
        self.horizontal_collision = horizontal_collision;
        if !on_ground {
            self.on_ground_no_blocks = false;
            if self.main_supporting_block_pos.is_some() {
                self.main_supporting_block_pos = None;
            }
        }
    }

    /// `Entity#setOnGround(boolean)` with the level-dependent supporting block
    /// update.
    pub fn set_on_ground_in_cluster<const N: usize>(
        &mut self,
        on_ground: bool,
        cluster: &Cluster<'_, N>,
    ) {
        self.on_ground = on_ground;
        self.check_supporting_block(cluster, on_ground, None);
    }

    /// `Entity#setOnGroundWithMovement(boolean, Vec3)` with the supporting
    /// block update.
    pub fn set_on_ground_with_movement_in_cluster<const N: usize>(
        &mut self,
        on_ground: bool,
        movement: Vec3,
        cluster: &Cluster<'_, N>,
    ) {
        self.set_on_ground_with_movement_and_collision_in_cluster(
            on_ground,
            self.horizontal_collision,
            movement,
            cluster,
        );
    }

    /// `Entity#setOnGroundWithMovement(boolean, boolean, Vec3)` with the
    /// supporting block update.
    pub fn set_on_ground_with_movement_and_collision_in_cluster<const N: usize>(
        &mut self,
        on_ground: bool,
        horizontal_collision: bool,
        movement: Vec3,
        cluster: &Cluster<'_, N>,
    ) {
        self.on_ground = on_ground;
        self.horizontal_collision = horizontal_collision;
        self.check_supporting_block(cluster, on_ground, Some(movement));
    }

    /// `Entity#checkSupportingBlock(boolean, Vec3)`.
    pub fn check_supporting_block<const N: usize>(
        &mut self,
        cluster: &Cluster<'_, N>,
        on_ground: bool,
        movement: Option<Vec3>,
    ) {
        self.check_supporting_block_with_context(
            cluster,
            CollisionContext::empty(),
            on_ground,
            movement,
        );
    }

    /// Context-aware form of [`EntityData::check_supporting_block`].
    pub fn check_supporting_block_with_context<const N: usize>(
        &mut self,
        cluster: &Cluster<'_, N>,
        context: CollisionContext,
        on_ground: bool,
        movement: Option<Vec3>,
    ) {
        if on_ground {
            let bounding_box = self.bb;
            let test_area = AABB::new(
                bounding_box.min_x,
                bounding_box.min_y - 1.0e-6,
                bounding_box.min_z,
                bounding_box.max_x,
                bounding_box.min_y,
                bounding_box.max_z,
            );
            let mut supporting_block =
                cluster.find_supporting_block_with_context(context, self.position, test_area);
            if supporting_block.is_some() || self.on_ground_no_blocks {
                self.main_supporting_block_pos = supporting_block;
            } else if let Some(movement) = movement {
                let on_ground_collision_test_area =
                    test_area.move_xyz(-movement.x, 0.0, -movement.z);
                supporting_block = cluster.find_supporting_block_with_context(
                    context,
                    self.position,
                    on_ground_collision_test_area,
                );
                self.main_supporting_block_pos = supporting_block;
            }
            self.on_ground_no_blocks = supporting_block.is_none();
        } else {
            self.on_ground_no_blocks = false;
            if self.main_supporting_block_pos.is_some() {
                self.main_supporting_block_pos = None;
            }
        }
    }

    /// Context-aware `setOnGroundWithMovement(boolean, boolean, Vec3)`.
    pub fn set_on_ground_with_movement_and_collision_in_cluster_with_context<const N: usize>(
        &mut self,
        on_ground: bool,
        horizontal_collision: bool,
        movement: Vec3,
        cluster: &Cluster<'_, N>,
        context: CollisionContext,
    ) {
        self.on_ground = on_ground;
        self.horizontal_collision = horizontal_collision;
        self.check_supporting_block_with_context(cluster, context, on_ground, Some(movement));
    }

    /// `Entity#isSupportedBy(BlockPos)`.
    pub fn is_supported_by(&self, pos: BlockPos) -> bool {
        self.main_supporting_block_pos == Some(pos)
    }

    pub fn main_supporting_block_pos(&self) -> Option<BlockPos> {
        self.main_supporting_block_pos
    }

    pub fn on_ground_no_blocks(&self) -> bool {
        self.on_ground_no_blocks
    }

    /// `Entity#getOnPosLegacy`: `getOnPos(0.2F)`.
    pub fn get_on_pos_legacy<const N: usize>(&self, cluster: &Cluster<'_, N>) -> BlockPos {
        self.get_on_pos_offset(cluster, 0.2_f32)
    }

    /// `Entity#getBlockPosBelowThatAffectsMyMovement`: `getOnPos(0.500001F)`.
    pub fn get_block_pos_below_that_affects_my_movement<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
    ) -> BlockPos {
        self.get_on_pos_offset(cluster, 0.500001_f32)
    }

    /// `Entity#getOnPos()`: `getOnPos(1.0E-5F)`.
    pub fn get_on_pos<const N: usize>(&self, cluster: &Cluster<'_, N>) -> BlockPos {
        self.get_on_pos_offset(cluster, 1.0e-5_f32)
    }

    /// `Entity#getOnPos(float)`.
    pub fn get_on_pos_offset<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        offset: f32,
    ) -> BlockPos {
        if let Some(on_pos) = self.main_supporting_block_pos {
            if offset <= 1.0e-5_f32 {
                on_pos
            } else {
                let below_state = cluster.get_block_state(on_pos).unwrap_or(BlockState::AIR);
                if (offset <= 0.5 && cluster.block_is_fence(below_state))
                    || cluster.block_is_wall(below_state)
                    || cluster.block_is_fence_gate(below_state)
                {
                    on_pos
                } else {
                    on_pos.at_y(floor_i32(self.position.y - offset as f64))
                }
            }
        } else {
            BlockPos::new(
                floor_i32(self.position.x),
                floor_i32(self.position.y - offset as f64),
                floor_i32(self.position.z),
            )
        }
    }

    /// `Entity#getBlockSpeedFactor()`.
    pub fn get_block_speed_factor<const N: usize>(&self, cluster: &Cluster<'_, N>) -> f32 {
        let state = cluster
            .get_block_state(self.block_position)
            .unwrap_or(BlockState::AIR);
        let speed_factor_here = if state == BlockState::AIR {
            1.0
        } else {
            cluster.block_speed_factor(state)
        };
        if !cluster.is_water(state) && !cluster.is_bubble_column(state) {
            if speed_factor_here == 1.0 {
                cluster.block_speed_factor(
                    cluster
                        .get_block_state(self.get_block_pos_below_that_affects_my_movement(cluster))
                        .unwrap_or(BlockState::AIR),
                )
            } else {
                speed_factor_here
            }
        } else {
            speed_factor_here
        }
    }

    /// `Entity#getBlockJumpFactor()`.
    pub fn get_block_jump_factor<const N: usize>(&self, cluster: &Cluster<'_, N>) -> f32 {
        let here = cluster.block_jump_factor(
            cluster
                .get_block_state(self.block_position)
                .unwrap_or(BlockState::AIR),
        );
        let below = cluster.block_jump_factor(
            cluster
                .get_block_state(self.get_block_pos_below_that_affects_my_movement(cluster))
                .unwrap_or(BlockState::AIR),
        );
        if here == 1.0 { below } else { here }
    }

    pub fn stuck_speed_multiplier(&self) -> Vec3 {
        self.stuck_speed_multiplier
    }

    pub fn set_stuck_speed_multiplier(&mut self, multiplier: Vec3) {
        self.stuck_speed_multiplier = multiplier;
    }

    /// `Entity#makeStuckInBlock`.
    pub fn make_stuck_in_block(&mut self, _state: BlockState, speed_multiplier: Vec3) {
        self.fall_distance = 0.0;
        self.stuck_speed_multiplier = speed_multiplier;
    }

    pub fn no_physics(&self) -> bool {
        self.no_physics
    }

    pub fn set_no_physics(&mut self, no_physics: bool) {
        self.no_physics = no_physics;
    }

    pub fn move_dist(&self) -> f32 {
        self.move_dist
    }

    pub fn fly_dist(&self) -> f32 {
        self.fly_dist
    }

    pub fn fall_distance(&self) -> f64 {
        self.fall_distance
    }

    pub fn next_step(&self) -> f32 {
        self.next_step
    }

    pub fn on_ground(&self) -> bool {
        self.on_ground
    }

    pub fn is_on_ground(&self) -> bool {
        self.on_ground
    }

    pub fn horizontal_collision(&self) -> bool {
        self.horizontal_collision
    }

    pub fn vertical_collision(&self) -> bool {
        self.vertical_collision
    }

    pub fn vertical_collision_below(&self) -> bool {
        self.vertical_collision_below
    }

    pub fn minor_horizontal_collision(&self) -> bool {
        self.minor_horizontal_collision
    }

    pub fn set_horizontal_collision(&mut self, value: bool) {
        self.horizontal_collision = value;
    }

    pub fn set_vertical_collision(&mut self, value: bool) {
        self.vertical_collision = value;
    }

    pub fn set_vertical_collision_below(&mut self, value: bool) {
        self.vertical_collision_below = value;
    }

    pub fn set_minor_horizontal_collision(&mut self, value: bool) {
        self.minor_horizontal_collision = value;
    }

    pub fn get_requires_precise_position(&self) -> bool {
        self.requires_precise_position
    }

    pub fn requires_precise_position(&self) -> bool {
        self.requires_precise_position
    }

    pub fn set_requires_precise_position(&mut self, requires_precise_position: bool) {
        self.requires_precise_position = requires_precise_position;
    }

    pub fn get_move_simulation_type(&self) -> MoveSimulationType {
        MoveSimulationType::AuthoritativeSide
    }

    pub fn move_simulation_type(&self) -> MoveSimulationType {
        self.get_move_simulation_type()
    }

    pub fn tick_count(&self) -> i32 {
        self.tick_count
    }

    /// `Entity#setOldPos`: copies the current position into `xo/yo/zo` and
    /// `xOld/yOld/zOld`.
    pub fn set_old_pos(&mut self) {
        self.xo = self.position.x;
        self.yo = self.position.y;
        self.zo = self.position.z;
        self.x_old = self.position.x;
        self.y_old = self.position.y;
        self.z_old = self.position.z;
    }

    pub fn set_old_pos_xyz(&mut self, position: Vec3) {
        self.xo = position.x;
        self.yo = position.y;
        self.zo = position.z;
        self.x_old = position.x;
        self.y_old = position.y;
        self.z_old = position.z;
    }

    /// `Entity#setOldPosAndRot` (rotation itself is not modelled yet).
    pub fn set_old_pos_and_rot(&mut self) {
        self.set_old_pos();
    }

    /// `Entity#commonTick`: updates old position and tick count before the
    /// entity-specific `tick` runs.
    pub fn common_tick(&mut self) {
        self.set_old_pos_and_rot();
        self.tick_count = self.tick_count.wrapping_add(1);
    }
}

fn lerp(alpha: f64, p0: f64, p1: f64) -> f64 {
    p0 + alpha * (p1 - p0)
}

/// Alias for [`EntityData`] (the vanilla `Entity` base state).
pub type EntityBase = EntityData;
/// Alias for [`EntityData`].
pub type EntityState = EntityData;

/// An entity: a movable object that lives in the world independently of the
/// block at its position, mirroring Minecraft's `Entity`. Unlike
/// [`crate::block::Block`], which is a singleton shared by every state of a
/// block type, each entity is a distinct object holding its own data, so its
/// hooks take `&mut self`.
///
/// Register entities with [`Cluster::add_entity`]; the cluster ticks them in
/// registration order, like `ServerLevel#entityTickList`.
///
/// Implementations based on [`EntityData`] can simply return it from
/// [`Entity::entity_state`] and [`Entity::entity_state_mut`]; every spatial
/// method below then works with vanilla semantics. Existing minimal entities
/// that only override [`Entity::pos`] continue to work through defaults.
pub trait Entity<const N: usize> {
    /// Optional pointer to the embedded [`EntityData`] base state.
    fn entity_state(&self) -> Option<&EntityData> {
        None
    }

    /// Mutable pointer to the embedded [`EntityData`] base state.
    fn entity_state_mut(&mut self) -> Option<&mut EntityData> {
        None
    }

    /// `Entity#blockPosition`. Kept as the original minimal trait method.
    fn pos(&self) -> BlockPos {
        match self.entity_state() {
            Some(state) => state.block_position,
            None => BlockPos::containing_vec(self.position()),
        }
    }

    /// `Entity#blockPosition`.
    fn block_position(&self) -> BlockPos {
        match self.entity_state() {
            Some(state) => state.block_position,
            None => BlockPos::containing_vec(self.position()),
        }
    }

    /// `Entity#position`.
    fn position(&self) -> Vec3 {
        match self.entity_state() {
            Some(state) => state.position,
            None => Vec3::at_lower_corner_of(self.pos()),
        }
    }

    /// `Entity#chunkPosition`.
    fn chunk_position(&self) -> ChunkPos {
        match self.entity_state() {
            Some(state) => state.chunk_position,
            None => self.block_position().chunk_pos(),
        }
    }

    /// `Entity#getUUID`. Minimal entities that do not expose [`EntityData`]
    /// report the nil UUID.
    fn get_uuid(&self) -> Uuid {
        self.entity_state().map_or(Uuid::nil(), |state| state.uuid)
    }

    /// Alias for [`Entity::get_uuid`].
    fn uuid(&self) -> Uuid {
        self.get_uuid()
    }

    /// `Entity#getStringUUID`.
    fn get_string_uuid(&self) -> String {
        self.get_uuid().to_string()
    }

    /// `Entity#setUUID`.
    fn set_uuid(&mut self, uuid: Uuid) {
        if let Some(state) = self.entity_state_mut() {
            state.set_uuid(uuid);
        }
    }

    /// `Entity#getId`: returns the integer entity id (eid). Panics before
    /// assignment just like vanilla's `IllegalStateException`.
    fn get_id(&self) -> i32 {
        match self.entity_state() {
            Some(state) => state.get_id(),
            None => panic!("Tried to access entity ID before ID assignment"),
        }
    }

    /// Alias for [`Entity::get_id`].
    fn id(&self) -> i32 {
        self.get_id()
    }

    /// `Entity#setId`.
    fn set_id(&mut self, id: i32) {
        if let Some(state) = self.entity_state_mut() {
            state.set_id(id);
        }
    }

    /// Raw entity id field without the unassigned check; `0` when unassigned.
    /// Minimal entities without [`EntityData`] report `0`.
    fn raw_id(&self) -> i32 {
        self.entity_state().map_or(0, |state| state.id)
    }

    /// Alias for [`Entity::get_id`] using the eid name.
    fn get_eid(&self) -> i32 {
        self.get_id()
    }

    /// Alias for [`Entity::get_id`].
    fn eid(&self) -> i32 {
        self.get_id()
    }

    /// Alias for [`Entity::set_id`].
    fn set_eid(&mut self, id: i32) {
        self.set_id(id);
    }

    /// `Entity#xo`.
    fn xo(&self) -> f64 {
        self.entity_state().map_or(0.0, |state| state.xo)
    }

    /// `Entity#yo`.
    fn yo(&self) -> f64 {
        self.entity_state().map_or(0.0, |state| state.yo)
    }

    /// `Entity#zo`.
    fn zo(&self) -> f64 {
        self.entity_state().map_or(0.0, |state| state.zo)
    }

    /// `Entity#getX`.
    fn get_x(&self) -> f64 {
        self.position().x
    }

    /// `Entity#getY`.
    fn get_y(&self) -> f64 {
        self.position().y
    }

    /// `Entity#getZ`.
    fn get_z(&self) -> f64 {
        self.position().z
    }

    fn get_block_x(&self) -> i32 {
        self.block_position().x()
    }

    fn get_block_y(&self) -> i32 {
        self.block_position().y()
    }

    fn get_block_z(&self) -> i32 {
        self.block_position().z()
    }

    /// `Entity#setPos(Vec3)`.
    fn set_position(&mut self, position: Vec3) {
        if let Some(state) = self.entity_state_mut() {
            state.set_position(position);
        }
    }

    /// Alias for [`Entity::set_position`].
    fn set_pos(&mut self, position: Vec3) {
        self.set_position(position);
    }

    /// `Entity#setPos(double, double, double)`.
    fn set_pos_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.set_position(Vec3::new(x, y, z));
    }

    fn set_position_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.set_pos_xyz(x, y, z);
    }

    /// `Entity#setPosRaw(double, double, double)`.
    fn set_pos_raw(&mut self, x: f64, y: f64, z: f64) {
        if let Some(state) = self.entity_state_mut() {
            state.set_pos_raw(x, y, z);
        }
    }

    fn set_position_raw(&mut self, x: f64, y: f64, z: f64) {
        self.set_pos_raw(x, y, z);
    }

    fn reapply_position(&mut self) {
        if let Some(state) = self.entity_state_mut() {
            state.reapply_position();
        }
    }

    fn make_bounding_box(&self) -> AABB {
        self.dimensions().make_bounding_box(self.position())
    }

    /// `Entity#getBoundingBox`.
    fn bounding_box(&self) -> AABB {
        match self.entity_state() {
            Some(state) => state.bb,
            None => self.make_bounding_box(),
        }
    }

    fn get_bounding_box(&self) -> AABB {
        self.bounding_box()
    }

    fn bb(&self) -> AABB {
        self.bounding_box()
    }

    /// `Entity#setBoundingBox`.
    fn set_bounding_box(&mut self, bb: AABB) {
        if let Some(state) = self.entity_state_mut() {
            state.bb = bb;
        }
    }

    /// `Entity#getInterpolatedBoundingBox(float)`.
    fn get_interpolated_bounding_box(&self, partial_ticks: f32) -> AABB {
        if let Some(state) = self.entity_state() {
            state.get_interpolated_bounding_box(partial_ticks)
        } else {
            self.bounding_box()
        }
    }

    fn dimensions(&self) -> EntityDimensions {
        self.entity_state()
            .map_or_else(EntityDimensions::default, |state| state.dimensions)
    }

    fn get_dimensions(&self) -> EntityDimensions {
        self.dimensions()
    }

    fn get_bb_width(&self) -> f32 {
        self.dimensions().width
    }

    fn get_bb_height(&self) -> f32 {
        self.dimensions().height
    }

    fn get_eye_height(&self) -> f32 {
        self.entity_state().map_or(0.0, |state| state.eye_height)
    }

    fn get_eye_y(&self) -> f64 {
        self.get_y() + self.get_eye_height() as f64
    }

    fn get_eye_position(&self) -> Vec3 {
        Vec3::new(self.get_x(), self.get_eye_y(), self.get_z())
    }

    /// `Entity#getPosition(float partialTickTime)`.
    fn get_position(&self, partial_tick: f32) -> Vec3 {
        let alpha = partial_tick as f64;
        Vec3::new(
            lerp(alpha, self.xo(), self.get_x()),
            lerp(alpha, self.yo(), self.get_y()),
            lerp(alpha, self.zo(), self.get_z()),
        )
    }

    /// `Entity#getEyePosition(float partialTickTime)`.
    fn get_eye_position_partial(&self, partial_tick: f32) -> Vec3 {
        let alpha = partial_tick as f64;
        Vec3::new(
            lerp(alpha, self.xo(), self.get_x()),
            lerp(alpha, self.yo(), self.get_y()) + self.get_eye_height() as f64,
            lerp(alpha, self.zo(), self.get_z()),
        )
    }

    fn get_x_progress(&self, progress: f64) -> f64 {
        self.get_x() + self.get_bb_width() as f64 * progress
    }

    fn get_y_progress(&self, progress: f64) -> f64 {
        self.get_y() + self.get_bb_height() as f64 * progress
    }

    fn get_z_progress(&self, progress: f64) -> f64 {
        self.get_z() + self.get_bb_width() as f64 * progress
    }

    /// `Entity#getDeltaMovement`.
    fn get_delta_movement(&self) -> Vec3 {
        self.entity_state()
            .map_or(Vec3::ZERO, |state| state.delta_movement)
    }

    /// Alias for [`Entity::get_delta_movement`].
    fn delta_movement(&self) -> Vec3 {
        self.get_delta_movement()
    }

    /// `Entity#setDeltaMovement(Vec3)`.
    fn set_delta_movement(&mut self, delta_movement: Vec3) {
        if let Some(state) = self.entity_state_mut() {
            state.set_delta_movement(delta_movement);
        }
    }

    fn set_delta_movement_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.set_delta_movement(Vec3::new(x, y, z));
    }

    /// `Entity#addDeltaMovement(Vec3)`.
    fn add_delta_movement(&mut self, momentum: Vec3) {
        if let Some(state) = self.entity_state_mut() {
            state.add_delta_movement(momentum);
        }
    }

    fn add_delta_movement_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.add_delta_movement(Vec3::new(x, y, z));
    }

    fn push(&mut self, impulse: Vec3) {
        self.add_delta_movement(impulse);
    }

    /// `Entity#setOnGround`.
    fn set_on_ground(&mut self, on_ground: bool) {
        if let Some(state) = self.entity_state_mut() {
            state.set_on_ground(on_ground);
        }
    }

    /// `Entity#setOnGroundWithMovement(boolean, Vec3)`.
    fn set_on_ground_with_movement(&mut self, on_ground: bool, movement: Vec3) {
        if let Some(state) = self.entity_state_mut() {
            state.set_on_ground_with_movement(on_ground, movement);
        }
    }

    /// `Entity#setOnGroundWithMovement(boolean, boolean, Vec3)`.
    fn set_on_ground_with_movement_and_collision(
        &mut self,
        on_ground: bool,
        horizontal_collision: bool,
        movement: Vec3,
    ) {
        if let Some(state) = self.entity_state_mut() {
            state.set_on_ground_with_movement_and_collision(
                on_ground,
                horizontal_collision,
                movement,
            );
        }
    }

    /// `Entity#onGround`.
    fn on_ground(&self) -> bool {
        self.entity_state().is_some_and(|state| state.on_ground)
    }

    fn is_on_ground(&self) -> bool {
        self.on_ground()
    }

    /// `Entity#horizontalCollision`.
    fn horizontal_collision(&self) -> bool {
        self.entity_state()
            .is_some_and(|state| state.horizontal_collision)
    }

    /// `Entity#verticalCollision`.
    fn vertical_collision(&self) -> bool {
        self.entity_state()
            .is_some_and(|state| state.vertical_collision)
    }

    fn vertical_collision_below(&self) -> bool {
        self.entity_state()
            .is_some_and(|state| state.vertical_collision_below)
    }

    fn minor_horizontal_collision(&self) -> bool {
        self.entity_state()
            .is_some_and(|state| state.minor_horizontal_collision)
    }

    fn set_horizontal_collision(&mut self, value: bool) {
        if let Some(state) = self.entity_state_mut() {
            state.horizontal_collision = value;
        }
    }

    fn set_vertical_collision(&mut self, value: bool) {
        if let Some(state) = self.entity_state_mut() {
            state.vertical_collision = value;
        }
    }

    fn set_vertical_collision_below(&mut self, value: bool) {
        if let Some(state) = self.entity_state_mut() {
            state.vertical_collision_below = value;
        }
    }

    fn set_minor_horizontal_collision(&mut self, value: bool) {
        if let Some(state) = self.entity_state_mut() {
            state.minor_horizontal_collision = value;
        }
    }

    /// `Entity#mainSupportingBlockPos`.
    fn main_supporting_block_pos(&self) -> Option<BlockPos> {
        self.entity_state()
            .and_then(|state| state.main_supporting_block_pos)
    }

    /// `Entity#isSupportedBy(BlockPos)`.
    fn is_supported_by(&self, pos: BlockPos) -> bool {
        self.main_supporting_block_pos() == Some(pos)
    }

    /// `Entity#onGroundNoBlocks`.
    fn on_ground_no_blocks(&self) -> bool {
        self.entity_state()
            .is_some_and(|state| state.on_ground_no_blocks)
    }

    /// `Entity#getOnPosLegacy`.
    fn get_on_pos_legacy(&self, cluster: &Cluster<'_, N>) -> BlockPos {
        self.entity_state().map_or_else(
            || BlockPos::containing_vec(self.position()),
            |state| state.get_on_pos_legacy(cluster),
        )
    }

    /// `Entity#getBlockPosBelowThatAffectsMyMovement`.
    fn get_block_pos_below_that_affects_my_movement(&self, cluster: &Cluster<'_, N>) -> BlockPos {
        self.entity_state().map_or_else(
            || {
                BlockPos::new(
                    floor_i32(self.get_x()),
                    floor_i32(self.get_y() - 0.500001_f32 as f64),
                    floor_i32(self.get_z()),
                )
            },
            |state| state.get_block_pos_below_that_affects_my_movement(cluster),
        )
    }

    /// `Entity#getOnPos`.
    fn get_on_pos(&self, cluster: &Cluster<'_, N>) -> BlockPos {
        self.entity_state()
            .map_or_else(|| self.block_position(), |state| state.get_on_pos(cluster))
    }

    /// `Entity#getBlockSpeedFactor`.
    fn get_block_speed_factor(&self, cluster: &Cluster<'_, N>) -> f32 {
        self.entity_state()
            .map_or(1.0, |state| state.get_block_speed_factor(cluster))
    }

    /// `Entity#getBlockJumpFactor`.
    fn get_block_jump_factor(&self, cluster: &Cluster<'_, N>) -> f32 {
        self.entity_state()
            .map_or(1.0, |state| state.get_block_jump_factor(cluster))
    }

    /// `Entity#stuckSpeedMultiplier`.
    fn stuck_speed_multiplier(&self) -> Vec3 {
        self.entity_state()
            .map_or(Vec3::ZERO, |state| state.stuck_speed_multiplier)
    }

    /// `Entity#makeStuckInBlock`.
    fn make_stuck_in_block(&mut self, block_state: BlockState, speed_multiplier: Vec3) {
        if let Some(state) = self.entity_state_mut() {
            state.make_stuck_in_block(block_state, speed_multiplier);
        }
    }

    /// `Entity#noPhysics`.
    fn no_physics(&self) -> bool {
        self.entity_state().is_some_and(|state| state.no_physics)
    }

    fn set_no_physics(&mut self, no_physics: bool) {
        if let Some(state) = self.entity_state_mut() {
            state.no_physics = no_physics;
        }
    }

    /// `Entity#moveDist`.
    fn move_dist(&self) -> f32 {
        self.entity_state().map_or(0.0, |state| state.move_dist)
    }

    /// `Entity#flyDist`.
    fn fly_dist(&self) -> f32 {
        self.entity_state().map_or(0.0, |state| state.fly_dist)
    }

    /// `Entity#fallDistance`.
    fn fall_distance(&self) -> f64 {
        self.entity_state().map_or(0.0, |state| state.fall_distance)
    }

    /// `Entity#nextStep`.
    fn next_step(&self) -> f32 {
        self.entity_state().map_or(1.0, |state| state.next_step)
    }

    /// `Entity#getRequiresPrecisePosition`.
    fn get_requires_precise_position(&self) -> bool {
        self.entity_state()
            .is_some_and(|state| state.requires_precise_position)
    }

    fn requires_precise_position(&self) -> bool {
        self.get_requires_precise_position()
    }

    /// `Entity#setRequiresPrecisePosition`.
    fn set_requires_precise_position(&mut self, requires_precise_position: bool) {
        if let Some(state) = self.entity_state_mut() {
            state.requires_precise_position = requires_precise_position;
        }
    }

    /// `Entity#getMoveSimulationType`. Defaults to `AUTHORITATIVE_SIDE`.
    fn get_move_simulation_type(&self) -> MoveSimulationType {
        MoveSimulationType::AuthoritativeSide
    }

    fn move_simulation_type(&self) -> MoveSimulationType {
        self.get_move_simulation_type()
    }

    /// `Entity#isLocalInstanceAuthoritative`: the cluster models a server
    /// level, where every entity's local instance is authoritative.
    fn is_local_instance_authoritative(&self) -> bool {
        true
    }

    /// `Entity#canSimulateMovement`.
    fn can_simulate_movement(&self) -> bool {
        match self.get_move_simulation_type() {
            MoveSimulationType::ServerAndClient => true,
            MoveSimulationType::AuthoritativeSide => self.is_local_instance_authoritative(),
            MoveSimulationType::AuthoritativeSideAndServer => true,
        }
    }

    fn tick_count(&self) -> i32 {
        self.entity_state().map_or(0, |state| state.tick_count)
    }

    /// `Entity#setOldPos`.
    fn set_old_pos(&mut self) {
        if let Some(state) = self.entity_state_mut() {
            state.set_old_pos();
        }
    }

    fn set_old_pos_xyz(&mut self, position: Vec3) {
        if let Some(state) = self.entity_state_mut() {
            state.set_old_pos_xyz(position);
        }
    }

    /// `Entity#setOldPosAndRot`.
    fn set_old_pos_and_rot(&mut self) {
        if let Some(state) = self.entity_state_mut() {
            state.set_old_pos_and_rot();
        }
    }

    /// `Entity#commonTick`: called before [`Entity::tick`] by
    /// `ServerLevel#tickNonPassenger`.
    fn common_tick(&mut self) {
        if let Some(state) = self.entity_state_mut() {
            state.common_tick();
        }
    }

    /// `Entity#maxUpStep`.
    fn max_up_step(&self) -> f32 {
        0.0
    }

    /// `Entity#maybeBackOffFromEdge` (protected). The base implementation
    /// returns the input movement unchanged.
    fn maybe_back_off_from_edge(&self, delta: Vec3, _mover_type: MoverType) -> Vec3 {
        delta
    }

    /// `Entity#isHorizontalCollisionMinor` (protected).
    fn is_horizontal_collision_minor(&self, _movement: Vec3) -> bool {
        false
    }

    /// `Entity#getEntityBounciness` (protected).
    fn get_entity_bounciness(&self) -> f64 {
        0.0
    }

    /// `Entity#getDefaultGravity` (protected).
    fn get_default_gravity(&self) -> f64 {
        0.0
    }

    /// `Entity#isNoGravity`.
    fn is_no_gravity(&self) -> bool {
        false
    }

    /// `Entity#getGravity`.
    fn get_gravity(&self) -> f64 {
        if self.is_no_gravity() {
            0.0
        } else {
            self.get_default_gravity()
        }
    }

    /// `Entity#getEffectiveGravity` (protected).
    fn get_effective_gravity(&self) -> f64 {
        self.get_gravity()
    }

    /// `Entity#applyGravity`: adds the effective gravity to vertical velocity,
    /// or clears vertical velocity when the entity has no gravity.
    fn apply_gravity(&mut self) {
        let delta = self.get_delta_movement();
        if self.is_no_gravity() {
            self.set_delta_movement(Vec3::new(delta.x, 0.0, delta.z));
        } else {
            let gravity = self.get_effective_gravity();
            self.set_delta_movement(Vec3::new(delta.x, delta.y - gravity, delta.z));
        }
    }

    /// `Entity#getAirDrag` (protected).
    fn get_air_drag(&self) -> f32 {
        0.98
    }

    /// `Entity#getMovementEmission` (protected).
    fn get_movement_emission(&self) -> MovementEmission {
        MovementEmission::All
    }

    /// The `LivingEntity` adjustment in `Entity#getBlockBounciness`: base
    /// entities multiply block restitution by `0.8F`.
    fn get_block_bounciness(&self, block_bounciness: f32) -> f64 {
        (block_bounciness * 0.8) as f64
    }

    /// `Entity#isSuppressingBounce`.
    fn is_suppressing_bounce(&self) -> bool {
        false
    }

    /// `Entity#isSteppingCarefully`.
    fn is_stepping_carefully(&self) -> bool {
        false
    }

    /// `Entity#isCrouching`.
    fn is_crouching(&self) -> bool {
        false
    }

    /// `Entity#isSwimming`.
    fn is_swimming(&self) -> bool {
        false
    }

    /// `Entity#isOnRails`.
    fn is_on_rails(&self) -> bool {
        false
    }

    /// `Entity#isInWater`.
    fn is_in_water(&self) -> bool {
        false
    }

    /// `Entity#isPassenger`.
    fn is_passenger(&self) -> bool {
        false
    }

    /// `Entity#isDescending` (used by `CollisionContext.of`).
    fn is_descending(&self) -> bool {
        false
    }

    /// `Entity#canBeCollidedWith(@Nullable Entity)`. The base entity is not
    /// collidable; entities that participate in entity collisions override.
    fn can_be_collided_with(&self) -> bool {
        false
    }

    /// `Entity#isPassengerOfSameVehicle(Entity)` (no passenger system yet).
    fn is_passenger_of_same_vehicle(&self, _other: &dyn Entity<N>) -> bool {
        false
    }

    /// `Entity#canCollideWith(Entity)`.
    fn can_collide_with(&self, other: &dyn Entity<N>) -> bool {
        other.can_be_collided_with() && !self.is_passenger_of_same_vehicle(other)
    }

    /// `Entity#ignoreExplosion`: whether explosion damage and knockback are
    /// skipped for this entity.
    fn ignore_explosion(&self) -> bool {
        false
    }

    /// The Y coordinate used for explosion direction/distance calculations.
    /// Vanilla uses the eye height for most entities and the feet for
    /// `PrimedTnt`.
    fn get_explosion_sample_y(&self) -> f64 {
        self.get_eye_y()
    }

    /// Explosion damage hook (`Entity#hurtServer` in the explosion path).
    /// The base entity has no health system, so this is a no-op; entities
    /// with health override it.
    fn hurt_by_explosion(&mut self, _amount: f32, _owner_uuid: Option<Uuid>) {}

    /// `Entity#setOnGround(boolean)` with supporting-block lookup.
    fn set_on_ground_in_cluster(&mut self, on_ground: bool, cluster: &Cluster<'_, N>) {
        if let Some(state) = self.entity_state_mut() {
            state.set_on_ground_in_cluster(on_ground, cluster);
        }
    }

    /// `Entity#setOnGroundWithMovement(boolean, Vec3)` with supporting-block
    /// lookup.
    fn set_on_ground_with_movement_in_cluster(
        &mut self,
        on_ground: bool,
        movement: Vec3,
        cluster: &Cluster<'_, N>,
    ) {
        if let Some(state) = self.entity_state_mut() {
            state.set_on_ground_with_movement_in_cluster(on_ground, movement, cluster);
        }
    }

    /// `Entity#setOnGroundWithMovement(boolean, boolean, Vec3)` with
    /// supporting-block lookup.
    fn set_on_ground_with_movement_and_collision_in_cluster(
        &mut self,
        on_ground: bool,
        horizontal_collision: bool,
        movement: Vec3,
        cluster: &Cluster<'_, N>,
    ) {
        if let Some(state) = self.entity_state_mut() {
            state.set_on_ground_with_movement_and_collision_in_cluster(
                on_ground,
                horizontal_collision,
                movement,
                cluster,
            );
        }
    }

    /// `Entity#getAvailableSpaceBelow(double)`.
    fn get_available_space_below(&self, cluster: &Cluster<'_, N>, max_distance: f64) -> f64 {
        self.entity_state().map_or(max_distance, |state| {
            get_available_space_below(state, self, cluster, max_distance)
        })
    }

    /// `Entity#move(MoverType, Vec3)`: moves the entity with vanilla collision
    /// resolution, sweep step-up, collision flags, supporting-block tracking,
    /// bounce restitution and movement emission.
    fn move_entity(&mut self, cluster: &mut Cluster<'_, N>, mover_type: MoverType, delta: Vec3) {
        let mut data = match self.entity_state() {
            Some(state) => *state,
            None => return,
        };
        move_entity_impl(&*self, &mut data, cluster, mover_type, delta);
        if let Some(state) = self.entity_state_mut() {
            *state = data;
        }
    }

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

struct BaseEntityHooks;

impl<const N: usize> Entity<N> for BaseEntityHooks {
    fn is_removed(&self) -> bool {
        false
    }

    fn set_removed(&mut self) {}

    fn clear_removed(&mut self) {}

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// `Mth.equal(double, double)`: `Math.abs(b - a) < 1.0E-5F`.
fn mth_equal(a: f64, b: f64) -> bool {
    (b - a).abs() < 1.0e-5_f32 as f64
}

/// `Direction.axisStepOrder(Vec3)`.
fn axis_step_order(movement: Vec3) -> [Axis; 3] {
    if movement.x.abs() < movement.z.abs() {
        [Axis::Y, Axis::Z, Axis::X]
    } else {
        [Axis::Y, Axis::X, Axis::Z]
    }
}

fn context_for<E: Entity<N> + ?Sized, const N: usize>(
    data: &EntityData,
    entity: &E,
) -> CollisionContext {
    CollisionContext::of_entity(data.position.y, entity.is_descending())
}

fn collect_colliders_ignoring_world_border<const N: usize>(
    cluster: &Cluster<'_, N>,
    context: CollisionContext,
    entity_colliders: &[VoxelShape],
    bounding_box: AABB,
) -> Vec<VoxelShape> {
    let mut colliders = Vec::with_capacity(entity_colliders.len() + 1);
    colliders.extend_from_slice(entity_colliders);
    colliders.extend(cluster.get_block_collisions(context, bounding_box));
    colliders
}

/// `Entity#collideWithShapes(Vec3, AABB, List<VoxelShape>)`.
pub fn collide_with_shapes(movement: Vec3, bounding_box: AABB, shapes: &[VoxelShape]) -> Vec3 {
    if shapes.is_empty() {
        return movement;
    }
    let mut resolved_movement = Vec3::ZERO;
    for axis in axis_step_order(movement) {
        let axis_movement = movement.get(axis);
        if axis_movement != 0.0 {
            let collision = Shapes::collide(
                axis,
                bounding_box.move_vec(resolved_movement),
                shapes,
                axis_movement,
            );
            resolved_movement = resolved_movement.with(axis, collision);
        }
    }
    resolved_movement
}

/// `Entity#collideBoundingBox(CollisionContext, Vec3, AABB, Level,
/// List<VoxelShape>)`.
pub fn collide_bounding_box<const N: usize>(
    movement: Vec3,
    bounding_box: AABB,
    cluster: &Cluster<'_, N>,
    context: CollisionContext,
    entity_colliders: &[VoxelShape],
) -> Vec3 {
    let colliders = collect_colliders_ignoring_world_border(
        cluster,
        context,
        entity_colliders,
        bounding_box.expand_towards(movement),
    );
    collide_with_shapes(movement, bounding_box, &colliders)
}

/// `Entity#collectAllColliders(Entity, Level, AABB)` (without a source entity
/// reference; entity collisions can be supplied by the caller).
pub fn collect_all_colliders<const N: usize>(
    cluster: &Cluster<'_, N>,
    context: CollisionContext,
    entity_colliders: &[VoxelShape],
    bounding_box: AABB,
) -> Vec<VoxelShape> {
    collect_colliders_ignoring_world_border(cluster, context, entity_colliders, bounding_box)
}

/// `Entity#collectCandidateStepUpHeights`.
pub fn collect_candidate_step_up_heights(
    bounding_box: AABB,
    colliders: &[VoxelShape],
    max_step_height: f32,
    step_height_to_skip: f32,
) -> Vec<f32> {
    let mut candidates: Vec<f32> = Vec::new();
    for collider in colliders {
        for &coord in collider.get_coords(Axis::Y) {
            let relative_coord = (coord - bounding_box.min_y) as f32;
            if relative_coord < 0.0 || relative_coord == step_height_to_skip {
                continue;
            }
            if relative_coord > max_step_height {
                break;
            }
            if !candidates.contains(&relative_coord) {
                candidates.push(relative_coord);
            }
        }
    }
    candidates.sort_unstable_by(|a, b| a.total_cmp(b));
    candidates
}

/// `Entity#getAvailableSpaceBelow(double)`.
pub fn get_available_space_below<const N: usize, E: Entity<N> + ?Sized>(
    data: &EntityData,
    entity: &E,
    cluster: &Cluster<'_, N>,
    max_distance: f64,
) -> f64 {
    let aabb = data.bb;
    let below = aabb
        .set_min_y(aabb.min_y - max_distance)
        .set_max_y(aabb.min_y);
    let context = context_for(data, entity);
    let entity_colliders = cluster.get_entity_collisions(entity, below);
    let colliders = collect_all_colliders(cluster, context, &entity_colliders, below);
    if colliders.is_empty() {
        max_distance
    } else {
        -Shapes::collide(Axis::Y, aabb, &colliders, -max_distance)
    }
}

fn limit_piston_movement<const N: usize>(
    data: &mut EntityData,
    cluster: &Cluster<'_, N>,
    vec: Vec3,
) -> Vec3 {
    if vec.length_sqr() <= 1.0e-7 {
        return vec;
    }
    let current_game_time = cluster.game_time();
    if current_game_time != data.piston_deltas_game_time {
        data.piston_deltas = [0.0; 3];
        data.piston_deltas_game_time = current_game_time;
    }
    if vec.x != 0.0 {
        let xa = apply_piston_movement_restriction(data, Axis::X, vec.x);
        if xa.abs() <= 1.0e-5_f32 as f64 {
            Vec3::ZERO
        } else {
            Vec3::new(xa, 0.0, 0.0)
        }
    } else if vec.y != 0.0 {
        let ya = apply_piston_movement_restriction(data, Axis::Y, vec.y);
        if ya.abs() <= 1.0e-5_f32 as f64 {
            Vec3::ZERO
        } else {
            Vec3::new(0.0, ya, 0.0)
        }
    } else if vec.z != 0.0 {
        let za = apply_piston_movement_restriction(data, Axis::Z, vec.z);
        if za.abs() <= 1.0e-5_f32 as f64 {
            Vec3::ZERO
        } else {
            Vec3::new(0.0, 0.0, za)
        }
    } else {
        Vec3::ZERO
    }
}

fn apply_piston_movement_restriction(data: &mut EntityData, axis: Axis, amount: f64) -> f64 {
    let ordinal = match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    };
    let min = (amount + data.piston_deltas[ordinal]).clamp(-0.51, 0.51);
    let amount = min - data.piston_deltas[ordinal];
    data.piston_deltas[ordinal] = min;
    amount
}

fn collide_entity_delta<E: Entity<N> + ?Sized, const N: usize>(
    entity: &E,
    data: &EntityData,
    cluster: &Cluster<'_, N>,
    movement: Vec3,
) -> Vec3 {
    let aabb = data.bb;
    let max_up_step = entity.max_up_step();
    let context = context_for(data, entity);
    let expanded = aabb
        .expand_towards(movement)
        .expand_towards_xyz(0.0, max_up_step as f64, 0.0);
    let entity_colliders = cluster.get_entity_collisions(entity, expanded);
    let movement_step = if movement.length_sqr() == 0.0 {
        movement
    } else {
        collide_bounding_box(movement, aabb, cluster, context, &entity_colliders)
    };
    let x_collision = movement.x != movement_step.x;
    let y_collision = movement.y != movement_step.y;
    let z_collision = movement.z != movement_step.z;
    let on_ground_after_collision = y_collision && movement.y < 0.0;
    if max_up_step > 0.0
        && (on_ground_after_collision || data.on_ground())
        && (x_collision || z_collision)
    {
        let grounded_aabb = if on_ground_after_collision {
            aabb.move_xyz(0.0, movement_step.y, 0.0)
        } else {
            aabb
        };
        let mut step_up_aabb =
            grounded_aabb.expand_towards_xyz(movement.x, max_up_step as f64, movement.z);
        if !on_ground_after_collision {
            step_up_aabb = step_up_aabb.expand_towards_xyz(0.0, -(1.0e-5_f32 as f64), 0.0);
        }
        let colliders = collect_colliders_ignoring_world_border(
            cluster,
            context,
            &entity_colliders,
            step_up_aabb,
        );
        let step_height_to_skip = movement_step.y as f32;
        let candidate_step_up_heights = collect_candidate_step_up_heights(
            grounded_aabb,
            &colliders,
            max_up_step,
            step_height_to_skip,
        );
        for candidate_step_up_height in candidate_step_up_heights {
            let step_from_ground = collide_with_shapes(
                Vec3::new(movement.x, candidate_step_up_height as f64, movement.z),
                grounded_aabb,
                &colliders,
            );
            if step_from_ground.horizontal_distance_sqr() > movement_step.horizontal_distance_sqr()
            {
                let distance_to_ground = aabb.min_y - grounded_aabb.min_y;
                return step_from_ground.subtract_xyz(0.0, distance_to_ground, 0.0);
            }
        }
    }
    movement_step
}

fn restitute_movement_after_collisions<E: Entity<N> + ?Sized, const N: usize>(
    entity: &E,
    data: &mut EntityData,
    cluster: &mut Cluster<'_, N>,
    effect_state: BlockState,
    x_collision: bool,
    z_collision: bool,
    movement: Vec3,
) {
    let mut restitution = if entity.is_suppressing_bounce() {
        0.0
    } else {
        entity.get_entity_bounciness()
    };
    let current_movement = data.get_delta_movement();
    let mut movement_after_bounce = current_movement;
    if x_collision {
        movement_after_bounce =
            movement_after_bounce.with(Axis::X, -current_movement.x * restitution);
    }
    if z_collision {
        movement_after_bounce =
            movement_after_bounce.with(Axis::Z, -current_movement.z * restitution);
    }
    let mut bounced = restitution > 0.0 && (x_collision || z_collision);
    if data.vertical_collision {
        if data.vertical_collision_below {
            restitution = if -current_movement.y > entity.get_effective_gravity()
                && !entity.is_suppressing_bounce()
                && !cluster.block_suppresses_bounce(effect_state)
            {
                restitution.max(
                    entity.get_block_bounciness(cluster.block_bounce_restitution(effect_state)),
                )
            } else {
                0.0
            };
        }
        let (gravity_compensation, effective_drag) = if restitution > 0.0 {
            let portion_with_movement = movement.y / current_movement.y;
            let gravity_compensation = portion_with_movement * entity.get_effective_gravity();
            let effective_drag = lerp(portion_with_movement, 1.0, entity.get_air_drag() as f64);
            bounced = true;
            (gravity_compensation, effective_drag)
        } else {
            (0.0, 1.0)
        };
        movement_after_bounce = movement_after_bounce.with(
            Axis::Y,
            (gravity_compensation - current_movement.y) * effective_drag * restitution,
        );
    }
    if bounced {
        let bounce_pos = data.get_block_pos_below_that_affects_my_movement(cluster);
        cluster.bounce_on(effect_state, bounce_pos, data.fall_distance);
        // `Entity#gameEvent(GameEvent.BOUNCE)` and `syncPosition` have no
        // systems yet.
    }
    data.set_delta_movement(movement_after_bounce);
}

#[allow(clippy::too_many_arguments)]
fn vibration_and_sound_effects_from_block<E: Entity<N> + ?Sized, const N: usize>(
    data: &EntityData,
    cluster: &Cluster<'_, N>,
    entity: &E,
    pos: BlockPos,
    block_state: BlockState,
    should_sound: bool,
    should_vibrate: bool,
    clipped_movement: Vec3,
) -> bool {
    if block_state == BlockState::AIR {
        return false;
    }
    let is_climbable = cluster.is_state_climbable(block_state);
    if (data.on_ground()
        || is_climbable
        || entity.is_crouching() && clipped_movement.y == 0.0
        || entity.is_on_rails())
        && !entity.is_swimming()
    {
        if should_sound {
            let _ = pos;
            // Block step sounds are not modelled yet.
        }
        if should_vibrate {
            // `Level#gameEvent(GameEvent.STEP, ...)` is not modelled yet.
        }
        true
    } else {
        false
    }
}

fn apply_movement_emission_and_play_sound<E: Entity<N> + ?Sized, const N: usize>(
    entity: &E,
    data: &mut EntityData,
    cluster: &Cluster<'_, N>,
    emission: MovementEmission,
    clipped_movement: Vec3,
    effect_pos: BlockPos,
    effect_state: BlockState,
) {
    let moved_distance = (clipped_movement.length() * 0.6_f32 as f64) as f32;
    let horizontal_moved_distance =
        (clipped_movement.horizontal_distance() * 0.6_f32 as f64) as f32;
    let supporting_pos = data.get_on_pos(cluster);
    let supporting_state = cluster
        .get_block_state(supporting_pos)
        .unwrap_or(BlockState::AIR);
    let climbing = cluster.is_state_climbable(supporting_state);
    data.move_dist += if climbing {
        moved_distance
    } else {
        horizontal_moved_distance
    };
    data.fly_dist += moved_distance;
    if data.move_dist > data.next_step && supporting_state != BlockState::AIR {
        let only_effect_state_emissions = supporting_pos == effect_pos;
        let mut produced_side_effects = vibration_and_sound_effects_from_block(
            data,
            cluster,
            entity,
            effect_pos,
            effect_state,
            emission.emits_sounds(),
            only_effect_state_emissions,
            clipped_movement,
        );
        if !only_effect_state_emissions {
            produced_side_effects |= vibration_and_sound_effects_from_block(
                data,
                cluster,
                entity,
                supporting_pos,
                supporting_state,
                false,
                emission.emits_events(),
                clipped_movement,
            );
        }
        if produced_side_effects {
            data.next_step = ((data.move_dist as i32) + 1) as f32;
        } else if entity.is_in_water() {
            data.next_step = ((data.move_dist as i32) + 1) as f32;
            // Swim sound / game event are not modelled yet.
        }
    } else if supporting_state == BlockState::AIR {
        // `Entity#processFlappingMovement` has no flapping entities yet.
    }
}

fn move_entity_impl<E: Entity<N> + ?Sized, const N: usize>(
    entity: &E,
    data: &mut EntityData,
    cluster: &mut Cluster<'_, N>,
    mover_type: MoverType,
    mut delta: Vec3,
) {
    if data.no_physics {
        data.set_pos_xyz(
            data.get_x() + delta.x,
            data.get_y() + delta.y,
            data.get_z() + delta.z,
        );
        // `recordMovement` is a no-op without an interpolation handler.
        data.horizontal_collision = false;
        data.vertical_collision = false;
        data.vertical_collision_below = false;
        data.minor_horizontal_collision = false;
        return;
    }

    if mover_type == MoverType::Piston {
        delta = limit_piston_movement(data, cluster, delta);
        if delta == Vec3::ZERO {
            return;
        }
    }

    if data.stuck_speed_multiplier.length_sqr() > 1.0e-7 {
        if mover_type != MoverType::Piston {
            delta = delta.multiply(data.stuck_speed_multiplier);
        }
        data.stuck_speed_multiplier = Vec3::ZERO;
        data.set_delta_movement(Vec3::ZERO);
    }

    delta = entity.maybe_back_off_from_edge(delta, mover_type);
    let movement = collide_entity_delta(entity, data, cluster, delta);
    let movement_length = movement.length_sqr();
    if movement_length > 1.0e-7 || delta.length_sqr() - movement_length < 1.0e-7 {
        let pos = data.position();
        let new_position = pos.add(movement);
        data.set_pos_xyz(new_position.x, new_position.y, new_position.z);
        // `recordMovement` is a no-op without an interpolation handler.
    }

    let x_collision = !mth_equal(delta.x, movement.x);
    let z_collision = !mth_equal(delta.z, movement.z);
    data.horizontal_collision = x_collision || z_collision;
    let moved_vertically = delta.y.abs() > 0.0;
    if moved_vertically || entity.is_local_instance_authoritative() {
        data.vertical_collision = delta.y != movement.y;
        data.vertical_collision_below = data.vertical_collision && delta.y < 0.0;
        let context = context_for(data, entity);
        data.set_on_ground_with_movement_and_collision_in_cluster_with_context(
            data.vertical_collision_below,
            data.horizontal_collision,
            movement,
            cluster,
            context,
        );
    }

    if data.horizontal_collision {
        data.minor_horizontal_collision = entity.is_horizontal_collision_minor(movement);
    } else {
        data.minor_horizontal_collision = false;
    }

    let effect_pos = data.get_on_pos_legacy(cluster);
    let effect_state = cluster
        .get_block_state(effect_pos)
        .unwrap_or(BlockState::AIR);
    if entity.can_simulate_movement()
        && (moved_vertically && data.vertical_collision || data.horizontal_collision)
    {
        restitute_movement_after_collisions(
            entity,
            data,
            cluster,
            effect_state,
            x_collision,
            z_collision,
            movement,
        );
    }

    // The cluster models the server level, where `!isClientSide()` is always
    // true for this branch.
    let emission = entity.get_movement_emission();
    if emission.emits_anything() && !entity.is_passenger() {
        apply_movement_emission_and_play_sound(
            entity,
            data,
            cluster,
            emission,
            movement,
            effect_pos,
            effect_state,
        );
    }

    let block_speed_factor = data.get_block_speed_factor(cluster) as f64;
    data.set_delta_movement(data.get_delta_movement().multiply_xyz(
        block_speed_factor,
        1.0,
        block_speed_factor,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::boxed::Box;
    use uuid::{Variant, Version};

    fn data() -> EntityData {
        EntityData::new(EntityDimensions::fixed(0.98, 0.98).with_eye_height(0.15))
    }

    #[test]
    fn constructor_generates_a_fresh_vanilla_uuid() {
        let a = data();
        let b = data();
        assert_ne!(a.get_uuid(), b.get_uuid());
        assert!(!a.get_uuid().is_nil());
        assert_eq!(a.get_uuid().get_version(), Some(Version::Random));
        assert_eq!(a.get_uuid().get_variant(), Variant::RFC4122);
        assert_eq!(a.get_uuid(), a.uuid());
        assert_eq!(a.get_string_uuid(), a.get_uuid().to_string());
    }

    #[test]
    fn set_uuid_replaces_the_uuid() {
        let mut a = data();
        let fixed = Uuid::parse_str("01234567-89ab-4def-8123-456789abcdef").unwrap();
        a.set_uuid(fixed);
        assert_eq!(a.get_uuid(), fixed);
        assert_eq!(a.get_string_uuid(), "01234567-89ab-4def-8123-456789abcdef");

        let mut b = EntityData::new_with_uuid(EntityDimensions::default(), fixed);
        assert_eq!(b.get_uuid(), fixed);
        b.set_uuid(a.get_uuid());
        assert_eq!(b.get_uuid(), fixed);
    }

    #[test]
    fn entity_id_is_assigned_from_the_level_and_zero_is_unassigned() {
        let mut data = data();
        assert_eq!(data.id, 0);
        assert_eq!(data.raw_id(), 0);
        assert!(!data.has_assigned_id());
        data.set_id(42);
        assert_eq!(data.get_id(), 42);
        assert_eq!(data.id(), 42);
        assert_eq!(data.get_eid(), 42);
        assert_eq!(data.eid(), 42);
        assert_eq!(data.raw_id(), 42);
        assert!(data.has_assigned_id());
        data.set_eid(7);
        assert_eq!(data.get_id(), 7);

        let loaded = EntityData::new_with_uuid_and_id(
            EntityDimensions::default(),
            Uuid::parse_str("01234567-89ab-4def-8123-456789abcdef").unwrap(),
            99,
        );
        assert_eq!(loaded.get_id(), 99);
    }

    #[test]
    #[should_panic(expected = "Tried to access entity ID before ID assignment")]
    fn get_id_before_assignment_panics_like_vanilla() {
        let _ = data().get_id();
    }

    #[test]
    fn constructor_matches_vanilla_initial_state() {
        let data = data();
        assert_eq!(data.position(), Vec3::ZERO);
        assert_eq!(data.block_position(), BlockPos::new(0, 0, 0));
        assert_eq!(data.chunk_position(), ChunkPos::new(0, 0));
        assert_eq!(data.xo(), 0.0);
        assert_eq!(data.yo(), 0.0);
        assert_eq!(data.zo(), 0.0);
        assert_eq!(data.delta_movement(), Vec3::ZERO);
        let half = (0.98_f32 / 2.0) as f64;
        let height = 0.98_f32 as f64;
        assert_eq!(
            data.bounding_box(),
            AABB::new(-half, 0.0, -half, half, height, half)
        );
        assert!(!data.on_ground());
        assert!(!data.horizontal_collision());
        assert!(!data.vertical_collision());
        assert!(!data.requires_precise_position());
    }

    #[test]
    fn set_pos_updates_cached_positions_and_box_but_not_old_pos() {
        let mut data = data();
        data.set_position(Vec3::new(-0.1, 64.0, 15.9));
        assert_eq!(data.block_position(), BlockPos::new(-1, 64, 15));
        assert_eq!(data.chunk_position(), ChunkPos::new(-1, 0));
        let half = (0.98_f32 / 2.0) as f64;
        let height = 0.98_f32 as f64;
        assert_eq!(
            data.bounding_box(),
            AABB::new(
                -0.1 - half,
                64.0,
                15.9 - half,
                -0.1 + half,
                64.0 + height,
                15.9 + half
            )
        );
        // setPos does not touch xo/yo/zo; commonTick snapshots them first.
        assert_eq!((data.xo(), data.yo(), data.zo()), (0.0, 0.0, 0.0));
        data.common_tick();
        assert_eq!((data.xo(), data.yo(), data.zo()), (-0.1, 64.0, 15.9));
        assert_eq!(data.tick_count(), 1);

        // Moving within the same chunk keeps the cached chunk; crossing the
        // boundary updates it.
        data.set_pos_raw(15.0, 64.0, 0.0);
        assert_eq!(data.block_position(), BlockPos::new(15, 64, 0));
        assert_eq!(data.chunk_position(), ChunkPos::new(0, 0));
        data.set_pos_raw(16.0, 64.0, 16.0);
        assert_eq!(data.block_position(), BlockPos::new(16, 64, 16));
        assert_eq!(data.chunk_position(), ChunkPos::new(1, 1));
        // setPosRaw leaves the bounding box alone.
        assert_eq!(data.bounding_box().min_x, -0.1 - half);
    }

    struct SolidBlock;
    static SOLID_BLOCK: SolidBlock = SolidBlock;

    impl<const N: usize> crate::block::Block<N> for SolidBlock {}

    struct HalfSlabBlock;
    static HALF_SLAB_BLOCK: HalfSlabBlock = HalfSlabBlock;

    impl<const N: usize> crate::block::Block<N> for HalfSlabBlock {
        fn shape(
            &self,
            _args: crate::block::ShapeArgs<'_, '_, N>,
        ) -> oxglt_util::shape::VoxelShape {
            oxglt_util::shape::Shapes::box_shape(0.0, 0.0, 0.0, 1.0, 0.5, 1.0)
        }
    }

    struct BouncyBlock;
    static BOUNCY_BLOCK: BouncyBlock = BouncyBlock;

    impl<const N: usize> crate::block::Block<N> for BouncyBlock {
        fn bounce_restitution(&self, _state: oxglt_util::blockstate::BlockState) -> f32 {
            1.0
        }
    }

    struct MoveEntity {
        base: EntityData,
        removed: bool,
        max_up_step: f32,
        collidable: bool,
    }

    impl MoveEntity {
        fn new(position: Vec3, max_up_step: f32) -> Self {
            Self {
                base: EntityData::with_position(EntityDimensions::scalable(0.6, 1.8), position),
                removed: false,
                max_up_step,
                collidable: false,
            }
        }
    }

    impl<const N: usize> Entity<N> for MoveEntity {
        fn entity_state(&self) -> Option<&EntityData> {
            Some(&self.base)
        }

        fn entity_state_mut(&mut self) -> Option<&mut EntityData> {
            Some(&mut self.base)
        }

        fn max_up_step(&self) -> f32 {
            self.max_up_step
        }

        fn can_be_collided_with(&self) -> bool {
            self.collidable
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
    }

    fn movement_cluster() -> (
        Cluster<'static, 4>,
        oxglt_util::blockstate::BlockState,
        oxglt_util::blockstate::BlockState,
    ) {
        use crate::palette::Palette;
        use oxglt_util::blockstate::BlockState;

        let solid = BlockState::new(1);
        let half = BlockState::new(2);
        let mut palette = Palette::new();
        palette.register(solid, &SOLID_BLOCK);
        palette.register(half, &HALF_SLAB_BLOCK);
        let mut cluster = Cluster::<4>::new(palette);
        cluster.get_or_create_chunk(ChunkPos::new(0, 0));
        (cluster, solid, half)
    }

    #[test]
    fn entity_move_lands_on_block_and_tracks_supporting_block() {
        let (mut cluster, solid, _half) = movement_cluster();
        let floor = BlockPos::new(0, 0, 0);
        cluster.set_block(floor, solid, 3);

        let mut entity = MoveEntity::new(Vec3::new(0.5, 3.0, 0.5), 0.0);
        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(0.0, -2.5, 0.0));

        assert_eq!(entity.base.position(), Vec3::new(0.5, 1.0, 0.5));
        assert_eq!(entity.base.bounding_box().min_y, 1.0);
        assert!(entity.base.on_ground());
        assert!(entity.base.vertical_collision());
        assert!(entity.base.vertical_collision_below());
        assert!(!entity.base.horizontal_collision());
        assert!(!entity.base.minor_horizontal_collision());
        assert_eq!(entity.base.main_supporting_block_pos(), Some(floor));
        assert!(entity.base.is_supported_by(floor));
        assert!(!entity.base.on_ground_no_blocks());

        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(0.0, -1.0, 0.0));
        assert_eq!(entity.base.position(), Vec3::new(0.5, 1.0, 0.5));
        assert!(entity.base.on_ground());
        assert!(entity.base.vertical_collision());
        assert!(entity.base.vertical_collision_below());
        assert_eq!(entity.base.get_on_pos_legacy(&cluster), floor);
        assert_eq!(entity.base.get_on_pos(&cluster), floor);
    }

    #[test]
    fn entity_move_supports_half_block_step_up() {
        let (mut cluster, solid, half) = movement_cluster();
        cluster.set_block(BlockPos::new(0, 0, 0), solid, 3);
        cluster.set_block(BlockPos::new(1, 1, 0), half, 3);

        let mut entity = MoveEntity::new(Vec3::new(0.5, 1.0, 0.5), 0.6);
        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(0.6, -0.1, 0.0));

        assert_eq!(entity.base.position(), Vec3::new(1.1, 1.5, 0.5));
        assert_eq!(entity.base.bounding_box().min_y, 1.5);
        assert!(!entity.base.horizontal_collision());
        assert!(entity.base.vertical_collision());
        assert!(entity.base.vertical_collision_below());
        assert!(entity.base.on_ground());

        // Without step-up height, the half slab blocks horizontal movement.
        let (mut cluster, solid, half) = movement_cluster();
        cluster.set_block(BlockPos::new(0, 0, 0), solid, 3);
        cluster.set_block(BlockPos::new(1, 1, 0), half, 3);
        let mut entity = MoveEntity::new(Vec3::new(0.5, 1.0, 0.5), 0.0);
        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(0.6, -0.1, 0.0));
        assert!((entity.base.position().x - 0.7).abs() < 1.0e-6);
        assert_eq!(entity.base.position().y, 1.0);
        assert!(entity.base.horizontal_collision());
    }

    #[test]
    fn entity_move_no_physics_ignores_collisions_and_clears_flags() {
        let (mut cluster, solid, _half) = movement_cluster();
        cluster.set_block(BlockPos::new(1, 1, 0), solid, 3);
        let mut entity = MoveEntity::new(Vec3::new(0.5, 1.0, 0.5), 0.0);
        entity.base.set_no_physics(true);
        entity.base.set_horizontal_collision(true);
        entity.base.set_vertical_collision(true);
        entity.base.set_vertical_collision_below(true);
        entity.base.set_minor_horizontal_collision(true);

        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(entity.base.position(), Vec3::new(1.5, 1.0, 0.5));
        assert!(!entity.base.horizontal_collision());
        assert!(!entity.base.vertical_collision());
        assert!(!entity.base.vertical_collision_below());
        assert!(!entity.base.minor_horizontal_collision());
    }

    #[test]
    fn entity_piston_movement_is_limited_to_051_per_tick() {
        let (mut cluster, _solid, _half) = movement_cluster();
        let mut entity = MoveEntity::new(Vec3::new(0.5, 5.0, 0.5), 0.0);
        entity.move_entity(&mut cluster, MoverType::PISTON, Vec3::new(1.0, 0.0, 0.0));
        assert!((entity.base.position().x - 1.01).abs() < 1.0e-9);
        entity.move_entity(&mut cluster, MoverType::PISTON, Vec3::new(1.0, 0.0, 0.0));
        assert!((entity.base.position().x - 1.01).abs() < 1.0e-9);
    }

    #[test]
    fn entity_stuck_speed_multiplier_and_limit_piston_offset() {
        let (mut cluster, _solid, _half) = movement_cluster();
        let mut entity = MoveEntity::new(Vec3::new(0.5, 5.0, 0.5), 0.0);
        entity
            .base
            .set_stuck_speed_multiplier(Vec3::new(0.5, 1.0, 1.0));
        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(1.0, 0.0, 0.0));
        assert!((entity.base.position().x - 1.0).abs() < 1.0e-9);
        assert_eq!(entity.base.stuck_speed_multiplier(), Vec3::ZERO);
    }

    #[test]
    fn entity_collides_with_collidable_entities() {
        let (mut cluster, _solid, _half) = movement_cluster();
        let mut target = MoveEntity::new(Vec3::new(1.5, 1.0, 0.5), 0.0);
        target.collidable = true;
        target.base.set_uuid(Uuid::from_u128(7));
        assert!(cluster.add_entity(Box::new(target)));

        let mut entity = MoveEntity::new(Vec3::new(0.5, 1.0, 0.5), 0.0);
        entity.base.set_uuid(Uuid::from_u128(8));
        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(1.0, 0.0, 0.0));
        assert!((entity.base.position().x - 0.9).abs() < 1.0e-6);
        assert!(entity.base.horizontal_collision());
    }

    #[test]
    fn entity_bounces_on_bouncy_block() {
        use crate::palette::Palette;
        use oxglt_util::blockstate::BlockState;

        let bouncy = BlockState::new(3);
        let mut palette = Palette::new();
        palette.register(bouncy, &BOUNCY_BLOCK);
        let mut cluster = Cluster::<4>::new(palette);
        cluster.get_or_create_chunk(ChunkPos::new(0, 0));
        cluster.set_block(BlockPos::new(0, 0, 0), bouncy, 3);

        let mut entity = MoveEntity::new(Vec3::new(0.5, 2.0, 0.5), 0.0);
        entity.base.set_delta_movement_xyz(0.0, -1.5, 0.0);
        entity.move_entity(&mut cluster, MoverType::SELF, Vec3::new(0.0, -1.5, 0.0));
        assert_eq!(entity.base.position().y, 1.0);
        let expected = 1.5 * (1.0 + (2.0 / 3.0) * (0.98_f32 as f64 - 1.0)) * (0.8_f32 as f64);
        assert!((entity.base.delta_movement().y - expected).abs() < 1.0e-5);
        assert!(entity.base.on_ground());
    }

    #[test]
    fn supporting_block_movement_fallback_keeps_previous_edge_support() {
        let (mut cluster, solid, _half) = movement_cluster();
        let floor = BlockPos::new(0, 0, 0);
        cluster.set_block(floor, solid, 3);

        let mut entity = MoveEntity::new(Vec3::new(1.6, 1.0, 0.5), 0.0);
        entity.base.set_on_ground_with_movement_in_cluster(
            true,
            Vec3::new(0.4, 0.0, 0.0),
            &cluster,
        );
        assert_eq!(entity.base.main_supporting_block_pos(), Some(floor));
        assert!(!entity.base.on_ground_no_blocks());

        let mut falling = MoveEntity::new(Vec3::new(1.6, 1.0, 0.5), 0.0);
        falling.base.set_on_ground_in_cluster(true, &cluster);
        assert_eq!(falling.base.main_supporting_block_pos(), None);
        assert!(falling.base.on_ground_no_blocks());
    }

    #[test]
    fn supporting_block_tie_uses_vanilla_yzx_order() {
        let (mut cluster, solid, _half) = movement_cluster();
        let left = BlockPos::new(0, 0, 0);
        let right = BlockPos::new(1, 0, 0);
        cluster.set_block(left, solid, 3);
        cluster.set_block(right, solid, 3);

        let mut entity = MoveEntity::new(Vec3::new(1.0, 1.0, 0.5), 0.0);
        entity.base.set_on_ground_in_cluster(true, &cluster);
        assert_eq!(entity.base.main_supporting_block_pos(), Some(right));
        assert!(entity.base.is_supported_by(right));
        assert!(!entity.base.is_supported_by(left));
    }

    #[test]
    fn cluster_world_bounds_match_vanilla_level_limits() {
        let (cluster, _solid, _half) = movement_cluster();
        assert_eq!(cluster.height(), 64);
        assert_eq!(cluster.min_y(), 0);
        assert_eq!(cluster.max_y(), 63);
        assert!(cluster.is_inside_build_height(0));
        assert!(cluster.is_inside_build_height(63));
        assert!(!cluster.is_inside_build_height(-1));
        assert!(!cluster.is_inside_build_height(64));
        assert!(cluster.is_outside_build_height(64));
        assert!(cluster.is_in_world_bounds(BlockPos::new(-30_000_000, 0, 29_999_999)));
        assert!(!cluster.is_in_world_bounds(BlockPos::new(30_000_000, 0, 0)));
        assert!(!cluster.is_in_world_bounds(BlockPos::new(0, 64, 0)));
    }

    #[test]
    fn movement_and_collision_state_match_vanilla() {
        let mut data = data();
        data.set_delta_movement(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(data.delta_movement(), Vec3::new(1.0, 2.0, 3.0));
        data.set_delta_movement(Vec3::new(f64::NAN, 0.0, 0.0));
        assert_eq!(data.delta_movement(), Vec3::new(1.0, 2.0, 3.0));
        data.add_delta_movement(Vec3::new(0.5, -0.5, 0.0));
        assert_eq!(data.delta_movement(), Vec3::new(1.5, 1.5, 3.0));
        data.add_delta_movement(Vec3::new(f64::INFINITY, 0.0, 0.0));
        assert_eq!(data.delta_movement(), Vec3::new(1.5, 1.5, 3.0));

        data.set_on_ground_with_movement_and_collision(true, true, Vec3::new(1.0, 0.0, 0.0));
        assert!(data.on_ground());
        assert!(data.horizontal_collision());
        data.set_vertical_collision(true);
        data.set_vertical_collision_below(true);
        assert!(data.vertical_collision());
        assert!(data.vertical_collision_below());
        data.set_requires_precise_position(true);
        assert!(data.requires_precise_position());
    }
}
