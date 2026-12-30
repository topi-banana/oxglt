//! WebAssembly bindings for the `oxglt` CPU renderer.
//!
//! The crate exposes a small, JS-friendly surface: a [`World`] (a cluster with
//! the redstone/piston blocks and solid cubes registered), a [`Renderer`] that
//! can optionally bake a resource pack and shader pack, and [`RenderedImage`].
//! Block states are passed as strings such as `"sticky_piston[facing=east]"`;
//! see `state` for the accepted syntax.

use oxglt_blocks::tnt::PrimedTnt;
use oxglt_core::{
    block::{Block, ConductorArgs},
    cluster::Cluster,
    palette::Palette,
};
use oxglt_render::{
    Camera, Renderer as CpuRenderer, ResourcePack, ShaderPack, TextureImage, Vec3,
    blocks::{BRICKS, OAK_PLANKS, STONE, TINTED_GLASS},
};
use oxglt_util::{blockstate::BlockState, pos::BlockPos};
use wasm_bindgen::prelude::*;

mod state;

use state::{format_block_state, parse_block_state};

/// Number of chunk sections in a [`World`]: y ranges over `[0, 384)`.
pub const SECTIONS: usize = 24;
/// Exclusive upper bound of the world height.
pub const WORLD_HEIGHT: i32 = 16 * SECTIONS as i32;
/// Largest supported render dimension in pixels.
const MAX_RENDER_DIMENSION: u32 = 4096;
/// Upper bound for a single `fill` call, to keep accidental allocations sane.
const MAX_FILL_VOLUME: i64 = 2_000_000;

/// Full solid cube that acts as a redstone conductor, matching the stand-in
/// used by the CLI, GUI demo and renderer examples.
struct SolidBlock;

impl<const N: usize> Block<N> for SolidBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        true
    }
}

static SOLID_BLOCK: SolidBlock = SolidBlock;

/// Pushable, non-redstone-conducting full cube standing in for tinted glass
/// (`Blocks.TINTED_GLASS` uses `isRedstoneConductor(Blocks::never)`).
struct TintedGlassBlock;

impl<const N: usize> Block<N> for TintedGlassBlock {}

static TINTED_GLASS_BLOCK: TintedGlassBlock = TintedGlassBlock;

fn palette() -> Palette<'static, SECTIONS> {
    let mut palette = Palette::new();
    oxglt_blocks::register(&mut palette);
    for state in [STONE, OAK_PLANKS, BRICKS] {
        palette.register(state, &SOLID_BLOCK);
    }
    palette.register(TINTED_GLASS, &TINTED_GLASS_BLOCK);
    palette
}

/// Installs a panic hook that forwards Rust panics to `console.error`.
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

/// A small Minecraft-like world backed by [`Cluster`].
#[wasm_bindgen]
pub struct World {
    cluster: Cluster<'static, SECTIONS>,
}

/// Plain-data snapshot of a live entity, converted to a JavaScript object by
/// [`World::entities`].
#[derive(Debug, Clone, PartialEq)]
struct EntitySnapshot {
    kind: &'static str,
    position: [i32; 3],
    fuse: Option<i32>,
    explosion_power: Option<f32>,
    block_state: Option<String>,
}

impl World {
    fn entity_snapshots(&self) -> Vec<EntitySnapshot> {
        self.cluster
            .entities()
            .map(|entity| {
                let pos = entity.pos();
                let position = [pos.x(), pos.y(), pos.z()];
                if let Some(tnt) = entity.as_any().downcast_ref::<PrimedTnt>() {
                    EntitySnapshot {
                        kind: "primed_tnt",
                        position,
                        fuse: Some(tnt.get_fuse()),
                        explosion_power: Some(tnt.explosion_power()),
                        block_state: Some(format_block_state(tnt.get_block_state())),
                    }
                } else {
                    EntitySnapshot {
                        kind: "unknown",
                        position,
                        fuse: None,
                        explosion_power: None,
                        block_state: None,
                    }
                }
            })
            .collect()
    }

