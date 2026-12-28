//! Built-in procedural fallback textures used when no resource pack is
//! loaded, or when a pack does not override a texture.

use alloc::{
    string::{String, ToString},
    vec,
};

use crate::pack::TextureImage;

fn hash2(x: u32, y: u32, seed: u32) -> u32 {
    let mut h =
        x.wrapping_mul(0x9E37_79B9) ^ y.wrapping_mul(0x85EB_CA6B) ^ seed.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

fn blank(size: u32) -> crate::pack::TextureImage {
    crate::pack::TextureImage::new(size, size, vec![0; (size * size * 4) as usize])
}

fn put(img: &mut TextureImage, x: u32, y: u32, c: [u8; 4]) {
    if x >= img.width || y >= img.height {
        return;
    }
    let i = ((y * img.width + x) * 4) as usize;
    img.rgba[i..i + 4].copy_from_slice(&c);
}

fn fill_rect(img: &mut TextureImage, x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 4]) {
    for y in y0..y1.min(img.height) {
        for x in x0..x1.min(img.width) {
            put(img, x, y, c);
        }
    }
}

fn scaled(img: &TextureImage, x: u32, y: u32) -> (u32, u32) {
    (
        (x * img.width / 16).min(img.width - 1),
        (y * img.height / 16).min(img.height - 1),
    )
}

fn set16(img: &mut TextureImage, x: u32, y: u32, c: [u8; 4]) {
    if img.width == 16 && img.height == 16 {
        put(img, x, y, c);
    } else {
        let (px, py) = scaled(img, x, y);
        put(img, px, py, c);
    }
}

fn set16_rect(img: &mut TextureImage, x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 4]) {
    for y in y0..y1 {
        for x in x0..x1 {
            set16(img, x, y, c);
        }
    }
}

fn noisy(img: &mut TextureImage, base: [i16; 3], seed: u32) {
    for y in 0..img.height {
        for x in 0..img.width {
            let n = (hash2(x, y, seed) % 21) as i16 - 10;
            let c = [
                (base[0] + n).clamp(0, 255) as u8,
                (base[1] + n).clamp(0, 255) as u8,
                (base[2] + n).clamp(0, 255) as u8,
                255,
            ];
            put(img, x, y, c);
        }
    }
}

