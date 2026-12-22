//! Shader-pack compatibility layer.
//!
//! Iris and OptiFine shader packs are GLSL programs intended for the GPU. This
//! crate never executes GLSL: it recognises the standard Iris/OptiFine pack
//! layout (`shaders/*.vsh`, `*.fsh`, `*.glsl`, `shaders.properties`,
//! `iris.properties`, `block.properties`, `lang/`), parses their options and
//! feature declarations, and maps them onto a deterministic CPU post-process
//! and lighting profile. Unrecognized GLSL is ignored safely rather than
//! failing the render.
//!
//! A pack without a shaderpack (or with only vanilla assets) selects
//! [`ShaderKind::Vanilla`], the plain Minecraft-like lighting/fog pipeline.

use alloc::{
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec::Vec,
};

use crate::pack::ResourcePack;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderKind {
    /// Vanilla Minecraft look; no shaderpack files.
    Vanilla,
    /// Iris-compatible shaderpack.
    Iris,
    /// OptiFine-compatible shaderpack.
    OptiFine,
}

impl ShaderKind {
    pub const fn name(self) -> &'static str {
        match self {
            ShaderKind::Vanilla => "vanilla",
            ShaderKind::Iris => "iris",
            ShaderKind::OptiFine => "optifine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneMapping {
    None,
    Reinhard,
    Filmic,
    Aces,
}

/// CPU-side shader profile consumed by the software renderer.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderSettings {
    /// Linear exposure multiplier.
    pub exposure: f32,
    /// Color saturation multiplier (1.0 = unchanged).
    pub saturation: f32,
    /// Contrast multiplier around mid-gray.
    pub contrast: f32,
    /// Output gamma (1.0 = vanilla sRGB values).
    pub gamma: f32,
    /// Vignette strength in `0..=1`.
    pub vignette: f32,
    /// Bloom blend strength in `0..=1` (0 disables the blur pass).
    pub bloom: f32,
    /// Whether directional shadows are enabled.
    pub shadows: bool,
    pub shadow_strength: f32,
    pub shadow_distance: f32,
    /// Distance fog toggle.
    pub fog: bool,
    pub fog_start: f32,
    pub fog_end: f32,
    pub fog_color: [f32; 3],
    /// Sky gradient colors.
    pub sky_zenith: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub sky_void: [f32; 3],
    /// Color/intensity of the sun disk (`intensity = 0` disables it).
    pub sun_color: [f32; 3],
    pub sun_intensity: f32,
    /// Underwater overlay support (enabled by water shader programs).
    pub underwater_fog: bool,
    pub water_fog_color: [f32; 3],
    pub water_wave_strength: f32,
    pub clouds: bool,
    pub old_lighting: bool,
    /// Extra brightness applied to emissive blocks (lit torches, powered
    /// components).
    pub emissive_boost: f32,
    pub ambient: f32,
    pub tone_mapping: ToneMapping,
    pub moon_color: [f32; 3],
}

impl Default for ShaderSettings {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            saturation: 1.0,
            contrast: 1.0,
            gamma: 1.0,
            vignette: 0.0,
            bloom: 0.0,
            shadows: false,
            shadow_strength: 1.0,
            shadow_distance: 64.0,
            fog: true,
            fog_start: 36.0,
            fog_end: 150.0,
            fog_color: [0.690, 0.804, 1.0],
            sky_zenith: [0.275, 0.490, 0.922],
            sky_horizon: [0.690, 0.804, 1.0],
            sky_void: [0.126, 0.141, 0.180],
            sun_color: [1.0, 0.95, 0.82],
            sun_intensity: 1.0,
            underwater_fog: false,
            water_fog_color: [0.05, 0.22, 0.34],
            water_wave_strength: 0.0,
            clouds: true,
            old_lighting: false,
            emissive_boost: 0.0,
            ambient: 1.0,
            tone_mapping: ToneMapping::None,
            moon_color: [0.78, 0.84, 1.0],
        }
    }
}

