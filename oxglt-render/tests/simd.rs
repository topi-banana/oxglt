//! IR-level checks that the scalar hot loops in `oxglt-render` are
//! auto-vectorized by the compiler. The wrappers below are intentionally thin
//! and `#[inline(never)]`: `#[inline]` production helpers are inlined into them
//! so `ir-assert` sees the vector operations emitted for the real render loops.

use core::fmt;

use ir_assert::env::EnvSpec;
use ir_assert::{FunctionIr, Predicate, assert_ir};
use oxglt_render::render::{
    apply_aces, apply_filmic, apply_reinhard, apply_saturation_contrast, blend_bloom_row,
    bloom_bright_row, blur_h_row, compute_luma, quantize_plane, quantize_plane_vignette,
    scale_colors,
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