    fn try_set_block(&mut self, x: i32, y: i32, z: i32, state: &str) -> Result<(), String> {
        let state = parse_block_state(state)?;
        if !(0..WORLD_HEIGHT).contains(&y) {
            return Err(format!(
                "y={y} is outside the world height (0..{WORLD_HEIGHT})"
            ));
        }
        self.cluster.set_block(BlockPos::new(x, y, z), state, 3);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn try_fill(
        &mut self,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        state: &str,
    ) -> Result<u32, String> {
        let state = parse_block_state(state)?;
        let x_min = x0.min(x1);
        let x_max = x0.max(x1);
        let y_min = y0.min(y1);
        let y_max = y0.max(y1);
        let z_min = z0.min(z1);
        let z_max = z0.max(z1);
        if y_min < 0 || y_max >= WORLD_HEIGHT {
            return Err(format!(
                "fill y range {y_min}..={y_max} is outside the world height (0..{WORLD_HEIGHT})"
            ));
        }
        let volume = (x_max as i64 - x_min as i64 + 1)
            * (y_max as i64 - y_min as i64 + 1)
            * (z_max as i64 - z_min as i64 + 1);
        if volume > MAX_FILL_VOLUME {
            return Err(format!(
                "fill volume {volume} exceeds the limit of {MAX_FILL_VOLUME} blocks"
            ));
        }
        let mut changed = 0u32;
        for y in y_min..=y_max {
            for z in z_min..=z_max {
                for x in x_min..=x_max {
                    if self.cluster.set_block(BlockPos::new(x, y, z), state, 3) {
                        changed += 1;
                    }
                }
            }
        }
        Ok(changed)
    }
}

#[wasm_bindgen]
impl World {
    #[wasm_bindgen(constructor)]
    pub fn new() -> World {
        World {
            cluster: Cluster::new(palette()),
        }
    }

    /// Places a block using vanilla `setBlock` semantics (flags = 3).
    ///
    /// `state` is a block-state string such as `"stone"`,
    /// `"sticky_piston[facing=east]"` or `"observer[facing=up]"`.
    pub fn set_block(&mut self, x: i32, y: i32, z: i32, state: &str) -> Result<(), JsError> {
        self.try_set_block(x, y, z, state)
            .map_err(|error| JsError::new(&error))
    }

    /// Returns the block state at a position as a block-state string, or
    /// `"air"` for unloaded/empty positions.
    pub fn get_block(&self, x: i32, y: i32, z: i32) -> String {
        let state = self
            .cluster
            .get_block_state(BlockPos::new(x, y, z))
            .unwrap_or(BlockState::AIR);
        format_block_state(state)
    }

    /// Fills an inclusive axis-aligned box with `state`, returning the number
    /// of blocks that changed.
    #[allow(clippy::too_many_arguments)]
    pub fn fill(
        &mut self,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        state: &str,
    ) -> Result<u32, JsError> {
        self.try_fill(x0, y0, z0, x1, y1, z1, state)
            .map_err(|error| JsError::new(&error))
    }

    /// Advances the simulation by `ticks` game ticks.
    pub fn tick(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.cluster.tick();
        }
    }

    #[wasm_bindgen(getter = gameTime)]
    pub fn game_time(&self) -> f64 {
        self.cluster.game_time() as f64
    }

    /// Live entities as plain JavaScript objects in registration order.
    ///
    /// Primed TNT is reported as
    /// `{ type: "primed_tnt", position: [x, y, z], fuse, explosionPower, blockState }`.
    #[wasm_bindgen(getter)]
    pub fn entities(&self) -> js_sys::Array {
        let entities = js_sys::Array::new();
        for snapshot in self.entity_snapshots() {
            let object = js_sys::Object::new();
            set_property(&object, "type", &JsValue::from_str(snapshot.kind));

            let position = js_sys::Array::new();
            for coordinate in snapshot.position {
                position.push(&JsValue::from(coordinate));
            }
            set_property(&object, "position", &position);

            if let Some(fuse) = snapshot.fuse {
                set_property(&object, "fuse", &JsValue::from(fuse));
            }
            if let Some(power) = snapshot.explosion_power {
                set_property(&object, "explosionPower", &JsValue::from_f64(power as f64));
            }
            if let Some(state) = &snapshot.block_state {
                set_property(&object, "blockState", &JsValue::from_str(state));
            }
            entities.push(&object);
        }
        entities
    }
}

