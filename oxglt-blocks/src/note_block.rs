//! Note block (`NoteBlock`), matching Minecraft Java 26.4.1.
//!
//! Properties (vanilla definition order): `INSTRUMENT` (27 values), `POWERED`
//! (2), `NOTE` (0..=24, fastest varying). The instrument comes from the state
//! above if that instrument `worksAboveNoteBlock()`, otherwise from the state
//! below (falling back to HARP if the block below is itself a mob/custom head).
//! Powering the block does not advance `NOTE`; it queues block event 0, which
//! plays the note sound/particles on a later tick.

use alloc::string::String;
use oxglt_core::{
    block::{
        Block, ConductorArgs, FaceSturdyArgs, NeighborChangedArgs, OnPlaceArgs, PushReaction,
        TriggerEventArgs, UpdateShapeArgs,
    },
    block_entity::{BlockEntity, BlockEntityTickArgs},
    cluster::Cluster,
    palette::Palette,
};
use oxglt_util::{blockstate::BlockState, direction::Axis, pos::BlockPos};

pub use oxglt_core::block::NoteBlockInstrument;

pub struct NoteBlock;

pub static NOTE_BLOCK: NoteBlock = NoteBlock;

/// `NoteBlock.DEFAULT_INSTRUMENT`.
pub const DEFAULT_INSTRUMENT: NoteBlockInstrument = NoteBlockInstrument::Harp;
/// `NoteBlock.NOTE_VOLUME`.
pub const NOTE_VOLUME: f32 = 3.0;
/// Number of `NOTE` property values (0..=24).
pub const NOTE_COUNT: u16 = 25;
/// `NoteBlockInstrument.values().length`.
pub const INSTRUMENT_COUNT: u16 = 27;

/// State id range for the note block. Kept clear of the redstone/piston ranges
/// and of the 2000..=2002 solid stand-ins used by the workspace.
pub const NOTE_BLOCK_BASE: u16 = 4096;
pub const NOTE_BLOCK_COUNT: u16 = INSTRUMENT_COUNT * 2 * NOTE_COUNT; // 1350

/// Default state: HARP, POWERED=false, NOTE=0.
pub const NOTE_BLOCK_STATE: BlockState = BlockState::new(NOTE_BLOCK_BASE);
pub const NOTE_BLOCK_DEFAULT_STATE: BlockState = NOTE_BLOCK_STATE;

pub const fn is_note_block(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= NOTE_BLOCK_BASE && raw < NOTE_BLOCK_BASE + NOTE_BLOCK_COUNT
}

/// `state.getValue(INSTRUMENT)`.
pub const fn note_block_instrument(state: BlockState) -> NoteBlockInstrument {
    if !is_note_block(state) {
        return DEFAULT_INSTRUMENT;
    }
    NoteBlockInstrument::from_index(((state.raw() - NOTE_BLOCK_BASE) / (2 * NOTE_COUNT)) as u8)
}

/// `state.getValue(POWERED)`.
pub const fn note_block_powered(state: BlockState) -> bool {
    if !is_note_block(state) {
        return false;
    }
    (state.raw() - NOTE_BLOCK_BASE) / NOTE_COUNT % 2 == 1
}

/// `state.getValue(NOTE)`.
pub const fn note_block_note(state: BlockState) -> u8 {
    if !is_note_block(state) {
        return 0;
    }
    ((state.raw() - NOTE_BLOCK_BASE) % NOTE_COUNT) as u8
}

pub const fn note_block_state(
    instrument: NoteBlockInstrument,
    powered: bool,
    note: u8,
) -> BlockState {
    let note = if note >= NOTE_COUNT as u8 {
        NOTE_COUNT as u8 - 1
    } else {
        note
    };
    BlockState::new(
        NOTE_BLOCK_BASE
            + instrument.index() as u16 * (2 * NOTE_COUNT)
            + powered as u16 * NOTE_COUNT
            + note as u16,
    )
}

pub const fn note_block_with_instrument(
    state: BlockState,
    instrument: NoteBlockInstrument,
) -> BlockState {
    note_block_state(
        instrument,
        note_block_powered(state),
        note_block_note(state),
    )
}

pub const fn note_block_with_powered(state: BlockState, powered: bool) -> BlockState {
    note_block_state(
        note_block_instrument(state),
        powered,
        note_block_note(state),
    )
}

