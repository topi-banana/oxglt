//! Template pools and pool elements.

use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::blocks::{Mirror, Rotation};
use crate::feature::config::FeatureRegistry;
use crate::feature::features::place_placed_feature;
use crate::feature::placement::{json_opt_str, json_str};
use crate::feature::region::{FeatureRegion, Pos};
use crate::json::Json;
use crate::math::RandomSource;

use super::bbox::BBox;
use super::template::{
    block_ignore_structure, block_ignore_structure_and_air, place_in_world, LiquidSettings,
    StructureProcessor, TemplateDef, TemplatePlaceSettings, TemplateStore,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Rigid,
    TerrainMatching,
}

impl Projection {
    fn from_name(name: &str) -> Self {
        match name.strip_prefix("minecraft:").unwrap_or(name) {
            "terrain_matching" => Projection::TerrainMatching,
            _ => Projection::Rigid,
        }
    }
    fn from_json(j: &Json) -> Self {
        match j {
            Json::Str(s) => Self::from_name(s),
            _ => Projection::Rigid,
        }
    }
}

#[derive(Clone)]
pub enum PoolElement {
    Single {
        location: String,
        processors: Rc<Vec<StructureProcessor>>,
        projection: Projection,
        liquid_override: Option<LiquidSettings>,
        legacy: bool,
    },
    List {
        elements: Vec<Rc<PoolElement>>,
        projection: Projection,
    },
    Feature {
        placed_feature: usize,
        projection: Projection,
    },
    Empty {
        projection: Projection,
    },
}

pub struct PoolParseCache {
    processors: alloc::collections::BTreeMap<String, Rc<Vec<StructureProcessor>>>,
}

impl PoolParseCache {
    pub(crate) fn new() -> Self {
        Self {
            processors: alloc::collections::BTreeMap::new(),
        }
    }

    fn processors_from_holder(&mut self, j: &Json) -> Rc<Vec<StructureProcessor>> {
        match j {
            Json::Str(s) => {
                let key = s.strip_prefix("minecraft:").unwrap_or(s).to_string();
                if let Some(p) = self.processors.get(&key) {
                    return p.clone();
                }
                let vec = StructureProcessor::parse_named(&key);
                let rc = Rc::new(vec);
                self.processors.insert(key, rc.clone());
                rc
            }
            Json::Object(_) => Rc::new(StructureProcessor::parse_list(j)),
            _ => Rc::new(Vec::new()),
        }
    }
}

impl Default for PoolParseCache {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
impl PoolElement {
    pub(crate) fn projection(&self) -> Projection {
        match self {
            PoolElement::Single { projection, .. }
            | PoolElement::List { projection, .. }
            | PoolElement::Feature { projection, .. }
            | PoolElement::Empty { projection } => *projection,
        }
    }

    fn set_projection(&mut self, projection: Projection) {
        match self {
            PoolElement::Single { projection: p, .. }
            | PoolElement::List { projection: p, .. }
            | PoolElement::Feature { projection: p, .. }
            | PoolElement::Empty { projection: p } => *p = projection,
        }
        if let PoolElement::List { elements, .. } = self {
            for e in elements.iter_mut() {
                if let Some(e) = Rc::get_mut(e) {
                    e.set_projection(projection);
                }
            }
        }
    }