fn set_property(object: &js_sys::Object, key: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(object, &JsValue::from_str(key), value);
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// Prepared software renderer with baked models and textures.
#[wasm_bindgen]
pub struct Renderer {
    inner: CpuRenderer,
}

impl Renderer {
    #[allow(clippy::too_many_arguments)]
    fn try_render(
        &self,
        world: &World,
        x: f32,
        y: f32,
        z: f32,
        yaw: f32,
        pitch: f32,
        fov: f32,
        width: u32,
        height: u32,
    ) -> Result<RenderedImage, String> {
        if width == 0 || height == 0 {
            return Err("render width and height must be positive".to_string());
        }
        if width > MAX_RENDER_DIMENSION || height > MAX_RENDER_DIMENSION {
            return Err(format!(
                "render dimensions are limited to {MAX_RENDER_DIMENSION}x{MAX_RENDER_DIMENSION}"
            ));
        }
        if ![x, y, z, yaw, pitch, fov].iter().all(|v| v.is_finite()) {
            return Err("camera values must be finite numbers".to_string());
        }
        if fov <= 0.0 || fov >= 180.0 {
            return Err("camera fov must be between 0 and 180 degrees".to_string());
        }
        let camera = Camera::from_degrees(Vec3::new(x, y, z), yaw, pitch, fov);
        let image = self.inner.render(&world.cluster, camera, width, height);
        Ok(RenderedImage {
            width: image.width,
            height: image.height,
            rgba: image.rgba,
        })
    }
}

fn build_renderer(resource_pack: &[u8], shader_pack: &[u8]) -> Result<CpuRenderer, String> {
    let resource = if resource_pack.is_empty() {
        None
    } else {
        Some(
            ResourcePack::from_zip_bytes(resource_pack)
                .map_err(|error| format!("resource pack: {error}"))?,
        )
    };
    let shader = if shader_pack.is_empty() {
        None
    } else {
        let pack = ResourcePack::from_zip_bytes(shader_pack)
            .map_err(|error| format!("shader pack: {error}"))?;
        Some(ShaderPack::from_pack(&pack))
    };
    Ok(CpuRenderer::new(resource.as_ref(), shader.as_ref()))
}

#[wasm_bindgen]
impl Renderer {
    /// Creates a renderer using the built-in models and procedural fallback
    /// textures.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Renderer {
        Renderer {
            inner: CpuRenderer::new(None, None),
        }
    }

    /// Creates a renderer baked from a resource pack `.zip`/`.jar` byte buffer.
    pub fn from_resource_pack(bytes: &[u8]) -> Result<Renderer, JsError> {
        Self::from_packs(bytes, &[])
    }

    /// Creates a renderer from optional resource-pack and shader-pack byte
    /// buffers. Pass an empty buffer to omit either pack.
    pub fn from_packs(resource_pack: &[u8], shader_pack: &[u8]) -> Result<Renderer, JsError> {
        build_renderer(resource_pack, shader_pack)
            .map(|inner| Renderer { inner })
            .map_err(|error| JsError::new(&error))
    }

    /// Renders one frame. The camera uses degrees, matching
    /// `Camera::from_degrees` in `oxglt-render`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        world: &World,
        x: f32,
        y: f32,
        z: f32,
        yaw: f32,
        pitch: f32,
        fov: f32,
        width: u32,
        height: u32,
    ) -> Result<RenderedImage, JsError> {
        self.try_render(world, x, y, z, yaw, pitch, fov, width, height)
            .map_err(|error| JsError::new(&error))
    }

    #[wasm_bindgen(getter = shaderName)]
    pub fn shader_name(&self) -> String {
        self.inner.shader.name.clone()
    }

    #[wasm_bindgen(getter = shaderKind)]
    pub fn shader_kind(&self) -> String {
        self.inner.shader.kind.name().to_string()
    }

    /// Non-fatal notes collected while baking the resource/shader pack.
    #[wasm_bindgen(getter)]
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = self.inner.scene.warnings.clone();
        warnings.extend(self.inner.shader.warnings.iter().cloned());
        warnings
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

/// A rendered frame: straight-alpha RGBA8 pixels plus a standalone PNG encoder.
#[wasm_bindgen]
pub struct RenderedImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[wasm_bindgen]
impl RenderedImage {
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Row-major RGBA8 pixels (`width * height * 4` bytes).
    pub fn rgba(&self) -> Vec<u8> {
        self.rgba.clone()
    }

