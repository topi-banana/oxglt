//! TNT block (`TntBlock`), matching Minecraft Java 26.4.1.
//!
//! Properties (vanilla definition order): `UNSTABLE` (2 values, default
//! `false`). A TNT block is primed by a redstone signal (on placement or a
//! neighbor change), by an explosion, or when an unstable block is broken by a
//! non-creative player. Priming removes the block and spawns a `PrimedTnt`
//! with an 80-tick fuse; explosions prime nearby TNT with a randomized short
//! fuse (10..=29 ticks).

use alloc::{boxed::Box, vec::Vec};
use core::ops::{Deref, DerefMut};
use oxglt_core::{
    block::{
        Block, ConductorArgs, FaceSturdyArgs, NeighborChangedArgs, OnPlaceArgs, PushReaction,
        UPDATE_CLIENTS, UPDATE_NEIGHBORS,
    },
    cluster::Cluster,
    entity::{
        Entity, EntityData, EntityDimensions, EntityTickArgs, MoveSimulationType, MovementEmission,
        MoverType,
    },
};
use oxglt_util::{
    blockstate::BlockState,
    math::{Vec3, floor_i32},
    pos::BlockPos,
    random::RandomSource,
    shape::CollisionContext,
};
use uuid::Uuid;

use crate::note_block::{NOTE_BLOCK_BASE, NOTE_BLOCK_COUNT};

pub struct TntBlock;

pub static TNT: TntBlock = TntBlock;
/// Alias matching the `TntBlock` class name.
pub static TNT_BLOCK: TntBlock = TntBlock;
pub type Tnt = TntBlock;

/// `BlockStateProperties.UNSTABLE` default value.
pub const DEFAULT_UNSTABLE: bool = false;
/// `PrimedTnt.DEFAULT_FUSE_TIME`.
pub const DEFAULT_FUSE: i32 = 80;
/// `PrimedTnt.DEFAULT_FUSE_TIME`.
pub const TNT_FUSE: i32 = DEFAULT_FUSE;
/// `PrimedTnt.DEFAULT_EXPLOSION_POWER`.
pub const DEFAULT_EXPLOSION_POWER: f32 = 4.0;
/// `PrimedTnt.DEFAULT_EXPLOSION_POWER`.
pub const TNT_EXPLOSION_POWER: f32 = DEFAULT_EXPLOSION_POWER;
/// `PrimedTnt.DEFAULT_EXPLOSION_POWER` used as the blast radius.
pub const TNT_EXPLOSION_RADIUS: f32 = DEFAULT_EXPLOSION_POWER;

/// State id range for TNT, continuing after the note block range.
pub const TNT_BASE: u16 = NOTE_BLOCK_BASE + NOTE_BLOCK_COUNT;
pub const TNT_BLOCK_BASE: u16 = TNT_BASE;
/// Number of TNT state values (`UNSTABLE` false/true).
pub const TNT_COUNT: u16 = 2;
pub const TNT_BLOCK_COUNT: u16 = TNT_COUNT;

/// Default state: `UNSTABLE=false`.
pub const TNT_STATE: BlockState = BlockState::new(TNT_BASE);
pub const TNT_DEFAULT_STATE: BlockState = TNT_STATE;
pub const TNT_BLOCK_STATE: BlockState = TNT_STATE;
pub const TNT_BLOCK_DEFAULT_STATE: BlockState = TNT_STATE;
/// State with `UNSTABLE=true`.
pub const TNT_UNSTABLE_STATE: BlockState = BlockState::new(TNT_BASE + 1);
pub const TNT_BLOCK_UNSTABLE_STATE: BlockState = TNT_UNSTABLE_STATE;

pub const fn is_tnt(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= TNT_BASE && raw < TNT_BASE + TNT_COUNT
}

pub const fn is_tnt_block(state: BlockState) -> bool {
    is_tnt(state)
}

/// `state.getValue(UNSTABLE)`.
pub const fn tnt_unstable(state: BlockState) -> bool {
    if !is_tnt(state) {
        return false;
    }
    (state.raw() - TNT_BASE) % 2 == 1
}

pub const fn tnt_block_unstable(state: BlockState) -> bool {
    tnt_unstable(state)
}

pub const fn is_tnt_unstable(state: BlockState) -> bool {
    tnt_unstable(state)
}

pub const fn tnt_state(unstable: bool) -> BlockState {
    BlockState::new(TNT_BASE + unstable as u16)
}

pub const fn tnt_block_state(unstable: bool) -> BlockState {
    tnt_state(unstable)
}

/// `state.setValue(UNSTABLE, unstable)`.
pub const fn tnt_with_unstable(state: BlockState, unstable: bool) -> BlockState {
    if is_tnt(state) {
        tnt_state(unstable)
    } else {
        state
    }
}

pub const fn tnt_block_with_unstable(state: BlockState, unstable: bool) -> BlockState {
    tnt_with_unstable(state, unstable)
}

/// Registers the TNT state range.
pub fn register<const N: usize>(palette: &mut oxglt_core::palette::Palette<'_, N>) {
    for i in 0..TNT_COUNT {
        palette.register(BlockState::new(TNT_BASE + i), &TNT);
    }
}

/// `TntBlock#prime(Level, BlockPos)`: spawn a primed TNT entity at the block.
pub fn prime<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos) -> bool {
    let tnt =
        PrimedTnt::new_at_with_random(Vec3::at_bottom_center_of(pos), cluster.random_mut(), None);
    cluster.add_entity(Box::new(tnt))
}

pub fn prime_tnt<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos) -> bool {
    prime(cluster, pos)
}

/// Vanilla name before the 26.x rename to `prime`.
pub fn on_caught_fire<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos) -> bool {
    prime(cluster, pos)
}

pub fn was_exploded<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos) -> bool {
    on_destroyed_by_explosion(cluster, pos)
}

pub fn was_exploded_with_roll<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    roll: i32,
) -> bool {
    on_destroyed_by_explosion_with_roll(cluster, pos, roll)
}

/// `TntBlock#playerWillDestroy`: breaking unstable TNT without creative mode
/// primes it. The block removal itself is performed by the caller.
pub fn player_will_destroy<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
    creative: bool,
) {
    if !creative && tnt_unstable(state) {
        prime(cluster, pos);
    }
}

/// `TntBlock#onDestroyedByExplosion`: spawn a primed TNT with the shortened
/// fuse (`random.nextInt(fuse / 4) + fuse / 8`). The caller supplies the
/// random value folded into the vanilla formula.
pub fn on_destroyed_by_explosion_with_roll<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    roll: i32,
) -> bool {
    let mut tnt =
        PrimedTnt::new_at_with_random(Vec3::at_bottom_center_of(pos), cluster.random_mut(), None);
    let fuse = (roll % (DEFAULT_FUSE / 4)) + DEFAULT_FUSE / 8;
    tnt.set_fuse(fuse);
    cluster.add_entity(Box::new(tnt))
}

/// `TntBlock#onDestroyedByExplosion` drawing its fuse roll from the level
/// random source after the entity constructor's launch-angle draw.
pub fn on_destroyed_by_explosion<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
) -> bool {
    let mut tnt =
        PrimedTnt::new_at_with_random(Vec3::at_bottom_center_of(pos), cluster.random_mut(), None);
    let fuse = cluster.random_mut().next_int_bound(DEFAULT_FUSE / 4) + DEFAULT_FUSE / 8;
    tnt.set_fuse(fuse);
    cluster.add_entity(Box::new(tnt))
}

fn lerp(alpha: f64, start: f64, end: f64) -> f64 {
    start + alpha * (end - start)
}

/// Legacy block-position explosion helper: centers a `PrimedTnt` blast at
/// `(x + 0.5, y + height(0.98) * 0.0625, z + 0.5)`.
pub fn explode_at<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos, power: f32) {
    let center = Vec3::new(
        pos.x() as f64 + 0.5,
        pos.y() as f64 + 0.98_f32 as f64 * 0.0625,
        pos.z() as f64 + 0.5,
    );
    explode_at_position(cluster, center, power, None);
}

/// Vanilla `Level#explode` entry point at an arbitrary entity center.
pub fn explode_at_position<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    center: Vec3,
    power: f32,
    owner_uuid: Option<Uuid>,
) {
    explode_internal(cluster, center, power, owner_uuid, None);
}

/// `PrimedTnt#explode`: blast at the primed entity's block position.
pub fn explode_primed<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos, power: f32) {
    explode_at(cluster, pos, power);
}

struct ExplosionTarget {
    uuid: Uuid,
    id: i32,
    damage: f32,
    knockback: Vec3,
}

