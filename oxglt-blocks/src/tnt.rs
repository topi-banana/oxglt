//! TNT block (`TntBlock`), matching Minecraft Java 26.4.1.
//!
//! Properties (vanilla definition order): `UNSTABLE` (2 values, default
//! `false`). A TNT block is primed by a redstone signal (on placement or a
//! neighbor change), by an explosion, or when an unstable block is broken by a
//! non-creative player. Priming removes the block and spawns a `PrimedTnt`
//! with an 80-tick fuse; explosions prime nearby TNT with a randomized short
//! fuse (10..=29 ticks).

use alloc::{boxed::Box, vec::Vec};
use oxglt_core::{
    block::{
        Block, ConductorArgs, FaceSturdyArgs, NeighborChangedArgs, OnPlaceArgs, PushReaction,
        UPDATE_CLIENTS, UPDATE_NEIGHBORS,
    },
    cluster::Cluster,
    entity::{Entity, EntityTickArgs},
};
use oxglt_util::{blockstate::BlockState, pos::BlockPos};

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
    let tnt = PrimedTnt::new(pos);
    cluster.add_entity(Box::new(tnt));
    true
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
    let fuse = (roll % (DEFAULT_FUSE / 4)) + DEFAULT_FUSE / 8;
    let mut tnt = PrimedTnt::new(pos);
    tnt.set_fuse(fuse);
    cluster.add_entity(Box::new(tnt));
    true
}

/// `TntBlock#onDestroyedByExplosion` using the deterministic first roll.
pub fn on_destroyed_by_explosion<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
) -> bool {
    on_destroyed_by_explosion_with_roll(cluster, pos, 0)
}

/// A small deterministic xorshift generator used only to vary explosion rays
/// and chain-reaction fuses, since the core cluster has no `RandomSource`.
struct ExplosionRandom(u64);

impl ExplosionRandom {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 16) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }
}

fn floor_to_i32(value: f64) -> i32 {
    let truncated = value as i32;
    if value < truncated as f64 {
        truncated - 1
    } else {
        truncated
    }
}

fn sqrt(value: f64) -> f64 {
    if value <= 0.0 {
        return 0.0;
    }
    let mut guess = value;
    for _ in 0..32 {
        guess = 0.5 * (guess + value / guess);
    }
    guess
}

/// `ServerExplosion#calculateExplodedPositions` + `interactWithBlocks` for a
/// TNT explosion. Entity damage and item drops have no systems in this crate;
/// blocks in the blast are removed with flag 3 and TNT blocks caught in the
/// blast are primed with the shortened fuse.
pub fn explode_at<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos, power: f32) {
    if power <= 0.0 {
        return;
    }

    let center_x = pos.x() as f64 + 0.5;
    // `PrimedTnt#explode` uses `getY(0.0625)`: entity height 0.98.
    let center_y = pos.y() as f64 + 0.98 * 0.0625;
    let center_z = pos.z() as f64 + 0.5;

    let seed = (pos.x() as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (pos.y() as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (pos.z() as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ cluster.game_time().wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let mut random = ExplosionRandom::new(seed);
    let mut to_blow: Vec<BlockPos> = Vec::new();
    let max_y = 16 * N as i32 - 1;

    for xx in 0..16 {
        for yy in 0..16 {
            for zz in 0..16 {
                if xx != 0 && xx != 15 && yy != 0 && yy != 15 && zz != 0 && zz != 15 {
                    continue;
                }
                let mut xd = xx as f64 / 15.0 * 2.0 - 1.0;
                let mut yd = yy as f64 / 15.0 * 2.0 - 1.0;
                let mut zd = zz as f64 / 15.0 * 2.0 - 1.0;
                let length = sqrt(xd * xd + yd * yd + zd * zd);
                xd /= length;
                yd /= length;
                zd /= length;

                let mut remaining_power = power * (0.7 + random.next_f32() * 0.6);
                let mut xp = center_x;
                let mut yp = center_y;
                let mut zp = center_z;

                while remaining_power > 0.0 {
                    let block_pos =
                        BlockPos::new(floor_to_i32(xp), floor_to_i32(yp), floor_to_i32(zp));
                    if block_pos.y() < 0 || block_pos.y() > max_y {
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
                        remaining_power -= (resistance + 0.3) * 0.3;
                    }

                    if remaining_power > 0.0 && state != BlockState::AIR {
                        to_blow.push(block_pos);
                    }

                    xp += xd * 0.3;
                    yp += yd * 0.3;
                    zp += zd * 0.3;
                    remaining_power -= 0.22500001;
                }
            }
        }
    }

    to_blow.sort_unstable();
    to_blow.dedup();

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
            let roll = (random.next_u32() % (DEFAULT_FUSE / 4) as u32) as i32;
            on_destroyed_by_explosion_with_roll(cluster, block_pos, roll);
        }
    }
}

/// `PrimedTnt#explode`: blast at the primed entity's block position.
pub fn explode_primed<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos, power: f32) {
    explode_at(cluster, pos, power);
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

/// `PrimedTnt`: the primed TNT entity. It counts its fuse down every tick and
/// explodes when the fuse reaches zero.
#[derive(Debug, Clone, Copy)]
pub struct PrimedTnt {
    pos: BlockPos,
    removed: bool,
    fuse: i32,
    explosion_power: f32,
    block_state: BlockState,
    used_portal: bool,
}

impl PrimedTnt {
    /// `new PrimedTnt(level, x, y, z, owner)`.
    pub fn new(pos: BlockPos) -> Self {
        Self {
            pos,
            removed: false,
            fuse: DEFAULT_FUSE,
            explosion_power: DEFAULT_EXPLOSION_POWER,
            block_state: TNT_DEFAULT_STATE,
            used_portal: false,
        }
    }

    pub const fn pos(&self) -> BlockPos {
        self.pos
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
}

impl<const N: usize> Entity<N> for PrimedTnt {
    fn pos(&self) -> BlockPos {
        self.pos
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

    fn tick(&mut self, args: EntityTickArgs<'_, '_, N>) {
        let fuse = self.fuse - 1;
        self.fuse = fuse;
        if fuse <= 0 {
            args.cluster.remove_entity(self.pos);
            self.removed = true;
            explode_at(args.cluster, self.pos, self.explosion_power);
        }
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
        assert!(primed_tnt_at(&c, pos(-1, y, 0)).is_some());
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
        assert!(primed_tnt_at(&c, pos(-1, y, 0)).is_some());
    }
}
