//! Structure start generation and placement.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::feature::region::{FeatureRegion, Pos};
use crate::math::{LegacyRandom, RandomSource};

use super::bbox::BBox;
use super::jigsaw::{add_pieces, create_pool_alias_lookup};
use super::piece::{post_process_piece, PostProcessContext, StructurePiece};
use super::registry::{
    JigsawConfig, OceanRuinTemp, RuinedPortalPlacement, RuinedPortalSetup, StructureDef,
    StructureKind, StructureRegistry, StructureSetDef, TerrainAdjustment,
};
use super::simple_pieces::*;
use super::template::transform_pos;
use super::temple_pieces::{DesertPyramidPiece, JungleTemplePiece};
use super::world::{GenerationStub, StructureContext, StructureWorld};
use crate::blocks::{Mirror, Rotation};
use crate::feature::region::HeightmapType;

#[allow(dead_code)]
pub struct StructureStart {
    pub(crate) structure: Rc<StructureDef>,
    chunk_x: i32,
    chunk_z: i32,
    pub(crate) pieces: Vec<StructurePiece>,
    references: i32,
}

impl StructureStart {
    /// Resets one-time post-processing flags so a cached start can be
    /// replayed into a fresh chunk region (feature-phase simulation).
    pub(crate) fn reset_post_process_state(&self) {
        for piece in &self.pieces {
            match piece {
                StructurePiece::Stronghold(p) => p.borrow_mut().reset_post_process_state(),
                StructurePiece::Mineshaft(p) => p.borrow_mut().reset_post_process_state(),
                StructurePiece::DesertPyramid(p) => p.borrow_mut().reset_post_process_state(),
                StructurePiece::JungleTemple(p) => p.borrow_mut().reset_post_process_state(),
                _ => {}
            }
        }
    }

    pub(crate) fn piece_bounding_box(&self) -> BBox {
        let mut iter = self.pieces.iter();
        let first = iter.next().expect("start has pieces");
        let mut bb = first.bbox();
        for p in iter {
            bb.encapsulate(&p.bbox());
        }
        bb
    }

    pub(crate) fn bounding_box(&self) -> BBox {
        let bb = self.piece_bounding_box();
        if self.structure.terrain_adaptation != TerrainAdjustment::None {
            bb.inflated_by(12)
        } else {
            bb
        }
    }

    pub(crate) fn place_in_chunk<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        ctx: &PostProcessContext,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        if self.pieces.is_empty() {
            return;
        }
        let center_bb = self.pieces[0].bbox();
        let center = center_bb.center();
        let reference_pos = Pos::new(center.x, center_bb.min_y, center.z);
        for piece in &self.pieces {
            if piece.bbox().intersects(chunk_bb) {
                post_process_piece(
                    piece,
                    region,
                    ctx,
                    random,
                    chunk_bb,
                    (chunk_x, chunk_z),
                    reference_pos,
                );
            }
        }
        // afterPlace hooks are handled by the owning structure implementations.
        super::after_place::after_place(self, region, ctx, random, chunk_bb);
    }
}

fn find_generation_point(context: &mut StructureContext) -> Option<GenerationStub> {
    let kind = context.structure.kind.clone();
    match kind {
        StructureKind::Jigsaw(cfg) => find_jigsaw_generation_point(context, &cfg),
        StructureKind::BuriedTreasure => find_buried_treasure(context),
        StructureKind::SwampHut => find_swamp_hut(context),
        StructureKind::Igloo => find_igloo(context),
        StructureKind::Shipwreck { is_beached } => find_shipwreck(context, is_beached),
        StructureKind::OceanRuin {
            temp,
            large_probability,
            cluster_probability,
        } => find_ocean_ruin(context, temp, large_probability, cluster_probability),
        StructureKind::RuinedPortal { setups } => find_ruined_portal(context, &setups),
        StructureKind::DesertPyramid => find_desert_pyramid(context),
        StructureKind::JungleTemple => find_jungle_temple(context),
        StructureKind::Mineshaft { mesa } => super::mineshaft::find_mineshaft(context, mesa),
        StructureKind::Stronghold => super::stronghold::find_stronghold(context),
        StructureKind::Monument => super::ocean_monument::find_ocean_monument(context),
        StructureKind::WoodlandMansion => super::mansion::find_mansion(context),
        StructureKind::NetherFossil { height } => find_nether_fossil(context, height),
        StructureKind::EndCity => find_end_city(context),
        StructureKind::Fortress => super::nether_fortress::find_fortress(context),
    }
}

