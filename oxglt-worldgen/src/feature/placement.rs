//! Placement modifiers, int/height providers, block predicates and rule tests.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::blocks;
use crate::json::Json;
use crate::math::{clamp_i32, Direction, RandomSource};

pub(crate) use super::region::{FeatureRegion, HeightmapType, Pos};

#[allow(dead_code)]
pub(crate) fn json_obj(j: &Json) -> &alloc::collections::BTreeMap<String, Json> {
    j.as_object().expect("JSON object")
}

pub(crate) fn json_str<'a>(j: &'a Json, key: &str) -> &'a str {
    j.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("missing string {key}"))
}

pub(crate) fn json_opt_str<'a>(j: &'a Json, key: &str) -> Option<&'a str> {
    j.get(key).and_then(|v| v.as_str())
}

pub(crate) fn json_i32(j: &Json, key: &str) -> i32 {
    j.get(key)
        .and_then(|v| v.as_i32())
        .unwrap_or_else(|| panic!("missing int {key}"))
}

pub(crate) fn json_opt_i32(j: &Json, key: &str) -> Option<i32> {
    j.get(key).and_then(|v| v.as_i32())
}

fn json_f64(j: &Json, key: &str) -> f64 {
    j.get(key)
        .and_then(|v| v.as_f64())
        .unwrap_or_else(|| panic!("missing float {key}"))
}

pub(crate) fn json_f32(j: &Json, key: &str) -> f32 {
    json_f64(j, key) as f32
}

pub(crate) fn json_opt_f32(j: &Json, key: &str, default: f32) -> f32 {
    j.get(key)
        .and_then(|v| v.as_f64())
        .map(|x| x as f32)
        .unwrap_or(default)
}

fn json_opt_f64(j: &Json, key: &str, default: f64) -> f64 {
    j.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
}

#[allow(dead_code)]
pub(crate) fn json_bool(j: &Json, key: &str) -> bool {
    j.get(key)
        .and_then(|v| v.as_bool())
        .unwrap_or_else(|| panic!("missing bool {key}"))
}

pub(crate) fn json_opt_bool(j: &Json, key: &str, default: bool) -> bool {
    j.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn json_name(j: &Json, key: &str) -> String {
    let s = json_str(j, key);
    String::from(s.strip_prefix("minecraft:").unwrap_or(s))
}

fn json_name_list(j: &Json, key: &str) -> Vec<String> {
    match j.get(key) {
        Some(Json::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str())
            .map(|s| String::from(s.strip_prefix("minecraft:").unwrap_or(s)))
            .collect(),
        Some(Json::Str(s)) => alloc::vec![String::from(s.strip_prefix("minecraft:").unwrap_or(s))],
        _ => Vec::new(),
    }
}

pub(crate) fn json_offset(j: &Json) -> [i32; 3] {
    match j {
        Json::Array(a) if a.len() >= 3 => [
            a[0].as_i32().unwrap_or(0),
            a[1].as_i32().unwrap_or(0),
            a[2].as_i32().unwrap_or(0),
        ],
        _ => [0, 0, 0],
    }
}

fn json_opt_offset(j: &Json, key: &str) -> [i32; 3] {
    j.get(key).map(json_offset).unwrap_or([0, 0, 0])
}

// ---------------------------------------------------------------------------
// Int / float / height providers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum FloatProvider {
    Constant(f32),
    Uniform {
        min: f32,
        max: f32,
    },
    ClampedNormal {
        mean: f32,
        deviation: f32,
        min: f32,
        max: f32,
    },
}

impl FloatProvider {
    pub(crate) fn parse(j: &Json) -> Self {
        let opt = |key: &str| j.get(key).and_then(|v| v.as_f64()).map(|x| x as f32);
        match j {
            Json::Number(n) => FloatProvider::Constant(*n as f32),
            Json::Object(_) => {
                let ty = json_opt_str(j, "type").unwrap_or("uniform");
                match ty.strip_prefix("minecraft:").unwrap_or(ty) {
                    "constant" => FloatProvider::Constant(opt("value").unwrap_or(0.0)),
                    "uniform" => FloatProvider::Uniform {
                        min: opt("min_inclusive").or_else(|| opt("min")).unwrap_or(0.0),
                        max: opt("max_exclusive").or_else(|| opt("max")).unwrap_or(0.0),
                    },
                    "clamped_normal" => FloatProvider::ClampedNormal {
                        mean: json_f32(j, "mean"),
                        deviation: json_f32(j, "deviation"),
                        min: opt("min_inclusive")
                            .or_else(|| opt("min"))
                            .unwrap_or(f32::MIN),
                        max: opt("max_inclusive")
                            .or_else(|| opt("max"))
                            .unwrap_or(f32::MAX),
                    },
                    _ => FloatProvider::Constant(0.0),
                }
            }
            _ => FloatProvider::Constant(0.0),
        }
    }

