//! `no_std` resource-pack storage, ZIP loading and PNG texture decoding.
//!
//! Packs can be constructed from an in-memory file map ([`ResourcePack::insert`])
//! or from the bytes of a `.zip` / Minecraft client `.jar`
//! ([`ResourcePack::from_zip_bytes`]). Paths use the standard Java Edition
//! layout (`pack.mcmeta`, `assets/<namespace>/textures/...`,
//! `assets/<namespace>/models/...`, `assets/<namespace>/blockstates/...`).

use alloc::{
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::fmt;

use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};

/// Decoded straight-alpha RGBA8 image, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureImage {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes in row-major order.
    pub rgba: Vec<u8>,
}

impl TextureImage {
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        debug_assert_eq!(rgba.len(), (width as usize) * (height as usize) * 4);
        Self {
            width,
            height,
            rgba,
        }
    }

    /// Creates a transparent image.
    pub fn transparent(width: u32, height: u32) -> Self {
        Self::new(
            width,
            height,
            vec![0; (width as usize) * (height as usize) * 4],
        )
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0, 0, 0, 0];
        }
        let x = x.min(self.width - 1);
        let y = y.min(self.height - 1);
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    pub(crate) fn set_pixel(&mut self, x: u32, y: u32, c: [u8; 4]) {
        if x >= self.width || y >= self.height {
            return;
        }
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        self.rgba[i..i + 4].copy_from_slice(&c);
    }

    /// Nearest-neighbor sampling. UVs are in normalized texture space with
    /// `(0, 0)` at the top-left corner.
    pub fn sample(&self, u: f32, v: f32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0, 0, 0, 0];
        }
        let u = u - libm::floorf(u);
        let v = v - libm::floorf(v);
        let x = ((u * self.width as f32) as i64).clamp(0, self.width as i64 - 1) as u32;
        let y = ((v * self.height as f32) as i64).clamp(0, self.height as i64 - 1) as u32;
        let i = ((y as usize) * (self.width as usize) + x as usize) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Nearest-neighbor downscale.
    pub fn downscale(&self, factor: u32) -> Self {
        let factor = factor.max(1);
        let width = (self.width / factor).max(1);
        let height = (self.height / factor).max(1);
        let mut rgba = vec![0u8; (width as usize) * (height as usize) * 4];
        for y in 0..height {
            for x in 0..width {
                let sx = (x * self.width / width).min(self.width.saturating_sub(1));
                let sy = (y * self.height / height).min(self.height.saturating_sub(1));
                let c = self.pixel(sx, sy);
                let i = ((y * width + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&c);
            }
        }
        Self::new(width, height, rgba)
    }

    /// Encodes this image as a valid RGBA8 PNG (stored/deflated scanlines).
    pub fn encode_png(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity((self.height as usize) * (self.width as usize * 4 + 1));
        for y in 0..self.height {
            raw.push(0); // filter type None
            let start = (y as usize) * (self.width as usize) * 4;
            let end = start + (self.width as usize) * 4;
            if let Some(row) = self.rgba.get(start..end) {
                raw.extend_from_slice(row);
            } else {
                raw.extend(core::iter::repeat_n(0u8, (self.width as usize) * 4));
            }
        }
        // zlib container with DEFLATE-compressed scanlines.
        let zlib = compress_to_vec_zlib(&raw, 6);
        let mut out = Vec::new();
        out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&self.width.to_be_bytes());
        ihdr.extend_from_slice(&self.height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, no interlace
        write_chunk(&mut out, b"IHDR", &ihdr);
        write_chunk(&mut out, b"IDAT", &zlib);
        write_chunk(&mut out, b"IEND", &[]);
        out
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// `no_std` container for the files of one resource pack.
#[derive(Debug, Clone, Default)]
pub struct ResourcePack {
    files: BTreeMap<String, Vec<u8>>,
    pub name: String,
    pub description: String,
    pub pack_format: Option<i64>,
    pub supported_formats: Option<String>,
    pub is_jar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    InvalidPack(String),
    InvalidPng(String),
    InvalidZip(String),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::InvalidPack(s) => write!(f, "invalid resource pack: {s}"),
            PackError::InvalidPng(s) => write!(f, "invalid PNG: {s}"),
            PackError::InvalidZip(s) => write!(f, "invalid ZIP: {s}"),
        }
    }
}