fn explode_internal<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    center: Vec3,
    power: f32,
    owner_uuid: Option<Uuid>,
    source: Option<(Uuid, i32)>,
) {
    if power <= 0.0 {
        return;
    }

    let mut to_blow: Vec<BlockPos> = Vec::new();
    for xx in 0..16 {
        for yy in 0..16 {
            for zz in 0..16 {
                if xx != 0 && xx != 15 && yy != 0 && yy != 15 && zz != 0 && zz != 15 {
                    continue;
                }
                // `ServerExplosion#calculateExplodedPositions` builds each
                // ray direction in float arithmetic before normalizing it as
                // a double.
                let xd = (xx as f32 / 15.0_f32 * 2.0_f32 - 1.0_f32) as f64;
                let yd = (yy as f32 / 15.0_f32 * 2.0_f32 - 1.0_f32) as f64;
                let zd = (zz as f32 / 15.0_f32 * 2.0_f32 - 1.0_f32) as f64;
                let length = libm::sqrt(xd * xd + yd * yd + zd * zd);
                let xd = xd / length;
                let yd = yd / length;
                let zd = zd / length;

                let mut remaining_power =
                    power * (0.7_f32 + cluster.random_mut().next_float() * 0.6_f32);
                let mut xp = center.x;
                let mut yp = center.y;
                let mut zp = center.z;

                while remaining_power > 0.0 {
                    let block_pos = BlockPos::containing(xp, yp, zp);
                    if !cluster.is_in_world_bounds(block_pos) {
                        break;
                    }

                    let state = cluster
                        .get_block_state(block_pos)
                        .unwrap_or(BlockState::AIR);
                    if state != BlockState::AIR {
                        let resistance = cluster
                            .palette()
                            .get(state)
                            .map_or(0.0, |block| block.explosion_resistance(state));
                        remaining_power -= (resistance + 0.3_f32) * 0.3_f32;
                        if remaining_power > 0.0 {
                            to_blow.push(block_pos);
                        }
                    }

                    xp += xd * 0.3;
                    yp += yd * 0.3;
                    zp += zd * 0.3;
                    remaining_power -= 0.22500001_f32;
                }
            }
        }
    }

    to_blow.sort_unstable();
    to_blow.dedup();

    // `ServerExplosion#explode` damages and knocks back entities before the
    // collected blocks are removed, so exposure rays still see the terrain.
    let targets = collect_explosion_targets(cluster, center, power, source);
    for target in targets {
        let entity = if !target.uuid.is_nil() {
            cluster.get_entity_mut_by_uuid(target.uuid)
        } else if target.id != 0 {
            cluster.get_entity_mut_by_id(target.id)
        } else {
            None
        };
        if let Some(entity) = entity {
            entity.hurt_by_explosion(target.damage, owner_uuid);
            let delta = entity.get_delta_movement();
            entity.set_delta_movement(delta.add(target.knockback));
        }
    }

    for block_pos in to_blow {
        let state = cluster
            .get_block_state(block_pos)
            .unwrap_or(BlockState::AIR);
        if state == BlockState::AIR {
            continue;
        }
        let tnt = is_tnt(state);
        // `BlockBehaviour#onExplosionHit`: set air with flag 3, then call
        // `wasExploded`. `TntBlock#dropFromExplosion` is false, so no drops.
        cluster.set_block(
            block_pos,
            BlockState::AIR,
            UPDATE_NEIGHBORS | UPDATE_CLIENTS,
        );
        if tnt {
            // `TntBlock#onDestroyedByExplosion`: construct the entity (which
            // consumes one nextDouble for its launch angle), then roll
            // `random.nextInt(fuse / 4) + fuse / 8`.
            let mut primed = PrimedTnt::new_at_with_random(
                Vec3::at_bottom_center_of(block_pos),
                cluster.random_mut(),
                owner_uuid,
            );
            let fuse = cluster.random_mut().next_int_bound(DEFAULT_FUSE / 4) + DEFAULT_FUSE / 8;
            primed.set_fuse(fuse);
            cluster.add_entity(Box::new(primed));
        }
    }
}

fn collect_explosion_targets<const N: usize>(
    cluster: &Cluster<'_, N>,
    center: Vec3,
    power: f32,
    source: Option<(Uuid, i32)>,
) -> Vec<ExplosionTarget> {
    let mut targets = Vec::new();
    for entity in cluster.entities() {
        if entity.is_removed() || entity.ignore_explosion() {
            continue;
        }
        if let Some((source_uuid, source_id)) = source
            && ((!source_uuid.is_nil() && entity.get_uuid() == source_uuid)
                || (source_id != 0 && entity.raw_id() == source_id))
        {
            continue;
        }

        let distance_ratio = libm::sqrt(entity.position().distance_to_sqr(center)) / power as f64;
        if distance_ratio > 1.0 {
            continue;
        }

        let dx = entity.get_x() - center.x;
        let dy = entity.get_explosion_sample_y() - center.y;
        let dz = entity.get_z() - center.z;
        let length = libm::sqrt(dx * dx + dy * dy + dz * dz);
        if length == 0.0 {
            continue;
        }
        let nx = dx / length;
        let ny = dy / length;
        let nz = dz / length;

        let seen = get_seen_percent(cluster, entity, center);
        let impact = (1.0 - distance_ratio) * seen as f64;
        let damage = (((impact * impact + impact) / 2.0 * 7.0 * power as f64 + 1.0) as i32) as f32;
        targets.push(ExplosionTarget {
            uuid: entity.get_uuid(),
            id: entity.raw_id(),
            damage,
            knockback: Vec3::new(nx * impact, ny * impact, nz * impact),
        });
    }
    targets
}

/// `ServerExplosion#getSeenPercent`: samples the entity bounding box on a
/// grid and counts the sample points with an unobstructed line to the
/// explosion center.
fn get_seen_percent<const N: usize>(
    cluster: &Cluster<'_, N>,
    entity: &dyn Entity<N>,
    center: Vec3,
) -> f32 {
    let aabb = entity.bounding_box();
    let d = 1.0 / ((aabb.max_x - aabb.min_x) * 2.0 + 1.0);
    let e = 1.0 / ((aabb.max_y - aabb.min_y) * 2.0 + 1.0);
    let f = 1.0 / ((aabb.max_z - aabb.min_z) * 2.0 + 1.0);
    let g = (1.0 - libm::floor(1.0 / d) * d) / 2.0;
    let h = (1.0 - libm::floor(1.0 / f) * f) / 2.0;
    if d < 0.0 || e < 0.0 || f < 0.0 {
        return 0.0;
    }

    let context = CollisionContext::of_entity(entity.get_y(), entity.is_descending());
    let mut seen = 0_i32;
    let mut total = 0_i32;
    let mut k = 0.0_f64;
    while k <= 1.0 {
        let mut l = 0.0_f64;
        while l <= 1.0 {
            let mut m = 0.0_f64;
            while m <= 1.0 {
                let n = lerp(k, aabb.min_x, aabb.max_x);
                let o = lerp(l, aabb.min_y, aabb.max_y);
                let p = lerp(m, aabb.min_z, aabb.max_z);
                let from = Vec3::new(n + g, o, p + h);
                if !ray_hits_block(cluster, from, center, context) {
                    seen += 1;
                }
                total += 1;
                m += f;
            }
            l += e;
        }
        k += d;
    }
    if total == 0 {
        0.0
    } else {
        seen as f32 / total as f32
    }
}

fn ray_hits_block<const N: usize>(
    cluster: &Cluster<'_, N>,
    from: Vec3,
    to: Vec3,
    context: CollisionContext,
) -> bool {
    let min_x = floor_i32(from.x.min(to.x));
    let max_x = floor_i32(from.x.max(to.x));
    let min_y = floor_i32(from.y.min(to.y));
    let max_y = floor_i32(from.y.max(to.y));
    let min_z = floor_i32(from.z.min(to.z));
    let max_z = floor_i32(from.z.max(to.z));
    for x in min_x..=max_x {
        for y in min_y..=max_y {
            for z in min_z..=max_z {
                let pos = BlockPos::new(x, y, z);
                if !cluster.is_in_world_bounds(pos) {
                    continue;
                }
                let Some(state) = cluster.get_block_state(pos) else {
                    continue;
                };
                if state == BlockState::AIR {
                    continue;
                }
                let shape = cluster.get_block_collision_shape(state, pos, context);
                if shape.is_empty() {
                    continue;
                }
                for aabb in shape.to_aabbs() {
                    if aabb.move_block_pos(pos).clip(from, to).is_some() {
                        return true;
                    }
                }
            }
        }
    }
    false
}

