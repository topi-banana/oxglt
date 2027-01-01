//! Vanilla `LevelChunk.postProcessGeneration` for generated chunks.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::blocks::{self, FluidKind, FluidState};
use crate::feature::region::FeatureRegion;
use crate::math::{Axis, Direction};

const AIR: u16 = 0;

/// Packed post-processing position lists, indexed by chunk section.
#[derive(Clone)]
pub struct PostProcessMarks<const N: usize> {
    sections: [Vec<u16>; N],
}

impl<const N: usize> PostProcessMarks<N> {
    pub(crate) fn new() -> Self {
        Self {
            sections: core::array::from_fn(|_| Vec::new()),
        }
    }

    #[inline]
    pub(crate) fn mark_local(&mut self, lx: i32, y: i32, lz: i32, min_y: i32) {
        let rel = y - min_y;
        if rel < 0 {
            return;
        }
        let section = (rel >> 4) as usize;
        if section >= N {
            return;
        }
        let packed = ((lx & 15) as u16) | (((y & 15) as u16) << 4) | (((lz & 15) as u16) << 8);
        self.sections[section].push(packed);
    }
}

impl<const N: usize> Default for PostProcessMarks<N> {
    fn default() -> Self {
        Self::new()
    }
}

fn post_get<const N: usize>(region: &FeatureRegion<N>, x: i32, y: i32, z: i32) -> u16 {
    region.get_block(x, y, z)
}

fn post_get_fluid<const N: usize>(region: &FeatureRegion<N>, x: i32, y: i32, z: i32) -> FluidState {
    blocks::fluid_state(post_get(region, x, y, z))
}

fn post_set<const N: usize>(
    region: &mut FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    state: u16,
) -> bool {
    if !region.is_inside_build_height(y) {
        return false;
    }
    let cx = x.div_euclid(16);
    let cz = z.div_euclid(16);
    let lx = x - cx * 16;
    let lz = z - cz * 16;
    if let Some(rc) = region.chunks.get_mut(&(cx, cz)) {
        rc.set_local(lx, y, lz, state);
        true
    } else {
        false
    }
}

fn is_liquid_block_state(state: u16) -> bool {
    matches!(blocks::block_name(state), "water" | "lava")
}

fn fluid_source(kind: FluidKind) -> FluidState {
    FluidState {
        kind,
        source: true,
        amount: 8,
    }
}

fn fluid_flowing(kind: FluidKind, amount: i32) -> FluidState {
    FluidState {
        kind,
        source: false,
        amount: amount.clamp(1, 8) as u8,
    }
}

fn level_str(level: u8) -> &'static str {
    match level {
        0 => "0",
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        6 => "6",
        7 => "7",
        8 => "8",
        9 => "9",
        10 => "10",
        11 => "11",
        12 => "12",
        13 => "13",
        14 => "14",
        _ => "15",
    }
}

fn legacy_block(kind: FluidKind, fluid: FluidState) -> u16 {
    let level = if fluid.source {
        0u8
    } else {
        let base = 8 - fluid.amount.min(8) as i32;
        if fluid.is_falling() {
            (base + 8) as u8
        } else {
            base as u8
        }
    };
    let name = match kind {
        FluidKind::Water => "water",
        FluidKind::Lava => "lava",
        FluidKind::Empty => return AIR,
    };
    blocks::with_property(blocks::default_state(name), "level", level_str(level))
}

#[inline]
fn is_source_of_kind(fluid: FluidState, kind: FluidKind) -> bool {
    fluid.kind == kind && fluid.source
}

#[inline]
fn has_same_above<const N: usize>(
    region: &FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    fluid: FluidState,
) -> bool {
    post_get_fluid(region, x, y + 1, z).kind == fluid.kind
}

fn fluid_height<const N: usize>(
    region: &FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    fluid: FluidState,
) -> f32 {
    if has_same_above(region, x, y, z, fluid) {
        1.0f32
    } else {
        fluid.amount as f32 / 9.0f32
    }
}

fn can_be_replaced_with<const N: usize>(
    current: FluidState,
    region: &FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    other: FluidState,
    direction: Direction,
) -> bool {
    match current.kind {
        FluidKind::Empty => true,
        FluidKind::Water => direction == Direction::Down && other.kind != FluidKind::Water,
        FluidKind::Lava => {
            fluid_height(region, x, y, z, current) >= 0.44444445f32
                && other.kind == FluidKind::Water
        }
    }
}

fn can_hold_any_fluid(state: u16) -> bool {
    blocks::is_liquid_block_container(state) || blocks::is_in_tag(state, "washed_away_by_fluids")
}

fn lbc_can_place_liquid(state: u16, fluid: FluidState) -> bool {
    fluid.kind == FluidKind::Water && blocks::property(state, "waterlogged") == Some("false")
}

fn can_hold_specific_fluid(state: u16, fluid: FluidState) -> bool {
    if blocks::is_liquid_block_container(state) {
        lbc_can_place_liquid(state, fluid)
    } else {
        true
    }
}

/// `FlowingFluid.canPassThroughWall`
#[allow(clippy::too_many_arguments)]
fn can_pass_through_wall<const N: usize>(
    region: &FeatureRegion<N>,
    direction: Direction,
    source_x: i32,
    source_y: i32,
    source_z: i32,
    source_state: u16,
    target_x: i32,
    target_y: i32,
    target_z: i32,
    target_state: u16,
) -> bool {
    let _ = region;
    let _ = (source_x, source_y, source_z, target_x, target_y, target_z);
    let target_full = blocks::collision_shape_is_full_block(target_state);
    if target_full {
        return false;
    }
    let source_full = blocks::collision_shape_is_full_block(source_state);
    if source_full {
        return false;
    }
    if blocks::collision_shape_is_empty(source_state)
        && blocks::collision_shape_is_empty(target_state)
    {
        return true;
    }
    // Partial collision shapes: the exact merged-face check is only relevant
    // for non-full shapes; approximations are refined as validation exposes
    // concrete shape pairs.
    let _ = direction;
    true
}