fn find_nether_fossil(
    context: &mut StructureContext,
    height: crate::feature::placement::HeightProvider,
) -> Option<GenerationStub> {
    let block_x = context.min_block_x() + context.random.next_int_bound(16);
    let block_z = context.min_block_z() + context.random.next_int_bound(16);
    let sea_level = context.sea_level();
    let min_y = context.min_y();
    let gen_depth = context.gen_depth();
    let mut y = height.sample(&mut context.random, min_y, gen_depth, sea_level);
    while y > sea_level {
        y -= 1;
        if context.base_column_is_empty(block_x, block_z, y + 1)
            && context.base_column_is_solid(block_x, block_z, y)
        {
            break;
        }
    }
    if y <= sea_level {
        return None;
    }
    let position = Pos::new(block_x, y, block_z);
    let rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
    const FOSSILS: [&str; 14] = [
        "nether_fossils/fossil_1",
        "nether_fossils/fossil_2",
        "nether_fossils/fossil_3",
        "nether_fossils/fossil_4",
        "nether_fossils/fossil_5",
        "nether_fossils/fossil_6",
        "nether_fossils/fossil_7",
        "nether_fossils/fossil_8",
        "nether_fossils/fossil_9",
        "nether_fossils/fossil_10",
        "nether_fossils/fossil_11",
        "nether_fossils/fossil_12",
        "nether_fossils/fossil_13",
        "nether_fossils/fossil_14",
    ];
    let template = FOSSILS[context.random.next_int_bound(FOSSILS.len() as i32) as usize];
    let piece = super::nether_fossil::NetherFossilPiece::new(
        context.registry,
        template,
        position,
        rotation,
    );
    Some(GenerationStub::new(
        position,
        alloc::vec![StructurePiece::NetherFossil(Rc::new(RefCell::new(piece)))],
    ))
}

fn find_end_city(context: &mut StructureContext) -> Option<GenerationStub> {
    super::end_city::find_end_city(context)
}

fn single_piece_lowest_y_check(context: &mut StructureContext, width: i32, depth: i32) -> bool {
    if !context.could_valid_biome_exist_on_top_of_chunk_center() {
        return false;
    }
    let min_x = context.min_block_x();
    let min_z = context.min_block_z();
    let lowest = get_lowest_y(context, min_x, min_z, width, depth);
    lowest >= context.sea_level()
}

fn find_desert_pyramid(context: &mut StructureContext) -> Option<GenerationStub> {
    if !single_piece_lowest_y_check(context, 21, 21) {
        return None;
    }
    on_top_of_chunk_center(context, HeightmapType::WorldSurfaceWg, |context| {
        let min_x = context.min_block_x();
        let min_z = context.min_block_z();
        let piece = DesertPyramidPiece::new(&mut context.random, min_x, min_z);
        alloc::vec![StructurePiece::DesertPyramid(Rc::new(RefCell::new(piece)))]
    })
}

fn find_jungle_temple(context: &mut StructureContext) -> Option<GenerationStub> {
    if !single_piece_lowest_y_check(context, 12, 15) {
        return None;
    }
    on_top_of_chunk_center(context, HeightmapType::WorldSurfaceWg, |context| {
        let min_x = context.min_block_x();
        let min_z = context.min_block_z();
        let piece = JungleTemplePiece::new(&mut context.random, min_x, min_z);
        alloc::vec![StructurePiece::JungleTemple(Rc::new(RefCell::new(piece)))]
    })
}

fn on_top_of_chunk_center(
    context: &mut StructureContext,
    hm: HeightmapType,
    mut build: impl FnMut(&mut StructureContext) -> Vec<StructurePiece>,
) -> Option<GenerationStub> {
    if !context.could_valid_biome_exist_on_top_of_chunk_center() {
        return None;
    }
    let bx = context.middle_block_x();
    let bz = context.middle_block_z();
    let by = context.first_occupied_height(bx, bz, hm);
    let pieces = build(context);
    Some(GenerationStub::new(Pos::new(bx, by, bz), pieces))
}