pub const fn note_block_with_note(state: BlockState, note: u8) -> BlockState {
    note_block_state(
        note_block_instrument(state),
        note_block_powered(state),
        note,
    )
}

/// `NoteBlock#getPitchFromNote`: `(float) Math.pow(2.0, (note - 12) / 12.0)`.
/// The 25 values are the exact Java double-to-float results.
pub const fn get_pitch_from_note(note: i32) -> f32 {
    const PITCHES: [f32; 25] = [
        0.5,
        0.5297316,
        0.561231,
        0.59460354,
        0.62996054,
        0.6674199,
        0.70710677,
        0.74915355,
        0.7937005,
        0.8408964,
        0.8908987,
        0.9438743,
        1.0,
        1.0594631,
        1.122462,
        1.1892071,
        1.2599211,
        1.3348398,
        core::f32::consts::SQRT_2,
        1.4983071,
        1.587401,
        1.6817929,
        1.7817974,
        1.8877486,
        2.0,
    ];
    if note < 0 {
        PITCHES[0]
    } else if note >= PITCHES.len() as i32 {
        PITCHES[PITCHES.len() - 1]
    } else {
        PITCHES[note as usize]
    }
}

/// `NoteBlock#setInstrument`: the state above wins if its instrument works
/// above a note block (mob/custom heads), else the state below is used, except
/// that a mob/custom head below falls back to HARP.
fn set_instrument<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
) -> BlockState {
    let above = cluster.instrument_at(pos.above());
    let instrument = if above.works_above_note_block() {
        above
    } else {
        let below = cluster.instrument_at(pos.below());
        if below.works_above_note_block() {
            DEFAULT_INSTRUMENT
        } else {
            below
        }
    };
    note_block_with_instrument(state, instrument)
}

/// `NoteBlock#playNote`: play only when the instrument works above the note
/// block (mob/custom heads) or the block above is air.
fn play_note<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos, state: BlockState) {
    let instrument = note_block_instrument(state);
    let above_air = cluster
        .get_block_state(pos.above())
        .unwrap_or(BlockState::AIR)
        == BlockState::AIR;
    if instrument.works_above_note_block() || above_air {
        cluster.add_block_event(pos, state, 0, 0);
    }
}

/// Minimal stand-in for `SkullBlockEntity`, used only to resolve the custom
/// sound id of a `CUSTOM_HEAD` instrument above a note block. Skull blocks
/// themselves are not registered in `oxglt-blocks` yet.
pub struct SkullBlockEntity {
    pos: BlockPos,
    removed: bool,
    note_block_sound: Option<String>,
}

impl SkullBlockEntity {
    pub fn new(pos: BlockPos, note_block_sound: Option<String>) -> Self {
        Self {
            pos,
            removed: false,
            note_block_sound,
        }
    }

    /// `SkullBlockEntity#getNoteBlockSound`.
    pub fn get_note_block_sound(&self) -> Option<&str> {
        self.note_block_sound.as_deref()
    }
}

impl<const N: usize> BlockEntity<N> for SkullBlockEntity {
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

    fn tick(&mut self, _args: BlockEntityTickArgs<'_, '_, N>) {}
}

/// Registers the note block state range.
pub fn register<const N: usize>(palette: &mut Palette<'_, N>) {
    for i in 0..NOTE_BLOCK_COUNT {
        palette.register(BlockState::new(NOTE_BLOCK_BASE + i), &NOTE_BLOCK);
    }
}

impl<const N: usize> Block<N> for NoteBlock {
    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        // The engine runs `on_place` for same-block state changes too; vanilla
        // only computes the placement instrument on a fresh placement.
        if is_note_block(*args.old_state) {
            return;
        }
        let new_state = set_instrument(cluster, pos, state);
        if new_state != state {
            cluster.set_block(pos, new_state, 2);
        }
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;

