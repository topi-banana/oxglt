//! Vanilla-compatible resource pack loading.
//!
//! Supports unzipped pack folders, `.zip` resource packs and Minecraft client
//! jars (`.jar`, which contain the vanilla assets tree). Packs are opened
//! read-only and looked up using the standard layout:
//!
//! ```text
//! pack.mcmeta
//! assets/minecraft/textures/block/<name>.png
//! assets/minecraft/models/block/<name>.json
//! assets/minecraft/blockstates/<name>.json
//! ```

use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde_json::Value;
use zip::ZipArchive;

use crate::texture::TextureImage;

#[derive(Debug)]
enum PackSource {
    Dir(PathBuf),
    Zip(Arc<Mutex<ZipArchive<fs::File>>>),
}

pub struct ResourcePack {
    /// Display name (folder/file stem).
    pub name: String,
    /// Description text from `pack.mcmeta`, if any.
    pub description: String,
    /// `pack.pack_format` from `pack.mcmeta`, if any.
    pub pack_format: Option<i64>,
    /// Human-readable supported format range, if declared.
    pub supported_formats: Option<String>,
    /// Path this pack was loaded from.
    pub origin: PathBuf,
    /// Whether this pack came from a client jar without a root pack.mcmeta.
    pub is_jar: bool,
    source: PackSource,
    prefix: String,
}

impl std::fmt::Debug for ResourcePack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourcePack")
            .field("name", &self.name)
            .field("pack_format", &self.pack_format)
            .field("origin", &self.origin)
            .finish()
    }
}

impl ResourcePack {
    /// Opens a resource pack directory, zip or jar.
    pub fn open(path: &Path) -> Result<Self, String> {
        let meta = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.is_dir() {
            Self::open_dir(path)
        } else {
            Self::open_zip(path)
        }
    }