fn source_neighbor_count<const N: usize>(
    region: &FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
) -> i32 {
    let mut count = 0;
    for d in Direction::HORIZONTAL {
        let nx = x + d.step_x();
        let nz = z + d.step_z();
        if is_source_of_kind(post_get_fluid(region, nx, y, nz), kind) {
            count += 1;
        }
    }
    count
}

fn get_new_liquid<const N: usize>(
    region: &FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    state: u16,
) -> FluidState {
    let mut highest = 0i32;
    let mut neighbor_sources = 0;
    for d in Direction::HORIZONTAL {
        let nx = x + d.step_x();
        let nz = z + d.step_z();
        let nstate = post_get(region, nx, y, nz);
        let nfluid = blocks::fluid_state(nstate);
        if nfluid.kind == kind
            && can_pass_through_wall(region, d, x, y, z, state, nx, y, nz, nstate)
        {
            if nfluid.source {
                neighbor_sources += 1;
            }
            if nfluid.amount as i32 > highest {
                highest = nfluid.amount as i32;
            }
        }
    }
    let can_convert = kind == FluidKind::Water;
    if neighbor_sources >= 2 && can_convert {
        let below = post_get(region, x, y - 1, z);
        let below_fluid = blocks::fluid_state(below);
        if blocks::is_solid_exact(below) || is_source_of_kind(below_fluid, kind) {
            return fluid_source(kind);
        }
    }
    let above_state = post_get(region, x, y + 1, z);
    let above_fluid = blocks::fluid_state(above_state);
    if !above_fluid.is_empty()
        && above_fluid.kind == kind
        && can_pass_through_wall(
            region,
            Direction::Up,
            x,
            y,
            z,
            state,
            x,
            y + 1,
            z,
            above_state,
        )
    {
        return fluid_flowing(kind, 8);
    }
    let drop = if kind == FluidKind::Water { 1 } else { 2 };
    let amount = highest - drop;
    if amount <= 0 {
        FluidState::EMPTY
    } else {
        fluid_flowing(kind, amount)
    }
}

fn is_water_hole<const N: usize>(
    region: &FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    top_state: u16,
    below_state: u16,
) -> bool {
    if !can_pass_through_wall(
        region,
        Direction::Down,
        x,
        y,
        z,
        top_state,
        x,
        y - 1,
        z,
        below_state,
    ) {
        return false;
    }
    let below_fluid = blocks::fluid_state(below_state);
    if below_fluid.kind == kind {
        return true;
    }
    can_hold_any_fluid(below_state) && can_hold_specific_fluid(below_state, fluid_flowing(kind, 8))
}

#[allow(clippy::too_many_arguments)]
fn can_maybe_pass_through<const N: usize>(
    region: &FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    source_state: u16,
    direction: Direction,
    test_x: i32,
    test_y: i32,
    test_z: i32,
    test_state: u16,
    test_fluid: FluidState,
    kind: FluidKind,
) -> bool {
    !is_source_of_kind(test_fluid, kind)
        && can_hold_any_fluid(test_state)
        && can_pass_through_wall(
            region,
            direction,
            x,
            y,
            z,
            source_state,
            test_x,
            test_y,
            test_z,
            test_state,
        )
}

#[allow(clippy::too_many_arguments)]
fn can_pass_through<const N: usize>(
    region: &FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    source_state: u16,
    direction: Direction,
    test_x: i32,
    test_y: i32,
    test_z: i32,
    test_state: u16,
    test_fluid: FluidState,
    kind: FluidKind,
) -> bool {
    can_maybe_pass_through(
        region,
        x,
        y,
        z,
        source_state,
        direction,
        test_x,
        test_y,
        test_z,
        test_state,
        test_fluid,
        kind,
    ) && can_hold_specific_fluid(test_state, fluid_flowing(kind, 8))
}

struct SpreadContext {
    origin_x: i32,
    origin_z: i32,
    state_cache: BTreeMap<(i32, i32), u16>,
    hole_cache: BTreeMap<(i32, i32), bool>,
}

impl SpreadContext {
    fn new(origin_x: i32, origin_z: i32) -> Self {
        Self {
            origin_x,
            origin_z,
            state_cache: BTreeMap::new(),
            hole_cache: BTreeMap::new(),
        }
    }

    fn key(&self, x: i32, z: i32) -> (i32, i32) {
        (x - self.origin_x, z - self.origin_z)
    }

    fn get_state<const N: usize>(
        &mut self,
        region: &FeatureRegion<N>,
        x: i32,
        y: i32,
        z: i32,
    ) -> u16 {
        let key = self.key(x, z);
        if let Some(&s) = self.state_cache.get(&key) {
            s
        } else {
            let s = post_get(region, x, y, z);
            self.state_cache.insert(key, s);
            s
        }
    }

    fn is_hole<const N: usize>(
        &mut self,
        region: &FeatureRegion<N>,
        kind: FluidKind,
        x: i32,
        y: i32,
        z: i32,
    ) -> bool {
        let key = self.key(x, z);
        if let Some(&v) = self.hole_cache.get(&key) {
            return v;
        }
        let state = self.get_state(region, x, y, z);
        let below_state = post_get(region, x, y - 1, z);
        let v = is_water_hole(region, kind, x, y, z, state, below_state);
        self.hole_cache.insert(key, v);
        v
    }
}

