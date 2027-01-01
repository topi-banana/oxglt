//! Structure pieces and their post-processing.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks::Rotation;
use crate::feature::config::FeatureRegistry;
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::RandomSource;

use super::bbox::BBox;
use super::end_city::EndCityPiece;
use super::mansion::MansionTemplatePiece;
use super::mineshaft::MineshaftPiece;
use super::nether_fortress::FortressPiece;
use super::nether_fossil::NetherFossilPiece;
use super::ocean_monument::OceanMonumentPiece;
use super::pools::{PoolElement, Projection};
use super::registry::StructureRegistry;
use super::simple_pieces::{
    BuriedTreasurePiece, IglooPiece, OceanRuinPiece, RuinedPortalPiece, ShipwreckPiece,
    SwampHutPiece,
};
use super::stronghold::StrongholdPiece;
use super::template::LiquidSettings;
use super::temple_pieces::{DesertPyramidPiece, JungleTemplePiece};
use crate::math::{LegacyRandom, PositionalRandom};

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct JigsawJunction {
    pub(crate) source_x: i32,
    pub(crate) source_ground_y: i32,
    pub(crate) source_z: i32,
    pub(crate) delta_y: i32,
    pub(crate) dest_projection: Projection,
}

#[derive(Clone)]
pub struct JigsawPiece {
    pub(crate) element: Rc<PoolElement>,
    pub(crate) position: Pos,
    pub(crate) ground_level_delta: i32,
    pub(crate) rotation: Rotation,
    pub(crate) bbox: BBox,
    pub(crate) junctions: Vec<JigsawJunction>,
    pub(crate) liquid_settings: LiquidSettings,
}

impl JigsawPiece {
    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.bbox = self.bbox.moved(dx, dy, dz);
        self.position = self.position.offset(dx, dy, dz);
    }
}

pub(crate) struct PostProcessContext<'a> {
    pub(crate) registry: &'a StructureRegistry,
    pub(crate) feature_registry: &'a FeatureRegistry,
    pub(crate) world_seed: i64,
}

pub(crate) fn post_process_piece<const N: usize>(
    piece: &StructurePiece,
    region: &mut FeatureRegion<N>,
    ctx: &PostProcessContext,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    chunk_pos: (i32, i32),
    reference_pos: Pos,
) {
    let _ = chunk_pos;
    match piece {
        StructurePiece::Jigsaw(jp) => {
            jp.element.place(
                &ctx.registry.templates,
                ctx.feature_registry,
                region,
                jp.position,
                reference_pos,
                jp.rotation,
                chunk_bb,
                random,
                jp.liquid_settings,
                false,
                ctx.world_seed,
            );
        }
        StructurePiece::BuriedTreasure(p) => {
            p.borrow_mut().post_process(region, random, chunk_bb);
        }
        StructurePiece::SwampHut(p) => {
            p.borrow_mut().post_process(region, random, chunk_bb);
        }
        StructurePiece::Igloo(p) => {
            p.borrow_mut().post_process(
                region,
                ctx.registry,
                random,
                chunk_bb,
                reference_pos,
                ctx.world_seed,
            );
        }
        StructurePiece::Shipwreck(p) => {
            p.borrow_mut().post_process(
                region,
                ctx.registry,
                random,
                chunk_bb,
                reference_pos,
                ctx.world_seed,
            );
        }
        StructurePiece::OceanRuin(p) => {
            p.borrow_mut().post_process(
                region,
                ctx.registry,
                random,
                chunk_bb,
                reference_pos,
                ctx.world_seed,
            );
        }
        StructurePiece::RuinedPortal(p) => {
            let mut lr = level_random_for_region(region);
            p.borrow_mut().post_process(
                region,
                ctx.registry,
                random,
                chunk_bb,
                reference_pos,
                ctx.world_seed,
                &mut lr,
            );
        }
        StructurePiece::DesertPyramid(p) => {
            p.borrow_mut().post_process(region, random, chunk_bb);
        }
        StructurePiece::JungleTemple(p) => {
            p.borrow_mut().post_process(region, random, chunk_bb);
        }
        StructurePiece::Mineshaft(p) => {
            super::mineshaft::post_process_piece(p, region, random, chunk_bb);
        }
        StructurePiece::Stronghold(p) => {
            super::stronghold::post_process_piece(p, region, random, chunk_bb);
        }
        StructurePiece::OceanMonument(p) => {
            super::ocean_monument::post_process_piece(p, region, random, chunk_bb);
        }
        StructurePiece::WoodlandMansion(p) => {
            p.borrow_mut().post_process(
                region,
                ctx.registry,
                random,
                chunk_bb,
                reference_pos,
                ctx.world_seed,
            );
        }
        StructurePiece::NetherFossil(p) => {
            p.borrow_mut().post_process(
                region,
                ctx.registry,
                random,
                chunk_bb,
                reference_pos,
                ctx.world_seed,
            );
        }
        StructurePiece::EndCity(p) => {
            p.borrow_mut().post_process(
                region,
                ctx.registry,
                random,
                chunk_bb,
                reference_pos,
                ctx.world_seed,
            );
        }
        StructurePiece::Fortress(p) => {
            p.borrow_mut().post_process(region, random, chunk_bb);
        }
    }
}

