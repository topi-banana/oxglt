use alloc::string::{String, ToString};
use oxglt_util::{
    math::floor_i32,
    pos::{BlockPos, ChunkPos},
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
        }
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

#[cfg(test)]
mod tests {
    use super::*;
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