impl ResourcePack {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a pack from `(path, bytes)` entries.
    pub fn from_files<I, K, V>(files: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<[u8]>,
    {
        let mut pack = Self::new();
        for (path, bytes) in files {
            pack.insert(path.as_ref(), bytes.as_ref().to_vec());
        }
        pack.finish()
    }

    pub fn insert(&mut self, path: &str, bytes: impl Into<Vec<u8>>) -> &mut Self {
        let key = path.replace('\\', "/");
        let key = key.trim_start_matches('/').to_string();
        let is_meta = key.eq_ignore_ascii_case("pack.mcmeta");
        self.files.insert(key, bytes.into());
        if is_meta {
            self.parse_meta();
        }
        self
    }

    fn finish(mut self) -> Self {
        self.parse_meta();
        self
    }

    fn parse_meta(&mut self) {
        let Some(meta) = self.read_asset_owned("pack.mcmeta") else {
            return;
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&meta) else {
            return;
        };
        let Some(pack) = value.get("pack") else {
            return;
        };
        if let Some(format) = pack.get("pack_format").and_then(|v| v.as_i64()) {
            self.pack_format = Some(format);
        }
        if let Some(formats) = pack.get("supported_formats") {
            self.supported_formats = match formats {
                serde_json::Value::Number(n) => n.as_i64().map(|v| v.to_string()),
                serde_json::Value::Array(arr) => {
                    let min = arr.first().and_then(|v| v.as_i64());
                    let max = arr.get(1).and_then(|v| v.as_i64());
                    match (min, max) {
                        (Some(min), Some(max)) => Some(format!("{min}..={max}")),
                        (Some(min), None) => Some(min.to_string()),
                        _ => None,
                    }
                }
                _ => None,
            };
        }
        if let Some(desc) = pack.get("description") {
            let text = text_component_to_string(desc);
            if !text.is_empty() {
                self.description = text;
            }
        }
    }

    /// Opens a resource pack from an in-memory `.zip` archive or Minecraft
    /// client `.jar`. Both stored and deflated entries are supported, as well
    /// as archives with a single nested root folder.
    pub fn from_zip_bytes(bytes: &[u8]) -> Result<Self, PackError> {
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        parse_zip(bytes, &mut entries)?;

        let prefix = detect_zip_prefix(entries.iter().map(|(name, _)| name.as_str()));
        let mut pack = Self::new();
        for (name, data) in entries {
            let relative = name
                .strip_prefix(&prefix)
                .unwrap_or(&name)
                .trim_start_matches('/')
                .to_string();
            if relative.is_empty() || relative.ends_with('/') {
                continue;
            }
            pack.files.insert(relative, data);
        }
        pack.is_jar = false;
        Ok(pack.finish())
    }

    /// Number of files stored in the pack.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Iterates over all stored relative file paths.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// Reads a file relative to the pack root. Exact matches are checked first
    /// and a case-insensitive / backslash-normalized fallback is applied, like
    /// Minecraft's case-insensitive resource lookup on Windows.
    pub fn read_asset(&self, relative: &str) -> Option<&[u8]> {
        let key = relative.replace('\\', "/");
        let key = key.trim_start_matches('/');
        if let Some(data) = self.files.get(key) {
            return Some(data);
        }
        self.files
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, data)| data.as_slice())
    }

    fn read_asset_owned(&self, relative: &str) -> Option<Vec<u8>> {
        self.read_asset(relative).map(|b| b.to_vec())
    }

    pub fn read_text(&self, relative: &str) -> Option<String> {
        let bytes = self.read_asset(relative)?;
        String::from_utf8(bytes.to_vec()).ok()
    }

    /// Reads and decodes a PNG texture by resource location
    /// (`minecraft:block/stone` or `block/stone`).
    pub fn read_texture(&self, resloc: &str) -> Result<Option<TextureImage>, PackError> {
        let (namespace, path) = split_resloc(resloc);
        let base = format!("assets/{namespace}/textures/");
        let mut candidates = vec![format!("{base}{path}.png")];
        if let Some(rest) = path.strip_prefix("block/") {
            candidates.push(format!("{base}blocks/{rest}.png"));
        } else if let Some(rest) = path.strip_prefix("blocks/") {
            candidates.push(format!("{base}block/{rest}.png"));
        } else if let Some(rest) = path.strip_prefix("item/") {
            candidates.push(format!("{base}items/{rest}.png"));
        } else if let Some(rest) = path.strip_prefix("items/") {
            candidates.push(format!("{base}item/{rest}.png"));
        }
        for candidate in candidates {
            let Some(bytes) = self.read_asset(&candidate) else {
                continue;
            };
            let image = decode_png(bytes)?;
            return Ok(Some(image));
        }
        Ok(None)
    }
}