#[derive(Clone)]
pub enum StructurePiece {
    Jigsaw(JigsawPiece),
    BuriedTreasure(Rc<RefCell<BuriedTreasurePiece>>),
    SwampHut(Rc<RefCell<SwampHutPiece>>),
    Igloo(Rc<RefCell<IglooPiece>>),
    Shipwreck(Rc<RefCell<ShipwreckPiece>>),
    OceanRuin(Rc<RefCell<OceanRuinPiece>>),
    RuinedPortal(Rc<RefCell<RuinedPortalPiece>>),
    DesertPyramid(Rc<RefCell<DesertPyramidPiece>>),
    JungleTemple(Rc<RefCell<JungleTemplePiece>>),
    Mineshaft(Rc<RefCell<MineshaftPiece>>),
    Stronghold(Rc<RefCell<StrongholdPiece>>),
    OceanMonument(Rc<RefCell<OceanMonumentPiece>>),
    WoodlandMansion(Rc<RefCell<MansionTemplatePiece>>),
    NetherFossil(Rc<RefCell<NetherFossilPiece>>),
    EndCity(Rc<RefCell<EndCityPiece>>),
    Fortress(Rc<RefCell<FortressPiece>>),
}

impl StructurePiece {
    pub(crate) fn bbox(&self) -> BBox {
        match self {
            StructurePiece::Jigsaw(p) => p.bbox,
            StructurePiece::BuriedTreasure(p) => p.borrow().base.bbox,
            StructurePiece::SwampHut(p) => p.borrow().base.bbox,
            StructurePiece::Igloo(p) => p.borrow().base.bbox,
            StructurePiece::Shipwreck(p) => p.borrow().base.bbox,
            StructurePiece::OceanRuin(p) => p.borrow().base.bbox,
            StructurePiece::RuinedPortal(p) => p.borrow().base.bbox,
            StructurePiece::DesertPyramid(p) => p.borrow().base.bbox,
            StructurePiece::JungleTemple(p) => p.borrow().base.bbox,
            StructurePiece::Mineshaft(p) => p.borrow().bbox(),
            StructurePiece::Stronghold(p) => p.borrow().bbox(),
            StructurePiece::OceanMonument(p) => p.borrow().bbox(),
            StructurePiece::WoodlandMansion(p) => p.borrow().base.bbox,
            StructurePiece::NetherFossil(p) => p.borrow().bbox(),
            StructurePiece::EndCity(p) => p.borrow().bbox(),
            StructurePiece::Fortress(p) => p.borrow().bbox(),
        }
    }

    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        match self {
            StructurePiece::Jigsaw(p) => p.move_by(dx, dy, dz),
            StructurePiece::BuriedTreasure(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::SwampHut(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::Igloo(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::Shipwreck(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::OceanRuin(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::RuinedPortal(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::DesertPyramid(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::JungleTemple(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::Mineshaft(p) => p.borrow_mut().move_by(dx, dy, dz),
            StructurePiece::Stronghold(p) => p.borrow_mut().move_by(dx, dy, dz),
            StructurePiece::OceanMonument(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::WoodlandMansion(p) => p.borrow_mut().base.move_by(dx, dy, dz),
            StructurePiece::NetherFossil(p) => p.borrow_mut().move_by(dx, dy, dz),
            StructurePiece::EndCity(p) => p.borrow_mut().move_by(dx, dy, dz),
            StructurePiece::Fortress(p) => p.borrow_mut().move_by(dx, dy, dz),
        }
    }

    pub(crate) fn is_close_to_chunk(&self, cx: i32, cz: i32, distance: i32) -> bool {
        self.bbox().is_close_to_chunk(cx, cz, distance)
    }
}

fn level_random_for_region<const N: usize>(region: &FeatureRegion<N>) -> PositionalRandom {
    let factory = region
        .main_random_factory
        .from_hash_of("minecraft:worldgen_region_random")
        .fork_positional();
    factory.at(region.center_cx * 16, 0, region.center_cz * 16)
}

pub(crate) fn positional_random_at_seed(seed: i64, pos: Pos) -> PositionalRandom {
    let mut base = LegacyRandom::new(seed);
    let factory = base.fork_positional();
    factory.at(pos.x, pos.y, pos.z)
}