#[allow(clippy::too_many_arguments)]
fn get_slope_distance<const N: usize>(
    region: &FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    pass: i32,
    from: Direction,
    state: u16,
    ctx: &mut SpreadContext,
) -> i32 {
    let mut lowest = 1000;
    let slope_find_distance = if kind == FluidKind::Water { 4 } else { 2 };
    for d in Direction::HORIZONTAL {
        if d != from {
            let tx = x + d.step_x();
            let tz = z + d.step_z();
            let test_state = ctx.get_state(region, tx, y, tz);
            let test_fluid = blocks::fluid_state(test_state);
            if can_pass_through(
                region, x, y, z, state, d, tx, y, tz, test_state, test_fluid, kind,
            ) {
                if ctx.is_hole(region, kind, tx, y, tz) {
                    return pass;
                }
                if pass < slope_find_distance {
                    let v = get_slope_distance(
                        region,
                        kind,
                        tx,
                        y,
                        tz,
                        pass + 1,
                        d.opposite(),
                        test_state,
                        ctx,
                    );
                    if v < lowest {
                        lowest = v;
                    }
                }
            }
        }
    }
    lowest
}

fn get_spread<const N: usize>(
    region: &FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    state: u16,
) -> Vec<(Direction, FluidState)> {
    let mut lowest = 1000;
    let mut result: Vec<(Direction, FluidState)> = Vec::new();
    let mut ctx: Option<SpreadContext> = None;
    for d in Direction::HORIZONTAL {
        let tx = x + d.step_x();
        let tz = z + d.step_z();
        let test_state = post_get(region, tx, y, tz);
        let test_fluid = blocks::fluid_state(test_state);
        if can_maybe_pass_through(
            region, x, y, z, state, d, tx, y, tz, test_state, test_fluid, kind,
        ) {
            let new_fluid = get_new_liquid(region, kind, tx, y, tz, test_state);
            if can_hold_specific_fluid(test_state, new_fluid) {
                let context = ctx.get_or_insert_with(|| SpreadContext::new(x, z));
                let distance = if context.is_hole(region, kind, tx, y, tz) {
                    0
                } else {
                    get_slope_distance(
                        region,
                        kind,
                        tx,
                        y,
                        tz,
                        1,
                        d.opposite(),
                        test_state,
                        context,
                    )
                };
                if distance < lowest {
                    result.clear();
                }
                if distance <= lowest {
                    if can_be_replaced_with(test_fluid, region, tx, y, tz, new_fluid, d) {
                        result.push((d, new_fluid));
                    }
                    lowest = distance;
                }
            }
        }
    }
    result.sort_by_key(|(d, _)| d.index());
    result
}

#[allow(clippy::too_many_arguments)]
fn spread_to<const N: usize>(
    region: &mut FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    state: u16,
    direction: Direction,
    target: FluidState,
) {
    if kind == FluidKind::Lava && direction == Direction::Down {
        let existing = post_get_fluid(region, x, y, z);
        if existing.is_water() {
            if is_liquid_block_state(state) {
                post_set(region, x, y, z, blocks::default_state("stone"));
            }
            return;
        }
    }
    if blocks::is_liquid_block_container(state) {
        if lbc_can_place_liquid(state, target) {
            let new_state = blocks::with_property(state, "waterlogged", "true");
            post_set(region, x, y, z, new_state);
        }
    } else {
        let legacy = legacy_block(kind, target);
        post_set(region, x, y, z, legacy);
    }
}

fn spread_to_sides<const N: usize>(
    region: &mut FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    fluid: FluidState,
    state: u16,
) {
    let drop = if kind == FluidKind::Water { 1 } else { 2 };
    let neighbor = if fluid.is_falling() {
        7
    } else {
        fluid.amount as i32 - drop
    };
    if neighbor > 0 {
        let spreads = get_spread(region, kind, x, y, z, state);
        for (direction, new_fluid) in spreads {
            let nx = x + direction.step_x();
            let nz = z + direction.step_z();
            let neighbor_state = post_get(region, nx, y, nz);
            spread_to(
                region,
                kind,
                nx,
                y,
                nz,
                neighbor_state,
                direction,
                new_fluid,
            );
        }
    }
}

fn spread<const N: usize>(
    region: &mut FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    state: u16,
    fluid: FluidState,
) {
    if fluid.is_empty() {
        return;
    }
    let bx = x;
    let by = y - 1;
    let bz = z;
    let below_state = post_get(region, bx, by, bz);
    let below_fluid = blocks::fluid_state(below_state);
    if can_maybe_pass_through(
        region,
        x,
        y,
        z,
        state,
        Direction::Down,
        bx,
        by,
        bz,
        below_state,
        below_fluid,
        kind,
    ) {
        let new_below = get_new_liquid(region, kind, bx, by, bz, below_state);
        if can_be_replaced_with(below_fluid, region, bx, by, bz, new_below, Direction::Down)
            && can_hold_specific_fluid(below_state, new_below)
        {
            spread_to(
                region,
                kind,
                bx,
                by,
                bz,
                below_state,
                Direction::Down,
                new_below,
            );
            if source_neighbor_count(region, kind, x, y, z) >= 3 {
                spread_to_sides(region, kind, x, y, z, fluid, state);
            }
            return;
        }
    }
    if fluid.source || !is_water_hole(region, kind, x, y, z, state, below_state) {
        spread_to_sides(region, kind, x, y, z, fluid, state);
    }
}

fn flowing_fluid_tick<const N: usize>(
    region: &mut FeatureRegion<N>,
    kind: FluidKind,
    x: i32,
    y: i32,
    z: i32,
    mut block_state: u16,
    mut fluid: FluidState,
) {
    if !fluid.source {
        let current_state = post_get(region, x, y, z);
        let new_fluid = get_new_liquid(region, kind, x, y, z, current_state);
        if new_fluid.is_empty() {
            fluid = new_fluid;
            block_state = AIR;
            post_set(region, x, y, z, block_state);
        } else if new_fluid != fluid {
            fluid = new_fluid;
            block_state = legacy_block(kind, fluid);
            post_set(region, x, y, z, block_state);
        }
    }
    spread(region, kind, x, y, z, block_state, fluid);
}

