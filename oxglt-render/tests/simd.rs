//! IR-level checks that the scalar hot loops in `oxglt-render` are
//! auto-vectorized by the compiler. The wrappers below are intentionally thin
//! and `#[inline(never)]`: `#[inline]` production helpers are inlined into them
//! so `ir-assert` sees the vector operations emitted for the real render loops.

use core::fmt;

use ir_assert::env::EnvSpec;
use ir_assert::{FunctionIr, Predicate, assert_ir};
use oxglt_render::math::{
    fast_exp2_nonpos, fast_inv_fourth, fast_pow_unit, fast_rsqrt, fast_rsqrt2, fast_sqrt,
    fast_sqrt2, pow64,
};
use oxglt_render::render::{
    apply_aces, apply_filmic, apply_gamma, apply_reinhard, apply_saturation_contrast,
    apply_sun_row, blend_bloom_acc, blend_bloom_row, bloom_bright_row, blur_h_row, cloud_fade_row,
    compute_luma, compute_vignette_factors, post_color_loop, quantize_pack_rgba,
    quantize_pack_rgba_vignette, quantize_plane, quantize_plane_vignette, scale_colors,
    sky_gradient_row,
};

/// Predicate asserting that the target function's LLVM IR contains at least
/// `min` vector arithmetic/cast/compare instructions (e.g. `<4 x float>`
/// `fmul`/`fadd`/`fdiv`/`fptoui`).
struct HasVectorArith {
    min: usize,
}

impl fmt::Display for HasVectorArith {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "vector_arith.len().ge({})", self.min)
    }
}

impl Predicate for HasVectorArith {
    fn evaluate(
        &self,
        fn_name: &str,
        functions: &std::collections::HashMap<String, FunctionIr>,
        _env: &EnvSpec,
    ) -> Result<(), String> {
        let function = functions
            .get(fn_name)
            .ok_or_else(|| format!("function '{fn_name}' not found in IR"))?;
        let count = vector_arith_count(&function.raw);
        if count >= self.min {
            Ok(())
        } else {
            Err(format!(
                "expected at least {} vector arithmetic instruction(s) in '{fn_name}', found {}",
                self.min, count
            ))
        }
    }
}

fn simd(min: usize) -> HasVectorArith {
    HasVectorArith { min }
}