    pub(crate) fn parse(j: &Json, cache: &mut PoolParseCache) -> Rc<PoolElement> {
        let el = j.get("element").unwrap_or(j);
        let ty = json_opt_str(el, "element_type")
            .or_else(|| json_opt_str(el, "type"))
            .unwrap_or("empty_pool_element");
        let projection = el
            .get("projection")
            .map(Projection::from_json)
            .unwrap_or(Projection::Rigid);
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "single_pool_element" | "legacy_single_pool_element" => {
                let mut location = json_str(el, "location").to_string();
                if let Some(rest) = location.strip_prefix("minecraft:") {
                    location = rest.to_string();
                }
                let processors = el
                    .get("processors")
                    .map(|p| cache.processors_from_holder(p))
                    .unwrap_or_else(|| Rc::new(Vec::new()));
                let liquid_override = el
                    .get("override_liquid_settings")
                    .and_then(|v| v.as_str())
                    .map(|s| {
                        if s == "ignore_waterlogging" {
                            LiquidSettings::IgnoreWaterlogging
                        } else {
                            LiquidSettings::ApplyWaterlogging
                        }
                    });
                Rc::new(PoolElement::Single {
                    location,
                    processors,
                    projection,
                    liquid_override,
                    legacy: ty.ends_with("legacy_single_pool_element"),
                })
            }
            "feature_pool_element" => {
                let feature = json_str(el, "feature");
                let name = feature.strip_prefix("minecraft:").unwrap_or(feature);
                let idx = crate::generated::feature_data::placed_name_index(name)
                    .unwrap_or_else(|| panic!("unknown placed feature {name}"));
                Rc::new(PoolElement::Feature {
                    placed_feature: idx,
                    projection,
                })
            }
            "list_pool_element" => {
                let mut elements = Vec::new();
                if let Some(arr) = el.get("elements").and_then(|v| v.as_array()) {
                    for e in arr {
                        elements.push(Self::parse(e, cache));
                    }
                }
                // ListPoolElement constructor overwrites children projections with its own.
                for e in &mut elements {
                    if let Some(inner) = Rc::get_mut(e) {
                        inner.set_projection(projection);
                    }
                }
                Rc::new(PoolElement::List {
                    elements,
                    projection,
                })
            }
            _ => Rc::new(PoolElement::Empty { projection }),
        }
    }

    pub(crate) fn get_bounding_box(
        &self,
        templates: &TemplateStore,
        position: Pos,
        rotation: Rotation,
    ) -> Option<BBox> {
        match self {
            PoolElement::Single { location, .. } => {
                let t = templates.get_or_empty(location);
                Some(t.get_bounding_box(position, rotation, Pos::new(0, 0, 0), Mirror::None))
            }
            PoolElement::List { elements, .. } => {
                let mut result: Option<BBox> = None;
                for e in elements {
                    if matches!(e.as_ref(), PoolElement::Empty { .. }) {
                        continue;
                    }
                    if let Some(bb) = e.get_bounding_box(templates, position, rotation) {
                        result = Some(match result {
                            None => bb,
                            Some(mut r) => {
                                r.encapsulate(&bb);
                                r
                            }
                        });
                    }
                }
                result
            }
            PoolElement::Feature { .. } => Some(BBox::new(
                position.x, position.y, position.z, position.x, position.y, position.z,
            )),
            PoolElement::Empty { .. } => None,
        }
    }

    pub(crate) fn get_size(&self, templates: &TemplateStore, rotation: Rotation) -> [i32; 3] {
        match self {
            PoolElement::Single { location, .. } => {
                templates.get_or_empty(location).size_rotated(rotation)
            }
            PoolElement::List { elements, .. } => {
                let mut size = [0, 0, 0];
                for e in elements {
                    let s = e.get_size(templates, rotation);
                    size[0] = size[0].max(s[0]);
                    size[1] = size[1].max(s[1]);
                    size[2] = size[2].max(s[2]);
                }
                size
            }
            _ => [0, 0, 0],
        }
    }

