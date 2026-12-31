//! Nether fossil structure pieces.

use alloc::string::{String, ToString};
use alloc::vec;

use crate::blocks::{self, Mirror, Rotation};
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;
use super::piece_base::PieceBase;
use super::registry::StructureRegistry;
use super::template::{
    block_ignore_structure_and_air, place_in_world, LiquidSettings, TemplatePlaceSettings,
};

pub struct NetherFossilPiece {
    base: PieceBase,
    template_name: String,
    template_position: Pos,
    rotation: Rotation,
}

impl NetherFossilPiece {
    pub(crate) fn new(
        registry: &StructureRegistry,
        template_location: &str,
        position: Pos,
        rotation: Rotation,
    ) -> Self {
        let name = template_location
            .strip_prefix("minecraft:")
            .unwrap_or(template_location)
            .to_string();
        let template = registry.templates.get_or_empty(&name);
        let bbox = template.get_bounding_box(position, rotation, Pos::new(0, 0, 0), Mirror::None);
        Self {
            base: PieceBase::new(bbox, Some(Direction::North)),
            template_name: name,
            template_position: position,
            rotation,
        }
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        registry: &StructureRegistry,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
        reference_pos: Pos,
        world_seed: i64,
    ) {
        let template = registry.templates.get_or_empty(&self.template_name);
        let fossil_bb = template.get_bounding_box(
            self.template_position,
            self.rotation,
            Pos::new(0, 0, 0),
            Mirror::None,
        );
        let mut local_bb = *chunk_bb;
        local_bb.encapsulate(&fossil_bb);
        let mut settings = TemplatePlaceSettings::new(self.rotation);
        settings.processors = vec![block_ignore_structure_and_air()];
        settings.bounding_box = Some(local_bb);
        settings.liquid_settings = LiquidSettings::ApplyWaterlogging;
        let _ = place_in_world(
            &template,
            region,
            self.template_position,
            reference_pos,
            &settings,
            random,
            2,
            world_seed,
        );
        // placeDriedGhast
        let center = fossil_bb.center();
        let mut legacy = crate::math::LegacyRandom::new(region.seed);
        let positional_factory = legacy.fork_positional();
        let mut positional_random = positional_factory.at(center.x, center.y, center.z);
        if positional_random.next_float() < 0.5f32 {
            let x = fossil_bb.min_x + positional_random.next_int_bound(fossil_bb.x_span());
            let y = fossil_bb.min_y;
            let z = fossil_bb.min_z + positional_random.next_int_bound(fossil_bb.z_span());
            let random_pos = Pos::new(x, y, z);
            let bs = region.get_block(x, y, z);
            if blocks::is_air(bs) && local_bb.is_inside_pos(random_pos) {
                let rotation = Rotation::VALUES[positional_random.next_int_bound(4) as usize];
                let state = blocks::rotate_state(blocks::default_state("dried_ghast"), rotation);
                region.set_block_with_flags(x, y, z, state, 2);
            }
        }
        self.base.bbox = fossil_bb;
    }

    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.base.move_by(dx, dy, dz);
        self.template_position = self.template_position.offset(dx, dy, dz);
    }

    pub(crate) fn bbox(&self) -> BBox {
        self.base.bbox
    }
}