        let signal = cluster.has_neighbor_signal(pos);
        if signal != note_block_powered(state) {
            if signal {
                play_note(cluster, pos, state);
            }
            let new_state = note_block_with_powered(state, signal);
            cluster.set_block(pos, new_state, 3);
        }
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let state = *args.state;
        if args.direction_to_neighbour.axis() == Axis::Y {
            set_instrument(args.cluster, *args.position, state)
        } else {
            state
        }
    }

    fn trigger_event(&self, args: TriggerEventArgs<'_, '_, N>) -> bool {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let instrument = note_block_instrument(state);

        // Tunable instruments compute their pitch and spawn a NOTE particle;
        // non-tunable instruments always play at pitch 1.0.
        let _pitch = if instrument.is_tunable() {
            get_pitch_from_note(note_block_note(state) as i32)
        } else {
            1.0
        };

        if instrument.has_custom_sound() {
            let has_sound = cluster
                .get_block_entity(pos.above())
                .and_then(|entity| entity.as_any().downcast_ref::<SkullBlockEntity>())
                .and_then(|head| head.get_note_block_sound())
                .is_some();
            if !has_sound {
                return false;
            }
        }

        // `playSeededSound` at volume 3.0, SoundSource.RECORDS, position
        // centered horizontally and 0.5 up, plus `gameEvent(NOTE_BLOCK_PLAY)`;
        // neither system exists in this crate yet.
        true
    }

    /// `Blocks.NOTE_BLOCK` registers `.instrument(NoteBlockInstrument.BASS)`.
    fn instrument(&self, _state: BlockState) -> NoteBlockInstrument {
        NoteBlockInstrument::Bass
    }

    /// Full cube with the default collision shape: a redstone conductor.
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        true
    }

    fn is_face_sturdy(&self, _args: FaceSturdyArgs<'_, N>) -> bool {
        true
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redstone::{REDSTONE_BLOCK_STATE, observer};
    use oxglt_core::block::UPDATE_KNOWN_SHAPE;
    use oxglt_util::direction::Direction;

    const HARP: NoteBlockInstrument = NoteBlockInstrument::Harp;

    struct Solid;
    struct BasedrumBlock;
    struct SnareBlock;
    struct SkeletonHead;
    struct CustomHead;

    impl<const N: usize> Block<N> for Solid {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            true
        }
    }
    impl<const N: usize> Block<N> for BasedrumBlock {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            true
        }
        fn instrument(&self, _: BlockState) -> NoteBlockInstrument {
            NoteBlockInstrument::Basedrum
        }
    }
    impl<const N: usize> Block<N> for SnareBlock {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            true
        }
        fn instrument(&self, _: BlockState) -> NoteBlockInstrument {
            NoteBlockInstrument::Snare
        }
    }
    impl<const N: usize> Block<N> for SkeletonHead {
        fn instrument(&self, _: BlockState) -> NoteBlockInstrument {
            NoteBlockInstrument::Skeleton
        }
    }
    impl<const N: usize> Block<N> for CustomHead {
        fn instrument(&self, _: BlockState) -> NoteBlockInstrument {
            NoteBlockInstrument::CustomHead
        }
    }

    const SOLID: BlockState = BlockState::new(2000);
    const BASEDRUM: BlockState = BlockState::new(2001);
    const SNARE: BlockState = BlockState::new(2002);
    const SKELETON: BlockState = BlockState::new(2003);
    const CUSTOM: BlockState = BlockState::new(2004);

    fn cluster() -> Cluster<'static, 4> {
        let mut palette = Palette::new();
        crate::register(&mut palette);
        palette.register(SOLID, &Solid);
        palette.register(BASEDRUM, &BasedrumBlock);
        palette.register(SNARE, &SnareBlock);
        palette.register(SKELETON, &SkeletonHead);
        palette.register(CUSTOM, &CustomHead);
        Cluster::new(palette)
    }

    fn pos(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    #[test]
    fn state_layout_round_trips() {
        for instrument in NoteBlockInstrument::ALL {
            for powered in [false, true] {
                for note in 0..=24u8 {
                    let state = note_block_state(instrument, powered, note);
                    assert!(is_note_block(state));
                    assert_eq!(note_block_instrument(state), instrument);
                    assert_eq!(note_block_powered(state), powered);
                    assert_eq!(note_block_note(state), note);
                }
            }
        }
        assert_eq!(note_block_state(HARP, false, 0), NOTE_BLOCK_DEFAULT_STATE);
    }

    #[test]
    fn instrument_comes_from_below_unless_head_above() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), BASEDRUM, 3);
        c.set_block(pos(0, 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Basedrum);

        // A skull above overrides the block below.
        c.set_block(pos(0, 2, 0), SKELETON, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Skeleton);

        // Removing the skull falls back to the block below.
        c.set_block(pos(0, 2, 0), BlockState::AIR, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Basedrum);

        // Changing the block below updates the instrument.
        c.set_block(pos(0, 0, 0), SNARE, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Snare);

        // A head below does not provide an instrument; HARP is used.
        c.set_block(pos(0, 0, 0), SKELETON, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Harp);
    }

    #[test]
    fn lower_block_shape_update_runs_without_neighbor_flag() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), BASEDRUM, 3);
        c.set_block(pos(0, 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Basedrum);

        // Internal state changes use flag 2 only; vanilla still sends shape
        // updates because UPDATE_KNOWN_SHAPE is clear.
        c.set_block(pos(0, 0, 0), SNARE, 2);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Snare);

        // UPDATE_KNOWN_SHAPE suppresses the shape update entirely.
        c.set_block(pos(0, 0, 0), BASEDRUM, 3 | UPDATE_KNOWN_SHAPE);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Snare);
    }

    #[test]
    fn lower_block_change_notifies_observer_watching_note_block() {
        for flags in [3, 2] {
            let mut c = cluster();
            c.set_block(pos(0, 0, 0), BASEDRUM, 3);
            c.set_block(pos(0, 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
            c.set_block(
                pos(1, 1, 0),
                observer::observer_state(Direction::West, false),
                3,
            );

            c.set_block(pos(0, 0, 0), SNARE, flags);
            let state = c.get_block_state(pos(0, 1, 0)).unwrap();
            assert_eq!(note_block_instrument(state), NoteBlockInstrument::Snare);

            c.tick();
            c.tick();
            let observer_state = c.get_block_state(pos(1, 1, 0)).unwrap();
            assert!(
                observer::observer_powered(observer_state),
                "observer should pulse for lower-block flags {flags}"
            );
        }
    }

    #[test]
    fn note_block_on_observer_and_note_block() {
        let mut c = cluster();
        c.set_block(
            pos(0, 0, 0),
            observer::observer_state(Direction::North, false),
            3,
        );
        c.set_block(pos(0, 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Basedrum);

        c.set_block(pos(0, 2, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        let state = c.get_block_state(pos(0, 2, 0)).unwrap();
        assert_eq!(note_block_instrument(state), NoteBlockInstrument::Bass);
    }

    #[test]
    fn powering_queues_event_and_does_not_cycle_note() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), note_block_state(HARP, false, 7), 3);
        // Redstone block powers the note block.
        c.set_block(pos(1, 1, 0), REDSTONE_BLOCK_STATE, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert!(note_block_powered(state));
        assert_eq!(note_block_note(state), 7);
        assert_eq!(c.pending_block_events(), 1);

        c.tick();
        assert_eq!(c.pending_block_events(), 0);
        assert!(is_note_block(c.get_block_state(pos(0, 1, 0)).unwrap()));
    }

    #[test]
    fn note_block_above_blocks_play_unless_head_instrument() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        c.set_block(pos(0, 2, 0), SOLID, 3);
        c.set_block(pos(1, 1, 0), REDSTONE_BLOCK_STATE, 3);
        assert!(note_block_powered(c.get_block_state(pos(0, 1, 0)).unwrap()));
        assert_eq!(c.pending_block_events(), 0);

        // A mob head above allows the note to play: power cycle it.
        c.set_block(pos(0, 2, 0), SKELETON, 3);
        assert_eq!(
            note_block_instrument(c.get_block_state(pos(0, 1, 0)).unwrap()),
            NoteBlockInstrument::Skeleton
        );
        assert_eq!(c.pending_block_events(), 0);
        c.set_block(pos(1, 1, 0), BlockState::AIR, 3);
        c.set_block(pos(1, 1, 0), REDSTONE_BLOCK_STATE, 3);
        assert_eq!(c.pending_block_events(), 1);
    }

    #[test]
    fn custom_head_event_requires_custom_sound() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        c.set_block(pos(0, 2, 0), CUSTOM, 3);
        let state = c.get_block_state(pos(0, 1, 0)).unwrap();
        assert_eq!(
            note_block_instrument(state),
            NoteBlockInstrument::CustomHead
        );
        let block = c.palette().get(state).unwrap();
        let p = pos(0, 1, 0);
        assert!(!block.trigger_event(TriggerEventArgs {
            cluster: &mut c,
            state: &state,
            position: &p,
            id: 0,
            param: 0,
        }));
        assert!(NoteBlockInstrument::CustomHead.has_custom_sound());
        assert!(!NoteBlockInstrument::CustomHead.is_tunable());
    }

    #[test]
    fn pitch_matches_vanilla() {
        assert_eq!(get_pitch_from_note(0), 0.5);
        assert_eq!(get_pitch_from_note(12), 1.0);
        assert_eq!(get_pitch_from_note(24), 2.0);
        assert_eq!(get_pitch_from_note(6).to_bits(), 0.70710677f32.to_bits());
    }

    #[test]
    fn piston_moves_block_under_note_block_and_observer_pulses() {
        use crate::piston::piston_state;
        let y = 5;
        let mut c = cluster();
        c.set_block(pos(0, y, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        c.set_block(
            pos(1, y, 0),
            observer::observer_state(Direction::West, false),
            3,
        );
        c.set_block(pos(-1, y - 1, 0), SNARE, 3);
        c.set_block(
            pos(-2, y - 1, 0),
            piston_state(Direction::East, false, false),
            3,
        );
        c.set_block(pos(-2, y, 0), REDSTONE_BLOCK_STATE, 3);
        assert_eq!(c.pending_block_events(), 1);

        for _ in 0..3 {
            c.tick();
        }
        assert_eq!(
            note_block_instrument(c.get_block_state(pos(0, y, 0)).unwrap()),
            NoteBlockInstrument::Snare
        );
        assert!(!observer::observer_powered(
            c.get_block_state(pos(1, y, 0)).unwrap()
        ));

        // The observer starts its 2-tick pulse two ticks after the note block
        // changes during the piston's block-entity tick.
        c.tick();
        assert!(!observer::observer_powered(
            c.get_block_state(pos(1, y, 0)).unwrap()
        ));
        c.tick();
        assert!(observer::observer_powered(
            c.get_block_state(pos(1, y, 0)).unwrap()
        ));
    }

    #[test]
    fn piston_pushes_block_away_from_under_note_block_and_observer_pulses() {
        use crate::piston::piston_state;
        let y = 5;
        let mut c = cluster();
        c.set_block(pos(0, y - 1, 0), SNARE, 3);
        c.set_block(pos(0, y, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        c.set_block(
            pos(1, y, 0),
            observer::observer_state(Direction::West, false),
            3,
        );
        c.set_block(
            pos(1, y - 1, 0),
            piston_state(Direction::West, false, false),
            3,
        );
        c.set_block(pos(2, y - 1, 0), REDSTONE_BLOCK_STATE, 3);
        assert_eq!(c.pending_block_events(), 1);

        for _ in 0..3 {
            c.tick();
        }
        assert_eq!(
            note_block_instrument(c.get_block_state(pos(0, y, 0)).unwrap()),
            NoteBlockInstrument::Harp
        );
        // The note block changes when the piston arm replaces the pushed block
        // on tick 1, so the observer has already pulsed by tick 3.
        assert!(observer::observer_powered(
            c.get_block_state(pos(1, y, 0)).unwrap()
        ));
    }
    #[test]
    fn sticky_piston_pulse_observer_sees_note_block_change() {
        use crate::piston::piston_state;
        use crate::tnt::TNT_DEFAULT_STATE;
        let y = 2;
        let mut c = cluster();
        c.set_block(pos(0, y, 0), TNT_DEFAULT_STATE, 3);
        c.set_block(
            pos(1, y, 0),
            observer::observer_state(Direction::North, false),
            3,
        );
        c.set_block(pos(2, y, 0), piston_state(Direction::West, false, true), 3);
        c.set_block(
            pos(-2, y, 0),
            piston_state(Direction::East, false, false),
            3,
        );
        c.set_block(pos(0, y + 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        c.set_block(
            pos(-1, y + 1, 0),
            observer::observer_state(Direction::East, false),
            3,
        );

        // One-tick activation pulse for the sticky piston.
        c.set_block(pos(2, y, 1), REDSTONE_BLOCK_STATE, 3);
        c.tick();
        c.set_block(pos(2, y, 1), BlockState::AIR, 3);
        c.tick();
        assert_eq!(
            note_block_instrument(c.get_block_state(pos(0, y + 1, 0)).unwrap()),
            NoteBlockInstrument::Basedrum
        );

        // Observer reacts after the usual two-tick delay and then resets.
        let mut saw_powered = false;
        for _ in 0..4 {
            c.tick();
            if observer::observer_powered(c.get_block_state(pos(-1, y + 1, 0)).unwrap()) {
                saw_powered = true;
                break;
            }
        }
        assert!(
            saw_powered,
            "observer should pulse after the note block changes"
        );
    }
}