fn fluid_state_tick<const N: usize>(
    region: &mut FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    block_state: u16,
    fluid: FluidState,
) {
    match fluid.kind {
        FluidKind::Empty => {}
        FluidKind::Water => {
            flowing_fluid_tick(region, FluidKind::Water, x, y, z, block_state, fluid)
        }
        FluidKind::Lava => flowing_fluid_tick(region, FluidKind::Lava, x, y, z, block_state, fluid),
    }
}

fn should_bubble_column_occupy(state: u16) -> bool {
    let fluid = blocks::fluid_state(state);
    fluid.kind == FluidKind::Water && fluid.source
}

fn bubble_can_occupy(state: u16) -> bool {
    blocks::block_name(state) == "bubble_column"
        || (is_liquid_block_state(state) && should_bubble_column_occupy(state))
}

fn bubble_column_default(drag_down: bool) -> u16 {
    let s = blocks::default_state("bubble_column");
    blocks::with_property(s, "drag", if drag_down { "true" } else { "false" })
}

fn get_column_state(current: u16, below: u16) -> u16 {
    if blocks::block_name(current) == "bubble_column" {
        return current;
    }
    if blocks::is_in_tag(below, "enables_bubble_column_push_up") {
        return bubble_column_default(false);
    }
    if blocks::is_in_tag(below, "enables_bubble_column_drag_down") {
        return bubble_column_default(true);
    }
    if blocks::block_name(below) == "bubble_column" {
        return blocks::default_state("water");
    }
    current
}

fn update_bubble_column<const N: usize>(
    region: &mut FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    below_state: u16,
) {
    let current = post_get(region, x, y, z);
    if !bubble_can_occupy(current) {
        return;
    }
    let column_state = get_column_state(current, below_state);
    post_set(region, x, y, z, column_state);
    let mut cy = y + 1;
    loop {
        let state = post_get(region, x, cy, z);
        if !bubble_can_occupy(state) {
            break;
        }
        if !post_set(region, x, cy, z, column_state) {
            return;
        }
        cy += 1;
    }
}

fn liquid_block_tick<const N: usize>(
    region: &mut FeatureRegion<N>,
    state: u16,
    x: i32,
    y: i32,
    z: i32,
) {
    if should_bubble_column_occupy(state) {
        let below_state = post_get(region, x, y - 1, z);
        update_bubble_column(region, x, y, z, below_state);
    }
}

fn multiface_has_any_face(state: u16) -> bool {
    for d in Direction::VALUES {
        if blocks::property(state, multiface_face_prop(d)) == Some("true") {
            return true;
        }
    }
    false
}

fn multiface_face_prop(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn vine_face_prop(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn vine_has_faces(state: u16) -> bool {
    blocks::property(state, "up") == Some("true")
        || blocks::property(state, "north") == Some("true")
        || blocks::property(state, "east") == Some("true")
        || blocks::property(state, "south") == Some("true")
        || blocks::property(state, "west") == Some("true")
}

fn vine_can_support_at_face<const N: usize>(
    region: &FeatureRegion<N>,
    pos: crate::feature::region::Pos,
    dir: Direction,
) -> bool {
    if dir == Direction::Down {
        return false;
    }
    let n = pos.relative(dir);
    let ns = region.get_block(n.x, n.y, n.z);
    if blocks::can_attach_to(ns, dir.opposite()) {
        return true;
    }
    if !dir.axis_is_horizontal() {
        return false;
    }
    let above = pos.above();
    let astate = region.get_block(above.x, above.y, above.z);
    blocks::block_name(astate) == "vine"
        && blocks::property(astate, vine_face_prop(dir)) == Some("true")
}

fn vine_get_updated_state<const N: usize>(
    region: &FeatureRegion<N>,
    state_in: u16,
    pos: crate::feature::region::Pos,
) -> u16 {
    let mut state = state_in;
    if blocks::property(state, "up") == Some("true") {
        let above = pos.above();
        let astate = region.get_block(above.x, above.y, above.z);
        let up = blocks::can_attach_to(astate, Direction::Up);
        state = blocks::with_property(state, "up", if up { "true" } else { "false" });
    }
    let mut above_cache: Option<u16> = None;
    for d in Direction::HORIZONTAL {
        let prop = vine_face_prop(d);
        if blocks::property(state, prop) == Some("true") {
            let mut can = vine_can_support_at_face(region, pos, d);
            if !can {
                let above_state = *above_cache.get_or_insert_with(|| {
                    let above = pos.above();
                    region.get_block(above.x, above.y, above.z)
                });
                can = blocks::block_name(above_state) == "vine"
                    && blocks::property(above_state, prop) == Some("true");
            }
            state = blocks::with_property(state, prop, if can { "true" } else { "false" });
        }
    }
    state
}

fn pale_moss_side_prop(d: Direction) -> &'static str {
    match d {
        Direction::North => "north",
        Direction::East => "east",
        Direction::South => "south",
        Direction::West => "west",
        _ => "none",
    }
}

fn pale_moss_can_support<const N: usize>(
    region: &FeatureRegion<N>,
    pos: crate::feature::region::Pos,
    dir: Direction,
) -> bool {
    if dir == Direction::Up {
        return false;
    }
    let n = pos.relative(dir);
    let ns = region.get_block(n.x, n.y, n.z);
    blocks::can_attach_to(ns, dir.opposite())
}

fn pale_moss_has_faces(state: u16) -> bool {
    if blocks::property(state, "bottom") == Some("true") {
        return true;
    }
    for d in Direction::HORIZONTAL {
        if blocks::property(state, pale_moss_side_prop(d)) != Some("none") {
            return true;
        }
    }
    false
}

fn pale_moss_get_updated_state<const N: usize>(
    region: &FeatureRegion<N>,
    state_in: u16,
    pos: crate::feature::region::Pos,
    force_base: bool,
) -> u16 {
    let mut state = state_in;
    let base_prop = blocks::property(state, "bottom") == Some("true");
    let base = force_base || base_prop;
    let mut above_state: Option<u16> = None;
    let mut below_state: Option<u16> = None;
    for dir in Direction::HORIZONTAL {
        let prop = pale_moss_side_prop(dir);
        let mut side: &'static str = if pale_moss_can_support(region, pos, dir) {
            if base {
                "low"
            } else {
                blocks::property(state, prop).unwrap_or("none")
            }
        } else {
            "none"
        };
        if side == "low" {
            let above =
                *above_state.get_or_insert_with(|| region.get_block(pos.x, pos.y + 1, pos.z));
            if blocks::block_name(above) == "pale_moss_carpet"
                && blocks::property(above, prop) != Some("none")
                && blocks::property(above, "bottom") == Some("false")
            {
                side = "tall";
            }
            if !base_prop {
                let below =
                    *below_state.get_or_insert_with(|| region.get_block(pos.x, pos.y - 1, pos.z));
                if blocks::block_name(below) == "pale_moss_carpet"
                    && blocks::property(below, prop) == Some("none")
                {
                    side = "none";
                }
            }
        }
        state = blocks::with_property(state, prop, side);
    }
    state
}

