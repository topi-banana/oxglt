use std::collections::BTreeSet;

use super::*;
use crate::texture::{fallback_texture, missing_texture, normalize_resloc};

fn needed(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|s| s.to_string()).collect()
}

#[test]
fn builds_fallback_atlas_without_pack() {
    let ctx = egui::Context::default();
    let keys = needed(&["minecraft:block/stone", "minecraft:item/redstone"]);
    let atlas = Atlas::build(&ctx, None, &keys);
    assert_eq!(atlas.packed_textures.len(), 0);
    assert_eq!(atlas.fallback_textures.len(), 2);
    assert!(atlas.errors.is_empty());
    for key in &keys {
        let sprite = atlas.sprites.get(key).expect("sprite present");
        assert!(sprite.min.x >= 0.0 && sprite.max.x <= 1.0);
        assert!(sprite.min.y >= 0.0 && sprite.max.y <= 1.0);
        assert!(sprite.width() > 0.0 && sprite.height() > 0.0);
        assert_eq!(atlas.sources.get(key), Some(&TextureSource::Fallback));
    }
    let [w, h] = atlas.handle.resolution();
    assert!(w.is_power_of_two());
    assert!(h.is_power_of_two());
    // Sprites must not overlap within the atlas.
    let mut rects: Vec<Rect> = atlas.sprites.values().copied().collect();
    rects.sort_by(|a, b| a.min.x.partial_cmp(&b.min.x).unwrap());
    for pair in rects.windows(2) {
        assert!(
            pair[0].max.x <= pair[1].min.x
                || pair[0].max.y <= pair[1].min.y
                || pair[1].max.y <= pair[0].min.y,
            "overlapping atlas sprites: {:?} {:?}",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn fallback_textures_are_valid_and_deterministic() {
    let stone_a = fallback_texture("minecraft:block/stone");
    let stone_b = fallback_texture("block/stone");
    assert_eq!((stone_a.width, stone_a.height), (16, 16));
    assert_eq!(stone_a.rgba, stone_b.rgba);
    assert!((0..stone_a.rgba.len() / 4).all(|i| stone_a.rgba[i * 4 + 3] == 255));

    let torch = fallback_texture("minecraft:block/redstone_torch");
    assert!((0..torch.rgba.len() / 4).any(|i| torch.rgba[i * 4 + 3] == 0));
    assert!((0..torch.rgba.len() / 4).any(|i| torch.rgba[i * 4 + 3] == 255));

    let unknown = fallback_texture("minecraft:block/does_not_exist");
    assert_eq!(unknown.rgba, missing_texture().rgba);
    assert_eq!(normalize_resloc("mypack:block/foo"), "block/foo");
    assert_eq!(normalize_resloc("block/foo"), "block/foo");
}

#[test]
fn loads_pack_textures_and_falls_back_only_for_missing_ones() {
    let dir = std::env::temp_dir().join(format!("oxglt-atlas-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/minecraft/textures/block")).unwrap();
    std::fs::write(
        dir.join("pack.mcmeta"),
        r#"{"pack":{"pack_format":15,"description":"Atlas Test"}}"#,
    )
    .unwrap();
    // 16x16 grey PNG.
    let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([128, 128, 128, 255]));
    img.save(dir.join("assets/minecraft/textures/block/stone.png"))
        .unwrap();

    let pack = ResourcePack::open(&dir).unwrap();
    let ctx = egui::Context::default();
    let keys = needed(&["minecraft:block/stone", "minecraft:block/smooth_stone"]);
    let atlas = Atlas::build(&ctx, Some(&pack), &keys);
    assert_eq!(
        atlas.sources.get("minecraft:block/stone"),
        Some(&TextureSource::Pack)
    );
    assert_eq!(
        atlas.sources.get("minecraft:block/smooth_stone"),
        Some(&TextureSource::Fallback)
    );
    assert_eq!(atlas.packed_textures, vec!["minecraft:block/stone"]);
    assert_eq!(
        atlas.fallback_textures,
        vec!["minecraft:block/smooth_stone"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn next_pow2_rounds_up() {
    assert_eq!(next_pow2(0), 1);
    assert_eq!(next_pow2(1), 1);
    assert_eq!(next_pow2(2), 2);
    assert_eq!(next_pow2(3), 4);
    assert_eq!(next_pow2(17), 32);
    assert_eq!(next_pow2(1024), 1024);
}