    /// Encodes the frame as a PNG file.
    pub fn png(&self) -> Vec<u8> {
        TextureImage::new(self.width, self.height, self.rgba.clone()).encode_png()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_edits_and_ticks() {
        let mut world = World::new();
        world.try_set_block(0, 0, 0, "stone").unwrap();
        assert_eq!(world.get_block(0, 0, 0), "stone");
        assert!(world.try_set_block(0, 0, 0, "not_a_block").is_err());
        assert!(world.try_set_block(0, -1, 0, "stone").is_err());

        let changed = world.try_fill(0, 1, 0, 2, 1, 2, "oak_planks").unwrap();
        assert_eq!(changed, 9);
        assert_eq!(world.get_block(2, 1, 2), "oak_planks");

        world
            .try_set_block(0, 2, 0, "sticky_piston[facing=east]")
            .unwrap();
        world.try_set_block(1, 2, 0, "slime_block").unwrap();
        world
            .try_set_block(2, 2, 2, "note_block[instrument=snare,note=7]")
            .unwrap();
        assert_eq!(
            world.get_block(2, 2, 2),
            "note_block[instrument=harp,powered=false,note=7]"
        );
        world.try_set_block(-2, 2, 0, "tnt").unwrap();
        assert_eq!(world.get_block(-2, 2, 0), "tnt[unstable=false]");
        world.try_set_block(0, 2, -1, "redstone_block").unwrap();
        world.tick(8);
        assert_eq!(world.get_block(2, 2, 0), "slime_block");
        assert_eq!(
            world.get_block(0, 2, 0),
            "sticky_piston[facing=east,extended=true]"
        );
    }

    #[test]
    fn tnt_duper_restores_blocks_and_primes_tnt() {
        let y = 2;
        let mut world = World::new();
        for (x, y, z, state) in [
            (0, y, 0, "tnt"),
            (1, y, 0, "observer[facing=north]"),
            (2, y, 0, "sticky_piston[facing=west]"),
            (-2, y, 0, "piston[facing=east]"),
            (0, y + 1, 0, "note_block"),
            (-1, y + 1, 0, "observer[facing=east]"),
            (0, y - 1, 1, "stone"),
            (1, y, 1, "redstone_block"),
            (0, y, 1, "redstone_wire"),
            (-1, y, 1, "note_block"),
        ] {
            world.try_set_block(x, y, z, state).unwrap();
        }

        // Activation pulse for the sticky piston.
        world.try_set_block(2, y, 1, "redstone_block").unwrap();
        world.tick(1);
        world.try_set_block(2, y, 1, "air").unwrap();
        world.tick(12);

        assert_eq!(world.get_block(-1, y, 0), "air");
        assert_eq!(world.get_block(0, y, 0), "tnt[unstable=false]");
        assert_eq!(
            world.get_block(1, y, 0),
            "observer[facing=north,powered=false]"
        );
        assert!(
            world
                .entity_snapshots()
                .iter()
                .any(|snapshot| snapshot.kind == "primed_tnt")
        );
    }

    #[test]
    fn tnt_duper_with_observer_slime_chain_primes_tnt() {
        let y = 2;
        let mut world = World::new();
        for (x, y, z, state) in [
            (0, y, 0, "tnt"),
            (0, y + 1, 1, "observer[facing=south]"),
            (0, y - 1, -1, "observer[facing=east]"),
            (-1, y - 1, -1, "observer[facing=down]"),
            (1, y - 1, -1, "tinted_glass"),
            (0, y, 1, "slime_block"),
            (-1, y + 1, 0, "slime_block"),
            (-1, y + 1, 1, "slime_block"),
            (1, y - 1, 0, "slime_block"),
            (1, y - 1, 1, "slime_block"),
            (-1, y, 1, "slime_block"),
            (0, y - 1, 1, "slime_block"),
            (-1, y, -1, "stone"),
            (-2, y, -1, "stone"),
            (2, y - 1, 0, "piston[facing=west]"),
            (-3, y - 1, -1, "sticky_piston[facing=east]"),
            (-3, y, -1, "piston[facing=up]"),
            (-1, y - 1, 0, "piston[facing=east]"),
        ] {
            world.try_set_block(x, y, z, state).unwrap();
        }

        // Activation pulse behind the west-facing normal piston.
        world.try_set_block(3, y - 1, 0, "redstone_block").unwrap();
        world.tick(1);
        world.try_set_block(3, y - 1, 0, "air").unwrap();
        world.tick(12);

        assert_eq!(world.get_block(-1, y, 0), "air");
        assert_eq!(world.get_block(0, y, 0), "tnt[unstable=false]");
        assert_eq!(
            world.get_block(0, y + 1, 1),
            "observer[facing=south,powered=false]"
        );
        assert_eq!(
            world.get_block(0, y - 1, -1),
            "observer[facing=east,powered=false]"
        );
        assert_eq!(
            world.get_block(-1, y - 1, -1),
            "observer[facing=down,powered=false]"
        );
        assert_eq!(world.get_block(1, y - 1, -1), "tinted_glass");
        assert_eq!(
            world.get_block(2, y - 1, 0),
            "piston[facing=west,extended=false]"
        );
        assert_eq!(
            world.get_block(-3, y - 1, -1),
            "sticky_piston[facing=east,extended=false]"
        );
        assert_eq!(
            world.get_block(-3, y, -1),
            "piston[facing=up,extended=false]"
        );
        assert_eq!(
            world.get_block(-1, y - 1, 0),
            "piston[facing=east,extended=false]"
        );
        assert!(
            world
                .entity_snapshots()
                .iter()
                .any(|snapshot| snapshot.kind == "primed_tnt")
        );
    }

    #[test]
    fn world_reports_primed_tnt_entities() {
        let mut world = World::new();
        assert!(world.entity_snapshots().is_empty());

        world.try_set_block(0, 1, 0, "tnt").unwrap();
        world.try_set_block(1, 1, 0, "redstone_block").unwrap();
        let snapshots = world.entity_snapshots();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].kind, "primed_tnt");
        assert_eq!(snapshots[0].position, [0, 1, 0]);
        assert_eq!(snapshots[0].fuse, Some(80));
        assert_eq!(snapshots[0].explosion_power, Some(4.0));
        assert_eq!(
            snapshots[0].block_state.as_deref(),
            Some("tnt[unstable=false]")
        );