pub(super) fn get_lowest_y(
    context: &mut StructureContext,
    min_x: i32,
    min_z: i32,
    size_x: i32,
    size_z: i32,
) -> i32 {
    let h00 = context.first_occupied_height(min_x, min_z, HeightmapType::WorldSurfaceWg);
    let h01 = context.first_occupied_height(min_x, min_z + size_z, HeightmapType::WorldSurfaceWg);
    let h10 = context.first_occupied_height(min_x + size_x, min_z, HeightmapType::WorldSurfaceWg);
    let h11 = context.first_occupied_height(
        min_x + size_x,
        min_z + size_z,
        HeightmapType::WorldSurfaceWg,
    );
    h00.min(h01).min(h10.min(h11))
}

fn get_mean_first_occupied_height(
    context: &mut StructureContext,
    min_x: i32,
    min_z: i32,
    size_x: i32,
    size_z: i32,
) -> i32 {
    let h00 = context.first_occupied_height(min_x, min_z, HeightmapType::WorldSurfaceWg);
    let h01 = context.first_occupied_height(min_x, min_z + size_z, HeightmapType::WorldSurfaceWg);
    let h10 = context.first_occupied_height(min_x + size_x, min_z, HeightmapType::WorldSurfaceWg);
    let h11 = context.first_occupied_height(
        min_x + size_x,
        min_z + size_z,
        HeightmapType::WorldSurfaceWg,
    );
    (h00.wrapping_add(h01).wrapping_add(h10).wrapping_add(h11)) / 4
}

fn find_buried_treasure(context: &mut StructureContext) -> Option<GenerationStub> {
    on_top_of_chunk_center(context, HeightmapType::OceanFloorWg, |context| {
        let offset = Pos::new(context.chunk_x * 16 + 9, 90, context.chunk_z * 16 + 9);
        alloc::vec![StructurePiece::BuriedTreasure(Rc::new(RefCell::new(
            BuriedTreasurePiece::new(offset)
        )))]
    })
}

fn find_swamp_hut(context: &mut StructureContext) -> Option<GenerationStub> {
    let min_x = context.chunk_x * 16;
    let min_z = context.chunk_z * 16;
    on_top_of_chunk_center(context, HeightmapType::WorldSurfaceWg, |context| {
        let piece = SwampHutPiece::new(&mut context.random, min_x, min_z);
        alloc::vec![StructurePiece::SwampHut(Rc::new(RefCell::new(piece)))]
    })
}

fn find_igloo(context: &mut StructureContext) -> Option<GenerationStub> {
    let min_x = context.chunk_x * 16;
    let min_z = context.chunk_z * 16;
    on_top_of_chunk_center(context, HeightmapType::WorldSurfaceWg, |context| {
        let rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
        let position = Pos::new(min_x, 90, min_z);
        let mut pieces = Vec::new();
        if context.random.next_double() < 0.5 {
            let depth = context.random.next_int_bound(8) + 4;
            pieces.push(StructurePiece::Igloo(Rc::new(RefCell::new(
                IglooPiece::new_with_registry(
                    context.registry,
                    "igloo/bottom",
                    position,
                    rotation,
                    depth * 3,
                ),
            ))));
            for i in 0..(depth - 1) {
                pieces.push(StructurePiece::Igloo(Rc::new(RefCell::new(
                    IglooPiece::new_with_registry(
                        context.registry,
                        "igloo/middle",
                        position,
                        rotation,
                        i * 3,
                    ),
                ))));
            }
        }
        pieces.push(StructurePiece::Igloo(Rc::new(RefCell::new(
            IglooPiece::new_with_registry(context.registry, "igloo/top", position, rotation, 0),
        ))));
        pieces
    })
}

const SHIPWRECK_BEACHED: [&str; 11] = [
    "shipwreck/with_mast",
    "shipwreck/sideways_full",
    "shipwreck/sideways_fronthalf",
    "shipwreck/sideways_backhalf",
    "shipwreck/rightsideup_full",
    "shipwreck/rightsideup_fronthalf",
    "shipwreck/rightsideup_backhalf",
    "shipwreck/with_mast_degraded",
    "shipwreck/rightsideup_full_degraded",
    "shipwreck/rightsideup_fronthalf_degraded",
    "shipwreck/rightsideup_backhalf_degraded",
];