fn split_resloc(resloc: &str) -> (&str, &str) {
    match resloc.split_once(':') {
        Some((ns, path)) if !ns.is_empty() => (ns, path.trim_start_matches('/')),
        _ => ("minecraft", resloc.trim_start_matches('/')),
    }
}

fn text_component_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => {
            let mut out = String::new();
            for item in items {
                out.push_str(&text_component_to_string(item));
            }
            out
        }
        serde_json::Value::Object(map) => {
            let mut out = String::new();
            if let Some(text) = map.get("text").and_then(|v| v.as_str()) {
                out.push_str(text);
            }
            if let Some(extra) = map.get("extra") {
                out.push_str(&text_component_to_string(extra));
            }
            out
        }
        _ => String::new(),
    }
}

// -- ZIP --------------------------------------------------------------------

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn parse_zip(bytes: &[u8], out: &mut Vec<(String, Vec<u8>)>) -> Result<(), PackError> {
    if bytes.len() < 22 {
        return Err(PackError::InvalidZip("archive is too short".into()));
    }
    // Find the end-of-central-directory record by scanning backwards.
    let min = bytes.len().saturating_sub(22 + 65535);
    let mut eocd = None;
    for pos in (min..=bytes.len() - 22).rev() {
        if bytes.get(pos..pos + 4) == Some(&[0x50, 0x4b, 0x05, 0x06]) {
            eocd = Some(pos);
            break;
        }
    }
    let eocd = eocd.ok_or_else(|| PackError::InvalidZip("missing EOCD record".into()))?;
    let entry_count = read_u16(bytes, eocd + 10).unwrap_or(0) as usize;
    let mut offset = read_u32(bytes, eocd + 16).unwrap_or(0) as usize;
    for _ in 0..entry_count {
        if bytes.get(offset..offset + 4) != Some(&[0x50, 0x4b, 0x01, 0x02]) {
            return Err(PackError::InvalidZip("bad central directory entry".into()));
        }
        let method = read_u16(bytes, offset + 10).unwrap_or(0);
        let compressed_size = read_u32(bytes, offset + 20).unwrap_or(0) as usize;
        let name_len = read_u16(bytes, offset + 28).unwrap_or(0) as usize;
        let extra_len = read_u16(bytes, offset + 30).unwrap_or(0) as usize;
        let comment_len = read_u16(bytes, offset + 32).unwrap_or(0) as usize;
        let local_offset = read_u32(bytes, offset + 42).unwrap_or(0) as usize;
        let raw_name = bytes
            .get(offset + 46..offset + 46 + name_len)
            .ok_or_else(|| PackError::InvalidZip("truncated entry name".into()))?;
        let name = String::from_utf8_lossy(raw_name).replace('\\', "/");
        offset += 46 + name_len + extra_len + comment_len;

        if name.ends_with('/') {
            continue;
        }
        if bytes.get(local_offset..local_offset + 4) != Some(&[0x50, 0x4b, 0x03, 0x04]) {
            return Err(PackError::InvalidZip(format!(
                "bad local header for {name}"
            )));
        }
        let local_name_len = read_u16(bytes, local_offset + 26).unwrap_or(0) as usize;
        let local_extra_len = read_u16(bytes, local_offset + 28).unwrap_or(0) as usize;
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        let compressed = bytes
            .get(data_start..data_start + compressed_size)
            .ok_or_else(|| PackError::InvalidZip(format!("truncated data for {name}")))?;
        let data = match method {
            0 => compressed.to_vec(),
            8 => decompress_to_vec_zlib_or_raw(compressed)
                .map_err(|e| PackError::InvalidZip(format!("{name}: {e}")))?,
            other => {
                return Err(PackError::InvalidZip(format!(
                    "{name}: unsupported compression method {other}"
                )));
            }
        };
        out.push((name, data));
    }
    Ok(())
}

