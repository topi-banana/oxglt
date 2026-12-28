# oxglt-render

`no_std` + `alloc`, single-threaded, pure-CPU renderer for
`oxglt_core::cluster::Cluster`. No GPU, graphics API, or worker threads are
used; a frame is rasterized into an RGBA8 buffer with a depth buffer.

## Usage

```rust
use oxglt_core::cluster::Cluster;
use oxglt_render::{Camera, RenderOptions, ResourcePack, ShaderPack, Vec3, render_cluster};

let world: Cluster<'static, 24> = Cluster::default();

// Resource packs can be built in memory or from .zip/.jar bytes.
let mut pack = ResourcePack::new();
pack.insert(
    "assets/minecraft/textures/block/stone.png",
    stone_png_bytes,
);

// Shaderpacks use the standard Iris/OptiFine layout under `shaders/`.
let shader_pack = ResourcePack::from_zip_bytes(shader_zip_bytes)?;
let shader = ShaderPack::from_pack(&shader_pack);

let image = render_cluster(
    &world,
    &RenderOptions {
        width: 1280,
        height: 720,
        camera: Camera::from_degrees(
            Vec3::new(0.5, 1.62, 0.5), // position
            90.0,                       // yaw (degrees)
            -15.0,                      // pitch (degrees)
            70.0,                       // vertical FOV (degrees)
        ),
        resource_pack: Some(&pack),
        shader: Some(&shader), // None => vanilla
    },
);

let rgba = &image.rgba;        // width * height * 4
let png = image.encode_png();  // standalone PNG encoder
```

For repeated frames, construct a `Renderer` once and call
`renderer.render(&cluster, camera, width, height)`; models, textures and
blockstates are baked lazily on construction.

### Flying machine example

`examples/flying_machine.rs` builds a working two-way flying machine (sticky
pistons, slime blocks and observers), ticks it across a platform, verifies the
flight and renders a screenshot:

```sh
cargo run -p oxglt-render --example flying_machine -- \
    --resource-pack /path/to/client.jar --output screenshots/flying_machine.png
```

Use `--tick N` to capture another point of the flight, or omit
`--resource-pack` to render with the built-in fallback textures. Pass an
Iris/OptiFine shaderpack `.zip` with `--shader-pack <PATH>` to render with its
CPU shader profile:

```sh
cargo run -p oxglt-render --example flying_machine -- \
    --resource-pack /path/to/client.jar \
    --shader-pack /path/to/ComplementaryUnbound_r5.10.1.zip \
    --output screenshots/flying_machine_complementary.png
```

## Resource packs

* In-memory file maps (`ResourcePack::new`, `insert`, `from_files`).
* Stored or deflated `.zip` and Minecraft client `.jar` bytes via
  `ResourcePack::from_zip_bytes`.
* Standard paths: `pack.mcmeta`, `assets/<ns>/textures/...` (including legacy
  `blocks/`, `items/` aliases), `models/...`, `blockstates/...`.
* Pure-Rust PNG decoder (grayscale/RGB/indexed/alpha, 1/2/4/8/16-bit,
  tRNS, Adam7, all filters) and a small PNG encoder.
* Blockstate `variants` / `multipart` conditions, model `parent` inheritance,
  element/face rotations, UV rotation, `cullface` and texture variables.
* Built-in vanilla-compatible models and procedural fallback textures for all
  `oxglt-blocks` states plus solid ids 2000–2002 (`stone`, `oak_planks`,
  `bricks`).

## Shader compatibility

`ShaderPack::from_pack` recognizes:

* **Vanilla**: no shaderpack, or vanilla `assets/minecraft/shaders` assets.
* **OptiFine**: `shaders/shaders.properties`, `*.vsh`/`*.fsh`/`*.glsl`,
  `shaders.properties`, `block.properties`, `lang/`.
* **Iris**: the same layout plus `shaders/iris.properties` / `shaders/iris/`.

Because GLSL cannot run without a GPU, the pack's properties, `#define`
options, block mappings and feature markers (shadows, bloom, fog, water,
tonemapping, vignette) are mapped onto a deterministic CPU profile
(`ShaderSettings`) used for lighting, fog, sky, tonemapping and post
processing. Unsupported GLSL programs are ignored safely; a warning is
recorded in `ShaderPack::warnings`. Individual settings can be overridden with
`ShaderPack::with_option`/`set_option`.

## Rendering features

* Software rasterizer with near/frustum clipping, perspective-correct
  texture/UV/color interpolation, depth buffer, face culling and alpha cutout.
* Separate back-to-front translucent pass for glass panes, slime and honey
  blocks.
* Sky gradient, sun/moon disks, optional simple clouds, distance fog.
* Built-in state decoding for redstone wire (including multipart/power
  overlays), glass panes (multipart connection models, pane-pane face
  skipping and transparency), torches, repeaters, comparators, observers,
  pistons, moving piston block entities, slime and honey blocks, plus entity
  rendering for primed TNT (using the TNT model at vanilla's 0.98 entity
  scale).
* Deterministic output: rendering uses no threads, randomness or global state.