impl<const N: usize> Block<N> for TntBlock {
    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        if is_tnt(*args.old_state) {
            return;
        }
        if cluster.has_neighbor_signal(pos) && prime(cluster, pos) {
            cluster.remove_block(pos, false);
        }
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        if cluster.has_neighbor_signal(pos) && prime(cluster, pos) {
            cluster.remove_block(pos, false);
        }
    }

    /// `Blocks.TNT` uses `.isRedstoneConductor(Blocks::never)`.
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        false
    }

    /// A full cube still has sturdy faces (redstone dust and diodes can sit on
    /// it even though it does not conduct).
    fn is_face_sturdy(&self, _args: FaceSturdyArgs<'_, N>) -> bool {
        true
    }

    /// TNT uses the default `PUSH_PULL` piston reaction.
    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Normal
    }

    /// `TntBlock#dropFromExplosion` returns false; TNT destroyed by an
    /// explosion is primed instead of dropping.
    fn drop_from_explosion(&self, _state: BlockState) -> bool {
        false
    }
}

/// `PrimedTnt.DEFAULT_EXPLOSION_POWER` etc.; the entity type dimensions are
/// `EntityType.Builder.sized(0.98F, 0.98F).eyeHeight(0.15F)`.
pub fn dimensions() -> EntityDimensions {
    EntityDimensions::fixed(0.98, 0.98).with_eye_height(0.15)
}

/// `PrimedTnt`: the primed TNT entity. Its spatial state is the vanilla
/// `Entity` base state (`EntityData`), including double-precision position,
/// previous-tick coordinates, chunk position, AABB, velocity and collision
/// flags. Every tick it applies gravity, moves with collision and drag,
/// applies on-ground friction, decrements its fuse and updates its water
/// state; when the fuse reaches zero it discards itself and explodes at
/// `getY(0.0625)`.
#[derive(Debug, Clone, Copy)]
pub struct PrimedTnt {
    base: EntityData,
    removed: bool,
    fuse: i32,
    explosion_power: f32,
    block_state: BlockState,
    used_portal: bool,
    owner_uuid: Option<Uuid>,
    in_water: bool,
}

impl Deref for PrimedTnt {
    type Target = EntityData;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for PrimedTnt {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl PrimedTnt {
    /// `new PrimedTnt(level, x, y, z, owner)` placed at the block's bottom
    /// center, like `TntBlock#prime`: `(x + 0.5, y, z + 0.5)`.
    pub fn new(pos: BlockPos) -> Self {
        Self::new_at_pos(Vec3::at_bottom_center_of(pos), None)
    }

    /// `new PrimedTnt(level, x, y, z, owner)` with explicit double position.
    pub fn new_at(x: f64, y: f64, z: f64) -> Self {
        Self::new_at_pos(Vec3::new(x, y, z), None)
    }

    /// Block-position constructor carrying the indirect source owner.
    pub fn new_with_owner(pos: BlockPos, owner_uuid: Option<Uuid>) -> Self {
        Self::new_at_pos(Vec3::at_bottom_center_of(pos), owner_uuid)
    }

    /// Explicit-position constructor carrying the indirect source owner.
    pub fn new_at_with_owner(x: f64, y: f64, z: f64, owner_uuid: Option<Uuid>) -> Self {
        Self::new_at_pos(Vec3::new(x, y, z), owner_uuid)
    }

    /// Block-position constructor drawing the launch angle from `random`.
    pub fn new_with_random(pos: BlockPos, random: &mut RandomSource) -> Self {
        Self::new_at_with_random(Vec3::at_bottom_center_of(pos), random, None)
    }

    /// Explicit-position constructor drawing the launch angle from `random`
    /// like `new PrimedTnt(level, x, y, z, owner)` using `level.random`.
    pub fn new_at_with_random(
        position: Vec3,
        random: &mut RandomSource,
        owner_uuid: Option<Uuid>,
    ) -> Self {
        Self::init(EntityData::new(dimensions()), position, random, owner_uuid)
    }

    fn new_at_pos(position: Vec3, owner_uuid: Option<Uuid>) -> Self {
        let base = EntityData::new(dimensions());
        let bits = base.get_uuid().as_u128();
        let seed = (bits as u64 ^ (bits >> 64) as u64) as i64;
        let mut random = RandomSource::new(seed);
        Self::init(base, position, &mut random, owner_uuid)
    }

    fn init(
        base: EntityData,
        position: Vec3,
        random: &mut RandomSource,
        owner_uuid: Option<Uuid>,
    ) -> Self {
        let mut tnt = Self {
            base,
            removed: false,
            fuse: DEFAULT_FUSE,
            explosion_power: DEFAULT_EXPLOSION_POWER,
            block_state: TNT_DEFAULT_STATE,
            used_portal: false,
            owner_uuid,
            in_water: false,
        };
        tnt.base.set_position(position);
        // `PrimedTnt` constructor: `this.setDeltaMovement(-sin(rot) * 0.02,
        // 0.2F, -cos(rot) * 0.02)` with
        // `rot = level.random.nextDouble() * 6.2831854820251465`.
        let rotation = random.next_double() * 6.283_185_482_025_146_5;
        tnt.base.set_delta_movement_xyz(
            -libm::sin(rotation) * 0.02,
            0.2_f32 as f64,
            -libm::cos(rotation) * 0.02,
        );
        tnt.base.set_old_pos_xyz(position);
        tnt.base.set_requires_precise_position(false);
        tnt
    }

    /// `PrimedTnt#getFuse`.
    pub const fn get_fuse(&self) -> i32 {
        self.fuse
    }

    /// `PrimedTnt#setFuse`.
    pub fn set_fuse(&mut self, fuse: i32) {
        self.fuse = fuse;
    }

    /// `PrimedTnt#getBlockState`.
    pub const fn get_block_state(&self) -> BlockState {
        self.block_state
    }

    /// `PrimedTnt#setBlockState`.
    pub fn set_block_state(&mut self, state: BlockState) {
        self.block_state = state;
    }

    pub const fn explosion_power(&self) -> f32 {
        self.explosion_power
    }

    pub fn set_explosion_power(&mut self, power: f32) {
        self.explosion_power = power.clamp(0.0, 128.0);
    }

    pub const fn used_portal(&self) -> bool {
        self.used_portal
    }

    pub fn set_used_portal(&mut self, used: bool) {
        self.used_portal = used;
    }

    /// Alias for [`PrimedTnt::used_portal`] matching `wasPortalUsed`.
    pub const fn was_portal_used(&self) -> bool {
        self.used_portal
    }

    /// Alias for [`PrimedTnt::set_used_portal`] matching `setPortalUsed`.
    pub fn set_portal_used(&mut self, used: bool) {
        self.used_portal = used;
    }

    /// `PrimedTnt#getOwner`: in this crate the owner is stored by UUID
    /// because there is no `LivingEntity` base class yet.
    pub const fn get_owner_uuid(&self) -> Option<Uuid> {
        self.owner_uuid
    }

    /// Alias for [`PrimedTnt::get_owner_uuid`].
    pub const fn owner_uuid(&self) -> Option<Uuid> {
        self.owner_uuid
    }

    /// `PrimedTnt#setOwner` UUID-backed equivalent.
    pub fn set_owner_uuid(&mut self, owner_uuid: Option<Uuid>) {
        self.owner_uuid = owner_uuid;
    }

    /// Alias for [`PrimedTnt::set_owner_uuid`].
    pub fn set_owner(&mut self, owner_uuid: Option<Uuid>) {
        self.set_owner_uuid(owner_uuid);
    }

    /// Builder-style owner assignment.
    pub fn with_owner(mut self, owner_uuid: Uuid) -> Self {
        self.owner_uuid = Some(owner_uuid);
        self
    }

    /// `PrimedTnt#getDefaultGravity`: 0.04 blocks/tick².
    pub const fn get_default_gravity(&self) -> f64 {
        0.04
    }

    /// `Entity#getGravity` for a `PrimedTnt`.
    pub const fn get_gravity(&self) -> f64 {
        self.get_default_gravity()
    }

    /// `Entity#getEffectiveGravity` for a `PrimedTnt`.
    pub const fn get_effective_gravity(&self) -> f64 {
        self.get_default_gravity()
    }

    /// `Entity#applyGravity`.
    pub fn apply_gravity(&mut self) {
        let delta = self.base.get_delta_movement();
        self.base
            .set_delta_movement_xyz(delta.x, delta.y - self.get_effective_gravity(), delta.z);
    }

    /// `PrimedTnt#getMovementEmission`: `NONE`.
    pub const fn get_movement_emission(&self) -> MovementEmission {
        MovementEmission::None
    }

    /// Whether the entity currently intersects water.
    pub const fn is_in_water(&self) -> bool {
        self.in_water
    }

    fn update_in_water_state_and_do_fluid_pushing<const N: usize>(
        &mut self,
        cluster: &Cluster<'_, N>,
    ) {
        // `Entity#updateInWaterStateAndDoFluidPushing` deflates the bounding
        // box by 1e-3 and scans overlapping fluid states. This crate has no
        // fluid-state flow model yet, so water detection and the fall-distance
        // reset are applied.
        let aabb = self.base.bb.deflate_all(0.001);
        let min_x = floor_i32(aabb.min_x);
        let max_x = floor_i32(aabb.max_x);
        let min_y = floor_i32(aabb.min_y);
        let max_y = floor_i32(aabb.max_y);
        let min_z = floor_i32(aabb.min_z);
        let max_z = floor_i32(aabb.max_z);
        let mut in_water = false;
        'scan: for x in min_x..=max_x {
            for y in min_y..=max_y {
                for z in min_z..=max_z {
                    let pos = BlockPos::new(x, y, z);
                    let Some(state) = cluster.get_block_state(pos) else {
                        continue;
                    };
                    if cluster.is_water(state) && (y as f64 + 1.0) >= aabb.min_y {
                        in_water = true;
                        break 'scan;
                    }
                }
            }
        }
        self.in_water = in_water;
        if in_water {
            self.base.fall_distance = 0.0;
        }
    }

    /// `PrimedTnt#getMoveSimulationType`.
    pub const fn get_move_simulation_type(&self) -> MoveSimulationType {
        MoveSimulationType::ServerAndClient
    }

    /// Alias for [`PrimedTnt::get_move_simulation_type`].
    pub const fn move_simulation_type(&self) -> MoveSimulationType {
        MoveSimulationType::ServerAndClient
    }
}

impl<const N: usize> Entity<N> for PrimedTnt {
    fn entity_state(&self) -> Option<&EntityData> {
        Some(&self.base)
    }