        world.tick(1);
        assert_eq!(world.entity_snapshots()[0].fuse, Some(79));
    }

    #[test]
    fn world_accepts_and_connects_glass_pane() {
        let mut world = World::new();
        world.try_set_block(0, 2, 0, "glass_pane").unwrap();
        assert_eq!(
            world.get_block(0, 2, 0),
            "glass_pane[north=false,east=false,south=false,west=false,waterlogged=false]"
        );
        assert!(
            world
                .try_set_block(1, 2, 0, "glass_pane[waterlogged=true]")
                .is_ok()
        );
        assert_eq!(
            world.get_block(0, 2, 0),
            "glass_pane[north=false,east=true,south=false,west=false,waterlogged=false]"
        );
        assert_eq!(
            world.get_block(1, 2, 0),
            "glass_pane[north=false,east=false,south=false,west=true,waterlogged=true]"
        );
        assert!(world.try_set_block(2, 2, 0, "stone").is_ok());
        assert_eq!(
            world.get_block(1, 2, 0),
            "glass_pane[north=false,east=true,south=false,west=true,waterlogged=true]"
        );
        assert!(world.try_set_block(2, 2, 0, "air").is_ok());
        assert_eq!(
            world.get_block(1, 2, 0),
            "glass_pane[north=false,east=false,south=false,west=true,waterlogged=true]"
        );
    }

    #[test]
    fn render_smoke() {
        let mut world = World::new();
        world.try_fill(-1, 0, -1, 1, 0, 1, "stone").unwrap();
        world.try_set_block(0, 1, 0, "slime_block").unwrap();
        world.try_set_block(0, 1, 1, "glass_pane").unwrap();
        let renderer = Renderer::new();
        let image = renderer
            .try_render(&world, 4.0, 4.0, 6.0, 25.0, -25.0, 60.0, 64, 48)
            .unwrap();
        assert_eq!((image.width(), image.height()), (64, 48));
        assert_eq!(image.rgba().len(), 64 * 48 * 4);
        assert!(image.png().starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