    pub(crate) fn get_shuffled_jigsaw_blocks(
        &self,
        templates: &TemplateStore,
        position: Pos,
        rotation: Rotation,
        random: &mut dyn RandomSource,
    ) -> Vec<super::template::JigsawBlockInfo> {
        match self {
            PoolElement::Single { location, .. } => {
                let t = templates.get_or_empty(location);
                let mut jigs = t.jigsaws(position, rotation);
                crate::feature::tree::shuffle(&mut jigs, random);
                jigs.sort_by_key(|jig| core::cmp::Reverse(jig.selection_priority));
                jigs
            }
            PoolElement::List { elements, .. } => {
                if let Some(first) = elements.first() {
                    first.get_shuffled_jigsaw_blocks(templates, position, rotation, random)
                } else {
                    Vec::new()
                }
            }
            PoolElement::Feature { .. } => {
                let mut state = crate::blocks::default_state("jigsaw");
                state = crate::blocks::with_property(state, "orientation", "down_south");
                vec![super::template::JigsawBlockInfo {
                    pos: position,
                    state,
                    joint: super::template::JointType::Rollable,
                    name: None,
                    pool: "minecraft:empty".to_string(),
                    target: "minecraft:empty".to_string(),
                    placement_priority: 0,
                    selection_priority: 0,
                }]
            }
            PoolElement::Empty { .. } => Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn place<const N: usize>(
        &self,
        templates: &TemplateStore,
        feature_registry: &FeatureRegistry,
        region: &mut FeatureRegion<N>,
        position: Pos,
        reference_pos: Pos,
        rotation: Rotation,
        chunk_bb: &BBox,
        random: &mut dyn RandomSource,
        liquid_settings: LiquidSettings,
        keep_jigsaws: bool,
        world_seed: i64,
    ) -> bool {
        match self {
            PoolElement::Single {
                location,
                processors,
                projection,
                liquid_override,
                legacy,
            } => {
                let template: Rc<TemplateDef> = templates.get_or_empty(location);
                let mut settings = TemplatePlaceSettings::new(rotation);
                settings.bounding_box = Some(*chunk_bb);
                settings.known_shape = true;
                settings.liquid_settings = liquid_override.unwrap_or(liquid_settings);
                if !*legacy {
                    settings.processors.push(block_ignore_structure());
                }
                if !keep_jigsaws {
                    settings
                        .processors
                        .push(StructureProcessor::JigsawReplacement);
                }
                settings.processors.extend(processors.iter().cloned());
                if *projection == Projection::TerrainMatching {
                    settings.processors.push(StructureProcessor::Gravity {
                        heightmap: crate::feature::region::HeightmapType::WorldSurfaceWg,
                        offset: -1,
                    });
                }
                if *legacy {
                    settings.processors.push(block_ignore_structure_and_air());
                }
                place_in_world(
                    &template,
                    region,
                    position,
                    reference_pos,
                    &settings,
                    random,
                    18,
                    world_seed,
                )
            }
            PoolElement::List { elements, .. } => {
                for e in elements {
                    if !e.place(
                        templates,
                        feature_registry,
                        region,
                        position,
                        reference_pos,
                        rotation,
                        chunk_bb,
                        random,
                        liquid_settings,
                        keep_jigsaws,
                        world_seed,
                    ) {
                        return false;
                    }
                }
                true
            }
            PoolElement::Feature { placed_feature, .. } => {
                let pf = &feature_registry.placed[*placed_feature];
                place_placed_feature(
                    pf,
                    feature_registry,
                    region,
                    random,
                    position,
                    None,
                    &feature_registry.info_noise,
                )
            }
            PoolElement::Empty { .. } => true,
        }
    }
}

pub struct PoolDef {
    pub(crate) name: String,
    pub(crate) fallback: String,
    pub(crate) elements: Vec<Rc<PoolElement>>,
    pub(crate) max_size: RefCell<Option<i32>>,
}

#[allow(dead_code)]
impl PoolDef {
    pub(crate) fn size(&self) -> usize {
        self.elements.len()
    }

    pub(crate) fn get_random_template<'a>(
        &'a self,
        random: &mut dyn RandomSource,
        empty: &'a Rc<PoolElement>,
    ) -> &'a Rc<PoolElement> {
        if self.elements.is_empty() {
            empty
        } else {
            &self.elements[random.next_int_bound(self.elements.len() as i32) as usize]
        }
    }

    pub(crate) fn get_shuffled_templates(
        &self,
        random: &mut dyn RandomSource,
    ) -> Vec<Rc<PoolElement>> {
        let mut v = self.elements.clone();
        crate::feature::tree::shuffle(&mut v, random);
        v
    }

    pub(crate) fn get_max_size(&self, templates: &TemplateStore) -> i32 {
        if let Some(v) = *self.max_size.borrow() {
            return v;
        }
        let mut max = 0;
        for e in &self.elements {
            if matches!(e.as_ref(), PoolElement::Empty { .. }) {
                continue;
            }
            if let Some(bb) = e.get_bounding_box(templates, Pos::new(0, 0, 0), Rotation::None) {
                max = max.max(bb.y_span());
            }
        }
        *self.max_size.borrow_mut() = Some(max);
        max
    }
}

impl Clone for PoolDef {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            fallback: self.fallback.clone(),
            elements: self.elements.clone(),
            max_size: RefCell::new(*self.max_size.borrow()),
        }
    }
}