    fn entity_state_mut(&mut self) -> Option<&mut EntityData> {
        Some(&mut self.base)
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

    fn get_move_simulation_type(&self) -> MoveSimulationType {
        MoveSimulationType::ServerAndClient
    }

    fn get_default_gravity(&self) -> f64 {
        0.04
    }

    fn get_movement_emission(&self) -> MovementEmission {
        MovementEmission::None
    }

    fn is_in_water(&self) -> bool {
        self.in_water
    }

    fn get_explosion_sample_y(&self) -> f64 {
        self.get_y()
    }

    fn hurt_by_explosion(&mut self, _amount: f32, _owner_uuid: Option<Uuid>) {
        // `PrimedTnt#hurtServer` always returns false.
    }

    fn tick(&mut self, args: EntityTickArgs<'_, '_, N>) {
        // `PrimedTnt#tick`.
        <Self as Entity<N>>::apply_gravity(self);
        let delta = self.base.get_delta_movement();
        <Self as Entity<N>>::move_entity(self, args.cluster, MoverType::SELF, delta);
        self.base
            .set_delta_movement(self.base.get_delta_movement().scale(0.98));
        if self.base.on_ground() {
            self.base
                .set_delta_movement(self.base.get_delta_movement().multiply_xyz(0.7, -0.5, 0.7));
        }

        let fuse = self.fuse - 1;
        self.fuse = fuse;
        if fuse <= 0 {
            self.removed = true;
            if self.base.raw_id() != 0 {
                args.cluster.remove_entity_by_id(self.base.raw_id());
            }
            let position = self.base.position();
            let center = Vec3::new(
                position.x,
                position.y + self.base.get_bb_height() as f64 * 0.0625,
                position.z,
            );
            let source = Some((self.base.get_uuid(), self.base.raw_id()));
            explode_internal(
                args.cluster,
                center,
                self.explosion_power,
                self.owner_uuid,
                source,
            );
        } else {
            self.update_in_water_state_and_do_fluid_pushing(args.cluster);
            // `Level#broadcastEntityEvent(this, (byte)17)` and the client
            // smoke particle have no sound/particle layer in this crate.
        }
        self.base.set_requires_precise_position(
            self.base.horizontal_collision || self.base.vertical_collision,
        );
    }
}

/// Inherent accessors forwarded to the embedded [`EntityData`]. Keeping these
/// inherent means callers do not have to import the `Entity` trait and cannot
/// hit const-generic inference ambiguities.
impl PrimedTnt {
    pub fn get_uuid(&self) -> uuid::Uuid {
        self.base.get_uuid()
    }

    pub fn uuid(&self) -> uuid::Uuid {
        self.base.uuid()
    }

    pub fn get_string_uuid(&self) -> alloc::string::String {
        self.base.get_string_uuid()
    }

    pub fn set_uuid(&mut self, uuid: uuid::Uuid) {
        self.base.set_uuid(uuid);
    }

    pub fn get_id(&self) -> i32 {
        self.base.get_id()
    }

    pub fn id(&self) -> i32 {
        self.base.id()
    }

    pub fn set_id(&mut self, id: i32) {
        self.base.set_id(id);
    }

    pub fn raw_id(&self) -> i32 {
        self.base.raw_id()
    }

    pub fn has_assigned_id(&self) -> bool {
        self.base.has_assigned_id()
    }

    pub fn get_eid(&self) -> i32 {
        self.base.get_eid()
    }

    pub fn eid(&self) -> i32 {
        self.base.eid()
    }

    pub fn set_eid(&mut self, id: i32) {
        self.base.set_eid(id);
    }

    pub fn position(&self) -> Vec3 {
        self.base.position()
    }

    pub fn pos(&self) -> BlockPos {
        self.base.pos()
    }

    pub fn block_position(&self) -> BlockPos {
        self.base.block_position()
    }

    pub fn chunk_position(&self) -> oxglt_util::pos::ChunkPos {
        self.base.chunk_position()
    }

    pub fn xo(&self) -> f64 {
        self.base.xo()
    }

    pub fn yo(&self) -> f64 {
        self.base.yo()
    }

    pub fn zo(&self) -> f64 {
        self.base.zo()
    }

    pub fn get_x(&self) -> f64 {
        self.base.get_x()
    }

    pub fn get_y(&self) -> f64 {
        self.base.get_y()
    }

    pub fn get_z(&self) -> f64 {
        self.base.get_z()
    }

    pub fn get_block_x(&self) -> i32 {
        self.base.get_block_x()
    }

    pub fn get_block_y(&self) -> i32 {
        self.base.get_block_y()
    }

    pub fn get_block_z(&self) -> i32 {
        self.base.get_block_z()
    }

    pub fn get_x_progress(&self, progress: f64) -> f64 {
        self.base.get_x_progress(progress)
    }

    pub fn get_y_progress(&self, progress: f64) -> f64 {
        self.base.get_y_progress(progress)
    }

    pub fn get_z_progress(&self, progress: f64) -> f64 {
        self.base.get_z_progress(progress)
    }

    pub fn get_eye_y(&self) -> f64 {
        self.base.get_eye_y()
    }

    pub fn get_eye_position(&self) -> Vec3 {
        self.base.get_eye_position()
    }

    pub fn get_eye_position_partial(&self, partial_tick: f32) -> Vec3 {
        self.base.get_eye_position_partial(partial_tick)
    }

    pub fn get_position_partial(&self, partial_tick: f32) -> Vec3 {
        self.base.get_position_partial(partial_tick)
    }

    pub fn get_position(&self, partial_tick: f32) -> Vec3 {
        self.base.get_position(partial_tick)
    }

    pub fn make_bounding_box(&self) -> oxglt_util::math::AABB {
        self.base.make_bounding_box()
    }

    pub fn make_bounding_box_at(&self, position: Vec3) -> oxglt_util::math::AABB {
        self.base.make_bounding_box_at(position)
    }

    pub fn bounding_box(&self) -> oxglt_util::math::AABB {
        self.base.bounding_box()
    }

    pub fn get_bounding_box(&self) -> oxglt_util::math::AABB {
        self.base.get_bounding_box()
    }

    pub fn bb(&self) -> oxglt_util::math::AABB {
        self.base.bb()
    }

    pub fn get_interpolated_bounding_box(&self, partial_ticks: f32) -> oxglt_util::math::AABB {
        self.base.get_interpolated_bounding_box(partial_ticks)
    }

    pub fn bb_width(&self) -> f32 {
        self.base.bb_width()
    }

    pub fn bb_height(&self) -> f32 {
        self.base.bb_height()
    }

    pub fn get_bb_width(&self) -> f32 {
        self.base.get_bb_width()
    }

    pub fn get_bb_height(&self) -> f32 {
        self.base.get_bb_height()
    }

    pub fn dimensions(&self) -> EntityDimensions {
        self.base.dimensions
    }