/// A parsed shaderpack profile, or [`ShaderPack::vanilla`] when no pack is
/// supplied.
#[derive(Debug, Clone)]
pub struct ShaderPack {
    pub kind: ShaderKind,
    pub name: String,
    pub settings: ShaderSettings,
    /// Optional pack properties from `shaders.properties`.
    pub properties: BTreeMap<String, String>,
    /// Normalized option values from properties / GLSL defines / options.txt.
    pub options: BTreeMap<String, String>,
    /// Shader program files discovered in the pack.
    pub programs: Vec<String>,
    /// OptiFine/Iris `block.<id>=...` mappings parsed from `block.properties`.
    pub block_properties: BTreeMap<u32, Vec<String>>,
    /// Non-fatal notes about unsupported shader features.
    pub warnings: Vec<String>,
}

impl Default for ShaderPack {
    fn default() -> Self {
        Self::vanilla()
    }
}

impl ShaderPack {
    /// The vanilla Minecraft-like profile.
    pub fn vanilla() -> Self {
        Self {
            kind: ShaderKind::Vanilla,
            name: "vanilla".to_string(),
            settings: ShaderSettings::default(),
            properties: BTreeMap::new(),
            options: BTreeMap::new(),
            programs: Vec::new(),
            block_properties: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }

    /// Detects whether a `ResourcePack` contains a shaderpack and which
    /// dialect it uses.
    pub fn detect(pack: &ResourcePack) -> ShaderKind {
        let mut has_iris = false;
        let mut has_shaderpack = false;
        for path in pack.paths() {
            let lower = path.to_ascii_lowercase();
            if lower == "shaders/iris.properties"
                || lower.starts_with("shaders/iris/")
                || lower == "iris.properties"
            {
                has_iris = true;
            }
            // Vanilla's own `assets/minecraft/shaders` tree is not an external
            // shaderpack; the vanilla preset represents it.
            if (lower.starts_with("shaders/") || lower == "shaders.properties")
                && (lower.ends_with(".vsh")
                    || lower.ends_with(".fsh")
                    || lower.ends_with(".gsh")
                    || lower.ends_with(".glsl")
                    || lower.ends_with(".properties"))
            {
                has_shaderpack = true;
            }
        }
        if has_iris {
            ShaderKind::Iris
        } else if has_shaderpack {
            ShaderKind::OptiFine
        } else {
            ShaderKind::Vanilla
        }
    }

    /// Loads the best CPU profile from a shaderpack stored as a
    /// [`ResourcePack`]. Returns the vanilla profile if no shader files exist.
    pub fn from_pack(pack: &ResourcePack) -> Self {
        Self::load(pack)
    }

    /// Alias for [`ShaderPack::from_pack`].
    pub fn load(pack: &ResourcePack) -> Self {
        let kind = Self::detect(pack);
        let mut shader = Self {
            kind,
            name: pack.name.clone(),
            settings: ShaderSettings::default(),
            properties: BTreeMap::new(),
            options: BTreeMap::new(),
            programs: Vec::new(),
            block_properties: BTreeMap::new(),
            warnings: Vec::new(),
        };
        if kind == ShaderKind::Vanilla {
            return shader;
        }

        // Read properties files first. Later files can override earlier ones.
        for path in [
            "shaders/shaders.properties",
            "shaders/iris.properties",
            "shaders.properties",
            "iris.properties",
            "shaders/options.txt",
            "options.txt",
        ] {
            if let Some(text) = pack.read_text(path) {
                if path.ends_with(".txt") {
                    shader.parse_options_txt(&text);
                } else {
                    shader.parse_properties(&text);
                }
            }
        }

        // Parse block.properties (OptiFine/Iris per-block shader ids).
        if let Some(text) = pack.read_text("shaders/block.properties") {
            shader.parse_block_properties(&text);
        }

        // Collect program files and scan GLSL for defines/feature hints.
        let mut program_paths: Vec<String> = pack
            .paths()
            .filter(|p| {
                let lower = p.to_ascii_lowercase();
                lower.starts_with("shaders/")
                    && (lower.ends_with(".vsh")
                        || lower.ends_with(".fsh")
                        || lower.ends_with(".gsh")
                        || lower.ends_with(".glsl"))
            })
            .map(|p| p.to_string())
            .collect();
        program_paths.sort();
        shader.programs = program_paths;

        let mut all_source = String::new();
        let program_paths = shader.programs.clone();
        for path in &program_paths {
            if let Some(text) = pack.read_text(path) {
                shader.scan_glsl(path, &text);
                all_source.push_str(&text);
                all_source.push('\n');
            }
        }
        shader.apply_feature_presets(&all_source);
        shader.apply_known_options();
        shader
    }

    /// Applies an option override, e.g. from a launcher/config UI.
    pub fn with_option(mut self, key: &str, value: &str) -> Self {
        self.set_option(key, value);
        self
    }

    /// Sets a shader option and immediately updates the CPU profile.
    pub fn set_option(&mut self, key: &str, value: &str) {
        self.options
            .insert(key.to_ascii_lowercase(), value.trim().to_string());
        self.apply_single_option(key, value);
    }

    fn parse_options_txt(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once(':').or_else(|| line.split_once('=')) {
                self.set_option(key.trim(), value.trim());
            }
        }
    }

