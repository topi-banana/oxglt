// Ergonomic JavaScript facade over the wasm-bindgen output in `./generated/`.
//
// Call `await init()` once before creating a `World` or `Renderer`.
import wasmInit, {
  World as WasmWorld,
  Renderer as WasmRenderer,
} from './generated/oxglt_wasm.js';

let initPromise = null;
let initialized = false;

/**
 * Initializes the WebAssembly module. Safe to call multiple times.
 * @param {string | URL | Request | Response | BufferSource | WebAssembly.Module} [input]
 * @returns {Promise<void>}
 */
export async function init(input) {
  if (!initPromise) {
    initPromise = (input === undefined ? wasmInit() : wasmInit({ module_or_path: input }))
      .then(() => {
        initialized = true;
      })
      .catch((error) => {
        initPromise = null;
        throw error;
      });
  }
  await initPromise;
}

export default init;

function assertInitialized() {
  if (!initialized) {
    throw new Error(
      'oxglt-wasm is not initialized: `await init()` before creating a World or Renderer',
    );
  }
}

/** Common block names accepted by `World#setBlock` / `World#fill`. */
export const Blocks = Object.freeze({
  AIR: 'air',
  STONE: 'stone',
  OAK_PLANKS: 'oak_planks',
  BRICKS: 'bricks',
  SLIME: 'slime_block',
  HONEY: 'honey_block',
  REDSTONE_BLOCK: 'redstone_block',
  REDSTONE_WIRE: 'redstone_wire',
  REDSTONE_TORCH: 'redstone_torch',
  REDSTONE_WALL_TORCH: 'redstone_wall_torch',
  REPEATER: 'repeater',
  COMPARATOR: 'comparator',
  OBSERVER: 'observer',
  PISTON: 'piston',
  STICKY_PISTON: 'sticky_piston',
  NOTE_BLOCK: 'note_block',
  TNT: 'tnt',
  GLASS_PANE: 'glass_pane',
});

/** Direction names for block-state properties such as `facing`. */
export const Directions = Object.freeze({
  DOWN: 'down',
  UP: 'up',
  NORTH: 'north',
  SOUTH: 'south',
  WEST: 'west',
  EAST: 'east',
});

const worldInternals = new WeakMap();

function toBytes(value, label) {
  if (value instanceof Uint8Array) return value;
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  if (ArrayBuffer.isView(value)) {
    return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
  }
  throw new TypeError(`${label} must be a Uint8Array, ArrayBuffer or typed array`);
}

function vec3(value, label) {
  let components;
  if (Array.isArray(value) && value.length >= 3) {
    components = [value[0], value[1], value[2]];
  } else if (
    value !== null &&
    typeof value === 'object' &&
    'x' in value &&
    'y' in value &&
    'z' in value
  ) {
    components = [value.x, value.y, value.z];
  } else {
    throw new TypeError(`${label} must be [x, y, z] or { x, y, z }`);
  }
  return components.map((component, index) => {
    const number = Number(component);
    if (!Number.isFinite(number)) {
      throw new TypeError(`${label}[${index}] must be a finite number`);
    }
    return number;
  });
}

function finiteNumber(value, label, fallback) {
  if (value === undefined || value === null) return fallback;
  const number = Number(value);
  if (!Number.isFinite(number)) {
    throw new TypeError(`${label} must be a finite number`);
  }
  return number;
}

/**
 * Builds a camera that looks from `eye` toward `target`.
 * @param {[number, number, number] | {x: number, y: number, z: number}} eye
 * @param {[number, number, number] | {x: number, y: number, z: number}} target
 * @param {number} [fov] Vertical field of view in degrees.
 */
export function lookAt(eye, target, fov = 70) {
  const [ex, ey, ez] = vec3(eye, 'eye');
  const [tx, ty, tz] = vec3(target, 'target');
  const dx = tx - ex;
  const dy = ty - ey;
  const dz = tz - ez;
  if (dx === 0 && dy === 0 && dz === 0) {
    throw new Error('lookAt: eye and target must be different points');
  }
  const degrees = 180 / Math.PI;
  return {
    position: [ex, ey, ez],
    yaw: Math.atan2(dx, -dz) * degrees,
    pitch: Math.atan2(dy, Math.hypot(dx, dz)) * degrees,
    fov: finiteNumber(fov, 'fov', 70),
  };
}

function resolveCamera(camera) {
  if (camera === undefined || camera === null) {
    return { position: [0.5, 1.62, 0.5], yaw: 0, pitch: 0, fov: 70 };
  }
  if (typeof camera !== 'object') {
    throw new TypeError('camera must be an object');
  }
  return {
    position:
      camera.position === undefined || camera.position === null
        ? [0.5, 1.62, 0.5]
        : vec3(camera.position, 'camera.position'),
    yaw: finiteNumber(camera.yaw, 'camera.yaw', 0),
    pitch: finiteNumber(camera.pitch, 'camera.pitch', 0),
    fov: finiteNumber(camera.fov, 'camera.fov', 70),
  };
}

/**
 * A Minecraft-like world with redstone components, pistons and solid blocks.
 *
 * Block states are strings using Minecraft's property syntax, for example
 * `"sticky_piston[facing=east]"` or `"observer[facing=up]"`.
 */