    pub fn get_dimensions(&self) -> EntityDimensions {
        self.base.get_dimensions()
    }

    pub fn get_eye_height(&self) -> f32 {
        self.base.get_eye_height()
    }

    pub fn get_delta_movement(&self) -> Vec3 {
        self.base.get_delta_movement()
    }

    pub fn delta_movement(&self) -> Vec3 {
        self.base.delta_movement()
    }

    pub fn on_ground(&self) -> bool {
        self.base.on_ground()
    }

    pub fn is_on_ground(&self) -> bool {
        self.base.is_on_ground()
    }

    pub fn horizontal_collision(&self) -> bool {
        self.base.horizontal_collision()
    }

    pub fn vertical_collision(&self) -> bool {
        self.base.vertical_collision()
    }

    pub fn vertical_collision_below(&self) -> bool {
        self.base.vertical_collision_below()
    }

    pub fn minor_horizontal_collision(&self) -> bool {
        self.base.minor_horizontal_collision()
    }

    pub fn get_requires_precise_position(&self) -> bool {
        self.base.get_requires_precise_position()
    }

    pub fn requires_precise_position(&self) -> bool {
        self.base.requires_precise_position()
    }

    pub fn tick_count(&self) -> i32 {
        self.base.tick_count()
    }

    pub fn can_simulate_movement(&self) -> bool {
        true
    }

    /// `Entity#move(MoverType, Vec3)` via the base entity state.
    pub fn move_entity<const N: usize>(
        &mut self,
        cluster: &mut Cluster<'_, N>,
        mover_type: MoverType,
        delta: Vec3,
    ) {
        <Self as Entity<N>>::move_entity(self, cluster, mover_type, delta);
    }

    pub fn set_position(&mut self, position: Vec3) {
        self.base.set_position(position);
    }

    pub fn set_pos(&mut self, position: Vec3) {
        self.base.set_pos(position);
    }

    pub fn set_pos_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.base.set_pos_xyz(x, y, z);
    }

    pub fn set_position_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.base.set_position_xyz(x, y, z);
    }

    pub fn set_pos_raw(&mut self, x: f64, y: f64, z: f64) {
        self.base.set_pos_raw(x, y, z);
    }

    pub fn set_position_raw(&mut self, x: f64, y: f64, z: f64) {
        self.base.set_position_raw(x, y, z);
    }

    pub fn set_pos_raw_vec(&mut self, position: Vec3) {
        self.base.set_pos_raw_vec(position);
    }

    pub fn reapply_position(&mut self) {
        self.base.reapply_position();
    }

    pub fn set_bounding_box(&mut self, bb: oxglt_util::math::AABB) {
        self.base.set_bounding_box(bb);
    }

    pub fn set_delta_movement(&mut self, delta_movement: Vec3) {
        self.base.set_delta_movement(delta_movement);
    }

    pub fn set_delta_movement_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.base.set_delta_movement_xyz(x, y, z);
    }

    pub fn add_delta_movement(&mut self, momentum: Vec3) {
        self.base.add_delta_movement(momentum);
    }

    pub fn add_delta_movement_xyz(&mut self, x: f64, y: f64, z: f64) {
        self.base.add_delta_movement_xyz(x, y, z);
    }

    pub fn push(&mut self, impulse: Vec3) {
        self.base.push(impulse);
    }

    pub fn set_on_ground(&mut self, on_ground: bool) {
        self.base.set_on_ground(on_ground);
    }

    pub fn set_on_ground_with_movement(&mut self, on_ground: bool, movement: Vec3) {
        self.base.set_on_ground_with_movement(on_ground, movement);
    }

    pub fn set_on_ground_with_movement_and_collision(
        &mut self,
        on_ground: bool,
        horizontal_collision: bool,
        movement: Vec3,
    ) {
        self.base.set_on_ground_with_movement_and_collision(
            on_ground,
            horizontal_collision,
            movement,
        );
    }

    pub fn set_horizontal_collision(&mut self, value: bool) {
        self.base.set_horizontal_collision(value);
    }

    pub fn set_vertical_collision(&mut self, value: bool) {
        self.base.set_vertical_collision(value);
    }

    pub fn set_vertical_collision_below(&mut self, value: bool) {
        self.base.set_vertical_collision_below(value);
    }

    pub fn set_minor_horizontal_collision(&mut self, value: bool) {
        self.base.set_minor_horizontal_collision(value);
    }

    pub fn set_requires_precise_position(&mut self, requires_precise_position: bool) {
        self.base
            .set_requires_precise_position(requires_precise_position);
    }

    pub fn no_physics(&self) -> bool {
        self.base.no_physics()
    }

    pub fn set_no_physics(&mut self, no_physics: bool) {
        self.base.set_no_physics(no_physics);
    }

    pub fn stuck_speed_multiplier(&self) -> Vec3 {
        self.base.stuck_speed_multiplier()
    }

    pub fn set_stuck_speed_multiplier(&mut self, multiplier: Vec3) {
        self.base.set_stuck_speed_multiplier(multiplier);
    }

    pub fn make_stuck_in_block(&mut self, state: BlockState, speed_multiplier: Vec3) {
        self.base.make_stuck_in_block(state, speed_multiplier);
    }

    pub fn move_dist(&self) -> f32 {
        self.base.move_dist()
    }

    pub fn fly_dist(&self) -> f32 {
        self.base.fly_dist()
    }

    pub fn fall_distance(&self) -> f64 {
        self.base.fall_distance()
    }

    pub fn next_step(&self) -> f32 {
        self.base.next_step()
    }

    pub fn set_old_pos(&mut self) {
        self.base.set_old_pos();
    }

    pub fn set_old_pos_xyz(&mut self, position: Vec3) {
        self.base.set_old_pos_xyz(position);
    }

    pub fn set_old_pos_and_rot(&mut self) {
        self.base.set_old_pos_and_rot();
    }

    pub fn common_tick(&mut self) {
        self.base.common_tick();
    }

    pub fn set_eye_height(&mut self, eye_height: f32) {
        self.base.set_eye_height(eye_height);
    }

    pub fn set_dimensions(&mut self, dimensions: EntityDimensions) {
        self.base.set_dimensions(dimensions);
    }
}

/// Reads the primed TNT entity at `pos`, like
/// `level.getEntity(...) instanceof PrimedTnt`.
pub fn primed_tnt_at<const N: usize>(cluster: &Cluster<'_, N>, pos: BlockPos) -> Option<PrimedTnt> {
    cluster.find_entity_at::<PrimedTnt>(pos).copied()
}

pub fn entity_at<const N: usize>(cluster: &Cluster<'_, N>, pos: BlockPos) -> Option<PrimedTnt> {
    primed_tnt_at(cluster, pos)
}

pub fn tnt_entity_at<const N: usize>(cluster: &Cluster<'_, N>, pos: BlockPos) -> Option<PrimedTnt> {
    primed_tnt_at(cluster, pos)
}

pub fn get_primed_tnt<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
) -> Option<PrimedTnt> {
    primed_tnt_at(cluster, pos)
}

