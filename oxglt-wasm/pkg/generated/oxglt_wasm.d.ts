/* tslint:disable */
/* eslint-disable */

/**
 * A rendered frame: straight-alpha RGBA8 pixels plus a standalone PNG encoder.
 */
export class RenderedImage {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Encodes the frame as a PNG file.
     */
    png(): Uint8Array;
    /**
     * Row-major RGBA8 pixels (`width * height * 4` bytes).
     */
    rgba(): Uint8Array;
    readonly height: number;
    readonly width: number;
}

/**
 * Prepared software renderer with baked models and textures.
 */
export class Renderer {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Creates a renderer from optional resource-pack and shader-pack byte
     * buffers. Pass an empty buffer to omit either pack.
     */
    static from_packs(resource_pack: Uint8Array | number[], shader_pack: Uint8Array | number[]): Renderer;
    /**
     * Creates a renderer baked from a resource pack `.zip`/`.jar` byte buffer.
     */
    static from_resource_pack(bytes: Uint8Array | number[]): Renderer;
    /**
     * Creates a renderer using the built-in models and procedural fallback
     * textures.
     */
    constructor();
    /**
     * Renders one frame. The camera uses degrees, matching
     * `Camera::from_degrees` in `oxglt-render`.
     */
    render(world: World, x: number, y: number, z: number, yaw: number, pitch: number, fov: number, width: number, height: number): RenderedImage;
    readonly shaderKind: string;
    readonly shaderName: string;
    /**
     * Non-fatal notes collected while baking the resource/shader pack.
     */
    readonly warnings: string[];
}

/**
 * A small Minecraft-like world backed by [`Cluster`].
 */
export class World {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Fills an inclusive axis-aligned box with `state`, returning the number
     * of blocks that changed.
     */
    fill(x0: number, y0: number, z0: number, x1: number, y1: number, z1: number, state: string): number;
    /**
     * Returns the block state at a position as a block-state string, or
     * `"air"` for unloaded/empty positions.
     */
    get_block(x: number, y: number, z: number): string;
    constructor();
    /**
     * Places a block using vanilla `setBlock` semantics (flags = 3).
     *
     * `state` is a block-state string such as `"stone"`,
     * `"sticky_piston[facing=east]"` or `"observer[facing=up]"`.
     */
    set_block(x: number, y: number, z: number, state: string): void;
    /**
     * Advances the simulation by `ticks` game ticks.
     */
    tick(ticks: number): void;
    /**
     * Live entities as plain JavaScript objects in registration order.
     *
     * Primed TNT is reported as
     * `{ type: "primed_tnt", position: [x, y, z], fuse, explosionPower, blockState }`.
     */
    readonly entities: Array<any>;
    readonly gameTime: number;
}

/**
 * Installs a panic hook that forwards Rust panics to `console.error`.
 */
export function start(): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_renderedimage_free: (a: number, b: number) => void;
    readonly __wbg_renderer_free: (a: number, b: number) => void;
    readonly __wbg_world_free: (a: number, b: number) => void;
    readonly renderedimage_height: (a: number) => number;
    readonly renderedimage_png: (a: number) => [number, number];
    readonly renderedimage_rgba: (a: number) => [number, number];
    readonly renderedimage_width: (a: number) => number;
    readonly renderer_from_packs: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly renderer_from_resource_pack: (a: number, b: number) => [number, number, number];
    readonly renderer_new: () => number;
    readonly renderer_render: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number, number];
    readonly renderer_shader_kind: (a: number) => [number, number];
    readonly renderer_shader_name: (a: number) => [number, number];
    readonly renderer_warnings: (a: number) => [number, number];
    readonly start: () => void;
    readonly world_entities: (a: number) => any;
    readonly world_fill: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number, number];
    readonly world_game_time: (a: number) => number;
    readonly world_get_block: (a: number, b: number, c: number, d: number) => [number, number];
    readonly world_new: () => number;
    readonly world_set_block: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly world_tick: (a: number, b: number) => void;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __externref_drop_slice: (a: number, b: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