fn horizontal_prop_name(d: Direction) -> &'static str {
    match d {
        Direction::North => "north",
        Direction::East => "east",
        Direction::South => "south",
        Direction::West => "west",
        _ => "north",
    }
}

fn is_exception_for_connection(state: u16) -> bool {
    let name = blocks::block_name(state);
    name == "barrier"
        || name == "carved_pumpkin"
        || name == "jack_o_lantern"
        || name == "melon"
        || name == "pumpkin"
        || name.ends_with("_leaves")
        || blocks::is_in_tag(state, "shulker_boxes")
}

fn is_iron_bars(state: u16) -> bool {
    blocks::is_iron_bars_block(state)
}

fn fence_gate_connects_to_direction(state: u16, dir: Direction) -> bool {
    let facing = blocks::property(state, "facing").unwrap_or("north");
    let fdir = Direction::from_name(facing);
    fdir.axis() == dir.clockwise().axis()
}

fn fence_connects_to(self_state: u16, neighbor_state: u16, dir_towards_self: Direction) -> bool {
    let same_fence = blocks::is_in_tag(self_state, "fences")
        && blocks::is_in_tag(neighbor_state, "fences")
        && (blocks::is_in_tag(self_state, "wooden_fences")
            == blocks::is_in_tag(neighbor_state, "wooden_fences"));
    let gate = blocks::block_name(neighbor_state).ends_with("_fence_gate")
        && fence_gate_connects_to_direction(neighbor_state, dir_towards_self);
    let sturdy = blocks::is_face_sturdy(neighbor_state, dir_towards_self);
    (sturdy && !is_exception_for_connection(neighbor_state)) || same_fence || gate
}

fn iron_bars_attaches_to(neighbor_state: u16, sturdy: bool) -> bool {
    (sturdy && !is_exception_for_connection(neighbor_state))
        || is_iron_bars(neighbor_state)
        || blocks::is_in_tag(neighbor_state, "walls")
}

fn is_stairs_block(state: u16) -> bool {
    blocks::block_name(state).ends_with("_stairs")
}

fn stairs_can_take_shape<const N: usize>(
    region: &FeatureRegion<N>,
    state: u16,
    x: i32,
    y: i32,
    z: i32,
    dir: Direction,
) -> bool {
    let nx = x + dir.step_x();
    let ny = y + dir.step_y();
    let nz = z + dir.step_z();
    let ns = region.get_block(nx, ny, nz);
    if !is_stairs_block(ns) {
        return true;
    }
    let nfacing = blocks::property(ns, "facing").unwrap_or("north");
    let nhalf = blocks::property(ns, "half").unwrap_or("bottom");
    let sfacing = blocks::property(state, "facing").unwrap_or("north");
    let shalf = blocks::property(state, "half").unwrap_or("bottom");
    let _ = (x, y, z);
    nfacing != sfacing || nhalf != shalf
}

fn stairs_get_shape<const N: usize>(
    region: &FeatureRegion<N>,
    state: u16,
    x: i32,
    y: i32,
    z: i32,
) -> &'static str {
    let facing = Direction::from_name(blocks::property(state, "facing").unwrap_or("north"));
    let half = blocks::property(state, "half").unwrap_or("bottom");
    let fx = x + facing.step_x();
    let fz = z + facing.step_z();
    let n1 = region.get_block(fx, y, fz);
    if is_stairs_block(n1) && blocks::property(n1, "half").unwrap_or("bottom") == half {
        let nf = Direction::from_name(blocks::property(n1, "facing").unwrap_or("north"));
        if nf.axis() != facing.axis()
            && stairs_can_take_shape(region, state, x, y, z, nf.opposite())
        {
            return if nf == facing.counter_clockwise() {
                "outer_left"
            } else {
                "outer_right"
            };
        }
    }
    let back = facing.opposite();
    let n2 = region.get_block(x + back.step_x(), y, z + back.step_z());
    if is_stairs_block(n2) && blocks::property(n2, "half").unwrap_or("bottom") == half {
        let nf = Direction::from_name(blocks::property(n2, "facing").unwrap_or("north"));
        if nf.axis() != facing.axis() && stairs_can_take_shape(region, state, x, y, z, nf) {
            return if nf == facing.counter_clockwise() {
                "inner_left"
            } else {
                "inner_right"
            };
        }
    }
    "straight"
}