    fn parse_properties(&mut self, text: &str) {
        let mut pending = String::new();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let continued = line.ends_with('\\');
            let piece = if continued {
                &line[..line.len() - 1]
            } else {
                line
            };
            pending.push_str(piece);
            if continued {
                continue;
            }
            let full = core::mem::take(&mut pending);
            let Some((key, value)) = full.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            self.properties
                .insert(key.to_ascii_lowercase(), value.to_string());
            // Properties like `exposure=1.1` also act as options.
            if !matches!(
                key.to_ascii_lowercase().as_str(),
                "profile" | "screen" | "sliders" | "button"
            ) {
                self.options
                    .insert(key.to_ascii_lowercase(), value.to_string());
            }
        }
    }

    fn parse_block_properties(&mut self, text: &str) {
        let mut pending = String::new();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let continued = line.ends_with('\\');
            let piece = if continued {
                &line[..line.len() - 1]
            } else {
                line
            };
            pending.push_str(piece);
            if continued {
                continue;
            }
            let full = core::mem::take(&mut pending);
            let Some((key, value)) = full.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let Some(id) = key.strip_prefix("block.") else {
                continue;
            };
            let Ok(id) = id.parse::<u32>() else {
                continue;
            };
            let names = value
                .split_whitespace()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            self.block_properties.insert(id, names);
        }
    }

    fn scan_glsl(&mut self, path: &str, text: &str) {
        let lower_path = path.to_ascii_lowercase();
        for raw_line in text.lines() {
            let line = raw_line.split("//").next().unwrap_or("").trim();
            let Some(rest) = line.strip_prefix("#define") else {
                continue;
            };
            let mut parts = rest.trim().splitn(2, char::is_whitespace);
            let Some(name) = parts.next() else {
                continue;
            };
            let value = parts.next().unwrap_or("1").trim();
            let key = name.to_ascii_lowercase();
            // Keep known options/values; all-caps defines are standard shader
            // options in both OptiFine and Iris.
            if !value.is_empty() {
                self.options.insert(key, value.to_string());
            }
        }

        // Detect feature declarations from GLSL comments and constructs.
        let content = text.to_ascii_lowercase();
        if lower_path.starts_with("shaders/shadow") {
            self.settings.shadows = true;
        }
        if lower_path.contains("water")
            || content.contains("water_wave")
            || content.contains("waterwave")
        {
            self.settings.underwater_fog = true;
            self.settings.water_wave_strength = self.settings.water_wave_strength.max(0.15);
        }
        if content.contains("bloom") || content.contains("blur") {
            self.settings.bloom = self.settings.bloom.max(0.15);
        }
        if content.contains("vignette") {
            self.settings.vignette = self.settings.vignette.max(0.18);
        }
        if content.contains("aces") || content.contains("acesfilm") {
            self.settings.tone_mapping = ToneMapping::Aces;
        } else if content.contains("filmic") {
            self.settings.tone_mapping = ToneMapping::Filmic;
        } else if content.contains("reinhard") {
            self.settings.tone_mapping = ToneMapping::Reinhard;
        }
    }

    fn apply_feature_presets(&mut self, all_source: &str) {
        match self.kind {
            ShaderKind::Vanilla => {}
            ShaderKind::Iris => {
                // Iris's default pipeline is close to vanilla with a slightly
                // cooler/brighter grading when a pack does not override it.
                self.settings.exposure = self.settings.exposure.max(1.0);
                self.settings.saturation = self.settings.saturation.max(1.04);
                if self.settings.tone_mapping == ToneMapping::None {
                    self.settings.tone_mapping = ToneMapping::Filmic;
                }
            }
            ShaderKind::OptiFine => {
                self.settings.exposure = self.settings.exposure.max(1.0);
                self.settings.saturation = self.settings.saturation.max(1.02);
            }
        }
        let lower = all_source.to_ascii_lowercase();
        if lower.contains("shadow") {
            self.settings.shadows = true;
        }
        if lower.contains("cloud") {
            self.settings.clouds = true;
        }
        if lower.contains("fog") {
            self.settings.fog = true;
        }
        // A pack with deferred/composite programs implies a lighting pass.
        if self
            .programs
            .iter()
            .any(|p| p.contains("deferred") || p.contains("shadow"))
        {
            self.settings.shadows = true;
        }
        if self.warnings.is_empty() && !self.programs.is_empty() {
            self.warnings.push(format!(
                "{} shader program(s) detected; GLSL is approximated on the CPU pipeline",
                self.programs.len()
            ));
        }
    }

    fn apply_known_options(&mut self) {
        let keys: Vec<String> = self.options.keys().cloned().collect();
        for key in keys {
            if let Some(value) = self.options.get(&key).cloned() {
                self.apply_single_option(&key, &value);
            }
        }
    }

    fn apply_single_option(&mut self, key: &str, value: &str) {
        let key = key.to_ascii_lowercase();
        let value = value.trim();
        let lower = value.to_ascii_lowercase();
        let parse_f = |fallback: f32| parse_number(value).unwrap_or(fallback);
        let parse_bool = |fallback: bool| match lower.as_str() {
            "true" | "on" | "yes" | "1" => true,
            "false" | "off" | "no" | "0" => false,
            _ => fallback,
        };
        match key.as_str() {
            "shadowdistance" | "shadow_distance" => {
                let d = parse_f(self.settings.shadow_distance);
                self.settings.shadow_distance = d.max(0.0);
                self.settings.shadows = d > 0.0;
            }
            "shadows" | "shadow" | "shadow.enabled" | "enableshadows" | "enable_shadows" => {
                self.settings.shadows = parse_bool(self.settings.shadows);
            }
            "shadowstrength" | "shadow_strength" | "shadow_hardware_filtering" => {
                self.settings.shadow_strength =
                    parse_f(self.settings.shadow_strength).clamp(0.0, 1.0);
            }
            "bloom" | "bloom_strength" | "bloomstrength" => {
                self.settings.bloom = parse_f(self.settings.bloom).clamp(0.0, 1.0);
            }
            "vignette" | "vignette_strength" => {
                self.settings.vignette = parse_f(self.settings.vignette).clamp(0.0, 1.0);
            }
            "exposure" | "gamma_exposure" => {
                self.settings.exposure = parse_f(self.settings.exposure).clamp(0.05, 8.0);
            }
            "saturation" | "color_saturation" => {
                self.settings.saturation = parse_f(self.settings.saturation).clamp(0.0, 3.0);
            }
            "contrast" | "color_contrast" => {
                self.settings.contrast = parse_f(self.settings.contrast).clamp(0.0, 3.0);
            }
            "gamma" | "output_gamma" => {
                self.settings.gamma = parse_f(self.settings.gamma).clamp(0.2, 3.0);
            }
            "fog" | "fog.enabled" => {
                self.settings.fog = parse_bool(self.settings.fog);
            }
            "fogstart" | "fog_start" => {
                self.settings.fog_start = parse_f(self.settings.fog_start).max(0.0);
            }
            "fogend" | "fog_end" => {
                self.settings.fog_end = parse_f(self.settings.fog_end).max(0.0);
            }
            "fogcolor" | "fog_color" => {
                if let Some(c) = parse_color(value) {
                    self.settings.fog_color = c;
                }
            }
            "shadow_distance_far" => { /* consumed above */ }
            "underwaterfog" | "underwater_fog" => {
                self.settings.underwater_fog = parse_bool(self.settings.underwater_fog);
            }
            "watercolor" | "water_color" | "water_fog_color" => {
                if let Some(c) = parse_color(value) {
                    self.settings.water_fog_color = c;
                }
            }
            "waterwave" | "water_wave" | "wave" => {
                self.settings.water_wave_strength =
                    parse_f(self.settings.water_wave_strength).clamp(0.0, 1.0);
            }
            "clouds" => {
                self.settings.clouds = parse_bool(self.settings.clouds);
            }
            "oldlighting" | "old_lighting" => {
                self.settings.old_lighting = parse_bool(self.settings.old_lighting);
            }
            "ambient" | "ambient_light" => {
                self.settings.ambient = parse_f(self.settings.ambient).clamp(0.1, 2.0);
            }
            "emissive" | "emissive_boost" => {
                self.settings.emissive_boost =
                    parse_f(self.settings.emissive_boost).clamp(0.0, 2.0);
            }
            "sunintensity" | "sun_intensity" | "sun" => {
                if lower == "true" || lower == "false" {
                    self.settings.sun_intensity = if lower == "true" { 1.0 } else { 0.0 };
                } else {
                    self.settings.sun_intensity =
                        parse_f(self.settings.sun_intensity).clamp(0.0, 2.0);
                }
            }
            "sun_color" | "suncolor" => {
                if let Some(c) = parse_color(value) {
                    self.settings.sun_color = c;
                }
            }
            "skyzenith" | "sky_zenith" | "zenith" => {
                if let Some(c) = parse_color(value) {
                    self.settings.sky_zenith = c;
                    self.settings.fog_color = c;
                }
            }
            "skyhorizon" | "sky_horizon" | "horizon" => {
                if let Some(c) = parse_color(value) {
                    self.settings.sky_horizon = c;
                }
            }
            "tonemapping" | "tone_mapping" | "tonemap" => {
                self.settings.tone_mapping = match lower.as_str() {
                    "aces" => ToneMapping::Aces,
                    "filmic" => ToneMapping::Filmic,
                    "reinhard" => ToneMapping::Reinhard,
                    _ => ToneMapping::None,
                };
            }
            _ => {}
        }
    }
}

fn parse_number(value: &str) -> Option<f32> {
    let value = value.trim();
    if let Ok(v) = value.parse::<f32>() {
        return Some(v);
    }
    // GLSL literals such as `1.2f` / `0.5F`.
    if let Some(stripped) = value.strip_suffix(['f', 'F']) {
        return stripped.parse::<f32>().ok();
    }
    // vec3(1.0, 0.5, 0.2)
    if let Some(start) = value.find('(')
        && let Some(end) = value.rfind(')')
    {
        return value[start + 1..end]
            .split(',')
            .next()
            .and_then(parse_number);
    }
    None
}

fn parse_color(value: &str) -> Option<[f32; 3]> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]);
        }
        if hex.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]);
        }
        return None;
    }
    let inner = value
        .strip_prefix("vec3")
        .or_else(|| value.strip_prefix("vec4"))
        .unwrap_or(value);
    let inner = inner
        .trim()
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(inner);
    let parts: Vec<f32> = inner
        .split([',', ' ', '\t'])
        .filter(|p| !p.is_empty())
        .filter_map(parse_number)
        .collect();
    if parts.len() >= 3 {
        Some([parts[0], parts[1], parts[2]])
    } else {
        None
    }
}
