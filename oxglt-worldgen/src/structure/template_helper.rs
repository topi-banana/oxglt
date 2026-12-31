//! Shared `TemplateStructurePiece` post-processing behavior.

use alloc::vec::Vec;

use crate::blocks::{Mirror, Rotation};
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::RandomSource;

use super::bbox::BBox;
use super::registry::StructureRegistry;
use super::template::{
    place_in_world, LiquidSettings, StructureProcessor, TemplateInfo, TemplatePlaceSettings,
};

pub(crate) struct TemplatePieceParams {
    pub(crate) template_name: alloc::string::String,
    pub(crate) position: Pos,
    pub(crate) rotation: Rotation,
    pub(crate) mirror: Mirror,
    pub(crate) pivot: Pos,
    pub(crate) processors: Vec<StructureProcessor>,
    pub(crate) liquid_settings: LiquidSettings,
    pub(crate) known_shape: bool,
    pub(crate) bounding_box: BBox,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_template_piece<F, const N: usize>(
    params: &mut TemplatePieceParams,
    region: &mut FeatureRegion<N>,
    registry: &StructureRegistry,
    random: &mut dyn RandomSource,
    chunk_bb: &BBox,
    reference_pos: Pos,
    world_seed: i64,
    mut on_marker: F,
) -> bool
where
    F: FnMut(&mut FeatureRegion<N>, &str, Pos, &mut dyn RandomSource),
{
    let template = registry.templates.get_or_empty(&params.template_name);
    let mut settings = TemplatePlaceSettings::new(params.rotation);
    settings.mirror = params.mirror;
    settings.pivot = params.pivot;
    settings.processors = params.processors.clone();
    settings.liquid_settings = params.liquid_settings;
    settings.known_shape = params.known_shape;
    settings.bounding_box = Some(*chunk_bb);
    params.bounding_box = template.get_bounding_box(
        params.position,
        params.rotation,
        params.pivot,
        params.mirror,
    );
    let placed = place_in_world(
        &template,
        region,
        params.position,
        reference_pos,
        &settings,
        random,
        2,
        world_seed,
    );
    if !placed {
        return false;
    }
    let markers = template.filter_blocks(&settings, params.position, "structure_block");
    for m in markers {
        if m.info != 0 {
            if let Some(TemplateInfo::DataMarker { metadata }) =
                template.infos.get((m.info - 1) as usize)
            {
                on_marker(region, metadata, m.pos, random);
            }
        }
    }
    let jigsaws = template.filter_blocks(&settings, params.position, "jigsaw");
    for j in jigsaws {
        if j.info != 0 {
            if let Some(TemplateInfo::Jigsaw { final_state, .. }) =
                template.infos.get((j.info - 1) as usize)
            {
                region.set_block_with_flags(j.pos.x, j.pos.y, j.pos.z, *final_state, 3);
            }
        }
    }
    true
}