fn wall_side_connected(state: u16, prop: &str) -> bool {
    blocks::property(state, prop) != Some("none")
}

fn wall_connects_to(
    self_state: u16,
    neighbor_state: u16,
    neighbor_sturdy: bool,
    dir_towards_self: Direction,
) -> bool {
    let _ = self_state;
    if blocks::is_in_tag(neighbor_state, "walls") {
        return true;
    }
    if neighbor_sturdy && !is_exception_for_connection(neighbor_state) {
        return true;
    }
    if is_iron_bars(neighbor_state) {
        return true;
    }
    blocks::block_name(neighbor_state).ends_with("_fence_gate")
        && fence_gate_connects_to_direction(neighbor_state, dir_towards_self)
}

fn wall_apply_update<const N: usize>(
    _region: &FeatureRegion<N>,
    state: u16,
    above_state: u16,
    north: bool,
    east: bool,
    south: bool,
    west: bool,
) -> u16 {
    let mask = |dir: Direction| blocks::wall_down_covers_side(above_state, dir);
    let mut updated = state;
    let set_side = |s: u16, dir: Direction, connected: bool| {
        let side = if !connected {
            "none"
        } else if mask(dir) {
            "tall"
        } else {
            "low"
        };
        blocks::with_property(s, horizontal_prop_name(dir), side)
    };
    updated = set_side(updated, Direction::North, north);
    updated = set_side(updated, Direction::East, east);
    updated = set_side(updated, Direction::South, south);
    updated = set_side(updated, Direction::West, west);
    let up = wall_should_raise_post(updated, above_state);
    blocks::with_property(updated, "up", if up { "true" } else { "false" })
}

fn wall_should_raise_post(state: u16, above_state: u16) -> bool {
    if blocks::is_in_tag(above_state, "walls")
        && blocks::property(above_state, "up") == Some("true")
    {
        return true;
    }
    let north = blocks::property(state, "north").unwrap_or("none");
    let south = blocks::property(state, "south").unwrap_or("none");
    let east = blocks::property(state, "east").unwrap_or("none");
    let west = blocks::property(state, "west").unwrap_or("none");
    let north_none = north == "none";
    let south_none = south == "none";
    let east_none = east == "none";
    let west_none = west == "none";
    let all_none = north_none && south_none && east_none && west_none;
    if all_none || (north_none != south_none) || (west_none != east_none) {
        return true;
    }
    let opposite_tall = (north == "tall" && south == "tall") || (east == "tall" && west == "tall");
    if opposite_tall {
        return false;
    }
    if blocks::is_in_tag(above_state, "wall_post_override") {
        return true;
    }
    blocks::wall_down_covers_post(above_state)
}

