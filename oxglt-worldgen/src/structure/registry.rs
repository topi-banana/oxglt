//! Structure, structure set and template pool registry loaded from embedded JSON.

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::feature::placement::HeightProvider;
use crate::feature::region::HeightmapType;
use crate::json::Json;

use super::placement::{parse_biome_holder_set, StructurePlacement};
use super::pools::{PoolDef, PoolElement, PoolParseCache};
use super::template::{LiquidSettings, StructureProcessor, TemplateStore};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainAdjustment {
    None,
    Bury,
    BeardThin,
    BeardBox,
    Encapsulate,
}

impl TerrainAdjustment {
    fn from_name(s: &str) -> Self {
        match s {
            "bury" => TerrainAdjustment::Bury,
            "beard_thin" => TerrainAdjustment::BeardThin,
            "beard_box" => TerrainAdjustment::BeardBox,
            "encapsulate" => TerrainAdjustment::Encapsulate,
            _ => TerrainAdjustment::None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum JigsawHeight {
    Constant {
        kind: u8,
        value: i32,
    },
    Uniform {
        min: JigsawHeightAnchor,
        max: JigsawHeightAnchor,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum JigsawHeightAnchor {
    Absolute(i32),
    AboveBottom(i32),
    BelowTop(i32),
    RelativeToSeaLevel(i32),
}

impl JigsawHeightAnchor {
    fn parse(j: &Json) -> Self {
        if let Json::Object(map) = j {
            if let Some(v) = map.get("absolute").and_then(|v| v.as_i32()) {
                return JigsawHeightAnchor::Absolute(v);
            }
            if let Some(v) = map.get("above_bottom").and_then(|v| v.as_i32()) {
                return JigsawHeightAnchor::AboveBottom(v);
            }
            if let Some(v) = map.get("below_top").and_then(|v| v.as_i32()) {
                return JigsawHeightAnchor::BelowTop(v);
            }
            if let Some(v) = map.get("relative_to_sea_level").and_then(|v| v.as_i32()) {
                return JigsawHeightAnchor::RelativeToSeaLevel(v);
            }
        }
        JigsawHeightAnchor::Absolute(0)
    }

    fn resolve(&self, min_y: i32, height: i32, sea_level: i32) -> i32 {
        match *self {
            JigsawHeightAnchor::Absolute(v) => v,
            JigsawHeightAnchor::AboveBottom(v) => min_y + v,
            JigsawHeightAnchor::BelowTop(v) => (min_y + height - 1) - v,
            JigsawHeightAnchor::RelativeToSeaLevel(v) => sea_level + v,
        }
    }
}

impl JigsawHeight {
    fn parse(j: &Json) -> Self {
        if let Json::Object(map) = j {
            if let Some(ty) = map.get("type").and_then(|v| v.as_str()) {
                let ty = ty.strip_prefix("minecraft:").unwrap_or(ty);
                if ty == "uniform" {
                    return JigsawHeight::Uniform {
                        min: JigsawHeightAnchor::parse(map.get("min_inclusive").unwrap_or(j)),
                        max: JigsawHeightAnchor::parse(map.get("max_inclusive").unwrap_or(j)),
                    };
                }
            }
            // ConstantHeight is encoded directly as a vertical anchor.
            let anchor = JigsawHeightAnchor::parse(j);
            return match anchor {
                JigsawHeightAnchor::Absolute(v) => JigsawHeight::Constant { kind: 0, value: v },
                JigsawHeightAnchor::AboveBottom(v) => JigsawHeight::Constant { kind: 1, value: v },
                JigsawHeightAnchor::BelowTop(v) => JigsawHeight::Constant { kind: 2, value: v },
                JigsawHeightAnchor::RelativeToSeaLevel(v) => {
                    JigsawHeight::Constant { kind: 3, value: v }
                }
            };
        }
        JigsawHeight::Constant { kind: 0, value: 0 }
    }

    pub(crate) fn sample(
        &self,
        random: &mut dyn crate::math::RandomSource,
        min_y: i32,
        height: i32,
        sea_level: i32,
    ) -> i32 {
        match self {
            JigsawHeight::Constant { kind, value } => match kind {
                1 => min_y + *value,
                2 => (min_y + height - 1) - *value,
                3 => sea_level + *value,
                _ => *value,
            },
            JigsawHeight::Uniform { min, max } => {
                let min = min.resolve(min_y, height, sea_level);
                let max = max.resolve(min_y, height, sea_level);
                if min > max {
                    min
                } else {
                    random.next_int_bound(max - min + 1) + min
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum PoolAliasBinding {
    Direct {
        alias: String,
        target: String,
    },
    Random {
        alias: String,
        targets: Vec<(String, i32)>,
    },
    RandomGroup {
        groups: Vec<(Vec<PoolAliasBinding>, i32)>,
    },
}

impl PoolAliasBinding {
    fn parse(j: &Json) -> Self {
        let ty = j
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("minecraft:direct");
        let strip = |s: &str| s.strip_prefix("minecraft:").unwrap_or(s).to_string();
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "random" => {
                let alias = strip(j.get("alias").and_then(|v| v.as_str()).unwrap_or(""));
                let mut targets = Vec::new();
                if let Some(arr) = j.get("targets").and_then(|v| v.as_array()) {
                    for t in arr {
                        let data = t
                            .get("data")
                            .and_then(|v| v.as_str())
                            .or_else(|| t.as_str())
                            .unwrap_or("");
                        let weight = t.get("weight").and_then(|v| v.as_i32()).unwrap_or(1);
                        targets.push((strip(data), weight));
                    }
                }
                PoolAliasBinding::Random { alias, targets }
            }
            "random_group" => {
                let mut groups = Vec::new();
                if let Some(arr) = j.get("groups").and_then(|v| v.as_array()) {
                    for g in arr {
                        let weight = g.get("weight").and_then(|v| v.as_i32()).unwrap_or(1);
                        let mut bindings = Vec::new();
                        if let Some(data) = g.get("data").and_then(|v| v.as_array()) {
                            for b in data {
                                bindings.push(PoolAliasBinding::parse(b));
                            }
                        }
                        groups.push((bindings, weight));
                    }
                }
                PoolAliasBinding::RandomGroup { groups }
            }
            _ => PoolAliasBinding::Direct {
                alias: strip(j.get("alias").and_then(|v| v.as_str()).unwrap_or("")),
                target: strip(j.get("target").and_then(|v| v.as_str()).unwrap_or("")),
            },
        }
    }

    pub(crate) fn resolve(
        &self,
        random: &mut dyn crate::math::RandomSource,
        out: &mut BTreeMap<String, String>,
    ) {
        match self {
            PoolAliasBinding::Direct { alias, target } => {
                out.insert(alias.clone(), target.clone());
            }
            PoolAliasBinding::Random { alias, targets } => {
                if targets.is_empty() {
                    return;
                }
                let total: i32 = targets.iter().map(|(_, w)| *w).sum();
                let mut pick = random.next_int_bound(total);
                for (target, weight) in targets {
                    pick -= *weight;
                    if pick < 0 {
                        out.insert(alias.clone(), target.clone());
                        break;
                    }
                }
            }
            PoolAliasBinding::RandomGroup { groups } => {
                if groups.is_empty() {
                    return;
                }
                let total: i32 = groups.iter().map(|(_, w)| *w).sum();
                let mut pick = random.next_int_bound(total);
                for (bindings, weight) in groups {
                    pick -= *weight;
                    if pick < 0 {
                        for b in bindings {
                            b.resolve(random, out);
                        }
                        break;
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct JigsawConfig {
    pub(crate) start_pool: String,
    pub(crate) start_jigsaw_name: Option<String>,
    pub(crate) max_depth: i32,
    pub(crate) start_height: JigsawHeight,
    pub(crate) use_expansion_hack: bool,
    pub(crate) project_start_to_heightmap: Option<HeightmapType>,
    pub(crate) max_horizontal: i32,
    pub(crate) max_vertical: i32,
    pub(crate) pool_aliases: Vec<PoolAliasBinding>,
    pub(crate) dimension_padding_bottom: i32,
    pub(crate) dimension_padding_top: i32,
    pub(crate) liquid_settings: LiquidSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OceanRuinTemp {
    Warm,
    Cold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuinedPortalPlacement {
    OnLandSurface,
    PartlyBuried,
    Underground,
    InMountain,
    OnOceanFloor,
    InNether,
}

#[derive(Clone, Copy, Debug)]
pub struct RuinedPortalSetup {
    pub(crate) air_pocket_probability: f32,
    pub(crate) can_be_cold: bool,
    pub(crate) mossiness: f32,
    pub(crate) overgrown: bool,
    pub(crate) placement: RuinedPortalPlacement,
    pub(crate) replace_with_blackstone: bool,
    pub(crate) vines: bool,
    pub(crate) weight: f32,
}

#[derive(Clone, Debug)]
pub enum StructureKind {
    Jigsaw(JigsawConfig),
    BuriedTreasure,
    DesertPyramid,
    Igloo,
    JungleTemple,
    SwampHut,
    EndCity,
    Fortress,
    Mineshaft {
        mesa: bool,
    },
    Monument,
    NetherFossil {
        height: HeightProvider,
    },
    OceanRuin {
        temp: OceanRuinTemp,
        large_probability: f32,
        cluster_probability: f32,
    },
    RuinedPortal {
        setups: Vec<RuinedPortalSetup>,
    },
    Shipwreck {
        is_beached: bool,
    },
    Stronghold,
    WoodlandMansion,
}

#[derive(Clone, Debug)]
pub struct StructureDef {
    pub(crate) name: String,
    pub(crate) biomes: Vec<u16>,
    pub(crate) step: u8,
    pub(crate) terrain_adaptation: TerrainAdjustment,
    pub(crate) kind: StructureKind,
}

impl StructureDef {
    pub(crate) fn has_biome(&self, biome: u16) -> bool {
        self.biomes.contains(&biome)
    }
}

#[derive(Clone, Debug)]
pub struct StructureSetDef {
    name: String,
    pub(crate) structures: Vec<(String, i32)>,
    pub(crate) placement: StructurePlacement,
}

pub struct StructureRegistry {
    pub(crate) structures: Vec<Rc<StructureDef>>,
    pub(crate) structures_by_name: BTreeMap<String, Rc<StructureDef>>,
    pub(crate) sets: Vec<Rc<StructureSetDef>>,
    pub(crate) sets_by_name: BTreeMap<String, Rc<StructureSetDef>>,
    pub(crate) templates: TemplateStore,
    pools: RefCell<BTreeMap<String, Rc<PoolDef>>>,
    pool_parse_cache: RefCell<PoolParseCache>,
    pub(crate) empty_element: Rc<PoolElement>,
}

fn step_ordinal(name: &str) -> u8 {
    match name.strip_prefix("minecraft:").unwrap_or(name) {
        "raw_generation" => 0,
        "lakes" => 1,
        "local_modifications" => 2,
        "underground_structures" => 3,
        "surface_structures" => 4,
        "strongholds" => 5,
        "underground_ores" => 6,
        "underground_decoration" => 7,
        "fluid_springs" => 8,
        "vegetal_decoration" => 9,
        "top_layer_modification" => 10,
        _ => 4,
    }
}

fn strip_name(s: &str) -> String {
    s.strip_prefix("minecraft:").unwrap_or(s).to_string()
}

fn parse_structure(name: &str, src: &str) -> StructureDef {
    let j = Json::parse(src).expect("structure json");
    let biomes = j
        .get("biomes")
        .map(parse_biome_holder_set)
        .unwrap_or_default();
    let step = step_ordinal(
        j.get("step")
            .and_then(|v| v.as_str())
            .unwrap_or("surface_structures"),
    );
    let terrain_adaptation = TerrainAdjustment::from_name(
        j.get("terrain_adaptation")
            .and_then(|v| v.as_str())
            .unwrap_or("none"),
    );
    let ty = j.get("type").and_then(|v| v.as_str()).unwrap_or("noop");
    let kind = match ty.strip_prefix("minecraft:").unwrap_or(ty) {
        "jigsaw" => {
            let start_pool = strip_name(j.get("start_pool").and_then(|v| v.as_str()).unwrap_or(""));
            let start_jigsaw_name = j
                .get("start_jigsaw_name")
                .and_then(|v| v.as_str())
                .map(strip_name);
            let max_depth = j.get("size").and_then(|v| v.as_i32()).unwrap_or(0);
            let start_height = JigsawHeight::parse(j.get("start_height").unwrap_or(&Json::Null));
            let use_expansion_hack = j
                .get("use_expansion_hack")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let project_start_to_heightmap = j
                .get("project_start_to_heightmap")
                .and_then(|v| v.as_str())
                .map(HeightmapType::from_name);
            let (max_horizontal, max_vertical) = match j.get("max_distance_from_center") {
                Some(Json::Number(n)) => (*n as i32, *n as i32),
                Some(Json::Object(map)) => (
                    map.get("horizontal").and_then(|v| v.as_i32()).unwrap_or(80),
                    map.get("vertical").and_then(|v| v.as_i32()).unwrap_or(384),
                ),
                _ => (80, 80),
            };
            let mut pool_aliases = Vec::new();
            if let Some(arr) = j.get("pool_aliases").and_then(|v| v.as_array()) {
                for a in arr {
                    pool_aliases.push(PoolAliasBinding::parse(a));
                }
            }
            let (dimension_padding_bottom, dimension_padding_top) = match j.get("dimension_padding")
            {
                Some(Json::Number(n)) => {
                    let v = *n as i32;
                    (v, v)
                }
                Some(Json::Object(map)) => (
                    map.get("bottom").and_then(|v| v.as_i32()).unwrap_or(0),
                    map.get("top").and_then(|v| v.as_i32()).unwrap_or(0),
                ),
                _ => (0, 0),
            };
            let liquid_settings = match j.get("liquid_settings").and_then(|v| v.as_str()) {
                Some("ignore_waterlogging") => LiquidSettings::IgnoreWaterlogging,
                _ => LiquidSettings::ApplyWaterlogging,
            };
            StructureKind::Jigsaw(JigsawConfig {
                start_pool,
                start_jigsaw_name,
                max_depth,
                start_height,
                use_expansion_hack,
                project_start_to_heightmap,
                max_horizontal,
                max_vertical,
                pool_aliases,
                dimension_padding_bottom,
                dimension_padding_top,
                liquid_settings,
            })
        }
        "buried_treasure" => StructureKind::BuriedTreasure,
        "desert_pyramid" => StructureKind::DesertPyramid,
        "igloo" => StructureKind::Igloo,
        "jungle_temple" => StructureKind::JungleTemple,
        "swamp_hut" => StructureKind::SwampHut,
        "end_city" => StructureKind::EndCity,
        "fortress" => StructureKind::Fortress,
        "mineshaft" => StructureKind::Mineshaft {
            mesa: j.get("mineshaft_type").and_then(|v| v.as_str()) == Some("mesa"),
        },
        "ocean_monument" => StructureKind::Monument,
        "nether_fossil" => StructureKind::NetherFossil {
            height: j
                .get("height")
                .map(HeightProvider::parse)
                .unwrap_or(HeightProvider::Constant(
                    crate::feature::placement::VerticalAnchor::Absolute(64),
                )),
        },
        "ocean_ruin" => StructureKind::OceanRuin {
            temp: match j
                .get("biome_temp")
                .and_then(|v| v.as_str())
                .unwrap_or("cold")
            {
                "warm" => OceanRuinTemp::Warm,
                _ => OceanRuinTemp::Cold,
            },
            large_probability: j
                .get("large_probability")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32,
            cluster_probability: j
                .get("cluster_probability")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32,
        },
        "ruined_portal" => {
            let mut setups = Vec::new();
            if let Some(arr) = j.get("setups").and_then(|v| v.as_array()) {
                for s in arr {
                    let placement = match s
                        .get("placement")
                        .and_then(|v| v.as_str())
                        .unwrap_or("on_land_surface")
                    {
                        "partly_buried" => RuinedPortalPlacement::PartlyBuried,
                        "underground" => RuinedPortalPlacement::Underground,
                        "in_mountain" => RuinedPortalPlacement::InMountain,
                        "on_ocean_floor" => RuinedPortalPlacement::OnOceanFloor,
                        "in_nether" => RuinedPortalPlacement::InNether,
                        _ => RuinedPortalPlacement::OnLandSurface,
                    };
                    setups.push(RuinedPortalSetup {
                        air_pocket_probability: s
                            .get("air_pocket_probability")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0) as f32,
                        can_be_cold: s
                            .get("can_be_cold")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                        mossiness: s.get("mossiness").and_then(|v| v.as_f64()).unwrap_or(0.0)
                            as f32,
                        overgrown: s
                            .get("overgrown")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                        placement,
                        replace_with_blackstone: s
                            .get("replace_with_blackstone")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                        vines: s.get("vines").and_then(|v| v.as_bool()).unwrap_or(false),
                        weight: s.get("weight").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                    });
                }
            }
            StructureKind::RuinedPortal { setups }
        }
        "shipwreck" => StructureKind::Shipwreck {
            is_beached: j
                .get("is_beached")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        },
        "stronghold" => StructureKind::Stronghold,
        "woodland_mansion" => StructureKind::WoodlandMansion,
        _ => StructureKind::BuriedTreasure,
    };
    StructureDef {
        name: name.to_string(),
        biomes,
        step,
        terrain_adaptation,
        kind,
    }
}

#[allow(dead_code)]
impl StructureRegistry {
    pub(crate) fn load() -> Self {
        let mut structures = Vec::new();
        let mut structures_by_name = BTreeMap::new();
        for &(name, src) in crate::generated::structure_data::STRUCTURE_JSON {
            let def = Rc::new(parse_structure(name, src));
            structures_by_name.insert(name.to_string(), def.clone());
            structures.push(def);
        }
        structures.sort_by(|a, b| a.name.cmp(&b.name));
        let mut sets = Vec::new();
        let mut sets_by_name = BTreeMap::new();
        for &(name, src) in crate::generated::structure_data::STRUCTURE_SET_JSON {
            let j = Json::parse(src).expect("structure set json");
            let mut entries = Vec::new();
            if let Some(arr) = j.get("structures").and_then(|v| v.as_array()) {
                for e in arr {
                    let sname = e.get("structure").and_then(|v| v.as_str()).unwrap_or("");
                    let weight = e.get("weight").and_then(|v| v.as_i32()).unwrap_or(1);
                    entries.push((strip_name(sname), weight));
                }
            }
            let placement = StructurePlacement::parse(j.get("placement").expect("placement"));
            let def = Rc::new(StructureSetDef {
                name: name.to_string(),
                structures: entries,
                placement,
            });
            sets_by_name.insert(name.to_string(), def.clone());
            sets.push(def);
        }
        sets.sort_by(|a, b| a.name.cmp(&b.name));
        let empty_element = Rc::new(PoolElement::Empty {
            projection: super::pools::Projection::TerrainMatching,
        });
        Self {
            structures,
            structures_by_name,
            sets,
            sets_by_name,
            templates: TemplateStore::new(),
            pools: RefCell::new(BTreeMap::new()),
            pool_parse_cache: RefCell::new(PoolParseCache::new()),
            empty_element,
        }
    }

    pub(crate) fn get_pool(&self, name: &str) -> Rc<PoolDef> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if let Some(p) = self.pools.borrow().get(name) {
            return p.clone();
        }
        let src = crate::generated::structure_data::template_pool_json(name);
        let pool = if let Some(src) = src {
            let j = Json::parse(src).expect("template pool json");
            let fallback = strip_name(
                j.get("fallback")
                    .and_then(|v| v.as_str())
                    .unwrap_or("minecraft:empty"),
            );
            let mut elements = Vec::new();
            let mut cache = self.pool_parse_cache.borrow_mut();
            if let Some(arr) = j.get("elements").and_then(|v| v.as_array()) {
                for e in arr {
                    let el_json = e.get("element").unwrap_or(e);
                    let weight = e.get("weight").and_then(|v| v.as_i32()).unwrap_or(1);
                    let mut elem = PoolElement::parse(el_json, &mut cache);
                    // Apply projection from wrapper if element lacks one? element JSON always has its own for non-empty.
                    if let Some(inner) = Rc::get_mut(&mut elem) {
                        let _ = inner;
                    }
                    for _ in 0..weight.max(0) {
                        elements.push(elem.clone());
                    }
                }
            }
            Rc::new(PoolDef {
                name: name.to_string(),
                fallback,
                elements,
                max_size: RefCell::new(None),
            })
        } else {
            Rc::new(PoolDef {
                name: name.to_string(),
                fallback: "empty".to_string(),
                elements: Vec::new(),
                max_size: RefCell::new(None),
            })
        };
        self.pools
            .borrow_mut()
            .insert(name.to_string(), pool.clone());
        pool
    }

    pub(crate) fn processors_named(&self, name: &str) -> Vec<StructureProcessor> {
        StructureProcessor::parse_named(name)
    }
}