fn decompress_to_vec_zlib_or_raw(data: &[u8]) -> Result<Vec<u8>, String> {
    // ZIP method 8 stores a raw DEFLATE stream (no zlib header).
    miniz_oxide::inflate::decompress_to_vec(data)
        .or_else(|_| decompress_to_vec_zlib(data))
        .map_err(|e| format!("{e:?}"))
}

fn detect_zip_prefix<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let mut best: Option<String> = None;
    for name in names {
        let candidates = [
            name.find("assets/minecraft/").map(|idx| {
                if idx == 0 || name.as_bytes()[idx - 1] == b'/' {
                    &name[..idx]
                } else {
                    ""
                }
            }),
            name.strip_suffix("pack.mcmeta")
                .filter(|&prefix| !prefix.contains("assets/") && !prefix.contains("/datapacks/")),
        ];
        for candidate in candidates.into_iter().flatten() {
            if best
                .as_ref()
                .is_none_or(|current| candidate.len() < current.len())
            {
                best = Some(candidate.to_string());
            }
        }
    }
    best.unwrap_or_default()
}

// -- PNG --------------------------------------------------------------------

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// Decodes an 8-bit/16-bit, non-interlaced or Adam7-interlaced PNG into RGBA8.
/// Supports grayscale, RGB, indexed and grayscale+alpha/RGBA color types.
pub fn decode_png(bytes: &[u8]) -> Result<TextureImage, PackError> {
    if bytes.get(..8) != Some(&PNG_SIGNATURE) {
        return Err(PackError::InvalidPng("bad signature".into()));
    }
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut interlace = 0u8;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();

    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start
            .checked_add(len)
            .ok_or_else(|| PackError::InvalidPng("chunk length overflow".into()))?;
        let data = bytes
            .get(data_start..data_end)
            .ok_or_else(|| PackError::InvalidPng("truncated chunk".into()))?;
        pos = data_end + 4;
        match kind {
            b"IHDR" => {
                if data.len() < 13 {
                    return Err(PackError::InvalidPng("short IHDR".into()));
                }
                width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                height = u32::from_be_bytes(data[4..8].try_into().unwrap());
                bit_depth = data[8];
                color_type = data[9];
                if data[10] != 0 || data[11] != 0 {
                    return Err(PackError::InvalidPng(
                        "unsupported compression/filter method".into(),
                    ));
                }
                interlace = data[12];
                if width == 0 || height == 0 {
                    return Err(PackError::InvalidPng("zero image dimension".into()));
                }
            }
            b"PLTE" => {
                for chunk in data.as_chunks::<3>().0 {
                    palette.push(*chunk);
                }
            }
            b"tRNS" => trns = data.to_vec(),
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    if width == 0 || height == 0 {
        return Err(PackError::InvalidPng("missing IHDR".into()));
    }
    let channels: usize = match color_type {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => {
            return Err(PackError::InvalidPng(format!(
                "unsupported color type {color_type}"
            )));
        }
    };
    let valid_depth = match color_type {
        0 => matches!(bit_depth, 1 | 2 | 4 | 8 | 16),
        3 => matches!(bit_depth, 1 | 2 | 4 | 8),
        2 | 4 | 6 => matches!(bit_depth, 8 | 16),
        _ => false,
    };
    if !valid_depth {
        return Err(PackError::InvalidPng(format!(
            "unsupported bit depth {bit_depth} for color type {color_type}"
        )));
    }
    let decoded =
        decompress_to_vec_zlib(&idat).map_err(|e| PackError::InvalidPng(format!("zlib: {e:?}")))?;
    let mut image = TextureImage::transparent(width, height);
    let bits_per_pixel = channels * bit_depth as usize;
    let filter_bpp = bits_per_pixel.div_ceil(8).max(1);

    if interlace == 0 {
        let row_bytes = (width as usize * bits_per_pixel).div_ceil(8);
        let rows = unfilter_rows(
            &decoded,
            height as usize,
            row_bytes,
            filter_bpp,
            "non-interlaced image",
        )?;
        decode_pixels(
            &rows,
            width as usize,
            bit_depth,
            color_type,
            channels,
            &palette,
            &trns,
            |x, y, c| image.set_pixel(x as u32, y as u32, c),
        );
    } else if interlace == 1 {
        const X_START: [usize; 7] = [0, 4, 0, 2, 0, 1, 0];
        const Y_START: [usize; 7] = [0, 0, 4, 0, 2, 0, 1];
        const X_STEP: [usize; 7] = [8, 8, 4, 4, 2, 2, 1];
        const Y_STEP: [usize; 7] = [8, 8, 8, 4, 4, 2, 2];
        let mut cursor = 0usize;
        for pass in 0..7 {
            let pw = if width as usize > X_START[pass] {
                (width as usize - X_START[pass]).div_ceil(X_STEP[pass])
            } else {
                0
            };
            let ph = if height as usize > Y_START[pass] {
                (height as usize - Y_START[pass]).div_ceil(Y_STEP[pass])
            } else {
                0
            };
            if pw == 0 || ph == 0 {
                continue;
            }
            let row_bytes = (pw * bits_per_pixel).div_ceil(8);
            let pass_len = ph * (row_bytes + 1);
            let pass_data = decoded
                .get(cursor..cursor + pass_len)
                .ok_or_else(|| PackError::InvalidPng("truncated interlaced data".into()))?;
            cursor += pass_len;
            let rows = unfilter_rows(pass_data, ph, row_bytes, filter_bpp, "interlaced pass")?;
            decode_pixels(
                &rows,
                pw,
                bit_depth,
                color_type,
                channels,
                &palette,
                &trns,
                |x, y, c| {
                    let fx = X_START[pass] + x * X_STEP[pass];
                    let fy = Y_START[pass] + y * Y_STEP[pass];
                    image.set_pixel(fx as u32, fy as u32, c);
                },
            );
        }
    } else {
        return Err(PackError::InvalidPng(format!(
            "unsupported interlace method {interlace}"
        )));
    }
    Ok(image)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Reverses PNG scanline filters and returns raw unfiltered rows.
fn unfilter_rows(
    data: &[u8],
    rows: usize,
    row_bytes: usize,
    bpp: usize,
    label: &str,
) -> Result<Vec<Vec<u8>>, PackError> {
    let stride = row_bytes + 1;
    if data.len() < rows * stride {
        return Err(PackError::InvalidPng(format!("{label}: truncated data")));
    }
    let mut out: Vec<Vec<u8>> = Vec::with_capacity(rows);
    for y in 0..rows {
        let start = y * stride;
        let filter = data[start];
        let src = &data[start + 1..start + stride];
        let mut row = vec![0u8; row_bytes];
        let prev = if y > 0 { Some(&out[y - 1]) } else { None };
        for x in 0..row_bytes {
            let raw = src[x];
            let left = if x >= bpp { row[x - bpp] } else { 0 };
            let up = prev.map_or(0, |p| p[x]);
            let up_left = if x >= bpp {
                prev.map_or(0, |p| p[x - bpp])
            } else {
                0
            };
            row[x] = match filter {
                0 => raw,
                1 => raw.wrapping_add(left),
                2 => raw.wrapping_add(up),
                3 => raw.wrapping_add(((left as u16 + up as u16) / 2) as u8),
                4 => raw.wrapping_add(paeth(left, up, up_left)),
                other => {
                    return Err(PackError::InvalidPng(format!(
                        "{label}: unknown filter {other}"
                    )));
                }
            };
        }
        out.push(row);
    }
    Ok(out)
}

fn raw_sample(row: &[u8], bit_index: usize, bit_depth: u8) -> u32 {
    match bit_depth {
        16 => {
            let byte = bit_index / 8;
            let hi = row.get(byte).copied().unwrap_or(0) as u32;
            let lo = row.get(byte + 1).copied().unwrap_or(0) as u32;
            (hi << 8) | lo
        }
        8 => row.get(bit_index / 8).copied().unwrap_or(0) as u32,
        depth => {
            let byte = row.get(bit_index / 8).copied().unwrap_or(0) as u32;
            let shift = 8 - depth as u32 - (bit_index % 8) as u32;
            (byte >> shift) & ((1u32 << depth) - 1)
        }
    }
}

fn scale_sample(value: u32, bit_depth: u8) -> u8 {
    match bit_depth {
        16 => (value >> 8) as u8,
        8 => value as u8,
        depth => {
            let max = (1u32 << depth) - 1;
            ((value * 255 + max / 2) / max) as u8
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn decode_pixels(
    rows: &[Vec<u8>],
    width: usize,
    bit_depth: u8,
    color_type: u8,
    channels: usize,
    palette: &[[u8; 3]],
    trns: &[u8],
    mut emit: impl FnMut(usize, usize, [u8; 4]),
) {
    let depth = bit_depth as usize;
    for (y, row) in rows.iter().enumerate() {
        for x in 0..width {
            let base_bit = x * channels * depth;
            let color = match color_type {
                0 => {
                    let raw = raw_sample(row, base_bit, bit_depth);
                    let gray = scale_sample(raw, bit_depth);
                    let alpha = if trns.len() >= 2 {
                        let key = u16::from_be_bytes([trns[0], trns[1]]) as u32;
                        if raw == key { 0 } else { 255 }
                    } else {
                        255
                    };
                    [gray, gray, gray, alpha]
                }
                2 => {
                    let r = raw_sample(row, base_bit, bit_depth);
                    let g = raw_sample(row, base_bit + depth, bit_depth);
                    let b = raw_sample(row, base_bit + depth * 2, bit_depth);
                    let alpha = if trns.len() >= 6 {
                        let kr = u16::from_be_bytes([trns[0], trns[1]]) as u32;
                        let kg = u16::from_be_bytes([trns[2], trns[3]]) as u32;
                        let kb = u16::from_be_bytes([trns[4], trns[5]]) as u32;
                        if r == kr && g == kg && b == kb {
                            0
                        } else {
                            255
                        }
                    } else {
                        255
                    };
                    [
                        scale_sample(r, bit_depth),
                        scale_sample(g, bit_depth),
                        scale_sample(b, bit_depth),
                        alpha,
                    ]
                }
                3 => {
                    let index = raw_sample(row, base_bit, bit_depth) as usize;
                    let [r, g, b] = palette.get(index).copied().unwrap_or([0, 0, 0]);
                    let alpha = trns.get(index).copied().unwrap_or(255);
                    [r, g, b, alpha]
                }
                4 => {
                    let gray = scale_sample(raw_sample(row, base_bit, bit_depth), bit_depth);
                    let alpha =
                        scale_sample(raw_sample(row, base_bit + depth, bit_depth), bit_depth);
                    [gray, gray, gray, alpha]
                }
                _ => [
                    scale_sample(raw_sample(row, base_bit, bit_depth), bit_depth),
                    scale_sample(raw_sample(row, base_bit + depth, bit_depth), bit_depth),
                    scale_sample(raw_sample(row, base_bit + depth * 2, bit_depth), bit_depth),
                    scale_sample(raw_sample(row, base_bit + depth * 3, bit_depth), bit_depth),
                ],
            };
            emit(x, y, color);
        }
    }
}