    pub(crate) fn sample(&self, random: &mut dyn RandomSource) -> f32 {
        match self {
            FloatProvider::Constant(v) => *v,
            FloatProvider::Uniform { min, max } => {
                if *min >= *max {
                    *min
                } else {
                    random.next_float() * (*max - *min) + *min
                }
            }
            FloatProvider::ClampedNormal {
                mean,
                deviation,
                min,
                max,
            } => {
                let n = *mean + (random.next_gaussian() as f32) * *deviation;
                if n < *min {
                    *min
                } else if n > *max {
                    *max
                } else {
                    n
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveSurface {
    Ceiling,
    Floor,
}

impl CaveSurface {
    pub(crate) fn from_name(name: &str) -> Self {
        match name {
            "ceiling" => CaveSurface::Ceiling,
            _ => CaveSurface::Floor,
        }
    }
    pub(crate) fn direction(self) -> Direction {
        match self {
            CaveSurface::Ceiling => Direction::Up,
            CaveSurface::Floor => Direction::Down,
        }
    }
}

#[derive(Clone, Debug)]
pub enum IntProvider {
    Constant(i32),
    Uniform {
        min: i32,
        max: i32,
    },
    BiasedToBottom {
        min: i32,
        max: i32,
    },
    VeryBiasedToBottom {
        min: i32,
        max: i32,
    },
    Clamped {
        source: Box<IntProvider>,
        min: i32,
        max: i32,
    },
    ClampedNormal {
        mean: f32,
        deviation: f32,
        min: i32,
        max: i32,
    },
    WeightedList {
        entries: Vec<(i32, IntProvider)>,
    },
    Trapezoid {
        min: i32,
        max: i32,
        plateau: i32,
    },
}

impl IntProvider {
    pub(crate) fn parse(j: &Json) -> Self {
        match j {
            Json::Number(n) => IntProvider::Constant(*n as i32),
            Json::Object(_) => {
                let ty = json_opt_str(j, "type").unwrap_or_else(|| {
                    if (j.get("min_inclusive").is_some() && j.get("max_inclusive").is_some())
                        || (j.get("min").is_some() && j.get("max").is_some())
                    {
                        "uniform"
                    } else {
                        "constant"
                    }
                });
                match ty.strip_prefix("minecraft:").unwrap_or(ty) {
                    "constant" => IntProvider::Constant(json_opt_i32(j, "value").unwrap_or(0)),
                    "uniform" => IntProvider::Uniform {
                        min: json_opt_i32(j, "min_inclusive")
                            .or_else(|| json_opt_i32(j, "min"))
                            .unwrap_or(0),
                        max: json_opt_i32(j, "max_inclusive")
                            .or_else(|| json_opt_i32(j, "max"))
                            .unwrap_or(0),
                    },
                    "biased_to_bottom" => IntProvider::BiasedToBottom {
                        min: json_i32(j, "min_inclusive"),
                        max: json_i32(j, "max_inclusive"),
                    },
                    "very_biased_to_bottom" => IntProvider::VeryBiasedToBottom {
                        min: json_i32(j, "min_inclusive"),
                        max: json_i32(j, "max_inclusive"),
                    },
                    "clamped" => IntProvider::Clamped {
                        source: Box::new(IntProvider::parse(j.get("source").expect("source"))),
                        min: json_i32(j, "min_inclusive"),
                        max: json_i32(j, "max_inclusive"),
                    },
                    "clamped_normal" => IntProvider::ClampedNormal {
                        mean: json_f32(j, "mean"),
                        deviation: json_f32(j, "deviation"),
                        min: json_opt_i32(j, "min_inclusive")
                            .or_else(|| json_opt_i32(j, "min"))
                            .unwrap_or(i32::MIN),
                        max: json_opt_i32(j, "max_inclusive")
                            .or_else(|| json_opt_i32(j, "max"))
                            .unwrap_or(i32::MAX),
                    },
                    "weighted_list" => {
                        let mut entries = Vec::new();
                        if let Some(arr) = j.get("distribution").and_then(|v| v.as_array()) {
                            for e in arr {
                                let w = json_opt_i32(e, "weight").unwrap_or(1);
                                let data = e.get("data").expect("weighted data");
                                entries.push((w, IntProvider::parse(data)));
                            }
                        }
                        IntProvider::WeightedList { entries }
                    }
                    "trapezoid" => IntProvider::Trapezoid {
                        min: json_opt_i32(j, "min")
                            .or_else(|| json_opt_i32(j, "min_inclusive"))
                            .unwrap_or(0),
                        max: json_opt_i32(j, "max")
                            .or_else(|| json_opt_i32(j, "max_inclusive"))
                            .unwrap_or(0),
                        plateau: json_opt_i32(j, "plateau").unwrap_or(0),
                    },
                    _ => IntProvider::Constant(0),
                }
            }
            _ => IntProvider::Constant(0),
        }
    }

    pub(crate) fn sample(&self, random: &mut dyn RandomSource) -> i32 {
        match self {
            IntProvider::Constant(v) => *v,
            IntProvider::Uniform { min, max } => random_between_inclusive(random, *min, *max),
            IntProvider::BiasedToBottom { min, max } => {
                let inner = random.next_int_bound(*max - *min + 1);
                *min + random.next_int_bound(inner + 1)
            }
            IntProvider::VeryBiasedToBottom { min, max } => {
                let a = random.next_int_bound(*max - *min + 1);
                let b = random.next_int_bound(a + 1);
                *min + random.next_int_bound(b + 1)
            }
            IntProvider::Clamped { source, min, max } => {
                clamp_i32(source.sample(random), *min, *max)
            }
            IntProvider::ClampedNormal {
                mean,
                deviation,
                min,
                max,
            } => {
                let n = *mean + random.next_gaussian() as f32 * *deviation;
                clamp_f32(n, *min as f32, *max as f32) as i32
            }
            IntProvider::WeightedList { entries } => {
                if entries.is_empty() {
                    return 0;
                }
                let total: i32 = entries.iter().map(|(w, _)| *w).sum();
                let mut pick = random.next_int_bound(total.max(1));
                for (w, p) in entries {
                    pick -= *w;
                    if pick < 0 {
                        return p.sample(random);
                    }
                }
                entries[entries.len() - 1].1.sample(random)
            }
            IntProvider::Trapezoid { min, max, plateau } => {
                if *plateau == 0 && *max == -*min {
                    random.next_int_bound(*max + 1) - random.next_int_bound(*max + 1)
                } else {
                    let range = *max - *min;
                    if *plateau == range {
                        random_between_inclusive(random, *min, *max)
                    } else {
                        let plateau_start = (range - *plateau) / 2;
                        let plateau_end = range - plateau_start;
                        *min + random_between_inclusive(random, 0, plateau_end)
                            + random_between_inclusive(random, 0, plateau_start)
                    }
                }
            }
        }
    }

    pub(crate) fn min_inclusive(&self) -> i32 {
        match self {
            IntProvider::Constant(v) => *v,
            IntProvider::Uniform { min, .. }
            | IntProvider::BiasedToBottom { min, .. }
            | IntProvider::VeryBiasedToBottom { min, .. }
            | IntProvider::ClampedNormal { min, .. }
            | IntProvider::Trapezoid { min, .. } => *min,
            IntProvider::Clamped { source, min, .. } => (*min).max(source.min_inclusive()),
            IntProvider::WeightedList { entries } => entries
                .iter()
                .map(|(_, p)| p.min_inclusive())
                .min()
                .unwrap_or(i32::MAX),
        }
    }

    pub(crate) fn max_inclusive(&self) -> i32 {
        match self {
            IntProvider::Constant(v) => *v,
            IntProvider::Uniform { max, .. }
            | IntProvider::BiasedToBottom { max, .. }
            | IntProvider::VeryBiasedToBottom { max, .. }
            | IntProvider::ClampedNormal { max, .. }
            | IntProvider::Trapezoid { max, .. } => *max,
            IntProvider::Clamped { source, max, .. } => (*max).min(source.max_inclusive()),
            IntProvider::WeightedList { entries } => entries
                .iter()
                .map(|(_, p)| p.max_inclusive())
                .max()
                .unwrap_or(i32::MIN),
        }
    }
}

fn clamp_f32(v: f32, min: f32, max: f32) -> f32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

pub(crate) fn random_between_inclusive(random: &mut dyn RandomSource, min: i32, max: i32) -> i32 {
    random
        .next_int_bound(max.wrapping_sub(min).wrapping_add(1))
        .wrapping_add(min)
}

#[derive(Clone, Copy, Debug)]
pub enum VerticalAnchor {
    Absolute(i32),
    AboveBottom(i32),
    BelowTop(i32),
    RelativeToSeaLevel(i32),
}

impl VerticalAnchor {
    fn parse(j: &Json) -> Self {
        if let Some(v) = j.get("absolute").and_then(|x| x.as_i32()) {
            VerticalAnchor::Absolute(v)
        } else if let Some(v) = j.get("above_bottom").and_then(|x| x.as_i32()) {
            VerticalAnchor::AboveBottom(v)
        } else if let Some(v) = j.get("below_top").and_then(|x| x.as_i32()) {
            VerticalAnchor::BelowTop(v)
        } else if let Some(v) = j.get("relative_to_sea_level").and_then(|x| x.as_i32()) {
            VerticalAnchor::RelativeToSeaLevel(v)
        } else if let Some(v) = j.as_i32() {
            VerticalAnchor::Absolute(v)
        } else {
            VerticalAnchor::Absolute(0)
        }
    }
    fn resolve(&self, min_y: i32, height: i32, sea_level: i32) -> i32 {
        match self {
            VerticalAnchor::Absolute(v) => *v,
            VerticalAnchor::AboveBottom(v) => min_y + v,
            VerticalAnchor::BelowTop(v) => min_y + height - 1 - v,
            VerticalAnchor::RelativeToSeaLevel(v) => sea_level + v,
        }
    }
}

#[derive(Clone, Debug)]
pub enum HeightProvider {
    Constant(VerticalAnchor),
    Uniform {
        min: VerticalAnchor,
        max: VerticalAnchor,
    },
    BiasedToBottom {
        min: VerticalAnchor,
        max: VerticalAnchor,
        inner: i32,
    },
    VeryBiasedToBottom {
        min: VerticalAnchor,
        max: VerticalAnchor,
        inner: i32,
    },
    Trapezoid {
        min: VerticalAnchor,
        max: VerticalAnchor,
        plateau: i32,
    },
    WeightedList(Vec<(i32, HeightProvider)>),
}

impl HeightProvider {
    pub(crate) fn parse(j: &Json) -> Self {
        if j.get("type").is_none() {
            return HeightProvider::Constant(VerticalAnchor::parse(j));
        }
        let ty = json_str(j, "type");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "constant" => {
                HeightProvider::Constant(VerticalAnchor::parse(j.get("value").expect("value")))
            }
            "uniform" => HeightProvider::Uniform {
                min: VerticalAnchor::parse(j.get("min_inclusive").expect("min")),
                max: VerticalAnchor::parse(j.get("max_inclusive").expect("max")),
            },
            "biased_to_bottom" => HeightProvider::BiasedToBottom {
                min: VerticalAnchor::parse(j.get("min_inclusive").expect("min")),
                max: VerticalAnchor::parse(j.get("max_inclusive").expect("max")),
                inner: json_opt_i32(j, "inner").unwrap_or(1),
            },
            "very_biased_to_bottom" => HeightProvider::VeryBiasedToBottom {
                min: VerticalAnchor::parse(j.get("min_inclusive").expect("min")),
                max: VerticalAnchor::parse(j.get("max_inclusive").expect("max")),
                inner: json_opt_i32(j, "inner").unwrap_or(1),
            },
            "trapezoid" => HeightProvider::Trapezoid {
                min: VerticalAnchor::parse(j.get("min_inclusive").expect("min")),
                max: VerticalAnchor::parse(j.get("max_inclusive").expect("max")),
                plateau: json_opt_i32(j, "plateau").unwrap_or(0),
            },
            "weighted_list" => {
                let mut entries = Vec::new();
                if let Some(arr) = j.get("distribution").and_then(|v| v.as_array()) {
                    for e in arr {
                        entries.push((
                            json_opt_i32(e, "weight").unwrap_or(1),
                            HeightProvider::parse(e.get("data").expect("data")),
                        ));
                    }
                }
                HeightProvider::WeightedList(entries)
            }
            _ => HeightProvider::Constant(VerticalAnchor::Absolute(0)),
        }
    }

    pub(crate) fn sample(
        &self,
        random: &mut dyn RandomSource,
        min_y: i32,
        height: i32,
        sea_level: i32,
    ) -> i32 {
        match self {
            HeightProvider::Constant(a) => a.resolve(min_y, height, sea_level),
            HeightProvider::Uniform { min, max } => {
                let min = min.resolve(min_y, height, sea_level);
                let max = max.resolve(min_y, height, sea_level);
                if min > max {
                    min
                } else {
                    random_between_inclusive(random, min, max)
                }
            }
            HeightProvider::BiasedToBottom { min, max, inner } => {
                let min = min.resolve(min_y, height, sea_level);
                let max = max.resolve(min_y, height, sea_level);
                if max - min - *inner < 0 {
                    min
                } else {
                    let limit = random.next_int_bound(max - min - *inner + 1);
                    random.next_int_bound(limit + *inner) + min
                }
            }
            HeightProvider::VeryBiasedToBottom { min, max, inner } => {
                let min = min.resolve(min_y, height, sea_level);
                let max = max.resolve(min_y, height, sea_level);
                if max - min - *inner < 0 {
                    min
                } else {
                    let upper = random_between_inclusive(random, min + *inner, max);
                    let biased = random_between_inclusive(random, min, upper - 1);
                    random_between_inclusive(random, min, biased - 1 + *inner)
                }
            }
            HeightProvider::Trapezoid { min, max, plateau } => {
                let min = min.resolve(min_y, height, sea_level);
                let max = max.resolve(min_y, height, sea_level);
                if min > max {
                    return min;
                }
                let range = max - min;
                if *plateau >= range {
                    random_between_inclusive(random, min, max)
                } else {
                    let plateau_start = (range - *plateau) / 2;
                    let plateau_end = range - plateau_start;
                    min + random_between_inclusive(random, 0, plateau_end)
                        + random_between_inclusive(random, 0, plateau_start)
                }
            }
            HeightProvider::WeightedList(entries) => {
                if entries.is_empty() {
                    return 0;
                }
                let total: i32 = entries.iter().map(|(w, _)| *w).sum();
                let mut pick = random.next_int_bound(total.max(1));
                for (w, p) in entries {
                    pick -= *w;
                    if pick < 0 {
                        return p.sample(random, min_y, height, sea_level);
                    }
                }
                entries[entries.len() - 1]
                    .1
                    .sample(random, min_y, height, sea_level)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Rule tests (ore targets, disk targets, template processing)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum RuleTest {
    AllOf(Vec<RuleTest>),
    AnyOf(Vec<RuleTest>),
    AlwaysTrue,
    BlockMatch(u16),
    BlockStateMatch(u16),
    HeightMatch { min: i32, max: i32 },
    Not(Box<RuleTest>),
    RandomBlockMatch { block: u16, probability: f32 },
    RandomBlockStateMatch { state: u16, probability: f32 },
    TagMatch(String),
}

impl RuleTest {
    pub(crate) fn parse(j: &Json) -> Self {
        let ty = json_opt_str(j, "predicate_type")
            .or_else(|| json_opt_str(j, "type"))
            .unwrap_or("always_true");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "always_true" => RuleTest::AlwaysTrue,
            "block_match" => {
                let name = json_name(j, "block");
                RuleTest::BlockMatch(blocks::block_name_index(&name).unwrap_or(0) as u16)
            }
            "blockstate_match" => RuleTest::BlockStateMatch(blocks::resolve_state_json(
                j.get("block_state").expect("block_state"),
            )),
            "tag_match" => RuleTest::TagMatch(json_name(j, "tag")),
            "all_of" => RuleTest::AllOf(
                j.get("rules")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(RuleTest::parse).collect())
                    .unwrap_or_default(),
            ),
            "any_of" => RuleTest::AnyOf(
                j.get("rules")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(RuleTest::parse).collect())
                    .unwrap_or_default(),
            ),
            "not" => RuleTest::Not(Box::new(RuleTest::parse(j.get("rule").expect("rule")))),
            "height_match" => RuleTest::HeightMatch {
                min: json_opt_i32(j, "min_inclusive").unwrap_or(i32::MIN),
                max: json_opt_i32(j, "max_inclusive").unwrap_or(i32::MAX),
            },
            "random_block_match" => {
                let name = json_name(j, "block");
                RuleTest::RandomBlockMatch {
                    block: blocks::block_name_index(&name).unwrap_or(0) as u16,
                    probability: json_f32(j, "probability"),
                }
            }
            "random_blockstate_match" => RuleTest::RandomBlockStateMatch {
                state: blocks::resolve_state_json(j.get("block_state").expect("block_state")),
                probability: json_f32(j, "probability"),
            },
            _ => RuleTest::AlwaysTrue,
        }
    }

    pub(crate) fn test(&self, state: u16, pos: Pos, random: &mut dyn RandomSource) -> bool {
        match self {
            RuleTest::AllOf(rules) => rules.iter().all(|r| r.test(state, pos, random)),
            RuleTest::AnyOf(rules) => rules.iter().any(|r| r.test(state, pos, random)),
            RuleTest::AlwaysTrue => true,
            RuleTest::BlockMatch(b) => blocks::block_name_index_for_state(state) == *b,
            RuleTest::BlockStateMatch(s) => state == *s,
            RuleTest::HeightMatch { min, max } => *min <= pos.y && pos.y <= *max,
            RuleTest::Not(r) => !r.test(state, pos, random),
            RuleTest::RandomBlockMatch { block, probability } => {
                blocks::block_name_index_for_state(state) == *block
                    && random.next_float() < *probability
            }
            RuleTest::RandomBlockStateMatch {
                state: s,
                probability,
            } => state == *s && random.next_float() < *probability,
            RuleTest::TagMatch(tag) => blocks::is_in_tag(state, tag),
        }
    }
}

// ---------------------------------------------------------------------------
// Block predicates
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum BlockPredicate {
    AlwaysTrue,
    MatchingBlocks {
        offset: [i32; 3],
        blocks: Vec<u16>,
    },
    MatchingBlockTag {
        offset: [i32; 3],
        tag: String,
    },
    MatchingFluids {
        offset: [i32; 3],
        fluids: Vec<FluidMatch>,
        source: Option<bool>,
    },
    HasSturdyFace {
        offset: [i32; 3],
        direction: Direction,
    },
    Solid {
        offset: [i32; 3],
    },
    Replaceable {
        offset: [i32; 3],
    },
    WouldSurvive {
        offset: [i32; 3],
        state: u16,
    },
    InsideWorldBounds {
        offset: [i32; 3],
    },
    AllOf(Vec<BlockPredicate>),
    AnyOf(Vec<BlockPredicate>),
    Not(Box<BlockPredicate>),
    VolumeMatch {
        min: [i32; 3],
        max: [i32; 3],
        predicate: Box<BlockPredicate>,
    },
    BelowHeightmap {
        heightmap: HeightmapType,
    },
    HeightRange {
        min: VerticalAnchor,
        max: VerticalAnchor,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FluidMatch {
    Empty,
    Water,
    Lava,
}

impl BlockPredicate {
    pub(crate) fn parse(j: &Json) -> Self {
        let ty = json_opt_str(j, "type").unwrap_or("true");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "true" => BlockPredicate::AlwaysTrue,
            "matching_blocks" => {
                let blocks = json_name_list(j, "blocks")
                    .into_iter()
                    .filter_map(|n| blocks::block_name_index(&n).map(|i| i as u16))
                    .collect();
                BlockPredicate::MatchingBlocks {
                    offset: json_opt_offset(j, "offset"),
                    blocks,
                }
            }
            "matching_block_tag" => BlockPredicate::MatchingBlockTag {
                offset: json_opt_offset(j, "offset"),
                tag: json_name(j, "tag"),
            },
            "matching_fluids" => {
                let mut fluids = Vec::new();
                for f in json_name_list(j, "fluids") {
                    fluids.push(match f.as_str() {
                        "empty" => FluidMatch::Empty,
                        "lava" => FluidMatch::Lava,
                        _ => FluidMatch::Water,
                    });
                }
                let source = j.get("state").and_then(|s| s.as_object()).and_then(|o| {
                    o.get("source")
                        .and_then(|v| v.as_str())
                        .map(|v| v == "true")
                });
                BlockPredicate::MatchingFluids {
                    offset: json_opt_offset(j, "offset"),
                    fluids,
                    source,
                }
            }
            "has_sturdy_face" => BlockPredicate::HasSturdyFace {
                offset: json_opt_offset(j, "offset"),
                direction: Direction::from_name(json_opt_str(j, "direction").unwrap_or("down")),
            },
            "solid" => BlockPredicate::Solid {
                offset: json_opt_offset(j, "offset"),
            },
            "replaceable" => BlockPredicate::Replaceable {
                offset: json_opt_offset(j, "offset"),
            },
            "would_survive" => BlockPredicate::WouldSurvive {
                offset: json_opt_offset(j, "offset"),
                state: blocks::resolve_state_json(j.get("state").expect("state")),
            },
            "inside_world_bounds" => BlockPredicate::InsideWorldBounds {
                offset: json_opt_offset(j, "offset"),
            },
            "all_of" => BlockPredicate::AllOf(
                j.get("predicates")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(BlockPredicate::parse).collect())
                    .unwrap_or_default(),
            ),
            "any_of" => BlockPredicate::AnyOf(
                j.get("predicates")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(BlockPredicate::parse).collect())
                    .unwrap_or_default(),
            ),
            "not" => BlockPredicate::Not(Box::new(BlockPredicate::parse(
                j.get("predicate").expect("predicate"),
            ))),
            "volume_match" => BlockPredicate::VolumeMatch {
                min: json_offset(j.get("min").expect("min")),
                max: json_offset(j.get("max").expect("max")),
                predicate: Box::new(BlockPredicate::parse(j.get("match").expect("match"))),
            },
            "below_heightmap" => BlockPredicate::BelowHeightmap {
                heightmap: HeightmapType::from_name(json_str(j, "heightmap")),
            },
            "height_range" => BlockPredicate::HeightRange {
                min: VerticalAnchor::parse(j.get("min_inclusive").expect("min")),
                max: VerticalAnchor::parse(j.get("max_inclusive").expect("max")),
            },
            _ => BlockPredicate::AlwaysTrue,
        }
    }

    pub(crate) fn test<const N: usize>(&self, region: &FeatureRegion<N>, pos: Pos) -> bool {
        match self {
            BlockPredicate::AlwaysTrue => true,
            BlockPredicate::MatchingBlocks { offset, blocks } => {
                let state =
                    region.get_block(pos.x + offset[0], pos.y + offset[1], pos.z + offset[2]);
                let bi = blocks::block_name_index_for_state(state);
                blocks.contains(&bi)
            }
            BlockPredicate::MatchingBlockTag { offset, tag } => {
                let state =
                    region.get_block(pos.x + offset[0], pos.y + offset[1], pos.z + offset[2]);
                blocks::is_in_tag(state, tag)
            }
            BlockPredicate::MatchingFluids {
                offset,
                fluids,
                source,
            } => {
                let x = pos.x + offset[0];
                let y = pos.y + offset[1];
                let z = pos.z + offset[2];
                let f = region.get_fluid(x, y, z);
                let matched = match f.kind {
                    blocks::FluidKind::Empty => fluids.contains(&FluidMatch::Empty),
                    blocks::FluidKind::Water => fluids.contains(&FluidMatch::Water),
                    blocks::FluidKind::Lava => fluids.contains(&FluidMatch::Lava),
                };
                matched && source.map(|s| s == f.source).unwrap_or(true)
            }
            BlockPredicate::HasSturdyFace { offset, direction } => {
                let x = pos.x + offset[0];
                let y = pos.y + offset[1];
                let z = pos.z + offset[2];
                let state = region.get_block(x, y, z);
                blocks::is_face_sturdy(state, *direction)
            }
            BlockPredicate::Solid { offset } => {
                let state =
                    region.get_block(pos.x + offset[0], pos.y + offset[1], pos.z + offset[2]);
                blocks::is_solid(state)
            }
            BlockPredicate::Replaceable { offset } => {
                let state =
                    region.get_block(pos.x + offset[0], pos.y + offset[1], pos.z + offset[2]);
                blocks::can_be_replaced(state)
            }
            BlockPredicate::WouldSurvive { offset, state } => region.can_survive(
                *state,
                pos.x + offset[0],
                pos.y + offset[1],
                pos.z + offset[2],
            ),
            BlockPredicate::InsideWorldBounds { offset } => {
                region.is_inside_build_height(pos.y + offset[1])
            }
            BlockPredicate::AllOf(ps) => ps.iter().all(|p| p.test(region, pos)),
            BlockPredicate::AnyOf(ps) => ps.iter().any(|p| p.test(region, pos)),
            BlockPredicate::Not(p) => !p.test(region, pos),
            BlockPredicate::VolumeMatch {
                min,
                max,
                predicate,
            } => {
                for ox in min[0]..=max[0] {
                    for oz in min[2]..=max[2] {
                        for oy in min[1]..=max[1] {
                            if !predicate.test(region, pos.offset(ox, oy, oz)) {
                                return false;
                            }
                        }
                    }
                }
                true
            }
            BlockPredicate::BelowHeightmap { heightmap } => {
                pos.y < region.get_height(*heightmap, pos.x, pos.z)
            }
            BlockPredicate::HeightRange { min, max } => {
                let min = min.resolve(region.anchor_min_y, region.anchor_height, region.sea_level);
                let max = max.resolve(region.anchor_min_y, region.anchor_height, region.sea_level);
                pos.y >= min && pos.y <= max
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Placement modifiers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum PlacementModifier {
    Biome,
    InSquare,
    Count(IntProvider),
    CountOnEveryLayer(IntProvider),
    FixedPlacement(Vec<[i32; 3]>),
    Heightmap(HeightmapType),
    HeightRange(HeightProvider),
    Offset {
        x: IntProvider,
        y: IntProvider,
        z: IntProvider,
    },
    RarityFilter(i32),
    BlockPredicateFilter(BlockPredicate),
    SurfaceWaterDepthFilter(i32),
    EnvironmentScan {
        direction: Direction,
        target: BlockPredicate,
        allowed: BlockPredicate,
        max_steps: i32,
    },
    NoiseBasedCount {
        ratio: i32,
        factor: f64,
        offset: f64,
    },
    NoiseThresholdCount {
        level: f64,
        below: i32,
        above: i32,
    },
    SurfaceRelativeThresholdFilter {
        heightmap: HeightmapType,
        min: i32,
        max: i32,
    },
    RandomChance(f32),
    RandomlySelected(Vec<PlacementModifier>),
    Cuboid {
        xz_size: IntProvider,
        y_size: IntProvider,
        include_edges: bool,
        include_interior: bool,
    },
}

impl PlacementModifier {
    pub(crate) fn parse(j: &Json) -> Self {
        let ty = json_str(j, "type");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "biome" => PlacementModifier::Biome,
            "in_square" => PlacementModifier::InSquare,
            "count" => PlacementModifier::Count(IntProvider::parse(j.get("count").expect("count"))),
            "count_on_every_layer" => PlacementModifier::CountOnEveryLayer(IntProvider::parse(
                j.get("count").expect("count"),
            )),
            "fixed_placement" => PlacementModifier::FixedPlacement(
                j.get("positions")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(json_offset).collect())
                    .unwrap_or_default(),
            ),
            "heightmap" => {
                PlacementModifier::Heightmap(HeightmapType::from_name(json_str(j, "heightmap")))
            }
            "height_range" => PlacementModifier::HeightRange(HeightProvider::parse(
                j.get("height").expect("height"),
            )),
            "offset" => PlacementModifier::Offset {
                x: IntProvider::parse(j.get("x").expect("x")),
                y: IntProvider::parse(j.get("y").expect("y")),
                z: IntProvider::parse(j.get("z").expect("z")),
            },
            "rarity_filter" => PlacementModifier::RarityFilter(json_i32(j, "chance")),
            "block_predicate_filter" => PlacementModifier::BlockPredicateFilter(
                BlockPredicate::parse(j.get("predicate").expect("predicate")),
            ),
            "surface_water_depth_filter" => {
                PlacementModifier::SurfaceWaterDepthFilter(json_i32(j, "max_water_depth"))
            }
            "environment_scan" => PlacementModifier::EnvironmentScan {
                direction: Direction::from_name(json_str(j, "direction_of_search")),
                target: BlockPredicate::parse(j.get("target_condition").expect("target")),
                allowed: j
                    .get("allowed_search_condition")
                    .map(BlockPredicate::parse)
                    .unwrap_or(BlockPredicate::AlwaysTrue),
                max_steps: json_i32(j, "max_steps"),
            },
            "noise_based_count" => PlacementModifier::NoiseBasedCount {
                ratio: json_i32(j, "noise_to_count_ratio"),
                factor: json_f64(j, "noise_factor"),
                offset: json_opt_f64(j, "noise_offset", 0.0),
            },
            "noise_threshold_count" => PlacementModifier::NoiseThresholdCount {
                level: json_f64(j, "noise_level"),
                below: json_i32(j, "below_noise"),
                above: json_i32(j, "above_noise"),
            },
            "surface_relative_threshold_filter" => {
                PlacementModifier::SurfaceRelativeThresholdFilter {
                    heightmap: HeightmapType::from_name(json_str(j, "heightmap")),
                    min: json_opt_i32(j, "min_inclusive").unwrap_or(i32::MIN),
                    max: json_opt_i32(j, "max_inclusive").unwrap_or(i32::MAX),
                }
            }
            "random_chance" => PlacementModifier::RandomChance(json_f32(j, "chance")),
            "randomly_selected" => PlacementModifier::RandomlySelected(
                j.get("placements")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(PlacementModifier::parse).collect())
                    .unwrap_or_default(),
            ),
            "cuboid" => PlacementModifier::Cuboid {
                xz_size: IntProvider::parse(j.get("xz_size").expect("xz_size")),
                y_size: IntProvider::parse(j.get("y_size").expect("y_size")),
                include_edges: json_opt_bool(j, "include_edges", true),
                include_interior: json_opt_bool(j, "include_interior", true),
            },
            _ => PlacementModifier::Biome,
        }
    }

    pub(crate) fn modify<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        top_feature: Option<usize>,
        random: &mut dyn RandomSource,
        origin: Pos,
        output: &mut Vec<Pos>,
        noise_source: &mut dyn FnMut(f64, f64) -> f64,
    ) {
        match self {
            PlacementModifier::Biome => {
                if region.flat_biome_features {
                    // The flat generator's adjusted feature sets contain every
                    // feature that is placed through this phase.
                    if top_feature.is_some() {
                        output.push(origin);
                    }
                } else if let Some(feature_idx) = top_feature {
                    let biome = region.get_biome(origin.x, origin.y, origin.z);
                    if biome_has_feature_for(region.dimension, biome, feature_idx) {
                        output.push(origin);
                    }
                }
            }
            PlacementModifier::InSquare => {
                let x = random.next_int_bound(16) + origin.x;
                let z = random.next_int_bound(16) + origin.z;
                output.push(Pos::new(x, origin.y, z));
            }
            PlacementModifier::Count(provider) => {
                let count = provider.sample(random);
                for _ in 0..count {
                    output.push(origin);
                }
            }
            PlacementModifier::CountOnEveryLayer(provider) => {
                let mut layer = 0i32;
                loop {
                    let mut found_any = false;
                    let mut i = 0i32;
                    loop {
                        let limit = provider.sample(random);
                        if !(i < limit) {
                            break;
                        }
                        let x = random.next_int_bound(16) + origin.x;
                        let z = random.next_int_bound(16) + origin.z;
                        let start_y = region.get_height(HeightmapType::MotionBlocking, x, z);
                        let y = find_on_ground_y_position(region, x, start_y, z, layer);
                        if y != i32::MAX {
                            output.push(Pos::new(x, y, z));
                            found_any = true;
                        }
                        i += 1;
                    }
                    if !found_any {
                        break;
                    }
                    layer += 1;
                }
            }
            PlacementModifier::FixedPlacement(positions) => {
                let chunk_x = origin.x >> 4;
                let chunk_z = origin.z >> 4;
                for p in positions {
                    if (p[0] >> 4) == chunk_x && (p[2] >> 4) == chunk_z {
                        output.push(Pos::new(p[0], p[1], p[2]));
                    }
                }
            }
            PlacementModifier::Heightmap(ty) => {
                let height = region.get_height(*ty, origin.x, origin.z);
                if height > region.min_y {
                    output.push(Pos::new(origin.x, height, origin.z));
                }
            }
            PlacementModifier::HeightRange(hp) => {
                let y = hp.sample(
                    random,
                    region.anchor_min_y,
                    region.anchor_height,
                    region.sea_level,
                );
                output.push(Pos::new(origin.x, y, origin.z));
            }
            PlacementModifier::Offset { x, y, z } => {
                let dx = x.sample(random);
                let dy = y.sample(random);
                let dz = z.sample(random);
                output.push(origin.offset(dx, dy, dz));
            }
            PlacementModifier::RarityFilter(chance) => {
                if random.next_float() < 1.0f32 / (*chance as f32) {
                    output.push(origin);
                }
            }
            PlacementModifier::BlockPredicateFilter(pred) => {
                if pred.test(region, origin) {
                    output.push(origin);
                }
            }
            PlacementModifier::SurfaceWaterDepthFilter(max_depth) => {
                let ocean = region.get_height(HeightmapType::OceanFloor, origin.x, origin.z);
                let surface = region.get_height(HeightmapType::WorldSurface, origin.x, origin.z);
                if surface - ocean <= *max_depth {
                    output.push(origin);
                }
            }
            PlacementModifier::EnvironmentScan {
                direction,
                target,
                allowed,
                max_steps,
            } => {
                let mut pos = origin;
                if allowed.test(region, pos) {
                    for _ in 0..*max_steps {
                        if target.test(region, pos) {
                            output.push(pos);
                            return;
                        }
                        pos = pos.relative(*direction);
                        if !region.is_inside_build_height(pos.y) {
                            return;
                        }
                        if !allowed.test(region, pos) {
                            break;
                        }
                    }
                    if target.test(region, pos) {
                        output.push(pos);
                    }
                }
            }
            PlacementModifier::NoiseBasedCount {
                ratio,
                factor,
                offset,
            } => {
                let noise = noise_source(origin.x as f64 / *factor, origin.z as f64 / *factor);
                let count = libm::ceil((noise + *offset) * *ratio as f64) as i32;
                for _ in 0..count {
                    output.push(origin);
                }
            }
            PlacementModifier::NoiseThresholdCount {
                level,
                below,
                above,
            } => {
                let noise = noise_source(origin.x as f64 / 200.0, origin.z as f64 / 200.0);
                let count = if noise < *level { *below } else { *above };
                for _ in 0..count {
                    output.push(origin);
                }
            }
            PlacementModifier::SurfaceRelativeThresholdFilter {
                heightmap,
                min,
                max,
            } => {
                let surface = region.get_height(*heightmap, origin.x, origin.z) as i64;
                let min_y = surface + *min as i64;
                let max_y = surface + *max as i64;
                let y = origin.y as i64;
                if min_y <= y && y <= max_y {
                    output.push(origin);
                }
            }
            PlacementModifier::RandomChance(chance) => {
                if random.next_float() < *chance {
                    output.push(origin);
                }
            }
            PlacementModifier::RandomlySelected(list) => {
                if !list.is_empty() {
                    let idx = random.next_int_bound(list.len() as i32) as usize;
                    list[idx].modify(region, top_feature, random, origin, output, noise_source);
                }
            }
            PlacementModifier::Cuboid {
                xz_size,
                y_size,
                include_edges,
                include_interior,
            } => {
                let height = y_size.sample(random);
                let width = xz_size.sample(random);
                let length = xz_size.sample(random);
                for x in 0..width {
                    let x_face = x == 0 || x == width - 1;
                    for y in 0..height {
                        let y_face = y == 0 || y == height - 1;
                        for z in 0..length {
                            let z_face = z == 0 || z == length - 1;
                            if (*include_edges
                                || (!x_face || !y_face)
                                    && (!z_face || !y_face)
                                    && (!x_face || !z_face))
                                && (*include_interior || x_face || y_face || z_face)
                            {
                                output.push(origin.offset(x, y, z));
                            }
                        }
                    }
                }
            }
        }
    }
}

fn find_on_ground_y_position<const N: usize>(
    region: &FeatureRegion<N>,
    x: i32,
    y_start: i32,
    z: i32,
    layer_to_place_on: i32,
) -> i32 {
    let is_empty =
        |state: u16| blocks::is_air(state) || matches!(blocks::block_name(state), "water" | "lava");
    let mut current_y = y_start;
    let mut current_block = region.get_block(x, current_y, z);
    let mut current_layer = 0i32;
    let mut y = y_start;
    while y > region.min_y {
        current_y = y - 1;
        let below_block = region.get_block(x, current_y, z);
        if !is_empty(below_block)
            && is_empty(current_block)
            && blocks::block_name(below_block) != "bedrock"
        {
            if current_layer == layer_to_place_on {
                return current_y + 1;
            }
            current_layer += 1;
        }
        current_block = below_block;
        y -= 1;
    }
    i32::MAX
}

/// Whether `biome`'s generation settings contain the placed feature with global
/// index `feature_idx` (same semantics as `BiomeGenerationSettings.hasFeature`).
fn biome_has_feature_for(
    dimension: crate::feature::region::DimensionKind,
    biome: u16,
    feature_idx: usize,
) -> bool {
    use crate::feature::region::DimensionKind;
    use crate::generated::feature_data::{
        BIOME_FEATURE_STEPS, END_BIOME_FEATURE_STEPS, END_FEATURE_STEPS, FEATURE_STEPS,
        NETHER_BIOME_FEATURE_STEPS, NETHER_FEATURE_STEPS,
    };
    let (steps, biome_steps) = match dimension {
        DimensionKind::Overworld => (FEATURE_STEPS, BIOME_FEATURE_STEPS),
        DimensionKind::Nether => (NETHER_FEATURE_STEPS, NETHER_BIOME_FEATURE_STEPS),
        DimensionKind::End => (END_FEATURE_STEPS, END_BIOME_FEATURE_STEPS),
    };
    let biome = biome as usize;
    if biome >= biome_steps.len() {
        return false;
    }
    for (step, positions) in biome_steps[biome].iter().enumerate() {
        if step >= steps.len() {
            continue;
        }
        let list = steps[step];
        for &pos in positions.iter() {
            if let Some(&idx) = list.get(pos as usize) {
                if idx as usize == feature_idx {
                    return true;
                }
            }
        }
    }
    false
}

#[allow(dead_code)]
pub(crate) fn biome_has_feature(biome: u16, feature_idx: usize) -> bool {
    biome_has_feature_for(
        crate::feature::region::DimensionKind::Overworld,
        biome,
        feature_idx,
    )
}