    fn open_dir(path: &Path) -> Result<Self, String> {
        let root = if dir_has_pack_content(path) {
            path.to_path_buf()
        } else {
            let mut subdirs: Vec<PathBuf> = fs::read_dir(path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_dir() && dir_has_pack_content(p))
                .collect();
            subdirs.sort();
            subdirs.into_iter().next().ok_or_else(|| {
                format!("{} is not a resource pack (no pack.mcmeta)", path.display())
            })?
        };

        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "resource-pack".to_string());
        let mut pack = Self {
            name,
            description: String::new(),
            pack_format: None,
            supported_formats: None,
            origin: root.clone(),
            is_jar: false,
            source: PackSource::Dir(root),
            prefix: String::new(),
        };
        if let Some(meta_bytes) = pack.read_asset("pack.mcmeta") {
            pack.apply_meta(&meta_bytes);
        }
        Ok(pack)
    }

    fn open_zip(path: &Path) -> Result<Self, String> {
        let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let archive = ZipArchive::new(file).map_err(|e| format!("{}: {e}", path.display()))?;
        let archive = Arc::new(Mutex::new(archive));
        let prefix = {
            let archive = archive.lock().map_err(|_| "zip archive lock failed")?;
            find_zip_prefix(&archive).ok_or_else(|| {
                format!("{} is not a resource pack or Minecraft jar", path.display())
            })?
        };
        let stem = path
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "resource-pack".to_string());
        let mut pack = Self {
            name: stem,
            description: String::new(),
            pack_format: None,
            supported_formats: None,
            origin: path.to_path_buf(),
            is_jar: path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jar")),
            source: PackSource::Zip(archive),
            prefix,
        };
        if let Some(meta_bytes) = pack.read_asset("pack.mcmeta") {
            pack.apply_meta(&meta_bytes);
        }
        Ok(pack)
    }

    fn apply_meta(&mut self, bytes: &[u8]) {
        let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
            return;
        };
        let Some(pack) = value.get("pack") else {
            return;
        };
        if let Some(format) = pack.get("pack_format").and_then(Value::as_i64) {
            self.pack_format = Some(format);
        }
        if let Some(formats) = pack.get("supported_formats") {
            self.supported_formats = match formats {
                Value::Number(n) => n.as_i64().map(|v| v.to_string()),
                Value::Array(arr) => {
                    let min = arr.first().and_then(Value::as_i64);
                    let max = arr.get(1).and_then(Value::as_i64);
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

    /// Reads a file at `relative` from the pack root (or the detected nested
    /// folder prefix for zips).
    pub fn read_asset(&self, relative: &str) -> Option<Vec<u8>> {
        let relative = relative.trim_start_matches('/');
        match &self.source {
            PackSource::Dir(root) => fs::read(root.join(relative)).ok(),
            PackSource::Zip(archive) => {
                let entry_name = format!("{}{}", self.prefix, relative);
                let mut archive = archive.lock().ok()?;
                // Resolve a case-insensitive/backslash-normalized name first so
                // the archive is not mutably borrowed while scanning names.
                let resolved = if archive.index_for_name(&entry_name).is_some() {
                    entry_name.clone()
                } else {
                    let normalized = entry_name.replace('\\', "/");
                    archive
                        .file_names()
                        .filter_map(Result::ok)
                        .find(|name| name.replace('\\', "/").eq_ignore_ascii_case(&normalized))
                        .map(|name| name.into_owned())?
                };
                let mut file = archive.by_name(&resolved).ok()?;
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).ok()?;
                Some(bytes)
            }
        }
    }

    /// Reads a text asset as UTF-8.
    pub fn read_text(&self, relative: &str) -> Option<String> {
        let bytes = self.read_asset(relative)?;
        String::from_utf8(bytes).ok()
    }

    /// Reads a PNG texture by resource location (`minecraft:block/stone`).
    /// Returns `Ok(None)` if the pack does not provide that texture.
    pub fn read_texture(&self, resloc: &str) -> Result<Option<TextureImage>, String> {
        let (namespace, path) = split_resloc(resloc);
        let mut candidates = Vec::new();
        let base = format!("assets/{namespace}/textures/");
        candidates.push(format!("{base}{path}.png"));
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
            let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
                .map_err(|e| format!("{candidate}: {e}"))?;
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            if w == 0 || h == 0 {
                return Err(format!("{candidate}: empty image"));
            }
            return Ok(Some(TextureImage::new(w, h, rgba.into_raw())));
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

fn dir_has_pack_content(path: &Path) -> bool {
    path.join("pack.mcmeta").is_file() || path.join("assets").is_dir()
}

fn find_zip_prefix(archive: &ZipArchive<fs::File>) -> Option<String> {
    let mut meta_prefixes: Vec<String> = Vec::new();
    let mut asset_prefixes: Vec<(usize, String)> = Vec::new();
    for raw_name in archive.file_names().flatten() {
        let name = raw_name.replace('\\', "/");
        if let Some(prefix) = name.strip_suffix("pack.mcmeta") {
            // Ignore pack.mcmeta files that belong to the assets tree (e.g.
            // `assets/pack.mcmeta` in Mojang's assets zips) or datapacks.
            if !prefix.contains("assets/") && !prefix.contains("/datapacks/") {
                meta_prefixes.push(prefix.to_string());
            }
        }
        if let Some(idx) = name.find("assets/minecraft/") {
            let at_boundary = idx == 0 || name.as_bytes()[idx - 1] == b'/';
            if at_boundary {
                let prefix = name[..idx].to_string();
                asset_prefixes.push((prefix.len(), prefix));
            }
        }
    }
    // Prefer the root that actually contains `assets/minecraft/`; zips such
    // as Mojang's assets archives have no root pack.mcmeta and may contain
    // unrelated nested `pack.mcmeta` files.
    if let Some((_, prefix)) = asset_prefixes.into_iter().min_by_key(|(len, _)| *len) {
        return Some(prefix);
    }
    meta_prefixes.into_iter().min_by_key(String::len)
}

fn text_component_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(text_component_to_string)
            .collect::<Vec<_>>()
            .join(""),
        Value::Object(map) => {
            let mut out = String::new();
            if let Some(text) = map.get("text").and_then(Value::as_str) {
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

/// A pack found by scanning the usual Minecraft locations.
#[derive(Debug, Clone)]
pub struct PackCandidate {
    pub path: PathBuf,
    pub name: String,
    pub source: &'static str,
    pub detail: String,
    pub is_jar: bool,
}

/// Scans common resource pack directories and installed Minecraft client jars.
pub fn discover_packs() -> Vec<PackCandidate> {
    let mut candidates = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let mut pack_dirs: Vec<(PathBuf, &'static str)> = Vec::new();
    if let Ok(cwd) = env::current_dir() {
        pack_dirs.push((cwd.join("resourcepacks"), "project"));
    }
    if let Some(home) = home_dir() {
        if let Ok(mc_home) = env::var("MINECRAFT_HOME") {
            pack_dirs.push((PathBuf::from(mc_home).join("resourcepacks"), "minecraft"));
        }
        pack_dirs.push((home.join(".minecraft/resourcepacks"), "minecraft"));
        pack_dirs.push((
            home.join(".var/app/com.mojang.Minecraft/.minecraft/resourcepacks"),
            "flatpak",
        ));
        pack_dirs.push((
            home.join("snap/minecraft-java-edition/current/.minecraft/resourcepacks"),
            "snap",
        ));
    }

    for (dir, source) in &pack_dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut entries: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    || p.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            })
            .collect();
        entries.sort();
        for path in entries {
            let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !seen.insert(canonical) {
                continue;
            }
            if let Ok(pack) = ResourcePack::open(&path) {
                let detail = format_meta(&pack);
                candidates.push(PackCandidate {
                    path,
                    name: pack.name.clone(),
                    source,
                    detail,
                    is_jar: pack.is_jar,
                });
            }
        }
    }

    // Installed vanilla client jars contain the vanilla assets tree.
    if let Some(home) = home_dir() {
        let mut version_roots = Vec::new();
        if let Ok(mc_home) = env::var("MINECRAFT_HOME") {
            version_roots.push(PathBuf::from(mc_home).join("versions"));
        }
        version_roots.push(home.join(".minecraft/versions"));
        version_roots.push(home.join(".var/app/com.mojang.Minecraft/.minecraft/versions"));
        for versions in version_roots {
            let Ok(entries) = fs::read_dir(&versions) else {
                continue;
            };
            for entry in entries.filter_map(|e| e.ok()) {
                let dir = entry.path();
                if !dir.is_dir() {
                    continue;
                }
                let Ok(jars) = fs::read_dir(&dir) else {
                    continue;
                };
                for jar in jars.filter_map(|e| e.ok()).map(|e| e.path()) {
                    if !jar
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
                    {
                        continue;
                    }
                    let fname = jar.file_name().unwrap_or_default().to_string_lossy();
                    if fname.contains("-sources") || fname.contains("-javadoc") {
                        continue;
                    }
                    let canonical = fs::canonicalize(&jar).unwrap_or_else(|_| jar.clone());
                    if !seen.insert(canonical) {
                        continue;
                    }
                    if let Ok(_pack) = ResourcePack::open(&jar) {
                        let version = dir
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        candidates.push(PackCandidate {
                            path: jar,
                            name: format!("Vanilla {version}"),
                            source: "client jar",
                            detail: "vanilla assets".to_string(),
                            is_jar: true,
                        });
                    }
                }
            }
        }
    }

    // Prefer selectable resource packs over client jars, keeping the order
    // deterministic within each group.
    candidates.sort_by_key(|c| (c.is_jar, c.name.to_lowercase()));
    candidates
}

fn format_meta(pack: &ResourcePack) -> String {
    match (pack.pack_format, &pack.supported_formats) {
        (Some(f), Some(range)) => format!("format {f} ({range})"),
        (Some(f), None) => format!("format {f}"),
        (None, _) if pack.is_jar => "client jar".to_string(),
        _ => "no pack_format".to_string(),
    }
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests;