pub type TntEntity = PrimedTnt;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redstone::REDSTONE_BLOCK_STATE;
    use oxglt_core::palette::Palette;

    struct Solid;
    impl<const N: usize> Block<N> for Solid {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            true
        }
    }
    const SOLID: BlockState = BlockState::new(2000);

    /// Tinted glass stand-in: pushable, not a redstone conductor
    /// (`Blocks.TINTED_GLASS` uses `isRedstoneConductor(Blocks::never)`).
    struct TintedGlass;
    impl<const N: usize> Block<N> for TintedGlass {}
    const TINTED_GLASS: BlockState = BlockState::new(2003);

    fn cluster() -> Cluster<'static, 4> {
        let mut palette = Palette::new();
        crate::register(&mut palette);
        palette.register(SOLID, &Solid);
        palette.register(TINTED_GLASS, &TintedGlass);
        Cluster::new(palette)
    }

    fn pos(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    #[test]
    fn state_layout_round_trips() {
        assert!(is_tnt(TNT_DEFAULT_STATE));
        assert!(!tnt_unstable(TNT_DEFAULT_STATE));
        let unstable = tnt_state(true);
        assert!(is_tnt(unstable));
        assert!(tnt_unstable(unstable));
        assert_eq!(tnt_with_unstable(unstable, false), TNT_DEFAULT_STATE);
        assert_eq!(TNT_COUNT, 2);
    }

    #[test]
    fn adjacent_power_primes_tnt_and_removes_block() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), TNT_DEFAULT_STATE, 3);
        assert!(is_tnt(c.get_block_state(pos(0, 1, 0)).unwrap()));
        assert_eq!(c.entity_count(), 0);
        c.set_block(pos(1, 1, 0), REDSTONE_BLOCK_STATE, 3);
        assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
        assert_eq!(c.entity_count(), 1);
        assert_eq!(primed_tnt_at(&c, pos(0, 1, 0)).unwrap().get_fuse(), 80);
    }

    #[test]
    fn placing_powered_tnt_primes_it_immediately() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(1, 1, 0), REDSTONE_BLOCK_STATE, 3);
        c.set_block(pos(0, 1, 0), TNT_DEFAULT_STATE, 3);
        assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
        assert_eq!(c.entity_count(), 1);
    }

    #[test]
    fn fuse_counts_down_and_removes_entity() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(1, 1, 0), REDSTONE_BLOCK_STATE, 3);
        c.set_block(pos(0, 1, 0), TNT_DEFAULT_STATE, 3);
        for tick in 1..80 {
            c.tick();
            assert_eq!(
                primed_tnt_at(&c, pos(0, 1, 0)).unwrap().get_fuse(),
                80 - tick
            );
        }
        c.tick();
        assert!(primed_tnt_at(&c, pos(0, 1, 0)).is_none());
        assert_eq!(c.entity_count(), 0);
    }

    #[test]
    fn tnt_is_a_sturdy_non_conductor_and_pushable() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        // `Blocks.TNT` chooses `.isRedstoneConductor(Blocks::never)`.
        assert!(!c.is_redstone_conductor(pos(0, 0, 0), TNT_DEFAULT_STATE));
        assert!(is_tnt(TNT_DEFAULT_STATE));
        let block = c.palette().get(TNT_DEFAULT_STATE).unwrap();
        assert_eq!(
            block.piston_push_reaction(TNT_DEFAULT_STATE),
            PushReaction::Normal
        );
        assert!(!block.drop_from_explosion(TNT_DEFAULT_STATE));
        assert_eq!(block.explosion_resistance(TNT_DEFAULT_STATE), 0.0);
    }

    #[test]
    fn explosion_removes_nearby_blocks_and_primes_chain_tnt() {
        let mut c = cluster();
        for x in -2..=3 {
            for z in -2..=2 {
                c.set_block(pos(x, 0, z), SOLID, 3);
            }
        }
        c.set_block(pos(0, 1, 0), TNT_UNSTABLE_STATE, 3);
        c.set_block(pos(2, 1, 0), TNT_DEFAULT_STATE, 3);
        assert!(prime(&mut c, pos(0, 1, 0)));
        c.set_block(pos(0, 1, 0), BlockState::AIR, 3);
        for _ in 0..80 {
            c.tick();
        }
        assert_eq!(c.get_block_state(pos(1, 1, 0)), Some(BlockState::AIR));
        // The chain-primed TNT uses the shortened fuse 10..=29 and remains
        // primed after the first explosion removes its block.
        assert!(
            is_tnt(c.get_block_state(pos(2, 1, 0)).unwrap_or(BlockState::AIR))
                || primed_tnt_at(&c, pos(2, 1, 0)).is_some()
        );
        if let Some(tnt) = primed_tnt_at(&c, pos(2, 1, 0)) {
            assert!((10..=29).contains(&tnt.get_fuse()));
        }
    }

    #[test]
    fn unstable_tnt_primes_when_broken_without_creative() {
        let mut c = cluster();
        let state = tnt_state(true);
        c.set_block(pos(0, 0, 0), state, 3);
        player_will_destroy(&mut c, pos(0, 0, 0), state, false);
        assert_eq!(c.entity_count(), 1);

        let mut c = cluster();
        c.set_block(pos(0, 0, 0), state, 3);
        player_will_destroy(&mut c, pos(0, 0, 0), state, true);
        assert_eq!(c.entity_count(), 0);
    }

    #[test]
    fn tnt_duper_primes_entity_and_restores_blocks() {
        use crate::{
            note_block::NOTE_BLOCK_DEFAULT_STATE,
            piston::piston_state,
            redstone::{RedstoneSide, observer::observer_state, wire::WireState},
        };
        use oxglt_util::direction::Direction;
        let y = 2;
        let mut c = cluster();
        // Exact TNT duper layout: sticky piston pushes the TNT and observer
        // west, the observer pulse fires the normal piston to push them back,
        // and the note block/wire prime the moving TNT on the way.
        c.set_block(pos(0, y, 0), TNT_DEFAULT_STATE, 3);
        c.set_block(pos(1, y, 0), observer_state(Direction::North, false), 3);
        c.set_block(pos(2, y, 0), piston_state(Direction::West, false, true), 3);
        c.set_block(
            pos(-2, y, 0),
            piston_state(Direction::East, false, false),
            3,
        );
        c.set_block(pos(0, y + 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        c.set_block(pos(-1, y + 1, 0), observer_state(Direction::East, false), 3);
        c.set_block(pos(0, y - 1, 1), SOLID, 3);
        c.set_block(pos(1, y, 1), REDSTONE_BLOCK_STATE, 3);
        c.set_block(
            pos(0, y, 1),
            WireState {
                power: 0,
                north: RedstoneSide::None,
                east: RedstoneSide::None,
                south: RedstoneSide::None,
                west: RedstoneSide::None,
            }
            .encode(),
            3,
        );
        c.set_block(pos(-1, y, 1), NOTE_BLOCK_DEFAULT_STATE, 3);

        // Activation pulse for the sticky piston.
        c.set_block(pos(2, y, 1), REDSTONE_BLOCK_STATE, 3);
        c.tick();
        c.set_block(pos(2, y, 1), BlockState::AIR, 3);
        for _ in 0..12 {
            c.tick();
        }

        assert_eq!(c.get_block_state(pos(-1, y, 0)), Some(BlockState::AIR));
        assert_eq!(c.get_block_state(pos(0, y, 0)), Some(TNT_DEFAULT_STATE));
        assert_eq!(
            c.get_block_state(pos(1, y, 0)),
            Some(observer_state(Direction::North, false))
        );
        assert!(
            c.entities()
                .any(|entity| entity.as_any().downcast_ref::<PrimedTnt>().is_some())
        );
    }

    #[test]
    fn tnt_duper_with_observer_slime_chain_primes_entity_and_restores_blocks() {
        use crate::{
            piston::{SLIME, piston_state},
            redstone::observer::observer_state,
        };
        use oxglt_util::direction::Direction;
        let y = 2;
        let mut c = cluster();
        // Compact slime TNT duper with three observers, a sticky piston
        // driven observer chain, and a non-conducting tinted glass spacer.
        c.set_block(pos(0, y, 0), TNT_DEFAULT_STATE, 3);
        c.set_block(pos(0, y + 1, 1), observer_state(Direction::South, false), 3);
        c.set_block(pos(0, y - 1, -1), observer_state(Direction::East, false), 3);
        c.set_block(
            pos(-1, y - 1, -1),
            observer_state(Direction::Down, false),
            3,
        );
        c.set_block(pos(1, y - 1, -1), TINTED_GLASS, 3);
        for (x, dy, z) in [
            (0, 0, 1),
            (-1, 1, 0),
            (-1, 1, 1),
            (1, -1, 0),
            (1, -1, 1),
            (-1, 0, 1),
            (0, -1, 1),
        ] {
            c.set_block(pos(x, y + dy, z), SLIME, 3);
        }
        c.set_block(pos(-1, y, -1), SOLID, 3);
        c.set_block(pos(-2, y, -1), SOLID, 3);
        c.set_block(
            pos(2, y - 1, 0),
            piston_state(Direction::West, false, false),
            3,
        );
        c.set_block(
            pos(-3, y - 1, -1),
            piston_state(Direction::East, false, true),
            3,
        );
        c.set_block(pos(-3, y, -1), piston_state(Direction::Up, false, false), 3);
        c.set_block(
            pos(-1, y - 1, 0),
            piston_state(Direction::East, false, false),
            3,
        );

        // Activation pulse for the west-facing normal piston. The power source
        // sits behind it at (3,y-1,0), away from the slime cluster.
        c.set_block(pos(3, y - 1, 0), REDSTONE_BLOCK_STATE, 3);
        c.tick();
        c.set_block(pos(3, y - 1, 0), BlockState::AIR, 3);
        for _ in 0..12 {
            c.tick();
        }

        assert_eq!(c.get_block_state(pos(-1, y, 0)), Some(BlockState::AIR));
        assert_eq!(c.get_block_state(pos(0, y, 0)), Some(TNT_DEFAULT_STATE));
        assert_eq!(
            c.get_block_state(pos(0, y + 1, 1)),
            Some(observer_state(Direction::South, false))
        );
        assert_eq!(
            c.get_block_state(pos(0, y - 1, -1)),
            Some(observer_state(Direction::East, false))
        );
        assert_eq!(
            c.get_block_state(pos(-1, y - 1, -1)),
            Some(observer_state(Direction::Down, false))
        );
        assert_eq!(c.get_block_state(pos(1, y - 1, -1)), Some(TINTED_GLASS));
        assert_eq!(
            c.get_block_state(pos(2, y - 1, 0)),
            Some(piston_state(Direction::West, false, false))
        );
        assert_eq!(
            c.get_block_state(pos(-3, y - 1, -1)),
            Some(piston_state(Direction::East, false, true))
        );
        assert_eq!(
            c.get_block_state(pos(-3, y, -1)),
            Some(piston_state(Direction::Up, false, false))
        );
        assert_eq!(
            c.get_block_state(pos(-1, y - 1, 0)),
            Some(piston_state(Direction::East, false, false))
        );
        for (x, dy, z) in [
            (0, 0, 1),
            (-1, 1, 0),
            (-1, 1, 1),
            (1, -1, 0),
            (1, -1, 1),
            (-1, 0, 1),
            (0, -1, 1),
        ] {
            assert_eq!(c.get_block_state(pos(x, y + dy, z)), Some(SLIME));
        }
        assert!(
            c.entities()
                .any(|entity| entity.as_any().downcast_ref::<PrimedTnt>().is_some())
        );
    }
}

#[cfg(test)]
mod entity_state_tests {
    use super::*;
    use alloc::string::ToString;
    use oxglt_core::entity::MoveSimulationType;
    use oxglt_core::palette::Palette;
    use uuid::{Uuid, Variant, Version};

    #[test]
    fn primed_tnt_uses_a_fresh_vanilla_style_uuid() {
        let a = PrimedTnt::new(BlockPos::new(1, 2, 3));
        let b = PrimedTnt::new(BlockPos::new(1, 2, 3));
        assert_ne!(a.get_uuid(), b.get_uuid());
        assert_eq!(a.get_uuid().get_version(), Some(Version::Random));
        assert_eq!(a.get_uuid().get_variant(), Variant::RFC4122);
        assert_eq!(a.get_string_uuid(), a.get_uuid().to_string());

        let fixed = Uuid::parse_str("01234567-89ab-4def-8123-456789abcdef").unwrap();
        let mut tnt = PrimedTnt::new(BlockPos::new(1, 2, 3));
        tnt.set_uuid(fixed);
        assert_eq!(tnt.get_uuid(), fixed);
        assert_eq!(
            tnt.get_string_uuid(),
            "01234567-89ab-4def-8123-456789abcdef"
        );
    }

    #[test]
    #[should_panic(expected = "Tried to access entity ID before ID assignment")]
    fn primed_tnt_id_is_unassigned_until_added_to_cluster() {
        let tnt = PrimedTnt::new(BlockPos::new(1, 2, 3));
        assert_eq!(tnt.raw_id(), 0);
        assert!(!tnt.has_assigned_id());
        let _ = tnt.get_id();
    }

    #[test]
    fn cluster_uses_entity_uuids_for_lookup_and_dedup() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let pos = BlockPos::new(0, 1, 0);
        cluster.get_or_create_chunk(pos.chunk_pos());

        let first = PrimedTnt::new(pos);
        let uuid = first.get_uuid();
        assert!(cluster.add_entity(Box::new(first)));
        assert!(cluster.get_entity_by_uuid(uuid).is_some());
        assert!(cluster.entity_by_uuid(uuid).is_some());
        assert!(cluster.find_entity_by_uuid(uuid).is_some());
        let id = cluster.get_entity_by_uuid(uuid).unwrap().get_id();
        assert!(id > 0);
        assert!(cluster.get_entity_by_id(id).is_some());

        let mut duplicate = PrimedTnt::new(pos);
        duplicate.set_uuid(uuid);
        assert!(!cluster.add_entity(Box::new(duplicate)));
        assert_eq!(cluster.entity_count(), 1);

        assert!(cluster.get_entity_mut_by_uuid(uuid).is_some());
        assert!(cluster.remove_entity_by_uuid(uuid));
        assert!(cluster.get_entity_by_uuid(uuid).is_none());
        assert!(!cluster.remove_entity_by_uuid(uuid));
    }

    #[test]
    fn primed_tnt_spawns_at_vanilla_bottom_center() {
        let pos = BlockPos::new(3, 64, -2);
        let tnt = PrimedTnt::new(pos);
        assert_eq!(tnt.position(), Vec3::new(3.5, 64.0, -1.5));
        assert_eq!(tnt.pos(), pos);
        assert_eq!(tnt.chunk_position(), pos.chunk_pos());
        assert_eq!((tnt.xo(), tnt.yo(), tnt.zo()), (3.5, 64.0, -1.5));
        assert_eq!(tnt.get_bb_width(), 0.98);
        assert_eq!(tnt.get_bb_height(), 0.98);
        assert_eq!(tnt.get_eye_height(), 0.15);
        let half = (0.98_f32 / 2.0) as f64;
        let height = 0.98_f32 as f64;
        assert_eq!(
            tnt.bounding_box(),
            oxglt_util::math::AABB::new(
                3.5 - half,
                64.0,
                -1.5 - half,
                3.5 + half,
                64.0 + height,
                -1.5 + half
            )
        );
        assert_eq!(tnt.get_delta_movement().y, 0.2_f32 as f64);
        assert_eq!(
            tnt.get_move_simulation_type(),
            MoveSimulationType::ServerAndClient
        );
        assert_eq!(tnt.position(), PrimedTnt::new(pos).position());
    }

    #[test]
    fn cluster_numbers_int_entity_ids_like_vanilla() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let pos = BlockPos::new(0, 1, 0);
        cluster.get_or_create_chunk(pos.chunk_pos());

        let first = PrimedTnt::new(pos);
        let first_uuid = first.get_uuid();
        assert!(cluster.add_entity(Box::new(first)));
        assert_eq!(cluster.get_entity_by_uuid(first_uuid).unwrap().get_id(), 1);

        let second = PrimedTnt::new(pos);
        let second_uuid = second.get_uuid();
        assert!(cluster.add_entity(Box::new(second)));
        assert_eq!(cluster.get_entity_by_uuid(second_uuid).unwrap().get_id(), 2);
        assert!(cluster.has_entity_with_id(2));
        assert!(cluster.get_entity_by_id(2).is_some());
        assert!(cluster.entity_by_id(2).is_some());
        assert!(cluster.get_entity_mut_by_id(2).is_some());

        // An entity that already has an id (e.g. loaded/recreated) keeps it.
        let mut explicit = PrimedTnt::new(pos);
        explicit.set_id(10);
        let explicit_uuid = explicit.get_uuid();
        assert!(cluster.add_entity(Box::new(explicit)));
        assert_eq!(
            cluster.get_entity_by_uuid(explicit_uuid).unwrap().get_id(),
            10
        );

        // Reserve the next counter value, then verify getNextEntityId skips it.
        let mut reserved = PrimedTnt::new(pos);
        reserved.set_id(3);
        assert!(cluster.add_entity(Box::new(reserved)));
        assert_eq!(cluster.get_next_entity_id(), 4);
        let auto = PrimedTnt::new(pos);
        let auto_uuid = auto.get_uuid();
        assert!(cluster.add_entity(Box::new(auto)));
        assert_eq!(cluster.get_entity_by_uuid(auto_uuid).unwrap().get_id(), 5);

        // Duplicate integer ids are rejected just like duplicate UUIDs.
        let mut duplicate_id = PrimedTnt::new(pos);
        duplicate_id.set_id(5);
        assert!(!cluster.add_entity(Box::new(duplicate_id)));

        assert!(cluster.remove_entity_by_id(10));
        assert!(cluster.get_entity_by_id(10).is_none());
        assert!(!cluster.has_entity_with_id(10));
        assert!(!cluster.remove_entity_by_id(10));
    }

    struct WaterBlock;
    static WATER_BLOCK: WaterBlock = WaterBlock;
    const WATER_STATE: BlockState = BlockState::new(2400);

    impl<const N: usize> Block<N> for WaterBlock {
        fn has_collision(&self, _state: BlockState) -> bool {
            false
        }

        fn is_water(&self, _state: BlockState) -> bool {
            true
        }
    }

    struct ProbeEntity {
        base: EntityData,
        removed: bool,
        damage: f32,
        owner_uuid: Option<Uuid>,
    }

    impl ProbeEntity {
        fn new(position: Vec3) -> Self {
            let mut base =
                EntityData::with_position(EntityDimensions::scalable(0.6, 1.8), position);
            base.set_old_pos();
            Self {
                base,
                removed: false,
                damage: 0.0,
                owner_uuid: None,
            }
        }
    }

    impl<const N: usize> Entity<N> for ProbeEntity {
        fn entity_state(&self) -> Option<&EntityData> {
            Some(&self.base)
        }

        fn entity_state_mut(&mut self) -> Option<&mut EntityData> {
            Some(&mut self.base)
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

        fn hurt_by_explosion(&mut self, amount: f32, owner_uuid: Option<Uuid>) {
            self.damage += amount;
            self.owner_uuid = owner_uuid;
        }
    }

    #[test]
    fn primed_tnt_uses_vanilla_random_launch_velocity_and_owner() {
        let owner = Uuid::from_u128(0x1234_5678_9abc_def0);
        let mut random = RandomSource::new(42);
        let tnt = PrimedTnt::new_at_with_random(Vec3::new(1.0, 2.0, 3.0), &mut random, Some(owner));
        let mut expected = RandomSource::new(42);
        let angle = expected.next_double() * 6.283_185_482_025_146_5;
        let delta = tnt.get_delta_movement();
        assert_eq!(delta.x, -libm::sin(angle) * 0.02);
        assert_eq!(delta.y, 0.2_f32 as f64);
        assert_eq!(delta.z, -libm::cos(angle) * 0.02);
        assert_eq!(tnt.get_owner_uuid(), Some(owner));
        assert_eq!(tnt.owner_uuid(), Some(owner));
        assert_eq!(tnt.get_default_gravity(), 0.04);
        assert_eq!(tnt.get_movement_emission(), MovementEmission::None);

        // The no-level constructor still produces a vanilla launch vector
        // with horizontal speed 0.02 from a fresh entity UUID seed.
        let fresh = PrimedTnt::new(BlockPos::new(0, 1, 0));
        let delta = fresh.get_delta_movement();
        assert_eq!(delta.y, 0.2_f32 as f64);
        assert!((libm::sqrt(delta.x * delta.x + delta.z * delta.z) - 0.02).abs() < 1.0e-12);
    }

    #[test]
    fn cluster_prime_draws_launch_angle_from_level_random() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let pos = BlockPos::new(0, 1, 0);
        cluster.get_or_create_chunk(pos.chunk_pos());
        cluster.set_random_seed(0);

        assert!(prime(&mut cluster, pos));
        let tnt = primed_tnt_at(&cluster, pos).unwrap();
        let mut expected = RandomSource::new(0);
        let angle = expected.next_double() * 6.283_185_482_025_146_5;
        assert_eq!(tnt.get_delta_movement().x, -libm::sin(angle) * 0.02);
        assert_eq!(tnt.get_delta_movement().z, -libm::cos(angle) * 0.02);
    }

    #[test]
    fn primed_tnt_ticks_apply_gravity_move_drag_and_fuse_countdown() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let pos = BlockPos::new(0, 1, 0);
        cluster.get_or_create_chunk(pos.chunk_pos());

        let mut tnt = PrimedTnt::new(pos);
        tnt.set_position(Vec3::new(0.5, 1.0, 0.5));
        let uuid = tnt.get_uuid();
        tnt.set_delta_movement_xyz(0.0, 0.2, 0.0);
        assert!(cluster.add_entity(Box::new(tnt)));
        cluster.tick();

        let entity = cluster.get_entity_by_uuid(uuid).unwrap();
        let tnt = entity.as_any().downcast_ref::<PrimedTnt>().unwrap();
        assert!((tnt.get_y() - 1.16).abs() < 1.0e-12);
        assert!((tnt.get_delta_movement().y - (0.2 - 0.04) * 0.98).abs() < 1.0e-12);
        assert_eq!(tnt.get_fuse(), 79);
        assert_eq!(tnt.xo(), 0.5);
        assert_eq!(tnt.yo(), 1.0);
        assert_eq!(tnt.tick_count(), 1);
    }

    #[test]
    fn primed_tnt_landing_applies_ground_friction() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let pos = BlockPos::new(0, 1, 0);
        cluster.get_or_create_chunk(pos.chunk_pos());
        cluster.set_block_state(BlockPos::new(0, 0, 0), TNT_DEFAULT_STATE);

        let mut tnt = PrimedTnt::new(pos);
        tnt.set_position(Vec3::new(0.5, 1.0, 0.5));
        let uuid = tnt.get_uuid();
        tnt.set_delta_movement_xyz(0.1, 0.0, 0.0);
        assert!(cluster.add_entity(Box::new(tnt)));
        cluster.tick();

        let entity = cluster.get_entity_by_uuid(uuid).unwrap();
        let tnt = entity.as_any().downcast_ref::<PrimedTnt>().unwrap();
        assert_eq!(tnt.get_y(), 1.0);
        assert!(tnt.on_ground());
        assert!(tnt.vertical_collision());
        assert!((tnt.get_x() - 0.6).abs() < 1.0e-12);
        // move's 0.98 drag followed by the on-ground (0.7, -0.5, 0.7)
        // multiplier.
        assert!((tnt.get_delta_movement().x - 0.1 * 0.98 * 0.7).abs() < 1.0e-12);
        assert_eq!(tnt.get_delta_movement().y, 0.0);
        assert_eq!(tnt.get_fuse(), 79);
        assert!(tnt.requires_precise_position());
    }

    #[test]
    fn primed_tnt_updates_water_state_after_moving() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        palette.register(WATER_STATE, &WATER_BLOCK);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let pos = BlockPos::new(0, 2, 0);
        cluster.get_or_create_chunk(pos.chunk_pos());
        for y in 0..5 {
            cluster.set_block_state(BlockPos::new(0, y, 0), WATER_STATE);
        }

        let mut tnt = PrimedTnt::new(pos);
        tnt.set_position(Vec3::new(0.5, 2.0, 0.5));
        let uuid = tnt.get_uuid();
        tnt.set_delta_movement_xyz(0.0, 0.0, 0.0);
        assert!(cluster.add_entity(Box::new(tnt)));
        cluster.tick();

        let entity = cluster.get_entity_by_uuid(uuid).unwrap();
        let tnt = entity.as_any().downcast_ref::<PrimedTnt>().unwrap();
        assert!(tnt.is_in_water());
        assert_eq!(tnt.base.fall_distance(), 0.0);
    }

    #[test]
    fn explosion_applies_damage_hook_and_knockback_with_owner() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let tnt_pos = BlockPos::new(0, 2, 0);
        cluster.get_or_create_chunk(tnt_pos.chunk_pos());

        let owner = Uuid::from_u128(0xfeed_face_cafe_beef);
        let mut tnt = PrimedTnt::new(tnt_pos);
        tnt.set_owner_uuid(Some(owner));
        tnt.set_fuse(1);
        tnt.set_delta_movement_xyz(0.0, 0.0, 0.0);
        tnt.base.set_no_physics(true);
        assert!(cluster.add_entity(Box::new(tnt)));

        let target = ProbeEntity::new(Vec3::new(2.5, 2.0, 0.5));
        let target_uuid = target.base.get_uuid();
        assert!(cluster.add_entity(Box::new(target)));
        cluster.tick();

        assert!(primed_tnt_at(&cluster, tnt_pos).is_none());
        let entity = cluster.get_entity_by_uuid(target_uuid).unwrap();
        let probe = entity.as_any().downcast_ref::<ProbeEntity>().unwrap();
        assert!(probe.damage > 0.0);
        assert_eq!(probe.owner_uuid, Some(owner));
        assert!(probe.base.get_delta_movement().x > 0.0);
    }

    #[test]
    fn cluster_tick_snapshots_old_position_and_tnt_updates_precise_flag() {
        let mut palette: Palette<'static, 24> = Palette::new();
        crate::register(&mut palette);
        let mut cluster: Cluster<'static, 24> = Cluster::new(palette);
        let pos = BlockPos::new(0, 1, 0);
        cluster.get_or_create_chunk(pos.chunk_pos());
        // Put a floor under the TNT so the tick's downward gravity produces a
        // vertical collision; `requiresPrecisePosition` follows that collision.
        cluster.set_block_state(BlockPos::new(0, 0, 0), TNT_DEFAULT_STATE);

        let mut tnt = PrimedTnt::new(pos);
        tnt.set_position(Vec3::new(0.5, 1.0, 0.5));
        tnt.set_delta_movement_xyz(0.0, 0.0, 0.0);
        cluster.add_entity(Box::new(tnt));
        cluster.tick();
        let tnt = primed_tnt_at(&cluster, pos).unwrap();
        assert_eq!((tnt.xo(), tnt.yo(), tnt.zo()), (0.5, 1.0, 0.5));
        assert!(tnt.requires_precise_position());
        assert_eq!(tnt.tick_count(), 1);
    }
}