fn update_shape<const N: usize>(
    region: &FeatureRegion<N>,
    state: u16,
    x: i32,
    y: i32,
    z: i32,
    dir: Direction,
    neighbor_state: u16,
) -> u16 {
    let pos = crate::feature::region::Pos::new(x, y, z);
    let name = blocks::block_name(state);
    let nx = x + dir.step_x();
    let ny = y + dir.step_y();
    let nz = z + dir.step_z();
    if blocks::is_in_tag(state, "fences") && dir.axis_is_horizontal() {
        let connects = fence_connects_to(state, neighbor_state, dir.opposite());
        return blocks::with_property(
            state,
            horizontal_prop_name(dir),
            if connects { "true" } else { "false" },
        );
    }
    if blocks::is_iron_bars_block(state) && dir.axis_is_horizontal() {
        let sturdy = blocks::is_face_sturdy(neighbor_state, dir.opposite());
        let attaches = iron_bars_attaches_to(neighbor_state, sturdy);
        return blocks::with_property(
            state,
            horizontal_prop_name(dir),
            if attaches { "true" } else { "false" },
        );
    }
    if name.ends_with("_fence_gate") {
        let facing = Direction::from_name(blocks::property(state, "facing").unwrap_or("north"));
        if dir.axis() == facing.clockwise().axis() {
            let opposite = dir.opposite();
            let other = post_get(region, x + opposite.step_x(), y, z + opposite.step_z());
            let in_wall =
                blocks::is_in_tag(neighbor_state, "walls") || blocks::is_in_tag(other, "walls");
            return blocks::with_property(state, "in_wall", if in_wall { "true" } else { "false" });
        }
        return state;
    }
    if is_stairs_block(state) && dir.axis_is_horizontal() {
        let shape = stairs_get_shape(region, state, x, y, z);

        return blocks::with_property(state, "shape", shape);
    }
    if blocks::is_in_tag(state, "walls") {
        match dir {
            Direction::Down => return state,
            Direction::Up => {
                let north = wall_side_connected(state, "north");
                let east = wall_side_connected(state, "east");
                let south = wall_side_connected(state, "south");
                let west = wall_side_connected(state, "west");
                return wall_apply_update(region, state, neighbor_state, north, east, south, west);
            }
            _ => {
                let opposite = dir.opposite();
                let sturdy = blocks::is_face_sturdy(neighbor_state, opposite);
                let connects = wall_connects_to(state, neighbor_state, sturdy, opposite);
                let north = if dir == Direction::North {
                    connects
                } else {
                    wall_side_connected(state, "north")
                };
                let east = if dir == Direction::East {
                    connects
                } else {
                    wall_side_connected(state, "east")
                };
                let south = if dir == Direction::South {
                    connects
                } else {
                    wall_side_connected(state, "south")
                };
                let west = if dir == Direction::West {
                    connects
                } else {
                    wall_side_connected(state, "west")
                };
                let above_state = post_get(region, x, y + 1, z);
                let _ = (nx, ny, nz);
                return wall_apply_update(region, state, above_state, north, east, south, west);
            }
        }
    }
    if name == "glow_lichen" || name == "sculk_vein" {
        if !multiface_has_any_face(state) {
            return AIR;
        }
        if blocks::property(state, multiface_face_prop(dir)) == Some("true")
            && !blocks::can_attach_to(neighbor_state, dir.opposite())
        {
            let updated = blocks::with_property(state, multiface_face_prop(dir), "false");
            if !multiface_has_any_face(updated) {
                return AIR;
            }
            return updated;
        }
        return state;
    }
    if name == "vine" {
        if dir == Direction::Down {
            return state;
        }
        let updated = vine_get_updated_state(region, state, pos);
        if !vine_has_faces(updated) {
            return AIR;
        }
        return updated;
    }
    if name == "pale_moss_carpet" {
        if !region.can_survive(state, x, y, z) {
            return AIR;
        }
        let updated = pale_moss_get_updated_state(region, state, pos, false);
        if !pale_moss_has_faces(updated) {
            return AIR;
        }
        return updated;
    }
    if name == "pale_hanging_moss" {
        let below = pos.below();
        let bstate = region.get_block(below.x, below.y, below.z);
        let tip = blocks::block_name(bstate) != "pale_hanging_moss";
        return blocks::with_property(state, "tip", if tip { "true" } else { "false" });
    }
    if name == "mangrove_propagule" {
        if !region.can_survive(state, x, y, z) {
            return AIR;
        }
        return state;
    }
    if name == "cocoa" {
        let facing = blocks::property(state, "facing").unwrap_or("north");
        if dir == Direction::from_name(facing) {
            let support_dir = Direction::from_name(facing).opposite();
            let sp = pos.relative(support_dir);
            let support = region.get_block(sp.x, sp.y, sp.z);
            if !blocks::is_in_tag(support, "supports_cocoa")
                && blocks::block_name(support) != "jungle_log"
            {
                return AIR;
            }
        }
        return state;
    }
    // `DoublePlantBlock.updateShape` (used by tall grass/ferns/flowers,
    // tall seagrass, small dripleaf, ...) removes either half when the
    // opposite half changes to a different block.
    if matches!(
        name,
        "tall_grass"
            | "large_fern"
            | "sunflower"
            | "lilac"
            | "rose_bush"
            | "peony"
            | "tall_seagrass"
            | "small_dripleaf"
    ) && blocks::property(state, "half").is_some()
    {
        let half = blocks::property(state, "half").unwrap_or("lower");
        let is_lower = half == "lower";
        let dir_up = dir == Direction::Up;
        let same_block_other_half = blocks::block_name(neighbor_state) == name
            && blocks::property(neighbor_state, "half") != Some(half);
        let first_branch =
            dir.axis() != crate::math::Axis::Y || (is_lower != dir_up) || same_block_other_half;
        if !first_branch {
            return AIR;
        }
        if is_lower && dir == Direction::Down && !region.can_survive(state, x, y, z) {
            return AIR;
        }
        return if !region.can_survive(state, x, y, z) {
            AIR
        } else {
            state
        };
    }
    // Blocks whose vanilla `updateShape` only schedules a block tick (rather
    // than replacing themselves with air) remain in place during worldgen
    // post-processing.
    if name == "cactus" || name == "sugar_cane" {
        return state;
    }
    if name == "bamboo_sapling" {
        if !region.can_survive(state, x, y, z) {
            return AIR;
        }
        if dir == Direction::Up && blocks::block_name(neighbor_state) == "bamboo" {
            return blocks::default_state("bamboo");
        }
        return state;
    }
    if name == "bamboo" {
        if dir == Direction::Up && blocks::block_name(neighbor_state) == "bamboo" {
            let a = blocks::property(state, "age").unwrap_or("0");
            let na = blocks::property(neighbor_state, "age").unwrap_or("0");
            if na > a {
                return blocks::with_property(state, "age", if a == "0" { "1" } else { "0" });
            }
        }
        return state;
    }
    if name == "spore_blossom" || name == "hanging_roots" {
        if dir == Direction::Up && !region.can_survive(state, x, y, z) {
            return AIR;
        }
        return state;
    }
    // `VegetationBlock` (and several support-dependent blocks such as
    // sea pickle, snow layers, ...) drop themselves when their support
    // disappears. `can_survive` encodes those support rules.
    if !region.can_survive(state, x, y, z) {
        return AIR;
    }
    state
}

pub(crate) fn update_from_neighbour_shapes<const N: usize>(
    region: &FeatureRegion<N>,
    initial_state: u16,
    x: i32,
    y: i32,
    z: i32,
) -> u16 {
    let mut state = initial_state;
    for dir in [
        Direction::West,
        Direction::East,
        Direction::North,
        Direction::South,
        Direction::Down,
        Direction::Up,
    ] {
        let nx = x + dir.step_x();
        let ny = y + dir.step_y();
        let nz = z + dir.step_z();
        let neighbor_state = post_get(region, nx, ny, nz);
        state = update_shape(region, state, x, y, z, dir, neighbor_state);
    }
    state
}

fn cycle_axis(cycle: u8, axis: Axis) -> Axis {
    let idx = match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    };
    let new_idx = match cycle {
        0 => idx,
        1 => (idx + 1) % 3,
        _ => (idx + 2) % 3,
    };
    match new_idx {
        0 => Axis::X,
        1 => Axis::Y,
        _ => Axis::Z,
    }
}

fn cycle_inverse(cycle: u8) -> u8 {
    match cycle {
        0 => 0,
        1 => 2,
        _ => 1,
    }
}