fn has_vector_type(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<'
            && let Some(rel_end) = line[i + 1..].find('>')
        {
            let inner = &line[i + 1..i + 1 + rel_end];
            let mut parts = inner.split(" x ");
            if let (Some(num), Some(ty), None) = (parts.next(), parts.next(), parts.next())
                && num.trim().parse::<u32>().is_ok()
                && matches!(
                    ty.trim(),
                    "float" | "double" | "half" | "i8" | "i16" | "i32" | "i64" | "ptr"
                )
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn vector_arith_count(raw: &str) -> usize {
    raw.lines()
        .filter(|line| {
            let line = line.trim();
            if line.is_empty()
                || line.starts_with(';')
                || line.starts_with("define ")
                || line.starts_with("declare ")
            {
                return false;
            }
            if !has_vector_type(line) {
                return false;
            }
            let body = match line.find('=') {
                Some(eq) => line[eq + 1..].trim(),
                None => line,
            };
            let opcode = body.split_whitespace().next().unwrap_or("");
            matches!(
                opcode,
                "fadd"
                    | "fsub"
                    | "fmul"
                    | "fdiv"
                    | "frem"
                    | "fneg"
                    | "add"
                    | "sub"
                    | "mul"
                    | "sdiv"
                    | "udiv"
                    | "srem"
                    | "urem"
                    | "icmp"
                    | "fcmp"
                    | "sitofp"
                    | "uitofp"
                    | "fptosi"
                    | "fptoui"
                    | "fpext"
                    | "fptrunc"
                    | "select"
                    | "and"
                    | "or"
                    | "xor"
                    | "shl"
                    | "lshr"
                    | "ashr"
            )
        })
        .count()
}

#[inline(never)]
fn wrapper_scale_colors(colors: &mut [f32], exposure: f32) {
    scale_colors(colors, exposure);
}

#[inline(never)]
fn wrapper_apply_reinhard(colors: &mut [f32]) {
    apply_reinhard(colors);
}

#[inline(never)]
fn wrapper_apply_filmic(colors: &mut [f32]) {
    apply_filmic(colors);
}

#[inline(never)]
fn wrapper_apply_aces(colors: &mut [f32]) {
    apply_aces(colors);
}

#[inline(never)]
fn wrapper_compute_luma(r: &[f32], g: &[f32], b: &[f32], luma: &mut [f32]) {
    compute_luma(r, g, b, luma);
}

#[inline(never)]
fn wrapper_apply_saturation_contrast(
    colors: &mut [f32],
    luma: &[f32],
    saturation: f32,
    contrast: f32,
) {
    apply_saturation_contrast(colors, luma, saturation, contrast);
}

#[inline(never)]
fn wrapper_bloom_bright_row(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    out_r: &mut [f32],
    out_g: &mut [f32],
    out_b: &mut [f32],
) {
    bloom_bright_row(r, g, b, out_r, out_g, out_b);
}

#[inline(never)]
fn wrapper_blur_h_row(row: &[f32], out: &mut [f32], w: usize) {
    blur_h_row(row, out, w);
}

#[inline(never)]
fn wrapper_blend_bloom_row(
    ring: &[f32],
    slots: [usize; 5],
    channel: usize,
    w: usize,
    dst_row: &mut [f32],
    bloom: f32,
) {
    blend_bloom_row(ring, slots, channel, w, dst_row, bloom);
}

#[inline(never)]
fn wrapper_quantize_plane(src: &[f32], dst: &mut [u8]) {
    quantize_plane(src, dst);
}

#[inline(never)]
fn wrapper_quantize_plane_vignette(src: &[f32], factors: &[f32], dst: &mut [u8]) {
    quantize_plane_vignette(src, factors, dst);
}

#[test]
fn post_process_color_loops_are_auto_vectorized() {
    assert_ir!(simd(1), wrapper_scale_colors);
    assert_ir!(simd(1), wrapper_apply_reinhard);
    assert_ir!(simd(1), wrapper_apply_filmic);
    assert_ir!(simd(1), wrapper_apply_aces);
    assert_ir!(simd(1), wrapper_compute_luma);
    assert_ir!(simd(1), wrapper_apply_saturation_contrast);
}

#[test]
fn bloom_loops_are_auto_vectorized() {
    assert_ir!(simd(1), wrapper_bloom_bright_row);
    assert_ir!(simd(1), wrapper_blur_h_row);
    assert_ir!(simd(1), wrapper_blend_bloom_row);
}

#[test]
fn quantization_loops_are_auto_vectorized() {
    assert_ir!(simd(1), wrapper_quantize_plane);
    assert_ir!(simd(1), wrapper_quantize_plane_vignette);
}

#[inline(never)]
fn wrapper_fast_rsqrt(x: &[f32], out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = fast_rsqrt(*s);
    }
}

#[inline(never)]
fn wrapper_fast_sqrt(x: &[f32], out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = fast_sqrt(*s);
    }
}

#[inline(never)]
fn wrapper_fast_pow_unit(x: &[f32], exponent: f32, out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = fast_pow_unit(*s, exponent);
    }
}

#[inline(never)]
fn wrapper_fast_exp2_nonpos(x: &[f32], out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = fast_exp2_nonpos(*s);
    }
}