const SHIPWRECK_OCEAN: [&str; 20] = [
    "shipwreck/with_mast",
    "shipwreck/upsidedown_full",
    "shipwreck/upsidedown_fronthalf",
    "shipwreck/upsidedown_backhalf",
    "shipwreck/sideways_full",
    "shipwreck/sideways_fronthalf",
    "shipwreck/sideways_backhalf",
    "shipwreck/rightsideup_full",
    "shipwreck/rightsideup_fronthalf",
    "shipwreck/rightsideup_backhalf",
    "shipwreck/with_mast_degraded",
    "shipwreck/upsidedown_full_degraded",
    "shipwreck/upsidedown_fronthalf_degraded",
    "shipwreck/upsidedown_backhalf_degraded",
    "shipwreck/sideways_full_degraded",
    "shipwreck/sideways_fronthalf_degraded",
    "shipwreck/sideways_backhalf_degraded",
    "shipwreck/rightsideup_full_degraded",
    "shipwreck/rightsideup_fronthalf_degraded",
    "shipwreck/rightsideup_backhalf_degraded",
];

fn find_shipwreck(context: &mut StructureContext, is_beached: bool) -> Option<GenerationStub> {
    let hm = if is_beached {
        HeightmapType::WorldSurfaceWg
    } else {
        HeightmapType::OceanFloorWg
    };
    let min_x = context.chunk_x * 16;
    let min_z = context.chunk_z * 16;
    // Precompute possible too-big adjustment after building the piece.
    let mut build_pieces: Option<Vec<StructurePiece>> = None;
    let stub = on_top_of_chunk_center(context, hm, |context| {
        let rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
        let position = Pos::new(min_x, 90, min_z);
        let arr: &[&str] = if is_beached {
            &SHIPWRECK_BEACHED
        } else {
            &SHIPWRECK_OCEAN
        };
        let template = arr[context.random.next_int_bound(arr.len() as i32) as usize];
        let piece = ShipwreckPiece::new_with_registry(
            context.registry,
            template,
            position,
            rotation,
            is_beached,
        );
        let mut pieces = alloc::vec![StructurePiece::Shipwreck(Rc::new(RefCell::new(piece)))];
        build_pieces = Some(Vec::new());
        let _ = &mut pieces;
        pieces
    })?;
    // The start-generation height adjustment runs after the piece list is built.
    if let Some(StructurePiece::Shipwreck(p)) = stub.pieces.first() {
        let mut p = p.borrow_mut();
        if p.is_too_big(context.registry) {
            let bb = p.base.bbox;
            let height = if is_beached {
                let min_y = get_lowest_y(context, bb.min_x, bb.min_z, bb.x_span(), bb.z_span());
                p.calculate_beached_position(context.registry, min_y, &mut context.random)
            } else {
                get_mean_first_occupied_height(
                    context,
                    bb.min_x,
                    bb.min_z,
                    bb.x_span(),
                    bb.z_span(),
                )
            };
            p.adjust_position_height(height);
        }
    }
    let _ = build_pieces;
    Some(stub)
}

// ---------------------------------------------------------------------------
// Ocean ruins
// ---------------------------------------------------------------------------

