//! Block state providers used by features.

use alloc::boxed::Box;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::blocks;
use crate::generated::noise::NoiseDef;
use crate::json::Json;
use crate::math::{
    clamp_f32, clamped_map_f64, Direction, LegacyRandom, PositionalRandom, RandomSource,
};
use crate::noise::NormalNoise;

use super::placement::{
    json_f32, json_i32, json_opt_i32, json_opt_str, json_str, BlockPredicate, IntProvider,
};
use super::region::{FeatureRegion, Pos};

#[derive(Clone)]
pub enum StateProvider {
    Simple(u16),
    Weighted(Vec<(i32, u16)>),
    RandomizedInt {
        source: Box<StateProvider>,
        property: String,
        values: IntProvider,
    },
    Noise(NoiseProvider),
    NoiseThreshold(NoiseThresholdProvider),
    DualNoise(DualNoiseProvider),
    RuleBased {
        fallback: Option<Box<StateProvider>>,
        rules: Vec<(BlockPredicate, Box<StateProvider>)>,
    },
    Rotated {
        state: Box<StateProvider>,
        direction: Option<Direction>,
    },
    CopyProperties {
        source: Box<StateProvider>,
    },
    RandomBlock {
        blocks: Vec<u16>,
    },
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct NoiseProvider {
    seed: i64,
    noise: NormalNoise,
    scale: f32,
    states: Vec<u16>,
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct NoiseThresholdProvider {
    seed: i64,
    noise: NormalNoise,
    scale: f32,
    threshold: f32,
    high_chance: f32,
    default_state: u16,
    low_states: Vec<u16>,
    high_states: Vec<u16>,
}

#[derive(Clone)]
pub struct DualNoiseProvider {
    variety_min: i32,
    variety_max: i32,
    slow_noise: NormalNoise,
    slow_scale: f32,
    fast: NoiseProvider,
}

fn provider_json(name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    crate::generated::feature_data::PROVIDER_JSON
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, j)| *j)
}

fn parse_state(j: &Json) -> u16 {
    match j {
        Json::Str(s) => blocks::resolve_state_string(s),
        _ => blocks::resolve_state_json(j),
    }
}

fn parse_state_list(j: &Json, key: &str) -> Vec<u16> {
    j.get(key)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(parse_state).collect())
        .unwrap_or_default()
}

fn make_noise(seed: i64, j: &Json) -> NormalNoise {
    let base_amplitude = j
        .get("base_amplitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let base_octave = json_opt_i32(j, "base_octave").unwrap_or(0);
    let octave_count = json_opt_i32(j, "octave_count").unwrap_or(1) as u32;
    let (normalize, legacy_normalize) = match j.get("normalize") {
        Some(Json::Bool(b)) => (*b, false),
        Some(Json::Str(s)) if s == "legacy" => (true, true),
        _ => (true, false),
    };
    let amplitudes: &'static [f64] = match j.get("amplitude_modifiers").and_then(|v| v.as_array()) {
        Some(a) if !a.is_empty() => {
            let vals: Vec<f64> = a.iter().filter_map(|v| v.as_f64()).collect();
            Box::leak(vals.into_boxed_slice())
        }
        _ => &[],
    };
    let def = NoiseDef {
        name: "provider",
        base_amplitude,
        base_octave,
        octave_count,
        normalize,
        legacy_normalize,
        amplitudes,
    };
    let mut random = PositionalRandom::Legacy(LegacyRandom::new(seed));
    NormalNoise::create(&def, &mut random)
}