#[inline(never)]
fn wrapper_pow64(x: &[f32], out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = pow64(*s);
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wrapper_sky_gradient_row(
    sx: &[f32],
    sy2: f32,
    raw_y: f32,
    horizon: [f32; 3],
    zenith: [f32; 3],
    void: [f32; 3],
    r: &mut [f32],
    g: &mut [f32],
    b: &mut [f32],
) {
    sky_gradient_row(sx, sy2, raw_y, horizon, zenith, void, r, g, b);
}

#[test]
fn sky_and_fast_math_loops_are_auto_vectorized() {
    assert_ir!(simd(1), wrapper_fast_rsqrt);
    assert_ir!(simd(1), wrapper_fast_sqrt);
    assert_ir!(simd(1), wrapper_fast_rsqrt2);
    assert_ir!(simd(1), wrapper_fast_sqrt2);
    assert_ir!(simd(1), wrapper_fast_inv_fourth);
    assert_ir!(simd(1), wrapper_fast_pow_unit);
    assert_ir!(simd(1), wrapper_fast_exp2_nonpos);
    assert_ir!(simd(1), wrapper_pow64);
    assert_ir!(simd(1), wrapper_sky_gradient_row);
    assert_ir!(simd(1), wrapper_apply_sun_row);
    assert_ir!(simd(1), wrapper_cloud_fade_row);
    assert_ir!(simd(1), wrapper_apply_gamma);
    assert_ir!(simd(1), wrapper_post_color_aces);
    assert_ir!(simd(1), wrapper_post_color_filmic);
    assert_ir!(simd(1), wrapper_compute_vignette_factors);
}

#[inline(never)]
fn wrapper_quantize_pack(r: &[f32], g: &[f32], b: &[f32], out: &mut [u8]) {
    quantize_pack_rgba(r, g, b, out);
}

#[inline(never)]
fn wrapper_quantize_pack_vignette(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    factors: &[f32],
    out: &mut [u8],
) {
    quantize_pack_rgba_vignette(r, g, b, factors, out);
}

#[inline(never)]
fn wrapper_fast_inv_fourth(x: &[f32], out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = fast_inv_fourth(*s);
    }
}

#[inline(never)]
fn wrapper_fast_rsqrt2(x: &[f32], out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = fast_rsqrt2(*s);
    }
}

#[inline(never)]
fn wrapper_fast_sqrt2(x: &[f32], out: &mut [f32]) {
    for (s, d) in x.iter().zip(out.iter_mut()) {
        *d = fast_sqrt2(*s);
    }
}

#[test]
fn pack_and_bloom_loops_are_auto_vectorized() {
    assert_ir!(simd(1), wrapper_quantize_pack);
    assert_ir!(simd(1), wrapper_quantize_pack_vignette);
    assert_ir!(simd(1), wrapper_blend_bloom_acc);
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wrapper_apply_sun_row(
    sx: &[f32],
    r: &mut [f32],
    g: &mut [f32],
    b: &mut [f32],
    raw_sun_row: f32,
    r_sun: f32,
    sy2: f32,
    cutoff_eff: f32,
    sun_color: [f32; 3],
    intensity: f32,
) {
    apply_sun_row(
        sx,
        r,
        g,
        b,
        raw_sun_row,
        r_sun,
        sy2,
        cutoff_eff,
        sun_color,
        intensity,
    );
}

#[inline(never)]
fn wrapper_cloud_fade_row(sx: &[f32], raw_y: f32, sy2: f32, out: &mut [f32]) {
    cloud_fade_row(sx, raw_y, sy2, out);
}

#[inline(never)]
fn wrapper_apply_gamma(colors: &mut [f32], inv_gamma: f32) {
    apply_gamma(colors, inv_gamma);
}

#[inline(never)]
fn wrapper_post_color_aces(r: &mut [f32], g: &mut [f32], b: &mut [f32]) {
    post_color_loop::<3, true, true>(r, g, b, 1.5, 0.8, 1.2, 1.0 / 2.2);
}

#[inline(never)]
fn wrapper_post_color_filmic(r: &mut [f32], g: &mut [f32], b: &mut [f32]) {
    post_color_loop::<2, true, false>(r, g, b, 1.0, 1.04, 1.0, 1.0);
}

#[inline(never)]
fn wrapper_compute_vignette_factors(
    factors: &mut [f32],
    w: usize,
    h: usize,
    vignette: f32,
    column_scratch: &mut Vec<f32>,
) {
    compute_vignette_factors(factors, w, h, vignette, column_scratch);
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wrapper_blend_bloom_acc(
    acc_r: &[f32],
    acc_g: &[f32],
    acc_b: &[f32],
    w: usize,
    dst_r: &mut [f32],
    dst_g: &mut [f32],
    dst_b: &mut [f32],
    bloom: f32,
) {
    blend_bloom_acc(acc_r, acc_g, acc_b, w, dst_r, dst_g, dst_b, bloom);
}
