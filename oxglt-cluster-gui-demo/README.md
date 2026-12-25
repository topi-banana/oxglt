# oxglt-cluster-gui-demo

A Minecraft-client-like first-person egui demo for operating an
`oxglt_core::Cluster` redstone world.

It replaces the terminal's top/side 2D grid with a 3D block world rendered
inside egui: mouse-look, WASD movement, jumping, creative flight, block
targeting, breaking/placing, a vanilla-style hotbar and held item, block
inspector tooltip, chat log, debug overlay and resource-pack manager.

## Running

```sh
# Run with a Vanilla-compatible resource pack (folder, .zip or Minecraft client .jar):
cargo run -p oxglt-cluster-gui-demo -- --resource-pack /path/to/resourcepack

# Or just let it auto-discover packs:
#   ./resourcepacks/, ~/.minecraft/resourcepacks/ and installed client jars
cargo run -p oxglt-cluster-gui-demo

# Auto-tick 20 ticks/s from startup:
cargo run -p oxglt-cluster-gui-demo -- --resource-pack pack.zip --play --tps 20
```

Options:

- `--resource-pack <PATH>` — standard resource pack directory, `.zip`, or a
  Minecraft client `.jar` (its bundled `assets/minecraft` tree is read).
- `--tps <1-120>` — auto-tick speed (default 10).
- `--play` — start with auto-tick playing.
- `--no-floor` — start without the generated 32x32 stone floor at `y=0`.

If no pack is found, the demo falls back to built-in procedural pixel-art
textures and tells you in the HUD (`press O for resource pack`). No Mojang
assets are bundled with this crate.

## Resource pack compatibility

Packs use the same layout as Vanilla resource packs:

```text
pack.mcmeta
assets/minecraft/textures/block/*.png
assets/minecraft/textures/item/*.png
assets/minecraft/models/block/*.json
```

If the pack has no model JSONs (the common "texture pack" case), built-in
models mirror the vanilla shapes and texture names for all supported blocks.
Pack model overrides are parsed too, including `parent` inheritance,
`textures` variables and element/face JSON. `blockstates/*.json` variants are
honored (custom model paths and rotations), and multipart redstone wire
blockstates are resolved per connection shape, including power-level overlay
models. Legacy `textures/blocks/` paths are also checked. Packed folders, zip
archives with a nested root folder, and Minecraft client jars are all
supported.

From the running app:

- Press `O` (or pause → Resource Packs) to inspect loaded textures, type a
  path, load any detected pack, or switch back to built-in fallback textures.
- Drop a pack folder or `.zip` onto the window to load it.

Supported blocks and textures:

| Hotbar slot | Block | Textures / models used |
| --- | --- | --- |
| 1 | Stone (solid conductor) | `block/stone` |
| 2 | Oak Planks (solid conductor) | `block/oak_planks` |
| 3 | Bricks (solid conductor) | `block/bricks` |
| 4 | Redstone Dust | `redstone_dust_dot/side*/line*/overlay`, dust multipart, power tint |
| 5 | Redstone Torch | `redstone_torch` / `redstone_torch_off`; side faces become wall torches |
| 6 | Wall Redstone Torch | wall torch template model |
| 7 | Redstone Repeater | `repeater_1tick..4tick[_on][_locked]`, `item/repeater` |
| 8 | Redstone Comparator | `comparator[_on][_subtract]`, `item/comparator` |
| 9 | Observer | `observer[_on]` six-face cube |
| 10 (`0`) | Piston | `piston[_extended]`, `piston_top`, `piston_side`, `piston_bottom`, `piston_inner` |
| 11 (`y`) | Sticky Piston | `sticky_piston[_extended]`, `piston_top_sticky` |
| 12 (`u`) | Slime Block | `slime_block` |
| 13 (`i`) | Honey Block | `honey_block` (`honey_block_top/side/bottom`) |
| 14 (`j`) | TNT | `tnt`, `tnt_top`, `tnt_side`, `tnt_bottom` (primed TNT entity uses `tnt_top/side/bottom`) |

The redstone dust renders with vanilla multipart connection models and the
vanilla power-level color; torches, repeaters, comparators, observers,
pistons, TNT, slime/honey blocks and solid cubes use the pack's PNGs. Piston
heads and moving-piston block entities render the piston arm and the block
being moved while a piston extends or retracts, while primed TNT entities
render the TNT model at vanilla's 0.98 entity scale. Flat items use their
vanilla item sprites (`item/redstone`, `item/repeater`, `item/comparator`,
block texture for torches); cubes use isometric model icons.

## Controls

**Movement (Minecraft-style)**

- `W A S D` / arrows — walk
- Mouse — look around while the cursor is captured
- Space — jump; double-tap Space toggles creative flight
- Shift — sneak / descend while flying
- Ctrl — sprint (or fast flight while forward)

**Blocks**

- Left click — break targeted block (hold to repeat)
- Right click — place selected block; on a repeater cycles delay 1–4; on a
  comparator toggles compare/subtract; sneak to bypass block interaction
- Middle click — pick targeted block into the hotbar (including pistons,
  piston heads, slime and honey blocks)
- `1`–`9`, `0`, `Y`, `U`, `I`, `J` / mouse wheel — select hotbar slot
- Selecting a torch and right-clicking a side face places a wall torch
- Repeaters/comparators face away from the player like vanilla; observers face
  the player (including up/down when looking vertically)
- Pistons and sticky pistons face the clicked block face (top face → up,
  side face → outward); power them with redstone torches or wire to extend
  and retract. Slime and honey blocks drag adjacent blocks like vanilla.

**Cluster simulation**

- `P` — play/pause auto-tick
- `t` / `T` / `.` — step 1 game tick
- `Shift+T` — step 20 ticks
- `F` — settle until no pending block ticks, block events, entities or
  moving-piston block entities remain
- `+` / `-` — auto-tick speed 1–120 tps
- `Ctrl+R` — reset world and regenerate the floor

**Interface**

- `E` — cluster operations / creative inventory (hotbar grid, simulation
  controls, target inspector, reset, resource packs)
- `H` — toggle block inspector tooltip (state, signal, pending tick)
- `F3` — debug overlay (position, chunk, facing, target, tick stats, pack info)
- `O` — resource pack manager
- `?` / `F1` — controls & help
- `Esc` — release mouse / pause menu

**Mouse capture**

While playing, the cursor is hidden and captured inside the normal game
window. On native Wayland the window uses pointer locking; on X11 it uses
pointer confinement. Under WSLg, where Wayland pointer constraints cannot clip the
Windows host cursor and a locked pointer suppresses RDP motion events, the
demo starts a small Windows PowerShell helper that calls `ClipCursor()` on the
game window's client area and recenters the cursor near the window edges. This
keeps the pointer inside the windowed game with unlimited mouse-look range; no
fullscreen mode is used. The helper exits (and releases the cursor clip) when
the capture stops or the app closes.

## Rendering notes

The world is drawn with egui's textured mesh painter: textured quads are
clipped against the near plane, back-face and opaque-neighbor culled, depth
sorted, and projected from a 70° first-person camera. The block selection
outline hides edges behind the target and opaque neighbors because egui meshes
have no depth buffer. This keeps the demo backend-agnostic and works with
eframe's wgpu or glow renderers.

## Tests

```sh
cargo test -p oxglt-cluster-gui-demo
```

The suite covers resource pack loading (directory/zip/jar/legacy paths),
model resolution and overrides, atlas building, wire multipart selection,
player collision/raycasting, block placement rules, simulation controls, and
headless egui frames for every overlay.