const WARM_RUINS: [&str; 8] = [
    "underwater_ruin/warm_1",
    "underwater_ruin/warm_2",
    "underwater_ruin/warm_3",
    "underwater_ruin/warm_4",
    "underwater_ruin/warm_5",
    "underwater_ruin/warm_6",
    "underwater_ruin/warm_7",
    "underwater_ruin/warm_8",
];
const RUINS_BRICK: [&str; 8] = [
    "underwater_ruin/brick_1",
    "underwater_ruin/brick_2",
    "underwater_ruin/brick_3",
    "underwater_ruin/brick_4",
    "underwater_ruin/brick_5",
    "underwater_ruin/brick_6",
    "underwater_ruin/brick_7",
    "underwater_ruin/brick_8",
];
const RUINS_CRACKED: [&str; 8] = [
    "underwater_ruin/cracked_1",
    "underwater_ruin/cracked_2",
    "underwater_ruin/cracked_3",
    "underwater_ruin/cracked_4",
    "underwater_ruin/cracked_5",
    "underwater_ruin/cracked_6",
    "underwater_ruin/cracked_7",
    "underwater_ruin/cracked_8",
];
const RUINS_MOSSY: [&str; 8] = [
    "underwater_ruin/mossy_1",
    "underwater_ruin/mossy_2",
    "underwater_ruin/mossy_3",
    "underwater_ruin/mossy_4",
    "underwater_ruin/mossy_5",
    "underwater_ruin/mossy_6",
    "underwater_ruin/mossy_7",
    "underwater_ruin/mossy_8",
];
const BIG_RUINS_BRICK: [&str; 4] = [
    "underwater_ruin/big_brick_1",
    "underwater_ruin/big_brick_2",
    "underwater_ruin/big_brick_3",
    "underwater_ruin/big_brick_8",
];
const BIG_RUINS_CRACKED: [&str; 4] = [
    "underwater_ruin/big_cracked_1",
    "underwater_ruin/big_cracked_2",
    "underwater_ruin/big_cracked_3",
    "underwater_ruin/big_cracked_8",
];
const BIG_RUINS_MOSSY: [&str; 4] = [
    "underwater_ruin/big_mossy_1",
    "underwater_ruin/big_mossy_2",
    "underwater_ruin/big_mossy_3",
    "underwater_ruin/big_mossy_8",
];
const BIG_WARM_RUINS: [&str; 4] = [
    "underwater_ruin/big_warm_4",
    "underwater_ruin/big_warm_5",
    "underwater_ruin/big_warm_6",
    "underwater_ruin/big_warm_7",
];

fn find_ocean_ruin(
    context: &mut StructureContext,
    temp: OceanRuinTemp,
    large_probability: f32,
    cluster_probability: f32,
) -> Option<GenerationStub> {
    let min_x = context.chunk_x * 16;
    let min_z = context.chunk_z * 16;
    on_top_of_chunk_center(context, HeightmapType::OceanFloorWg, |context| {
        let position = Pos::new(min_x, 90, min_z);
        let rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
        let mut pieces = Vec::new();
        let is_large = context.random.next_float() <= large_probability;
        let base_integrity = if is_large { 0.9 } else { 0.8 };
        ocean_add_piece(
            context,
            &mut pieces,
            position,
            rotation,
            temp,
            is_large,
            base_integrity,
        );
        if is_large && context.random.next_float() <= cluster_probability {
            ocean_add_cluster(context, &mut pieces, rotation, position, temp);
        }
        pieces
    })
}

fn ocean_add_piece(
    context: &mut StructureContext,
    pieces: &mut Vec<StructurePiece>,
    position: Pos,
    rotation: Rotation,
    temp: OceanRuinTemp,
    is_large: bool,
    base_integrity: f32,
) {
    match temp {
        OceanRuinTemp::Warm => {
            let arr: &[&str] = if is_large {
                &BIG_WARM_RUINS
            } else {
                &WARM_RUINS
            };
            let loc = arr[context.random.next_int_bound(arr.len() as i32) as usize];
            let piece = OceanRuinPiece::new_with_registry(
                context.registry,
                loc,
                position,
                rotation,
                base_integrity,
                temp,
                is_large,
            );
            pieces.push(StructurePiece::OceanRuin(Rc::new(RefCell::new(piece))));
        }
        OceanRuinTemp::Cold => {
            let (bricks, cracked, mossy): (&[&str], &[&str], &[&str]) = if is_large {
                (&BIG_RUINS_BRICK, &BIG_RUINS_CRACKED, &BIG_RUINS_MOSSY)
            } else {
                (&RUINS_BRICK, &RUINS_CRACKED, &RUINS_MOSSY)
            };
            let idx = context.random.next_int_bound(bricks.len() as i32) as usize;
            for (loc, integrity) in [
                (bricks[idx], base_integrity),
                (cracked[idx], 0.7),
                (mossy[idx], 0.5),
            ] {
                let piece = OceanRuinPiece::new_with_registry(
                    context.registry,
                    loc,
                    position,
                    rotation,
                    integrity,
                    temp,
                    is_large,
                );
                pieces.push(StructurePiece::OceanRuin(Rc::new(RefCell::new(piece))));
            }
        }
    }
}

fn mth_next_int_inclusive(random: &mut crate::math::WorldgenRandom, min: i32, max: i32) -> i32 {
    random.next_int_bound(max - min + 1) + min
}