export class World {
  #raw;

  constructor() {
    assertInitialized();
    this.#raw = new WasmWorld();
    worldInternals.set(this, this.#raw);
  }

  #inner() {
    if (!this.#raw) throw new Error('World has been disposed');
    return this.#raw;
  }

  /** Places a block and notifies neighbors (vanilla `setBlock` flags = 3). */
  setBlock(x, y, z, state) {
    this.#inner().set_block(x, y, z, String(state));
  }

  /** Returns the block state at a position as a block-state string. */
  getBlock(x, y, z) {
    return this.#inner().get_block(x, y, z);
  }

  /**
   * Fills an inclusive box with a block state and returns the number of blocks
   * that changed.
   */
  fill(x0, y0, z0, x1, y1, z1, state) {
    return this.#inner().fill(x0, y0, z0, x1, y1, z1, String(state));
  }

  /** Advances the simulation by `ticks` game ticks (default 1). */
  tick(ticks = 1) {
    if (!Number.isInteger(ticks) || ticks < 0) {
      throw new TypeError('ticks must be a non-negative integer');
    }
    this.#inner().tick(ticks);
  }

  /** Number of game ticks simulated so far. */
  get gameTime() {
    return this.#inner().gameTime;
  }

  /**
   * Live entities in registration order. Each entry is a plain object such as
   * `{ type: "primed_tnt", position: [x, y, z], fuse, explosionPower, blockState }`.
   * @returns {import('./index.d.ts').WorldEntity[]}
   */
  get entities() {
    return this.#inner().entities;
  }

  dispose() {
    if (this.#raw) {
      this.#raw.free();
      this.#raw = null;
      worldInternals.delete(this);
    }
  }
}

/** A rendered frame. Pixel buffers are materialized lazily on first access. */
export class RenderedImage {
  #raw;
  #rgba = null;
  #png = null;

  constructor(raw) {
    this.#raw = raw;
  }

  #inner() {
    if (!this.#raw) throw new Error('RenderedImage has been disposed');
    return this.#raw;
  }

  get width() {
    return this.#inner().width;
  }

  get height() {
    return this.#inner().height;
  }

  /** Row-major RGBA8 pixels (`width * height * 4` bytes). */
  get rgba() {
    if (!this.#rgba) this.#rgba = this.#inner().rgba();
    return this.#rgba;
  }

  /** PNG-encoded image bytes. */
  get png() {
    if (!this.#png) this.#png = this.#inner().png();
    return this.#png;
  }

  dispose() {
    if (this.#raw) {
      this.#raw.free();
      this.#raw = null;
    }
  }
}

/**
 * Software renderer with baked models/textures. Can optionally bake a
 * resource pack (`.zip`/client `.jar`) and a shader pack (`.zip`).
 */
export class Renderer {
  #raw;

  constructor(options = {}) {
    assertInitialized();
    if (options === null || typeof options !== 'object') {
      throw new TypeError('Renderer options must be an object');
    }
    const hasResource = options.resourcePack !== undefined && options.resourcePack !== null;
    const hasShader = options.shaderPack !== undefined && options.shaderPack !== null;
    if (!hasResource && !hasShader) {
      this.#raw = new WasmRenderer();
      return;
    }
    const resourcePack = hasResource
      ? toBytes(options.resourcePack, 'resourcePack')
      : new Uint8Array(0);
    const shaderPack = hasShader ? toBytes(options.shaderPack, 'shaderPack') : new Uint8Array(0);
    this.#raw = WasmRenderer.from_packs(resourcePack, shaderPack);
  }

  #inner() {
    if (!this.#raw) throw new Error('Renderer has been disposed');
    return this.#raw;
  }

  /**
   * Renders `world` from a camera.
   * @param {World} world
   * @param {{ width?: number, height?: number, camera?: object }} [options]
   */
  render(world, options = {}) {
    if (!(world instanceof World)) {
      throw new TypeError('renderer.render(world, options): world must be a World instance');
    }
    const rawWorld = worldInternals.get(world);
    if (!rawWorld) throw new Error('World has been disposed');
    if (options === null || typeof options !== 'object') {
      throw new TypeError('render options must be an object');
    }
    const width = options.width === undefined ? 1280 : options.width;
    const height = options.height === undefined ? 720 : options.height;
    if (!Number.isInteger(width) || !Number.isInteger(height)) {
      throw new TypeError('width and height must be integers');
    }
    const camera = resolveCamera(options.camera);
    const rawImage = this.#inner().render(
      rawWorld,
      camera.position[0],
      camera.position[1],
      camera.position[2],
      camera.yaw,
      camera.pitch,
      camera.fov,
      width,
      height,
    );
    return new RenderedImage(rawImage);
  }

  /** Name of the active shader pack profile (`"vanilla"` by default). */
  get shaderName() {
    return this.#inner().shaderName;
  }

  /** Shader dialect: `"vanilla"`, `"iris"` or `"optifine"`. */
  get shaderKind() {
    return this.#inner().shaderKind;
  }

  /** Non-fatal pack warnings gathered while baking. */
  get warnings() {
    return this.#inner().warnings;
  }

  dispose() {
    if (this.#raw) {
      this.#raw.free();
      this.#raw = null;
    }
  }
}
