# oxglt-wasm

WebAssembly bindings for `oxglt-render`, exposed as a small browser-friendly
JavaScript package (`oxglt-wasm/pkg`). It runs the no_std CPU voxel renderer in
the browser: build worlds with redstone components and pistons, tick the
simulation, and render RGBA / PNG frames without a GPU.

## Build

Requirements:

* Rust with the `wasm32-unknown-unknown` target
* `wasm-bindgen` CLI **0.2.130** (matching the crate dependency)

```sh
cargo install wasm-bindgen-cli --version 0.2.130
./scripts/build-wasm.sh
```

The script builds the crate in release mode and writes the wasm-bindgen output
(`oxglt_wasm.js`, `oxglt_wasm_bg.wasm`, `.d.ts`) into
`oxglt-wasm/pkg/generated/`. The generated files are committed, so importing the
package does not require a Rust toolchain.

Run the Rust tests (block-state parsing, ticking, render smoke test) with:

```sh
cargo test -p oxglt-wasm
```

## Usage

```js
import init, { World, Renderer, Blocks, lookAt } from 'oxglt-wasm';

await init();

const world = new World();
world.fill(-4, 0, -4, 4, 0, 4, Blocks.STONE);
world.setBlock(0, 1, 0, 'tnt');
world.setBlock(1, 1, 0, 'redstone_block');
console.log(world.entities); // [{ type: 'primed_tnt', position: [0, 1, 0], fuse: 80, ... }]
world.tick(10);
console.log(world.entities[0].fuse); // 70
console.log(world.getBlock(1, 1, 0));

const renderer = new Renderer(); // optional: new Renderer({ resourcePack, shaderPack })
const image = renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([7.2, 5.0, 7.8], [3.0, 3.4, 1.0], 45),
});

image.width; // 1280
image.height; // 720
image.rgba; // Uint8Array (width * height * 4)
image.png; // Uint8Array (PNG file)
```

`init()` only needs to be called once per realm (main thread, worker, ...).
`oxglt-wasm/pkg/index.d.ts` contains the full TypeScript declarations.

### World

| API | Description |
| --- | --- |
| `new World()` | Creates a world with all `oxglt-blocks` components and the `stone` / `oak_planks` / `bricks` solid blocks registered. `y` ranges over `0..383`. |
| `world.setBlock(x, y, z, state)` | Places a block with vanilla `setBlock` flags = 3 (runs hooks and notifies neighbors). |
| `world.getBlock(x, y, z)` | Returns the canonical block-state string (`"air"` for unloaded/empty positions). |
| `world.fill(x0, y0, z0, x1, y1, z1, state)` | Inclusive box fill; returns the number of blocks that changed. |
| `world.tick(ticks = 1)` | Advances the simulation (`gameTime` increments). |
| `world.gameTime` | Number of ticks simulated so far. |
| `world.entities` | Live entities in registration order as plain objects. Primed TNT entries have `{ type: "primed_tnt", position: [x, y, z], fuse, explosionPower, blockState }`. |

### Block states

States are strings using Minecraft's property syntax. Names and values are
case-insensitive, unspecified properties use vanilla defaults, and `getBlock`
returns the canonical form.

| Block | Properties |
| --- | --- |
| `air`, `stone`, `oak_planks`, `bricks`, `slime_block`, `honey_block`, `redstone_block` | — |
| `piston`, `sticky_piston` | `facing=down\|up\|north\|south\|west\|east`, `extended=true\|false` |
| `observer` | `facing` (6 directions), `powered=true\|false` |
| `repeater` | `facing` (horizontal), `delay=1..4`, `locked`, `powered` |
| `comparator` | `facing` (horizontal), `mode=compare\|subtract`, `powered`, `output=0..15` |
| `redstone_wire` | `north\|east\|south\|west=none\|side\|up`, `power=0..15` |
| `redstone_torch` | `lit=true\|false` |
| `redstone_wall_torch` | `facing` (horizontal), `lit=true\|false` |
| `piston_head` | `facing` (6 directions), `type=normal\|sticky`, `short=true\|false` |
| `moving_piston` | `facing` (6 directions), `type=normal\|sticky` |
| `note_block` | `instrument=...` (27 instruments), `powered=true\|false`, `note=0..24` |
| `tnt` | `unstable=true\|false` |
| `glass_pane` (alias `pane`) | `north`, `east`, `south`, `west` (booleans), `waterlogged=true\|false` |

Examples: `"stone"`, `"sticky_piston[facing=east]"`,
`"observer[facing=up]"`, `"repeater[facing=west,delay=2]"`,
`"redstone_wire[north=side,power=15]"`,
`"glass_pane[waterlogged=true]"`.

Glass panes connect automatically to sturdy horizontal neighbours and other
panes when placed or when neighbours change, and render with vanilla-style
multipart geometry and translucency (built-in models plus resource-pack
`glass_pane.json` multipart / sprite-object texture overrides).

### Renderer

`new Renderer(options?)` bakes the scene once and reuses models/textures across
frames:

* `options.resourcePack` — `.zip` or Minecraft client `.jar` bytes
  (`Uint8Array` / `ArrayBuffer`); enables pack textures, blockstate/model JSON
  and built-in fallbacks.
* `options.shaderPack` — Iris/OptiFine shaderpack `.zip` bytes; mapped to the
  deterministic CPU shader profile.
* No options → built-in models and procedural fallback textures.

`renderer.render(world, { width = 1280, height = 720, camera })` returns a
`RenderedImage`. Camera fields are `position: [x, y, z]`, `yaw` and `pitch` in
degrees and vertical `fov` in degrees; `lookAt(eye, target, fov = 70)` builds
one from two points. Dimensions are limited to `4096×4096`.

`RenderedImage` exposes `width`, `height`, `rgba` and `png` (both lazily
materialized `Uint8Array`s). `renderer.shaderName`, `renderer.shaderKind`
(`vanilla`, `iris`, `optifine`) and `renderer.warnings` describe the baked
profile.

## Notes

* In this engine a diode's `facing` points toward its input, so
  `repeater[facing=west]` passes power from west to east; a piston's `facing`
  is its push direction.
* `slime_block` and `honey_block` stick to every adjacent movable block,
  including a floor they rest on. Leave an air gap below them if a piston
  should move them.

## Playground

`playground/` is a Vue 3 + Vite SPA that uses this package in a worker: write
JavaScript on the left, see the rendered PNG on the right. See
[`playground/README.md`](../playground/README.md).
