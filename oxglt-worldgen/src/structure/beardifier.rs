//! Structure terrain blending (`Beardifier`).

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::math::{fast_inv_sqrt_f64, length_squared_f32, sqrt_f32};

use super::bbox::BBox;
use super::piece::StructurePiece;
use super::registry::TerrainAdjustment;
use super::structures::StructureStart;

const BEARD_KERNEL_BYTES: &[u8] = include_bytes!("../../data/beard_kernel.bin");

#[inline]
fn beard_kernel_value(xi: i32, yi: i32, zi: i32) -> f32 {
    let idx = ((zi * 24 * 24 + xi * 24 + yi) * 4) as usize;
    f32::from_le_bytes([
        BEARD_KERNEL_BYTES[idx],
        BEARD_KERNEL_BYTES[idx + 1],
        BEARD_KERNEL_BYTES[idx + 2],
        BEARD_KERNEL_BYTES[idx + 3],
    ])
}

#[derive(Clone, Debug)]
pub struct Rigid {
    bbox: BBox,
    terrain_adjustment: TerrainAdjustment,
    ground_level_delta: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Junction {
    source_x: i32,
    source_ground_y: i32,
    source_z: i32,
}

pub struct Beardifier {
    pieces: Vec<Rigid>,
    junctions: Vec<Junction>,
    affected_box: Option<BBox>,
}

impl Beardifier {
    fn empty() -> Self {
        Self {
            pieces: Vec::new(),
            junctions: Vec::new(),
            affected_box: None,
        }
    }

    pub(crate) fn for_structures_in_chunk(
        starts: &[Rc<StructureStart>],
        chunk_x: i32,
        chunk_z: i32,
    ) -> Self {
        let filtered: Vec<&Rc<StructureStart>> = starts
            .iter()
            .filter(|s| s.structure.terrain_adaptation != TerrainAdjustment::None)
            .collect();
        if filtered.is_empty() {
            return Self::empty();
        }
        let chunk_start_x = chunk_x * 16;
        let chunk_start_z = chunk_z * 16;
        let mut rigids = Vec::new();
        let mut junctions = Vec::new();
        let mut any_box: Option<BBox> = None;
        let include = |bb: &BBox, any: &mut Option<BBox>| {
            *any = Some(match *any {
                None => *bb,
                Some(mut b) => {
                    b.encapsulate(bb);
                    b
                }
            });
        };
        for start in filtered {
            let terrain = start.structure.terrain_adaptation;
            for piece in &start.pieces {
                if !piece.is_close_to_chunk(chunk_x, chunk_z, 12) {
                    continue;
                }
                if let StructurePiece::Jigsaw(jp) = piece {
                    if jp.element.projection() == super::pools::Projection::Rigid {
                        rigids.push(Rigid {
                            bbox: jp.bbox,
                            terrain_adjustment: terrain,
                            ground_level_delta: jp.ground_level_delta,
                        });
                        include(&jp.bbox, &mut any_box);
                    }
                    for j in &jp.junctions {
                        let jx = j.source_x;
                        let jz = j.source_z;
                        if jx > chunk_start_x - 12
                            && jz > chunk_start_z - 12
                            && jx < chunk_start_x + 15 + 12
                            && jz < chunk_start_z + 15 + 12
                        {
                            junctions.push(Junction {
                                source_x: jx,
                                source_ground_y: j.source_ground_y,
                                source_z: jz,
                            });
                            let jb =
                                BBox::new(jx, j.source_ground_y, jz, jx, j.source_ground_y, jz);
                            include(&jb, &mut any_box);
                        }
                    }
                } else {
                    let bb = piece.bbox();
                    rigids.push(Rigid {
                        bbox: bb,
                        terrain_adjustment: terrain,
                        ground_level_delta: 0,
                    });
                    include(&bb, &mut any_box);
                }
            }
        }
        match any_box {
            None => Self::empty(),
            Some(b) => Self {
                pieces: rigids,
                junctions,
                affected_box: Some(b.inflated_by(24)),
            },
        }
    }

    #[inline]
    pub(crate) fn sample_value(&self, x: i32, y: i32, z: i32) -> f32 {
        if let Some(bb) = self.affected_box {
            if bb.is_inside(x, y, z) {
                return self.sample_value_unchecked(x, y, z);
            }
        }
        0.0
    }

    fn sample_value_unchecked(&self, bx: i32, by: i32, bz: i32) -> f32 {
        let mut noise_value = 0.0f32;
        for rigid in &self.pieces {
            let box_ = rigid.bbox;
            let dx = 0.max((box_.min_x - bx).max(bx - box_.max_x));
            let dz = 0.max((box_.min_z - bz).max(bz - box_.max_z));
            let ground_y = box_.min_y + rigid.ground_level_delta;
            let dy_to_ground = by - ground_y;
            let dy = match rigid.terrain_adjustment {
                TerrainAdjustment::None => 0,
                TerrainAdjustment::Bury | TerrainAdjustment::BeardThin => dy_to_ground,
                TerrainAdjustment::BeardBox => 0.max((ground_y - by).max(by - box_.max_y)),
                TerrainAdjustment::Encapsulate => 0.max((box_.min_y - by).max(by - box_.max_y)),
            };
            let contrib = match rigid.terrain_adjustment {
                TerrainAdjustment::None => 0.0,
                TerrainAdjustment::Bury => {
                    get_bury_contribution(dx as f32, dy as f32 / 2.0, dz as f32)
                }
                TerrainAdjustment::BeardThin | TerrainAdjustment::BeardBox => {
                    get_beard_contribution(dx, dy, dz, dy_to_ground) * 0.8
                }
                TerrainAdjustment::Encapsulate => {
                    get_bury_contribution(dx as f32 / 2.0, dy as f32 / 2.0, dz as f32 / 2.0) * 0.8
                }
            };
            noise_value += contrib;
        }
        for j in &self.junctions {
            let dx = bx - j.source_x;
            let dy = by - j.source_ground_y;
            let dz = bz - j.source_z;
            noise_value += get_beard_contribution(dx, dy, dz, dy) * 0.4;
        }
        noise_value
    }
}

fn get_bury_contribution(dx: f32, dy: f32, dz: f32) -> f32 {
    let distance_sq = length_squared_f32(dx, dy, dz);
    if distance_sq >= 36.0 {
        0.0
    } else {
        1.0 - sqrt_f32(distance_sq) / 6.0
    }
}

fn get_beard_contribution(dx: i32, dy: i32, dz: i32, y_to_ground: i32) -> f32 {
    let xi = dx + 12;
    let yi = dy + 12;
    let zi = dz + 12;
    if !(0..24).contains(&xi) || !(0..24).contains(&yi) || !(0..24).contains(&zi) {
        return 0.0;
    }
    let dy_with_offset = y_to_ground as f32 + 0.5;
    let distance_sq = length_squared_f32(dx as f32, dy_with_offset, dz as f32);
    let value = -dy_with_offset * (fast_inv_sqrt_f64((distance_sq / 2.0) as f64) as f32) / 2.0;
    value * beard_kernel_value(xi, yi, zi)
}