/// Generates a 16x16 pixel-art stand-in for the given resource location
/// (e.g. `minecraft:block/stone`). Unknown textures become a magenta checker.
pub fn fallback_texture(resloc: &str) -> crate::pack::TextureImage {
    let path = normalize_resloc(resloc);
    let name = path.rsplit('/').next().unwrap_or(&path);
    match name {
        "stone" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [128, 128, 128], 1);
            for x in 0..16 {
                for y in 0..16 {
                    let h = hash2(x / 2, y / 2, 7) % 17;
                    if h == 0 {
                        put(&mut img, x, y, [104, 104, 104, 255]);
                    }
                }
            }
            img
        }
        "smooth_stone" | "smooth_stone_slab_side" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [162, 162, 162], 2);
            for i in 0..16 {
                put(&mut img, i, 0, [112, 112, 112, 255]);
                put(&mut img, i, 15, [112, 112, 112, 255]);
                put(&mut img, 0, i, [112, 112, 112, 255]);
                put(&mut img, 15, i, [112, 112, 112, 255]);
            }
            img
        }
        "oak_planks" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            for y in 0..16u32 {
                for x in 0..16u32 {
                    let n = (hash2(x / 2, y, 11) % 17) as i16 - 8;
                    let grain = if (x + y * 3) % 7 == 0 { -12 } else { 0 };
                    put(
                        &mut img,
                        x,
                        y,
                        [
                            (166 + n + grain).clamp(0, 255) as u8,
                            (133 + n + grain).clamp(0, 255) as u8,
                            (82 + n + grain).clamp(0, 255) as u8,
                            255,
                        ],
                    );
                }
            }
            for y in [3, 7, 11, 15] {
                for x in 0..16 {
                    put(&mut img, x, y, [112, 86, 50, 255]);
                }
            }
            for row in 0..4 {
                let sx = if row % 2 == 0 { 4 } else { 11 };
                let y0 = row * 4;
                for y in y0..(y0 + 3).min(16) {
                    put(&mut img, sx, y, [112, 86, 50, 255]);
                }
            }
            img
        }
        "bricks" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            fill_rect(&mut img, 0, 0, 16, 16, [170, 164, 154, 255]);
            for row in 0..4u32 {
                let y0 = row * 4;
                let offset = if row % 2 == 0 { 0 } else { 4 };
                for brick in 0..4u32 {
                    let x0 = (brick * 8 + offset) % 16;
                    for y in y0..(y0 + 3).min(16) {
                        for dx in 0..7u32 {
                            let x = (x0 + dx) % 16;
                            let n = (hash2(x, y, 13) % 19) as i16 - 9;
                            put(
                                &mut img,
                                x,
                                y,
                                [
                                    (152 + n).clamp(0, 255) as u8,
                                    (74 + n / 2).clamp(0, 255) as u8,
                                    (58 + n / 2).clamp(0, 255) as u8,
                                    255,
                                ],
                            );
                        }
                    }
                }
            }
            img
        }
        "bedrock" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [72, 72, 74], 17);
            for x in 0..16 {
                for y in 0..16 {
                    let h = hash2(x / 2, y / 2, 19) % 11;
                    if h < 3 {
                        let c = if h == 0 { 38 } else { 104 };
                        put(&mut img, x, y, [c, c, c, 255]);
                    }
                }
            }
            img
        }
        "redstone" => {
            // Vanilla item sprite for redstone dust (item/redstone.png).
            let mut img = blank(16);
            let pts = [
                (5, 9),
                (6, 9),
                (7, 9),
                (8, 9),
                (9, 9),
                (10, 9),
                (4, 10),
                (5, 10),
                (6, 10),
                (7, 10),
                (8, 10),
                (9, 10),
                (10, 10),
                (11, 10),
                (4, 11),
                (5, 11),
                (6, 11),
                (7, 11),
                (8, 11),
                (9, 11),
                (10, 11),
                (11, 11),
                (5, 12),
                (6, 12),
                (7, 12),
                (8, 12),
                (9, 12),
                (10, 12),
                (6, 13),
                (7, 13),
                (8, 13),
                (9, 13),
                (7, 8),
                (8, 8),
            ];
            for (i, (x, y)) in pts.iter().enumerate() {
                let shade = match (i * 7) % 5 {
                    0 => 210,
                    1 => 70,
                    2 => 150,
                    3 => 44,
                    _ => 110,
                };
                set16(&mut img, *x, *y, [shade, 12, 10, 255]);
            }
            for (x, y) in [(6, 10), (8, 11), (7, 12), (9, 10), (5, 11)] {
                set16(&mut img, x, y, [255, 78, 52, 255]);
            }
            img
        }
        "redstone_block" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [122, 24, 18], 97);
            // Dark seams framing four compact redstone clusters.
            for i in 0..16 {
                set16(&mut img, 7, i, [78, 14, 12, 255]);
                set16(&mut img, 8, i, [86, 16, 14, 255]);
                set16(&mut img, i, 7, [78, 14, 12, 255]);
                set16(&mut img, i, 8, [86, 16, 14, 255]);
            }
            for &(ox, oy) in &[(0u32, 0u32), (9, 0), (0, 9), (9, 9)] {
                set16_rect(&mut img, ox + 2, oy + 2, ox + 5, oy + 5, [170, 36, 26, 255]);
                set16_rect(&mut img, ox + 2, oy + 2, ox + 4, oy + 4, [214, 58, 38, 255]);
                set16(&mut img, ox + 3, oy + 3, [252, 104, 68, 255]);
                set16(&mut img, ox + 1, oy + 3, [146, 28, 22, 255]);
                set16(&mut img, ox + 3, oy + 1, [146, 28, 22, 255]);
            }
            img
        }
        "redstone_torch" | "redstone_torch_off" => {
            let on = name == "redstone_torch";
            let mut img = blank(16);
            // stick
            set16_rect(&mut img, 7, 8, 9, 16, [116, 68, 42, 255]);
            set16_rect(&mut img, 7, 9, 8, 15, [148, 92, 58, 255]);
            if on {
                set16_rect(&mut img, 6, 5, 10, 9, [176, 28, 22, 255]);
                set16_rect(&mut img, 7, 5, 9, 8, [255, 86, 48, 255]);
                set16(&mut img, 7, 6, [255, 214, 150, 255]);
                set16(&mut img, 8, 6, [255, 160, 96, 255]);
            } else {
                set16_rect(&mut img, 7, 6, 9, 9, [92, 20, 18, 255]);
                set16_rect(&mut img, 7, 7, 8, 9, [122, 34, 28, 255]);
            }
            img
        }
        "redstone_dust_dot" => {
            let mut img = blank(16);
            let pts = [
                (6, 5),
                (7, 5),
                (8, 5),
                (9, 5),
                (5, 6),
                (6, 6),
                (7, 6),
                (8, 6),
                (9, 6),
                (10, 6),
                (5, 7),
                (6, 7),
                (7, 7),
                (8, 7),
                (9, 7),
                (10, 7),
                (5, 8),
                (6, 8),
                (7, 8),
                (8, 8),
                (9, 8),
                (10, 8),
                (6, 9),
                (7, 9),
                (8, 9),
                (9, 9),
                (6, 10),
                (7, 10),
                (8, 10),
                (9, 10),
                (7, 11),
                (8, 11),
            ];
            for (i, (x, y)) in pts.iter().enumerate() {
                let v = 190 + ((i * 37) % 60) as u8;
                set16(&mut img, *x, *y, [v, v, v, 255]);
            }
            img
        }
        "redstone_dust_line0" | "redstone_dust_line1" => {
            let mut img = blank(16);
            for y in 0..16u32 {
                let wiggle = match (y + if name.ends_with('1') { 3 } else { 0 }) % 5 {
                    0 => 0,
                    1 => 0,
                    2 => 1,
                    3 => 0,
                    _ => 0,
                };
                for dx in 0..4u32 {
                    if dx == 0 || dx == 3 {
                        continue;
                    }
                    let v = 200 + ((y * 29 + dx * 17) % 50) as u8;
                    set16(&mut img, 6 + wiggle + dx, y, [v, v, v, 255]);
                }
            }
            img
        }
        "redstone_dust_overlay" => blank(16),
        "repeater" | "repeater_on" | "comparator" | "comparator_on" => {
            let on = name.ends_with("_on");
            let comparator = name.starts_with("comparator");
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [158, 158, 158], 23);
            for i in 0..16 {
                put(&mut img, i, 0, [104, 104, 104, 255]);
                put(&mut img, i, 15, [104, 104, 104, 255]);
                put(&mut img, 0, i, [104, 104, 104, 255]);
                put(&mut img, 15, i, [104, 104, 104, 255]);
            }
            let wire = if on {
                [236, 38, 28, 255]
            } else {
                [86, 16, 14, 255]
            };
            if comparator {
                // three input direction tracks and the front torch notch
                for y in 2..12 {
                    set16(&mut img, 7, y, wire);
                    set16(&mut img, 8, y, wire);
                }
                set16_rect(&mut img, 4, 10, 6, 12, wire);
                set16_rect(&mut img, 10, 10, 12, 12, wire);
            } else {
                for y in 2..14 {
                    set16(&mut img, 7, y, wire);
                    set16(&mut img, 8, y, wire);
                }
            }
            let torch = if on {
                [255, 120, 52, 255]
            } else {
                [104, 30, 26, 255]
            };
            set16_rect(&mut img, 6, 4, 10, 8, torch);
            if !comparator {
                set16_rect(&mut img, 6, 10, 10, 14, torch);
            }
            img
        }
        "observer_side" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [92, 94, 100], 31);
            for i in 0..16 {
                put(&mut img, i, 0, [48, 50, 55, 255]);
                put(&mut img, i, 15, [48, 50, 55, 255]);
                put(&mut img, 0, i, [48, 50, 55, 255]);
                put(&mut img, 15, i, [48, 50, 55, 255]);
            }
            set16_rect(&mut img, 2, 2, 14, 3, [62, 65, 71, 255]);
            set16_rect(&mut img, 2, 13, 14, 14, [62, 65, 71, 255]);
            for (x, y) in [(2, 2), (13, 2), (2, 13), (13, 13)] {
                set16(&mut img, x, y, [138, 142, 150, 255]);
            }
            img
        }
        "observer_top" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [82, 84, 90], 37);
            for i in 0..16 {
                put(&mut img, i, 0, [44, 46, 51, 255]);
                put(&mut img, i, 15, [44, 46, 51, 255]);
                put(&mut img, 0, i, [44, 46, 51, 255]);
                put(&mut img, 15, i, [44, 46, 51, 255]);
            }
            set16_rect(&mut img, 4, 4, 12, 5, [116, 118, 126, 255]);
            set16_rect(&mut img, 4, 11, 12, 12, [116, 118, 126, 255]);
            set16_rect(&mut img, 4, 4, 5, 12, [116, 118, 126, 255]);
            set16_rect(&mut img, 11, 4, 12, 12, [116, 118, 126, 255]);
            set16_rect(&mut img, 7, 7, 9, 9, [40, 42, 46, 255]);
            img
        }
        "observer_front" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [104, 106, 112], 41);
            for i in 0..16 {
                put(&mut img, i, 0, [50, 52, 57, 255]);
                put(&mut img, i, 15, [50, 52, 57, 255]);
                put(&mut img, 0, i, [50, 52, 57, 255]);
                put(&mut img, 15, i, [50, 52, 57, 255]);
            }
            // the observer's "face": two recessed eyes
            set16_rect(&mut img, 3, 4, 7, 8, [36, 38, 42, 255]);
            set16_rect(&mut img, 9, 4, 13, 8, [36, 38, 42, 255]);
            set16_rect(&mut img, 4, 5, 6, 7, [188, 48, 36, 255]);
            set16_rect(&mut img, 10, 5, 12, 7, [188, 48, 36, 255]);
            set16(&mut img, 4, 5, [255, 190, 110, 255]);
            set16(&mut img, 10, 5, [255, 190, 110, 255]);
            set16_rect(&mut img, 6, 11, 10, 12, [40, 42, 46, 255]);
            img
        }
        "observer_back" | "observer_back_on" => {
            let on = name.ends_with("_on");
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [88, 90, 96], 43);
            for i in 0..16 {
                put(&mut img, i, 0, [48, 50, 55, 255]);
                put(&mut img, i, 15, [48, 50, 55, 255]);
                put(&mut img, 0, i, [48, 50, 55, 255]);
                put(&mut img, 15, i, [48, 50, 55, 255]);
            }
            let dot = if on {
                [255, 86, 40, 255]
            } else {
                [92, 24, 22, 255]
            };
            set16_rect(&mut img, 5, 5, 11, 11, [44, 46, 50, 255]);
            set16_rect(&mut img, 6, 6, 10, 10, dot);
            if on {
                set16_rect(&mut img, 7, 7, 9, 9, [255, 214, 140, 255]);
            }
            img
        }
        "piston_top" | "piston_top_sticky" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [176, 140, 88], 47);
            for i in 0..16 {
                put(&mut img, i, 0, [92, 68, 42, 255]);
                put(&mut img, i, 15, [92, 68, 42, 255]);
                put(&mut img, 0, i, [92, 68, 42, 255]);
                put(&mut img, 15, i, [92, 68, 42, 255]);
            }
            // wooden plate seams
            for i in 1..15 {
                set16(&mut img, i, 5, [130, 100, 58, 255]);
                set16(&mut img, i, 10, [130, 100, 58, 255]);
            }
            if name == "piston_top_sticky" {
                set16_rect(&mut img, 3, 3, 13, 13, [122, 190, 84, 255]);
                set16_rect(&mut img, 4, 4, 12, 12, [150, 214, 104, 255]);
                for (x, y) in [(4, 5), (11, 4), (5, 11), (10, 10), (8, 7)] {
                    set16(&mut img, x, y, [196, 236, 140, 255]);
                }
            }
            img
        }
        "piston_side" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [120, 118, 112], 53);
            for i in 0..16 {
                put(&mut img, i, 0, [58, 56, 54, 255]);
                put(&mut img, i, 15, [58, 56, 54, 255]);
                put(&mut img, 0, i, [58, 56, 54, 255]);
                put(&mut img, 15, i, [58, 56, 54, 255]);
            }
            for x in 2..14 {
                for y in 2..5 {
                    put(&mut img, x, y, [160, 126, 78, 255]);
                }
                for y in 11..14 {
                    put(&mut img, x, y, [160, 126, 78, 255]);
                }
            }
            img
        }
        "piston_bottom" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [92, 90, 86], 59);
            for i in 0..16 {
                put(&mut img, i, 0, [48, 46, 44, 255]);
                put(&mut img, i, 15, [48, 46, 44, 255]);
                put(&mut img, 0, i, [48, 46, 44, 255]);
                put(&mut img, 15, i, [48, 46, 44, 255]);
            }
            set16_rect(&mut img, 6, 6, 10, 10, [66, 64, 60, 255]);
            img
        }
        "piston_inner" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [96, 82, 66], 61);
            for y in 0..16 {
                set16_rect(&mut img, 6, y, 10, y + 1, [132, 112, 86, 255]);
            }
            for i in 0..16 {
                put(&mut img, i, 0, [58, 48, 38, 255]);
                put(&mut img, i, 15, [58, 48, 38, 255]);
            }
            img
        }
        "glass" => {
            let mut img = blank(16);
            let rows = [
                "###############o",
                "#..............o",
                "#...#..........x",
                "#..#...........x",
                "#.o............x",
                "#..............+",
                "#..............x",
                "#..............+",
                "#..............+",
                "#..............+",
                "#..............+",
                "#..............+",
                "o............#.+",
                "o...........#..+",
                "o..............o",
                "oo+o++++++++++oo",
            ];
            for (y, row) in rows.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    let color = match ch {
                        '#' => [208, 234, 233, 255],
                        '+' => [139, 193, 205, 255],
                        'o' => [168, 208, 217, 255],
                        'x' => [123, 174, 183, 255],
                        _ => continue,
                    };
                    set16(&mut img, x as u32, y as u32, color);
                }
            }
            img
        }
        "glass_pane_top" => {
            let mut img = blank(16);
            let rows = [
                ".......#o.......",
                ".......o+.......",
                ".......o+.......",
                ".......#+.......",
                ".......#o.......",
                ".......#o.......",
                ".......#o.......",
                ".......oo.......",
                ".......oo.......",
                ".......o+.......",
                ".......o+.......",
                ".......#o.......",
                ".......#o.......",
                ".......ox.......",
                ".......o+.......",
                ".......#+.......",
            ];
            for (y, row) in rows.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    let color = match ch {
                        '#' => [208, 234, 233, 255],
                        '+' => [139, 193, 205, 255],
                        'o' => [168, 208, 217, 255],
                        'x' => [123, 174, 183, 255],
                        _ => continue,
                    };
                    set16(&mut img, x as u32, y as u32, color);
                }
            }
            img
        }
        "slime_block" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [112, 198, 92], 67);
            for i in 0..16 {
                let shade = if (i / 2) % 2 == 0 {
                    [132, 214, 104]
                } else {
                    [96, 178, 78]
                };
                put(&mut img, i, 0, [shade[0], shade[1], shade[2], 255]);
                put(&mut img, i, 15, [shade[0], shade[1], shade[2], 255]);
                put(&mut img, 0, i, [shade[0], shade[1], shade[2], 255]);
                put(&mut img, 15, i, [shade[0], shade[1], shade[2], 255]);
            }
            for (x, y) in [
                (4, 4),
                (5, 4),
                (4, 5),
                (11, 5),
                (12, 5),
                (11, 6),
                (6, 11),
                (10, 10),
            ] {
                set16(&mut img, x, y, [178, 232, 138, 255]);
            }
            img
        }
        "note_block" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [126, 88, 52], 83);
            for i in 0..16 {
                put(&mut img, i, 0, [72, 48, 26, 255]);
                put(&mut img, i, 15, [72, 48, 26, 255]);
                put(&mut img, 0, i, [72, 48, 26, 255]);
                put(&mut img, 15, i, [72, 48, 26, 255]);
            }
            for i in 4..12 {
                put(&mut img, i, 4, [88, 58, 32, 255]);
                put(&mut img, i, 8, [88, 58, 32, 255]);
                put(&mut img, 4, i, [88, 58, 32, 255]);
                put(&mut img, 8, i, [88, 58, 32, 255]);
            }
            for (x, y) in [(2, 2), (9, 2), (2, 9), (9, 9)] {
                set16(&mut img, x, y, [168, 124, 72, 255]);
                set16(&mut img, x + 1, y, [168, 124, 72, 255]);
                set16(&mut img, x, y + 1, [168, 124, 72, 255]);
            }
            set16_rect(&mut img, 6, 6, 10, 10, [108, 72, 40, 255]);
            img
        }
        "tnt_side" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [188, 38, 32], 89);
            set16_rect(&mut img, 0, 5, 16, 11, [226, 216, 198, 255]);
            for x in 0..16 {
                put(&mut img, x, 5, [130, 26, 24, 255]);
                put(&mut img, x, 10, [130, 26, 24, 255]);
            }
            for (x0, letter) in [(1u32, 'T'), (6, 'N'), (11, 'T')] {
                let strokes: &[(u32, u32, u32, u32)] = match letter {
                    'T' => &[(0, 0, 4, 1), (1, 1, 3, 2), (2, 3, 3, 5)],
                    'N' => &[(0, 0, 1, 5), (3, 0, 4, 5), (1, 1, 2, 2), (2, 2, 3, 3)],
                    _ => &[(0, 0, 4, 1), (1, 1, 3, 2), (2, 3, 3, 5)],
                };
                for &(sx, sy, ex, ey) in strokes {
                    set16_rect(
                        &mut img,
                        x0 + sx,
                        6 + sy,
                        x0 + ex,
                        6 + ey,
                        [38, 24, 22, 255],
                    );
                }
            }
            img
        }
        "tnt_top" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [194, 48, 38], 91);
            for i in 0..16 {
                put(&mut img, i, 0, [126, 28, 24, 255]);
                put(&mut img, i, 15, [126, 28, 24, 255]);
                put(&mut img, 0, i, [126, 28, 24, 255]);
                put(&mut img, 15, i, [126, 28, 24, 255]);
            }
            set16_rect(&mut img, 6, 6, 10, 10, [226, 216, 198, 255]);
            set16_rect(&mut img, 7, 7, 9, 9, [72, 62, 52, 255]);
            img
        }
        "tnt_bottom" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            noisy(&mut img, [146, 32, 28], 93);
            for i in 0..16 {
                put(&mut img, i, 0, [92, 22, 20, 255]);
                put(&mut img, i, 15, [92, 22, 20, 255]);
                put(&mut img, 0, i, [92, 22, 20, 255]);
                put(&mut img, 15, i, [92, 22, 20, 255]);
            }
            img
        }
        "honey_block_top" | "honey_block_bottom" | "honey_block_side" | "honey_block" => {
            let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
            match name {
                "honey_block_side" => {
                    noisy(&mut img, [224, 150, 34], 71);
                    for x in [2u32, 6, 9, 13] {
                        let len = 5 + (x % 3) * 2;
                        set16_rect(&mut img, x, 0, x + 2, len, [244, 182, 62, 255]);
                        set16(&mut img, x, len, [190, 112, 20, 255]);
                    }
                    for i in 0..16 {
                        put(&mut img, i, 0, [150, 88, 16, 255]);
                    }
                }
                "honey_block_bottom" => {
                    noisy(&mut img, [196, 122, 24], 73);
                    set16_rect(&mut img, 3, 3, 13, 13, [176, 104, 18, 255]);
                    set16_rect(&mut img, 5, 5, 11, 11, [214, 142, 34, 255]);
                }
                _ => {
                    noisy(&mut img, [236, 166, 42], 79);
                    set16_rect(&mut img, 2, 2, 14, 14, [248, 194, 72, 255]);
                    set16_rect(&mut img, 4, 4, 12, 12, [224, 150, 34, 255]);
                    set16_rect(&mut img, 6, 6, 10, 10, [250, 204, 90, 255]);
                }
            }
            img
        }
        _ => missing_texture(),
    }
}

pub fn missing_texture() -> crate::pack::TextureImage {
    let mut img = TextureImage::new(16, 16, vec![0; 16 * 16 * 4]);
    for y in 0..16 {
        for x in 0..16 {
            let c = if ((x / 4) + (y / 4)) % 2 == 0 {
                [248, 0, 248, 255]
            } else {
                [24, 24, 24, 255]
            };
            put(&mut img, x, y, c);
        }
    }
    img
}

/// `minecraft:block/stone` -> `block/stone`.
pub fn normalize_resloc(resloc: &str) -> String {
    let path = resloc
        .strip_prefix("minecraft:")
        .or_else(|| resloc.split_once(':').map(|(_, p)| p))
        .unwrap_or(resloc);
    path.trim_start_matches('/').to_string()
}