fn ocean_add_cluster(
    context: &mut StructureContext,
    pieces: &mut Vec<StructurePiece>,
    rotation: Rotation,
    p: Pos,
    temp: OceanRuinTemp,
) {
    let parent_pos = Pos::new(p.x, 90, p.z);
    let parent_corner_rel = transform_pos(
        Pos::new(15, 0, 15),
        Mirror::None,
        rotation,
        Pos::new(0, 0, 0),
    );
    let parent_corner = parent_pos.offset(
        parent_corner_rel.x,
        parent_corner_rel.y,
        parent_corner_rel.z,
    );
    let parent_bb = BBox::from_corners(parent_pos, parent_corner);
    let parent_bottom_left = Pos::new(
        parent_pos.x.min(parent_corner.x),
        parent_pos.y,
        parent_pos.z.min(parent_corner.z),
    );
    let mut positions = ocean_all_positions(context, parent_bottom_left);
    let ruins = mth_next_int_inclusive(&mut context.random, 4, 8);
    for _ in 0..ruins {
        if !positions.is_empty() {
            let idx = context.random.next_int_bound(positions.len() as i32) as usize;
            let pos = positions.remove(idx);
            let next_rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
            let nc_rel = transform_pos(
                Pos::new(5, 0, 6),
                Mirror::None,
                next_rotation,
                Pos::new(0, 0, 0),
            );
            let next_corner = pos.offset(nc_rel.x, nc_rel.y, nc_rel.z);
            let next_bb = BBox::from_corners(pos, next_corner);
            if !next_bb.intersects(&parent_bb) {
                ocean_add_piece(context, pieces, pos, next_rotation, temp, false, 0.8);
            }
        }
    }
}

fn ocean_all_positions(context: &mut StructureContext, origin: Pos) -> Vec<Pos> {
    let r = &mut context.random;
    let mut out = Vec::new();
    let a = mth_next_int_inclusive(r, 1, 8);
    let b = mth_next_int_inclusive(r, 1, 7);
    out.push(origin.offset(-16 + a, 0, 16 + b));
    let a = mth_next_int_inclusive(r, 1, 8);
    let b = mth_next_int_inclusive(r, 1, 7);
    out.push(origin.offset(-16 + a, 0, b));
    let a = mth_next_int_inclusive(r, 1, 8);
    let b = mth_next_int_inclusive(r, 4, 8);
    out.push(origin.offset(-16 + a, 0, -16 + b));
    let a = mth_next_int_inclusive(r, 1, 7);
    let b = mth_next_int_inclusive(r, 1, 7);
    out.push(origin.offset(a, 0, 16 + b));
    let a = mth_next_int_inclusive(r, 1, 7);
    let b = mth_next_int_inclusive(r, 4, 6);
    out.push(origin.offset(a, 0, -16 + b));
    let a = mth_next_int_inclusive(r, 1, 7);
    let b = mth_next_int_inclusive(r, 3, 8);
    out.push(origin.offset(16 + a, 0, 16 + b));
    let a = mth_next_int_inclusive(r, 1, 7);
    let b = mth_next_int_inclusive(r, 1, 7);
    out.push(origin.offset(16 + a, 0, b));
    let a = mth_next_int_inclusive(r, 1, 7);
    let b = mth_next_int_inclusive(r, 4, 8);
    out.push(origin.offset(16 + a, 0, -16 + b));
    out
}

// ---------------------------------------------------------------------------
// Ruined portal
// ---------------------------------------------------------------------------

const RUINED_PORTAL_PORTALS: [&str; 10] = [
    "ruined_portal/portal_1",
    "ruined_portal/portal_2",
    "ruined_portal/portal_3",
    "ruined_portal/portal_4",
    "ruined_portal/portal_5",
    "ruined_portal/portal_6",
    "ruined_portal/portal_7",
    "ruined_portal/portal_8",
    "ruined_portal/portal_9",
    "ruined_portal/portal_10",
];
const RUINED_PORTAL_GIANT: [&str; 3] = [
    "ruined_portal/giant_portal_1",
    "ruined_portal/giant_portal_2",
    "ruined_portal/giant_portal_3",
];

fn ruined_sample_air_pocket(random: &mut crate::math::WorldgenRandom, limit: f32) -> bool {
    if limit == 0.0 {
        false
    } else if limit == 1.0 {
        true
    } else {
        random.next_float() < limit
    }
}