impl StateProvider {
    pub(crate) fn parse_holder(j: &Json) -> Self {
        match j {
            Json::Str(s) => {
                let name = s.strip_prefix("minecraft:").unwrap_or(s);
                if let Some(src) = provider_json(name) {
                    let parsed = Json::parse(src).expect("provider json");
                    StateProvider::parse_direct(&parsed)
                } else {
                    StateProvider::Simple(blocks::resolve_state_string(s))
                }
            }
            Json::Object(map) => {
                if map.contains_key("type") {
                    StateProvider::parse_direct(j)
                } else if map.contains_key("id") || map.contains_key("Name") {
                    StateProvider::Simple(blocks::resolve_state_json(j))
                } else {
                    StateProvider::Simple(cycles_fallback_state(j))
                }
            }
            Json::Number(n) => StateProvider::Simple(*n as u16),
            _ => StateProvider::Simple(0),
        }
    }

    fn parse_direct(j: &Json) -> Self {
        let ty = json_opt_str(j, "type").unwrap_or("simple");
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "weighted" => {
                let mut entries = Vec::new();
                if let Some(arr) = j.get("entries").and_then(|v| v.as_array()) {
                    for e in arr {
                        let weight = json_opt_i32(e, "weight").unwrap_or(1);
                        let data = e.get("data").expect("weighted data");
                        entries.push((weight, parse_state(data)));
                    }
                }
                StateProvider::Weighted(entries)
            }
            "randomized_int" => {
                let source = match j.get("source").expect("source") {
                    Json::Str(s) => {
                        let name = s.strip_prefix("minecraft:").unwrap_or(s);
                        if let Some(src) = provider_json(name) {
                            StateProvider::parse_direct(&Json::parse(src).expect("provider"))
                        } else {
                            StateProvider::Simple(blocks::resolve_state_string(s))
                        }
                    }
                    other => StateProvider::parse_holder(other),
                };
                StateProvider::RandomizedInt {
                    source: Box::new(source),
                    property: json_str(j, "property").to_string(),
                    values: IntProvider::parse(j.get("values").expect("values")),
                }
            }
            "noise" => {
                let seed = json_i32(j, "seed") as i64;
                let noise = make_noise(seed, j.get("noise").expect("noise"));
                StateProvider::Noise(NoiseProvider {
                    seed,
                    noise,
                    scale: json_f32(j, "scale"),
                    states: parse_state_list(j, "states"),
                })
            }
            "noise_threshold" => {
                let seed = json_i32(j, "seed") as i64;
                let noise = make_noise(seed, j.get("noise").expect("noise"));
                StateProvider::NoiseThreshold(NoiseThresholdProvider {
                    seed,
                    noise,
                    scale: json_f32(j, "scale"),
                    threshold: json_f32(j, "threshold"),
                    high_chance: json_f32(j, "high_chance"),
                    default_state: parse_state(j.get("default_state").expect("default_state")),
                    low_states: parse_state_list(j, "low_states"),
                    high_states: parse_state_list(j, "high_states"),
                })
            }
            "dual_noise" => {
                let seed = json_i32(j, "seed") as i64;
                let noise = make_noise(seed, j.get("noise").expect("noise"));
                let slow_noise = make_noise(seed, j.get("slow_noise").expect("slow_noise"));
                let variety = j.get("variety").and_then(|v| v.as_array());
                let (vmin, vmax) = match variety {
                    Some(a) if a.len() >= 2 => {
                        (a[0].as_i32().unwrap_or(1), a[1].as_i32().unwrap_or(1))
                    }
                    _ => (1, 1),
                };
                StateProvider::DualNoise(DualNoiseProvider {
                    variety_min: vmin,
                    variety_max: vmax,
                    slow_noise,
                    slow_scale: json_f32(j, "slow_scale"),
                    fast: NoiseProvider {
                        seed,
                        noise,
                        scale: json_f32(j, "scale"),
                        states: parse_state_list(j, "states"),
                    },
                })
            }
            "rule_based" => {
                let fallback = j
                    .get("fallback")
                    .filter(|v| !v.is_null())
                    .map(|v| Box::new(StateProvider::parse_holder(v)));
                let mut rules = Vec::new();
                if let Some(arr) = j.get("rules").and_then(|v| v.as_array()) {
                    for r in arr {
                        rules.push((
                            BlockPredicate::parse(r.get("if_true").expect("if_true")),
                            Box::new(StateProvider::parse_holder(r.get("then").expect("then"))),
                        ));
                    }
                }
                StateProvider::RuleBased { fallback, rules }
            }
            "rotated" => StateProvider::Rotated {
                state: Box::new(StateProvider::parse_holder(j.get("state").expect("state"))),
                direction: json_opt_str(j, "direction").map(Direction::from_name),
            },
            "copy_properties" => StateProvider::CopyProperties {
                source: Box::new(StateProvider::parse_holder(
                    j.get("source").expect("source"),
                )),
            },
            "random_block" => {
                fn add_entry(s: &str, out: &mut Vec<u16>) {
                    let s = s.strip_prefix("minecraft:").unwrap_or(s);
                    if let Some(tag) = s.strip_prefix('#') {
                        if let Some(vals) = crate::generated::block_tags::tag_blocks(tag) {
                            out.extend_from_slice(vals);
                        }
                    } else if let Some(i) = blocks::block_name_index(s) {
                        out.push(i as u16);
                    }
                }
                let mut blocks = Vec::new();
                match j.get("blocks") {
                    Some(Json::Str(s)) => add_entry(s, &mut blocks),
                    Some(Json::Array(a)) => {
                        for v in a {
                            if let Some(s) = v.as_str() {
                                add_entry(s, &mut blocks);
                            }
                        }
                    }
                    _ => {}
                }
                StateProvider::RandomBlock { blocks }
            }
            "simple" | "simple_state" => {
                if let Some(s) = j.get("state") {
                    StateProvider::Simple(parse_state(s))
                } else if j.get("id").is_some() || j.get("Name").is_some() {
                    StateProvider::Simple(blocks::resolve_state_json(j))
                } else {
                    StateProvider::Simple(0)
                }
            }
            _ => StateProvider::Simple(0),
        }
    }

    pub(crate) fn get_state<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        pos: Pos,
    ) -> u16 {
        self.get_optional_state(region, random, pos)
            .unwrap_or_else(|| region.get_block(pos.x, pos.y, pos.z))
    }

    pub(crate) fn get_optional_state<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        pos: Pos,
    ) -> Option<u16> {
        match self {
            StateProvider::Simple(s) => Some(*s),
            StateProvider::Weighted(entries) => {
                let total: i32 = entries.iter().map(|(w, _)| *w).sum();
                if total <= 0 {
                    return None;
                }
                let mut pick = random.next_int_bound(total);
                for (w, s) in entries {
                    pick -= *w;
                    if pick < 0 {
                        return Some(*s);
                    }
                }
                entries.last().map(|(_, s)| *s)
            }
            StateProvider::RandomizedInt {
                source,
                property,
                values,
            } => {
                let state = source.get_state(region, random, pos);
                let val = values.sample(random);
                let name = property.as_str();
                if blocks::property(state, name).is_some() {
                    let val_str = alloc::format!("{}", val);
                    Some(blocks::with_property(state, name, &val_str))
                } else {
                    Some(state)
                }
            }
            StateProvider::Noise(p) => Some(p.get_state(pos)),
            StateProvider::NoiseThreshold(p) => {
                let local = p.noise.get(
                    pos.x as f64 * p.scale as f64,
                    pos.y as f64 * p.scale as f64,
                    pos.z as f64 * p.scale as f64,
                ) as f64;
                if local < p.threshold as f64 {
                    if p.low_states.is_empty() {
                        return None;
                    }
                    let idx = random.next_int_bound(p.low_states.len() as i32) as usize;
                    Some(p.low_states[idx])
                } else if random.next_float() < p.high_chance {
                    if p.high_states.is_empty() {
                        None
                    } else {
                        let idx = random.next_int_bound(p.high_states.len() as i32) as usize;
                        Some(p.high_states[idx])
                    }
                } else {
                    Some(p.default_state)
                }
            }
            StateProvider::DualNoise(p) => {
                let slow_noise_value = |pos: Pos| -> f32 {
                    p.slow_noise.get(
                        pos.x as f64 * p.slow_scale as f64,
                        pos.y as f64 * p.slow_scale as f64,
                        pos.z as f64 * p.slow_scale as f64,
                    )
                };
                let variety_noise = slow_noise_value(pos) as f64;
                let local_variety = clamped_map_f64(
                    variety_noise,
                    -1.0,
                    1.0,
                    p.variety_min as f64,
                    (p.variety_max + 1) as f64,
                ) as i32;
                let mut possible = Vec::new();
                for i in 0..local_variety {
                    let off = Pos::new(pos.x + i * 54545, pos.y, pos.z + i * 34234);
                    let v = slow_noise_value(off);
                    possible.push(random_state_from_noise(&p.fast.states, v));
                }
                if possible.is_empty() {
                    return None;
                }
                let fast_value = p.fast.noise.get(
                    pos.x as f64 * p.fast.scale as f64,
                    pos.y as f64 * p.fast.scale as f64,
                    pos.z as f64 * p.fast.scale as f64,
                );
                Some(random_state_from_noise(&possible, fast_value))
            }
            StateProvider::RuleBased { fallback, rules } => {
                for (pred, then) in rules {
                    if pred.test(region, pos) {
                        if let Some(v) = then.get_optional_state(region, random, pos) {
                            return Some(v);
                        }
                    }
                }
                fallback
                    .as_ref()
                    .and_then(|f| f.get_optional_state(region, random, pos))
            }
            StateProvider::Rotated { state, direction } => {
                let dir = direction.unwrap_or_else(|| Direction::random(random));
                let mut s = state.get_state(region, random, pos);
                s = blocks::set_property_opt(s, "axis", dir.axis().name());
                s = blocks::set_property_opt(s, "facing", direction_name(dir));
                if dir.axis_is_horizontal() {
                    s = blocks::set_property_opt(s, "facing", direction_name(dir));
                }
                Some(s)
            }
            StateProvider::CopyProperties { source } => {
                let mut s = source.get_state(region, random, pos);
                let existing = region.get_block(pos.x, pos.y, pos.z);
                // withPropertiesOf copies all matching properties by name
                for prop in blocks::state_def(existing).props {
                    if let Some(v) = blocks::property(existing, prop.name) {
                        s = blocks::set_property_opt(s, prop.name, v);
                    }
                }
                Some(s)
            }
            StateProvider::RandomBlock { blocks } => {
                if blocks.is_empty() {
                    None
                } else {
                    let idx = random.next_int_bound(blocks.len() as i32) as usize;
                    let name = blocks::state_def(0).name;
                    let _ = name;
                    let block_index = blocks[idx];
                    // map block index back to default state via BLOCK_DEFS
                    Some(
                        crate::generated::block_schema::BLOCK_DEFS[block_index as usize].default_id,
                    )
                }
            }
        }
    }
}

fn cycles_fallback_state(j: &Json) -> u16 {
    let _ = j;
    0
}

fn direction_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn random_state_from_noise(states: &[u16], noise_value: f32) -> u16 {
    if states.is_empty() {
        return 0;
    }
    let placement = clamp_f32((1.0f32 + noise_value) / 2.0f32, 0.0f32, 0.9999f32);
    let idx = (placement * states.len() as f32) as i32 as usize;
    states[idx.min(states.len() - 1)]
}

impl NoiseProvider {
    fn get_state(&self, pos: Pos) -> u16 {
        let noise_value = self.noise.get(
            pos.x as f64 * self.scale as f64,
            pos.y as f64 * self.scale as f64,
            pos.z as f64 * self.scale as f64,
        );
        random_state_from_noise(&self.states, noise_value)
    }
}

use alloc::string::String;
