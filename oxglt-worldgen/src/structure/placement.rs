//! Structure set placements.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::json::Json;
use crate::math::{floor_div_i32, LegacyRandom, RandomSource};

use super::registry::StructureRegistry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrequencyReduction {
    Default,
    LegacyType1,
    LegacyType2,
    LegacyType3,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct RandomSpreadPlacement {
    locate_offset: [i32; 3],
    frequency_method: FrequencyReduction,
    frequency: f32,
    salt: i32,
    exclusion: Option<(String, i32)>,
    spacing: i32,
    separation: i32,
    triangular: bool,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct ConcentricRingsPlacement {
    locate_offset: [i32; 3],
    frequency_method: FrequencyReduction,
    frequency: f32,
    salt: i32,
    exclusion: Option<(String, i32)>,
    pub(crate) distance: i32,
    pub(crate) spread: i32,
    pub(crate) count: i32,
    pub(crate) preferred_biomes: Vec<u16>,
}

#[derive(Clone, Debug)]
pub enum StructurePlacement {
    RandomSpread(RandomSpreadPlacement),
    ConcentricRings(ConcentricRingsPlacement),
}

pub(crate) fn parse_biome_holder_set(j: &Json) -> Vec<u16> {
    let mut out = BTreeSet::new();
    fn add(j: &Json, out: &mut BTreeSet<u16>) {
        match j {
            Json::Str(s) => {
                if let Some(tag) = s.strip_prefix('#') {
                    if let Some(vals) = crate::generated::structure_data::biome_tag_values(tag) {
                        for &b in vals {
                            out.insert(b);
                        }
                    }
                } else if let Some(id) =
                    crate::generated::biomes::biome_id(s.strip_prefix("minecraft:").unwrap_or(s))
                {
                    out.insert(id);
                }
            }
            Json::Array(a) => {
                for v in a {
                    add(v, out);
                }
            }
            Json::Object(map) => {
                if let Some(Json::Str(tag)) = map.get("tag") {
                    if let Some(vals) = crate::generated::structure_data::biome_tag_values(
                        tag.strip_prefix('#').unwrap_or(tag),
                    ) {
                        for &b in vals {
                            out.insert(b);
                        }
                    }
                } else if let Some(Json::Str(name)) = map.get("id") {
                    if let Some(id) = crate::generated::biomes::biome_id(
                        name.strip_prefix("minecraft:").unwrap_or(name),
                    ) {
                        out.insert(id);
                    }
                } else if let Some(inner) = map.get("biomes") {
                    add(inner, out);
                }
            }
            _ => {}
        }
    }
    add(j, &mut out);
    out.into_iter().collect()
}

fn parse_offset(j: Option<&Json>) -> [i32; 3] {
    match j {
        Some(Json::Array(a)) if a.len() >= 3 => [
            a[0].as_i32().unwrap_or(0),
            a[1].as_i32().unwrap_or(0),
            a[2].as_i32().unwrap_or(0),
        ],
        _ => [0, 0, 0],
    }
}

#[allow(dead_code)]
impl StructurePlacement {
    pub(crate) fn parse(j: &Json) -> StructurePlacement {
        let ty = j
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("minecraft:random_spread");
        let locate_offset = parse_offset(j.get("locate_offset"));
        let frequency_method = match j
            .get("frequency_reduction_method")
            .and_then(|v| v.as_str())
            .unwrap_or("default")
            .strip_prefix("minecraft:")
            .unwrap_or_else(|| {
                j.get("frequency_reduction_method")
                    .and_then(|v| v.as_str())
                    .unwrap_or("default")
            }) {
            "legacy_type_1" => FrequencyReduction::LegacyType1,
            "legacy_type_2" => FrequencyReduction::LegacyType2,
            "legacy_type_3" => FrequencyReduction::LegacyType3,
            _ => FrequencyReduction::Default,
        };
        let frequency = j
            .get("frequency")
            .and_then(|v| v.as_f64())
            .map(|x| x as f32)
            .unwrap_or(1.0);
        let salt = j.get("salt").and_then(|v| v.as_i32()).unwrap_or(0);
        let exclusion = j.get("exclusion_zone").and_then(|e| {
            let other = e
                .get("other_set")
                .and_then(|v| v.as_str())?
                .strip_prefix("minecraft:")
                .unwrap_or(e.get("other_set")?.as_str()?)
                .to_string();
            let count = e.get("chunk_count").and_then(|v| v.as_i32()).unwrap_or(0);
            Some((other, count))
        });
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "concentric_rings" => StructurePlacement::ConcentricRings(ConcentricRingsPlacement {
                locate_offset,
                frequency_method,
                frequency,
                salt,
                exclusion,
                distance: j.get("distance").and_then(|v| v.as_i32()).unwrap_or(0),
                spread: j.get("spread").and_then(|v| v.as_i32()).unwrap_or(0),
                count: j.get("count").and_then(|v| v.as_i32()).unwrap_or(0),
                preferred_biomes: j
                    .get("preferred_biomes")
                    .map(parse_biome_holder_set)
                    .unwrap_or_default(),
            }),
            _ => StructurePlacement::RandomSpread(RandomSpreadPlacement {
                locate_offset,
                frequency_method,
                frequency,
                salt,
                exclusion,
                spacing: j.get("spacing").and_then(|v| v.as_i32()).unwrap_or(0),
                separation: j.get("separation").and_then(|v| v.as_i32()).unwrap_or(0),
                triangular: j
                    .get("spread_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("linear")
                    .strip_prefix("minecraft:")
                    .unwrap_or_else(|| {
                        j.get("spread_type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("linear")
                    })
                    == "triangular",
            }),
        }
    }

    pub(crate) fn locate_offset(&self) -> [i32; 3] {
        match self {
            StructurePlacement::RandomSpread(p) => p.locate_offset,
            StructurePlacement::ConcentricRings(p) => p.locate_offset,
        }
    }

    pub(crate) fn locate_pos(&self, cx: i32, cz: i32) -> [i32; 3] {
        let o = self.locate_offset();
        [cx * 16 + o[0], o[1], cz * 16 + o[2]]
    }
}

fn frequency_reducer(
    method: FrequencyReduction,
    seed: i64,
    salt: i32,
    source_x: i32,
    source_z: i32,
    probability: f32,
) -> bool {
    match method {
        FrequencyReduction::Default => {
            let mut r = LegacyRandom::new(0);
            r.set_large_feature_with_salt(seed, source_x, source_z, salt);
            r.next_float() < probability
        }
        FrequencyReduction::LegacyType1 => {
            let cx = source_x >> 4;
            let cz = source_z >> 4;
            let mut r = LegacyRandom::new(0);
            r.set_seed(((cx ^ (cz << 4)) as i64) ^ seed);
            r.next_int();
            r.next_int_bound((1.0f32 / probability) as i32) == 0
        }
        FrequencyReduction::LegacyType2 => {
            let mut r = LegacyRandom::new(0);
            r.set_large_feature_with_salt(seed, source_x, source_z, 10387320);
            r.next_float() < probability
        }
        FrequencyReduction::LegacyType3 => {
            let mut r = LegacyRandom::new(0);
            r.set_large_feature_seed(seed, source_x, source_z);
            r.next_double() < probability as f64
        }
    }
}

impl RandomSpreadPlacement {
    fn potential_structure_chunk(&self, seed: i64, source_x: i32, source_z: i32) -> (i32, i32) {
        let grid_x = floor_div_i32(source_x, self.spacing);
        let grid_z = floor_div_i32(source_z, self.spacing);
        let mut r = LegacyRandom::new(0);
        r.set_large_feature_with_salt(seed, grid_x, grid_z, self.salt);
        let limit = self.spacing - self.separation;
        let spread_x = if self.triangular {
            (r.next_int_bound(limit) + r.next_int_bound(limit)) / 2
        } else {
            r.next_int_bound(limit)
        };
        let spread_z = if self.triangular {
            (r.next_int_bound(limit) + r.next_int_bound(limit)) / 2
        } else {
            r.next_int_bound(limit)
        };
        (
            grid_x * self.spacing + spread_x,
            grid_z * self.spacing + spread_z,
        )
    }

    fn is_placement_chunk(&self, seed: i64, x: i32, z: i32) -> bool {
        let (px, pz) = self.potential_structure_chunk(seed, x, z);
        px == x && pz == z
    }

    fn apply_additional_chunk_restrictions(&self, seed: i64, x: i32, z: i32) -> bool {
        self.frequency.partial_cmp(&1.0f32) != Some(core::cmp::Ordering::Less)
            || frequency_reducer(self.frequency_method, seed, self.salt, x, z, self.frequency)
    }

    fn is_structure_chunk(
        &self,
        registry: &StructureRegistry,
        seed: i64,
        x: i32,
        z: i32,
        stronghold_rings: Option<&Vec<(i32, i32)>>,
    ) -> bool {
        if !(self.is_placement_chunk(seed, x, z)
            && self.apply_additional_chunk_restrictions(seed, x, z))
        {
            return false;
        }
        if let Some((other, count)) = &self.exclusion {
            if let Some(set) = registry.sets_by_name.get(other) {
                for test_x in (x - count)..=(x + count) {
                    for test_z in (z - count)..=(z + count) {
                        if set.placement.is_structure_chunk(
                            registry,
                            seed,
                            test_x,
                            test_z,
                            stronghold_rings,
                        ) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}

impl ConcentricRingsPlacement {
    fn apply_additional_chunk_restrictions(&self, seed: i64, x: i32, z: i32) -> bool {
        self.frequency.partial_cmp(&1.0f32) != Some(core::cmp::Ordering::Less)
            || frequency_reducer(self.frequency_method, seed, self.salt, x, z, self.frequency)
    }
}

impl StructurePlacement {
    pub(crate) fn is_structure_chunk(
        &self,
        registry: &StructureRegistry,
        seed: i64,
        x: i32,
        z: i32,
        stronghold_rings: Option<&Vec<(i32, i32)>>,
    ) -> bool {
        match self {
            StructurePlacement::RandomSpread(p) => {
                p.is_structure_chunk(registry, seed, x, z, stronghold_rings)
            }
            StructurePlacement::ConcentricRings(p) => {
                p.apply_additional_chunk_restrictions(seed, x, z)
                    && stronghold_rings
                        .map(|pos| pos.contains(&(x, z)))
                        .unwrap_or(false)
            }
        }
    }
}
