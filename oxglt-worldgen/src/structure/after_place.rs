//! Structure `afterPlace` hooks.

use alloc::vec::Vec;

use super::piece::{positional_random_at_seed, PostProcessContext, StructurePiece};
use super::structures::StructureStart;
use crate::blocks;
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::RandomSource;

pub(crate) fn after_place<const N: usize>(
    start: &StructureStart,
    region: &mut FeatureRegion<N>,
    ctx: &PostProcessContext,
    _random: &mut dyn RandomSource,
    chunk_bb: &super::bbox::BBox,
) {
    // Desert pyramid suspicious sand placement.
    let mut sand_positions: Vec<Pos> = Vec::new();
    let mut collapsed_roofs: Vec<Pos> = Vec::new();
    for piece in &start.pieces {
        if let StructurePiece::DesertPyramid(p) = piece {
            let p = p.borrow();
            sand_positions.extend_from_slice(&p.potential_suspicious_sand_world_positions);
            collapsed_roofs.push(p.random_collapsed_roof_pos);
        }
    }
    if sand_positions.is_empty() && collapsed_roofs.is_empty() {
        after_place_mansion(start, region, chunk_bb);
        return;
    }
    for pos in collapsed_roofs {
        place_suspicious_sand(chunk_bb, region, pos);
    }
    sand_positions.sort_by_key(|p| (p.y, p.z, p.x));
    sand_positions.dedup();
    let center = start.piece_bounding_box().center();
    let mut positional = positional_random_at_seed(ctx.world_seed, center);
    shuffle_positions(&mut sand_positions, &mut positional);
    let mut to_place = (sand_positions.len() as i32).min(5 + positional.next_int_bound(3));
    for pos in sand_positions {
        if to_place > 0 {
            to_place -= 1;
            place_suspicious_sand(chunk_bb, region, pos);
        } else if chunk_bb.is_inside_pos(pos) {
            region.set_block_with_flags(pos.x, pos.y, pos.z, blocks::default_state("sand"), 2);
        }
    }
    after_place_mansion(start, region, chunk_bb);
}

fn after_place_mansion<const N: usize>(
    start: &StructureStart,
    region: &mut FeatureRegion<N>,
    chunk_bb: &super::bbox::BBox,
) {
    if !start
        .pieces
        .iter()
        .any(|p| matches!(p, StructurePiece::WoodlandMansion(_)))
    {
        return;
    }
    let bounding_box = start.piece_bounding_box();
    let y_start = bounding_box.min_y;
    let min_y = region.min_y;
    let cobble = blocks::default_state("cobblestone");
    for x in chunk_bb.min_x..=chunk_bb.max_x {
        for z in chunk_bb.min_z..=chunk_bb.max_z {
            let start_pos = Pos::new(x, y_start, z);
            if !blocks::is_air(region.get_block(x, y_start, z))
                && bounding_box.is_inside_pos(start_pos)
                && start
                    .pieces
                    .iter()
                    .any(|p| p.bbox().is_inside_pos(start_pos))
            {
                let mut y = y_start - 1;
                while y > min_y {
                    let state = region.get_block(x, y, z);
                    if !blocks::is_air(state) && !blocks::is_liquid(state) {
                        break;
                    }
                    region.set_block_with_flags(x, y, z, cobble, 2);
                    y -= 1;
                }
            }
        }
    }
}

fn place_suspicious_sand<const N: usize>(
    chunk_bb: &super::bbox::BBox,
    region: &mut FeatureRegion<N>,
    pos: Pos,
) {
    if chunk_bb.is_inside_pos(pos) {
        region.set_block_with_flags(
            pos.x,
            pos.y,
            pos.z,
            blocks::default_state("suspicious_sand"),
            2,
        );
    }
}

fn shuffle_positions(positions: &mut [Pos], random: &mut dyn RandomSource) {
    let mut i = positions.len();
    while i > 1 {
        let j = random.next_int_bound(i as i32) as usize;
        positions.swap(i - 1, j);
        i -= 1;
    }
}