fn ruined_portal_heightmap(placement: RuinedPortalPlacement) -> HeightmapType {
    if placement == RuinedPortalPlacement::OnOceanFloor {
        HeightmapType::OceanFloorWg
    } else {
        HeightmapType::WorldSurfaceWg
    }
}

fn find_ruined_portal(
    context: &mut StructureContext,
    setups: &[RuinedPortalSetup],
) -> Option<GenerationStub> {
    let setup = if setups.len() > 1 {
        let total: f32 = setups.iter().map(|s| s.weight).sum();
        let mut pick = context.random.next_float();
        let mut chosen = None;
        for s in setups {
            pick -= s.weight / total;
            if pick < 0.0 {
                chosen = Some(*s);
                break;
            }
        }
        chosen?
    } else {
        *setups.first()?
    };
    let air_pocket = ruined_sample_air_pocket(&mut context.random, setup.air_pocket_probability);
    let template_loc: &str = if context.random.next_float() < 0.05 {
        RUINED_PORTAL_GIANT[context.random.next_int_bound(3) as usize]
    } else {
        RUINED_PORTAL_PORTALS[context.random.next_int_bound(10) as usize]
    };
    let template = context.registry.templates.get_or_empty(template_loc);
    let rotation = Rotation::VALUES[context.random.next_int_bound(4) as usize];
    let mirror = if context.random.next_float() < 0.5 {
        Mirror::None
    } else {
        Mirror::FrontBack
    };
    let pivot = Pos::new(template.size[0] / 2, 0, template.size[2] / 2);
    let base_position = Pos::new(context.chunk_x * 16, 0, context.chunk_z * 16);
    let bbox = template.get_bounding_box(base_position, rotation, pivot, mirror);
    let center = bbox.center();
    let hm = ruined_portal_heightmap(setup.placement);
    let surface_y = context.first_free_height(center.x, center.z, hm) - 1;
    let y_span = bbox.y_span();
    let projected_y = find_suitable_portal_y(
        context,
        setup.placement,
        air_pocket,
        surface_y,
        y_span,
        &bbox,
    );
    let origin = Pos::new(base_position.x, projected_y, base_position.z);
    let biome = context.noise_biome(origin.x >> 2, origin.y >> 2, origin.z >> 2);
    let cold =
        setup.can_be_cold && context.cold_enough_to_snow(biome, origin.x, origin.y, origin.z);
    let props = RuinedPortalPieceData {
        cold,
        mossiness: setup.mossiness,
        air_pocket,
        overgrown: setup.overgrown,
        vines: setup.vines,
        replace_with_blackstone: setup.replace_with_blackstone,
    };
    let piece = RuinedPortalPiece::new_with_registry(
        context.registry,
        template_loc,
        origin,
        rotation,
        mirror,
        pivot,
        setup.placement,
        props,
    );
    Some(GenerationStub::new(
        origin,
        alloc::vec![StructurePiece::RuinedPortal(Rc::new(RefCell::new(piece)))],
    ))
}

fn get_random_within_interval(
    random: &mut crate::math::WorldgenRandom,
    min_preferred: i32,
    max: i32,
) -> i32 {
    if min_preferred < max {
        mth_next_int_inclusive(random, min_preferred, max)
    } else {
        max
    }
}

