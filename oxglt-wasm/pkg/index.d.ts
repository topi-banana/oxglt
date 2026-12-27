export type Vec3 = readonly [number, number, number] | { readonly x: number; readonly y: number; readonly z: number };

export interface CameraOptions {
  /** Eye position, defaults to `[0.5, 1.62, 0.5]`. */
  position?: Vec3;
  /** Yaw in degrees, 0 looks toward north (-z). */
  yaw?: number;
  /** Pitch in degrees, positive looks up. */
  pitch?: number;
  /** Vertical field of view in degrees, default 70. */
  fov?: number;
}

export interface LookAtCamera {
  position: [number, number, number];
  yaw: number;
  pitch: number;
  fov: number;
}

/** A live entity snapshot returned by `world.entities`. */
export interface WorldEntity {
  /** Entity type, e.g. `"primed_tnt"`. */
  type: string;
  /** Block position `[x, y, z]`. */
  position: [number, number, number];
  /** Remaining fuse in ticks (primed TNT only). */
  fuse?: number;
  /** Explosion power (primed TNT only). */
  explosionPower?: number;
  /** Block state used for rendering (primed TNT only). */
  blockState?: string;
}

export interface RendererOptions {
  /** Resource pack `.zip` or Minecraft client `.jar` bytes. */
  resourcePack?: Uint8Array | ArrayBuffer | ArrayBufferView;
  /** Iris/OptiFine shader pack `.zip` bytes. */
  shaderPack?: Uint8Array | ArrayBuffer | ArrayBufferView;
}

export interface RenderOptions {
  /** Output width in pixels, default 1280 (max 4096). */
  width?: number;
  /** Output height in pixels, default 720 (max 4096). */
  height?: number;
  camera?: CameraOptions;
}

export type InitInput = string | URL | Request | Response | BufferSource | WebAssembly.Module;

/** Initializes the WebAssembly module. Call once before creating a World/Renderer. */
export function init(input?: InitInput): Promise<void>;
export default init;

export const Blocks: Readonly<{
  AIR: 'air';
  STONE: 'stone';
  OAK_PLANKS: 'oak_planks';
  BRICKS: 'bricks';
  SLIME: 'slime_block';
  HONEY: 'honey_block';
  REDSTONE_BLOCK: 'redstone_block';
  REDSTONE_WIRE: 'redstone_wire';
  REDSTONE_TORCH: 'redstone_torch';
  REDSTONE_WALL_TORCH: 'redstone_wall_torch';
  REPEATER: 'repeater';
  COMPARATOR: 'comparator';
  OBSERVER: 'observer';
  PISTON: 'piston';
  STICKY_PISTON: 'sticky_piston';
  NOTE_BLOCK: 'note_block';
  TNT: 'tnt';
  GLASS_PANE: 'glass_pane';
}>;

export const Directions: Readonly<{
  DOWN: 'down';
  UP: 'up';
  NORTH: 'north';
  SOUTH: 'south';
  WEST: 'west';
  EAST: 'east';
}>;

/** Builds a camera looking from `eye` toward `target` with a vertical FOV in degrees. */
export function lookAt(eye: Vec3, target: Vec3, fov?: number): LookAtCamera;

/**
 * A Minecraft-like world with redstone components, pistons and solid blocks.
 * Block states are strings using Minecraft's property syntax, e.g.
 * `"sticky_piston[facing=east]"`, `"observer[facing=up,powered=false]"`.
 */
export class World {
  constructor();
  setBlock(x: number, y: number, z: number, state: string): void;
  getBlock(x: number, y: number, z: number): string;
  fill(
    x0: number,
    y0: number,
    z0: number,
    x1: number,
    y1: number,
    z1: number,
    state: string,
  ): number;
  tick(ticks?: number): void;
  readonly gameTime: number;
  /** Live entities in registration order as plain objects. */
  readonly entities: WorldEntity[];
  dispose(): void;
}

/** A rendered frame; pixel buffers are materialized lazily on first access. */
export class RenderedImage {
  private constructor();
  readonly width: number;
  readonly height: number;
  /** Row-major RGBA8 pixels (`width * height * 4` bytes). */
  readonly rgba: Uint8Array;
  /** PNG-encoded image bytes. */
  readonly png: Uint8Array;
  dispose(): void;
}

/** Prepared software renderer with baked models and textures. */
export class Renderer {
  constructor(options?: RendererOptions);
  render(world: World, options?: RenderOptions): RenderedImage;
  readonly shaderName: string;
  readonly shaderKind: 'vanilla' | 'iris' | 'optifine' | string;
  readonly warnings: string[];
  dispose(): void;
}
