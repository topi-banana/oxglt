//! Texture loading and atlas packing.
//!
//! Every texture referenced by a baked model is read from the active resource
//! pack when present, otherwise replaced by the built-in fallback art. All
//! sprites are packed into one nearest-filtered egui texture so the whole
//! scene can be drawn as a single sorted textured mesh.

use std::collections::{BTreeSet, HashMap};

use eframe::egui::{self, ColorImage, Rect, TextureHandle, TextureOptions, pos2};

use crate::{
    resource_pack::ResourcePack,
    texture::{TextureImage, fallback_texture},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureSource {
    Pack,
    Fallback,
}

pub struct Atlas {
    pub handle: TextureHandle,
    /// Normalized UV rectangle (already inset to texel centers) per resloc.
    pub sprites: HashMap<String, Rect>,
    pub sources: HashMap<String, TextureSource>,
    pub packed_textures: Vec<String>,
    pub fallback_textures: Vec<String>,
    pub errors: Vec<String>,
}

impl Atlas {
    pub fn build(
        ctx: &egui::Context,
        pack: Option<&ResourcePack>,
        needed: &BTreeSet<String>,
    ) -> Self {
        let mut images: Vec<(String, TextureImage, TextureSource)> = Vec::new();
        let mut errors = Vec::new();
        let mut fallback_textures = Vec::new();
        let mut packed_textures = Vec::new();
        let mut sources = HashMap::new();

        for key in needed {
            let mut used: Option<(TextureImage, TextureSource)> = None;
            if let Some(pack) = pack {
                match pack.read_texture(key) {
                    Ok(Some(img)) => used = Some((img, TextureSource::Pack)),
                    Ok(None) => {}
                    Err(err) => {
                        errors.push(err);
                    }
                }
            }
            let (img, src) = used.unwrap_or_else(|| {
                let img = fallback_texture(key);
                (img, TextureSource::Fallback)
            });
            match src {
                TextureSource::Pack => packed_textures.push(key.clone()),
                TextureSource::Fallback => fallback_textures.push(key.clone()),
            }
            sources.insert(key.clone(), src);
            images.push((key.clone(), img, src));
        }

        if images.is_empty() {
            images.push((
                "minecraft:block/missingno".to_string(),
                fallback_texture("minecraft:block/missingno"),
                TextureSource::Fallback,
            ));
            fallback_textures.push("minecraft:block/missingno".to_string());
            sources.insert(
                "minecraft:block/missingno".to_string(),
                TextureSource::Fallback,
            );
        }

        let max_side = ctx.input(|i| i.max_texture_side).clamp(256, 4096) as u32;

        let (atlas_img, placements) = loop {
            match pack_atlas(&images, max_side) {
                Some(result) => break result,
                None => {
                    // Downscale every overly large sprite by half and retry.
                    for (_, img, _) in &mut images {
                        if img.width > 1 || img.height > 1 {
                            *img = img.downscale(2);
                        }
                    }
                }
            }
        };

        let (width, height) = (atlas_img.width, atlas_img.height);
        let color_image =
            ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &atlas_img.rgba);
        let handle = ctx.load_texture("oxglt_block_atlas", color_image, TextureOptions::NEAREST);

        let mut sprites = HashMap::new();
        for (key, (x, y, w, h)) in placements {
            let u_min = (x as f32 + 0.5) / width as f32;
            let v_min = (y as f32 + 0.5) / height as f32;
            let u_max = ((x + w) as f32 - 0.5) / width as f32;
            let v_max = ((y + h) as f32 - 0.5) / height as f32;
            sprites.insert(
                key,
                Rect::from_min_max(pos2(u_min, v_min), pos2(u_max, v_max)),
            );
        }

        Self {
            handle,
            sprites,
            sources,
            packed_textures,
            fallback_textures,
            errors,
        }
    }
}

fn next_pow2(mut v: u32) -> u32 {
    if v <= 1 {
        return 1;
    }
    v -= 1;
    v |= v >> 1;
    v |= v >> 2;
    v |= v >> 4;
    v |= v >> 8;
    v |= v >> 16;
    v + 1
}

type AtlasPlacement = (String, (u32, u32, u32, u32));

fn pack_atlas(
    images: &[(String, TextureImage, TextureSource)],
    max_side: u32,
) -> Option<(TextureImage, Vec<AtlasPlacement>)> {
    let pad = 1u32;
    let total_area: u64 = images
        .iter()
        .map(|(_, img, _)| (img.width as u64 + pad as u64) * (img.height as u64 + pad as u64))
        .sum();
    let max_w = images
        .iter()
        .map(|(_, img, _)| img.width)
        .max()
        .unwrap_or(1);

    let mut order: Vec<usize> = (0..images.len()).collect();
    order.sort_by_key(|&i| {
        let img = &images[i].1;
        (
            std::cmp::Reverse(img.height),
            std::cmp::Reverse(img.width),
            i,
        )
    });

    let mut width = next_pow2(max_w.max((total_area as f64).sqrt().ceil() as u32).max(16))
        .min(max_side)
        .max(max_w);
    if width > max_side {
        return None;
    }

    loop {
        let mut x = 0u32;
        let mut y = 0u32;
        let mut row_height = 0u32;
        let mut placements: Vec<(String, (u32, u32, u32, u32))> = Vec::with_capacity(images.len());
        let mut ok = true;
        for &i in &order {
            let (key, img, _) = &images[i];
            if x + img.width > width {
                x = 0;
                y += row_height + pad;
                row_height = 0;
            }
            if y + img.height > max_side || x + img.width > width {
                ok = false;
                break;
            }
            placements.push((key.clone(), (x, y, img.width, img.height)));
            x += img.width + pad;
            row_height = row_height.max(img.height);
        }
        if ok {
            let used_height = y + row_height;
            let height = next_pow2(used_height.max(16)).min(max_side);
            if used_height <= height {
                let mut rgba = vec![0u8; (width * height * 4) as usize];
                for (key, (px, py, w, h)) in &placements {
                    let Some((_, img, _)) = images.iter().find(|(k, _, _)| k == key) else {
                        continue;
                    };
                    for row in 0..*h {
                        let src_start = (row * img.width * 4) as usize;
                        let src_end = src_start + (*w * 4) as usize;
                        let dst_start = (((py + row) * width + px) * 4) as usize;
                        rgba[dst_start..dst_start + (*w * 4) as usize]
                            .copy_from_slice(&img.rgba[src_start..src_end]);
                    }
                }
                return Some((TextureImage::new(width, height, rgba), placements));
            }
        }
        if width < max_side {
            let next = next_pow2(width * 2);
            if next <= max_side && next > width {
                width = next;
                continue;
            }
        }
        return None;
    }
}

#[cfg(test)]
mod tests;