fn find_suitable_portal_y(
    context: &mut StructureContext,
    placement: RuinedPortalPlacement,
    air_pocket: bool,
    surface_y_at_center: i32,
    y_span: i32,
    bbox: &BBox,
) -> i32 {
    let min_y = context.min_y() + 15;
    let new_y = match placement {
        RuinedPortalPlacement::InNether => {
            if air_pocket {
                mth_next_int_inclusive(&mut context.random, 32, 100)
            } else if context.random.next_float() < 0.5 {
                mth_next_int_inclusive(&mut context.random, 27, 29)
            } else {
                mth_next_int_inclusive(&mut context.random, 29, 100)
            }
        }
        RuinedPortalPlacement::InMountain => {
            let max_y = surface_y_at_center - y_span;
            get_random_within_interval(&mut context.random, 70, max_y)
        }
        RuinedPortalPlacement::Underground => {
            let max_y = surface_y_at_center - y_span;
            get_random_within_interval(&mut context.random, min_y, max_y)
        }
        RuinedPortalPlacement::PartlyBuried => {
            surface_y_at_center - y_span + mth_next_int_inclusive(&mut context.random, 2, 8)
        }
        _ => surface_y_at_center,
    };
    let corners = [
        (bbox.min_x, bbox.min_z),
        (bbox.max_x, bbox.min_z),
        (bbox.min_x, bbox.max_z),
        (bbox.max_x, bbox.max_z),
    ];
    let columns: Vec<Vec<u8>> = corners
        .iter()
        .map(|&(x, z)| context.base_column_flags(x, z))
        .collect();
    let on_ocean_floor = placement == RuinedPortalPlacement::OnOceanFloor;
    let world_min_y = context.min_y();
    let mut projected_y = new_y;
    while projected_y > min_y {
        let mut corners_on_solid = 0;
        for col in &columns {
            let idx = projected_y - world_min_y;
            let flag = if idx >= 0 && (idx as usize) < col.len() {
                col[idx as usize]
            } else {
                0
            };
            let matches = if on_ocean_floor { flag == 1 } else { flag != 0 };
            if matches {
                corners_on_solid += 1;
                if corners_on_solid == 3 {
                    return projected_y;
                }
            }
        }
        projected_y -= 1;
    }
    projected_y
}

fn find_jigsaw_generation_point(
    context: &mut StructureContext,
    cfg: &JigsawConfig,
) -> Option<GenerationStub> {
    let min_y = context.min_y();
    let sea_level = context.sea_level();
    let gen_depth = context.gen_depth();
    let height = cfg
        .start_height
        .sample(&mut context.random, min_y, gen_depth, sea_level);
    let start_pos = Pos::new(context.chunk_x * 16, height, context.chunk_z * 16);
    let aliases = create_pool_alias_lookup(&cfg.pool_aliases, start_pos, context.seed);
    add_pieces(
        context,
        &cfg.start_pool,
        cfg.start_jigsaw_name.as_deref(),
        cfg.max_depth,
        start_pos,
        cfg.use_expansion_hack,
        cfg.project_start_to_heightmap,
        cfg.max_horizontal,
        cfg.max_vertical,
        &aliases,
        (cfg.dimension_padding_bottom, cfg.dimension_padding_top),
        cfg.liquid_settings,
    )
}

fn generate_structure_start(
    registry: &StructureRegistry,
    structure: Rc<StructureDef>,
    world: &mut dyn StructureWorld,
    seed: i64,
    chunk_x: i32,
    chunk_z: i32,
) -> Option<StructureStart> {
    let mut context =
        StructureContext::new(world, registry, structure.clone(), seed, chunk_x, chunk_z);
    let stub = find_generation_point(&mut context)?;
    if !context.is_valid_biome_at(stub.position) {
        return None;
    }
    if stub.pieces.is_empty() {
        return None;
    }
    Some(StructureStart {
        structure,
        chunk_x,
        chunk_z,
        pieces: stub.pieces,
        references: 0,
    })
}

pub(crate) fn try_generate_set_start(
    registry: &StructureRegistry,
    set: &StructureSetDef,
    world: &mut dyn StructureWorld,
    seed: i64,
    chunk_x: i32,
    chunk_z: i32,
) -> Option<StructureStart> {
    if set.structures.is_empty() {
        return None;
    }
    if set.structures.len() == 1 {
        let (name, _) = &set.structures[0];
        let structure = registry.structures_by_name.get(name)?.clone();
        return generate_structure_start(registry, structure, world, seed, chunk_x, chunk_z);
    }
    let mut options: Vec<(String, i32)> = set.structures.clone();
    let mut random = LegacyRandom::new(0);
    random.set_large_feature_seed(seed, chunk_x, chunk_z);
    let mut total: i32 = options.iter().map(|(_, w)| *w).sum();
    while !options.is_empty() {
        let mut choice = random.next_int_bound(total);
        let mut index = 0usize;
        for (_, w) in &options {
            choice -= *w;
            if choice < 0 {
                break;
            }
            index += 1;
        }
        let (name, weight) = options[index].clone();
        if let Some(structure) = registry.structures_by_name.get(&name) {
            if let Some(start) =
                generate_structure_start(registry, structure.clone(), world, seed, chunk_x, chunk_z)
            {
                return Some(start);
            }
        }
        options.remove(index);
        total -= weight;
    }
    None
}