fn cycle_val(cycle: u8, i: i32, j: i32, k: i32, axis: Axis) -> i32 {
    match cycle {
        0 => match axis {
            Axis::X => i,
            Axis::Y => j,
            Axis::Z => k,
        },
        1 => match axis {
            Axis::X => k,
            Axis::Y => i,
            Axis::Z => j,
        },
        _ => match axis {
            Axis::X => j,
            Axis::Y => k,
            Axis::Z => i,
        },
    }
}

fn dir_from_axis(axis: Axis, positive: bool) -> Direction {
    match (axis, positive) {
        (Axis::X, true) => Direction::East,
        (Axis::X, false) => Direction::West,
        (Axis::Y, true) => Direction::Up,
        (Axis::Y, false) => Direction::Down,
        (Axis::Z, true) => Direction::South,
        (Axis::Z, false) => Direction::North,
    }
}

/// `StructureTemplate.updateShapeAtEdge` with the `BitSetDiscreteVoxelShape`
/// face iteration order emitted by the tree feature.
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_tree_shape_at_edge<const N: usize>(
    region: &mut FeatureRegion<N>,
    shape: &[bool],
    min_x: i32,
    min_y: i32,
    min_z: i32,
    sx: usize,
    sy: usize,
    sz: usize,
) {
    let is_full = |x: i32, y: i32, z: i32| -> bool {
        if x < 0 || y < 0 || z < 0 {
            return false;
        }
        let (x, y, z) = (x as usize, y as usize, z as usize);
        if x >= sx || y >= sy || z >= sz {
            return false;
        }
        shape[x + sx * (y + sy * z)]
    };
    let size_axis = |axis: Axis| -> i32 {
        match axis {
            Axis::X => sx as i32,
            Axis::Y => sy as i32,
            Axis::Z => sz as i32,
        }
    };
    for cycle in 0u8..3u8 {
        let inv = cycle_inverse(cycle);
        let axis_z = cycle_axis(inv, Axis::Z);
        let size_x = size_axis(cycle_axis(inv, Axis::X));
        let size_y = size_axis(cycle_axis(inv, Axis::Y));
        let size_z = size_axis(axis_z);
        let dir_neg = dir_from_axis(axis_z, false);
        let dir_pos = dir_from_axis(axis_z, true);
        for i in 0..size_x {
            for j in 0..size_y {
                let mut last = false;
                for k in 0..=size_z {
                    let full = if k != size_z {
                        let x = cycle_val(inv, i, j, k, Axis::X);
                        let y = cycle_val(inv, i, j, k, Axis::Y);
                        let z = cycle_val(inv, i, j, k, Axis::Z);
                        is_full(x, y, z)
                    } else {
                        false
                    };
                    if !last && full {
                        let x = cycle_val(inv, i, j, k, Axis::X);
                        let y = cycle_val(inv, i, j, k, Axis::Y);
                        let z = cycle_val(inv, i, j, k, Axis::Z);
                        apply_tree_edge_face(region, min_x + x, min_y + y, min_z + z, dir_neg);
                    }
                    if last && !full {
                        let kk = k - 1;
                        let x = cycle_val(inv, i, j, kk, Axis::X);
                        let y = cycle_val(inv, i, j, kk, Axis::Y);
                        let z = cycle_val(inv, i, j, kk, Axis::Z);
                        apply_tree_edge_face(region, min_x + x, min_y + y, min_z + z, dir_pos);
                    }
                    last = full;
                }
            }
        }
    }
}

fn apply_tree_edge_face<const N: usize>(
    region: &mut FeatureRegion<N>,
    x: i32,
    y: i32,
    z: i32,
    dir: Direction,
) {
    let nx = x + dir.step_x();
    let ny = y + dir.step_y();
    let nz = z + dir.step_z();
    let state = region.get_block(x, y, z);
    let neighbor_state = region.get_block(nx, ny, nz);
    let new_state = update_shape(region, state, x, y, z, dir, neighbor_state);
    if state != new_state {
        region.set_block_with_flags(x, y, z, new_state, 2);
    }
    let new_neighbor_state = update_shape(
        region,
        neighbor_state,
        nx,
        ny,
        nz,
        dir.opposite(),
        new_state,
    );
    if neighbor_state != new_neighbor_state {
        region.set_block_with_flags(nx, ny, nz, new_neighbor_state, 2);
    }
}

/// Runs `LevelChunk.postProcessGeneration` for the chunk at `(cx, cz)`
/// using its collected marks inside `region`.
pub(crate) fn run_post_processing<const N: usize>(region: &mut FeatureRegion<N>, cx: i32, cz: i32) {
    let min_y = region.min_y;
    let sections = match region.chunks.get(&(cx, cz)) {
        Some(rc) => rc.post_processing.sections.clone(),
        None => return,
    };
    for (section_index, packed_list) in sections.iter().enumerate() {
        for &packed in packed_list {
            let lx = (packed & 15) as i32;
            let ly = ((packed >> 4) & 15) as i32;
            let lz = ((packed >> 8) & 15) as i32;
            let x = cx * 16 + lx;
            let y = min_y + section_index as i32 * 16 + ly;
            let z = cz * 16 + lz;
            let block_state = post_get(region, x, y, z);
            let fluid_state = blocks::fluid_state(block_state);
            if !fluid_state.is_empty() {
                fluid_state_tick(region, x, y, z, block_state, fluid_state);
            }
            if is_liquid_block_state(block_state) {
                liquid_block_tick(region, block_state, x, y, z);
            } else {
                let new_state = update_from_neighbour_shapes(region, block_state, x, y, z);
                if new_state != block_state {
                    post_set(region, x, y, z, new_state);
                }
            }
        }
    }
}
