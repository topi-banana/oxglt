// Dedicated worker that executes the playground snippet with the wasm renderer.
// Each run gets a fresh worker, so runaway code can be terminated safely.
import init, {
  Renderer as OxgltRenderer,
  RenderedImage,
  type RenderOptions,
  type RendererOptions,
} from 'oxglt-wasm';
import * as oxglt from 'oxglt-wasm';
import type { LogEntry, LogLevel, RunRequest, WorkerResponse } from './types';

interface WorkerScope {
  addEventListener(type: 'message', listener: (event: MessageEvent<RunRequest>) => void): void;
  postMessage(message: WorkerResponse, transfer?: Transferable[]): void;
}

const ctx = self as unknown as WorkerScope;
const MAX_LOGS = 200;
const logs: LogEntry[] = [];

function formatArg(value: unknown): string {
  if (typeof value === 'string') return value;
  if (value === null) return 'null';
  if (value === undefined) return 'undefined';
  if (typeof value === 'number' || typeof value === 'boolean' || typeof value === 'bigint') {
    return String(value);
  }
  if (value instanceof Error) return value.stack ?? `${value.name}: ${value.message}`;
  try {
    const text = JSON.stringify(
      value,
      (_key, item) => (typeof item === 'bigint' ? `${item}n` : item),
      2,
    );
    return text === undefined ? String(value) : text;
  } catch {
    return String(value);
  }
}

function capture(level: LogLevel): (...args: unknown[]) => void {
  return (...args: unknown[]) => {
    if (logs.length >= MAX_LOGS) return;
    logs.push({ level, text: args.map(formatArg).join(' ') });
  };
}

const sandboxConsole = {
  log: capture('log'),
  info: capture('info'),
  warn: capture('warn'),
  error: capture('error'),
  debug: capture('log'),
};

let initialized = false;

function shaderInfo(renderer: OxgltRenderer | null): { shaderName: string; shaderKind: string } {
  if (!renderer) return { shaderName: 'vanilla', shaderKind: 'vanilla' };
  return { shaderName: renderer.shaderName, shaderKind: renderer.shaderKind };
}

function cleanStack(stack: string | undefined): string {
  if (!stack) return '';
  // Drop the first line ("Error: message"). AsyncFunction frames look like
  // "at eval (eval at <anonymous> (workerUrl), <anonymous>:4:7)"; collapse
  // those to "at <anonymous>:4:7" and hide the worker's own URL frames.
  // `new AsyncFunction` adds two wrapper lines before the user's code.
  const lineOffset = 2;
  const lines = stack
    .split('\n')
    .slice(1)
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) =>
      line
        .replace(
          /^at eval \(eval at <anonymous> \([^)]*\), (<anonymous>:\d+:\d+)\)$/,
          'at $1',
        )
        .replace(/(<anonymous>):(\d+):(\d+)/g, (_match, where: string, line: string, column: string) => {
          const mapped = Math.max(1, Number(line) - lineOffset);
          return `${where}:${mapped}:${column}`;
        }),
    );
  const userFrames = lines.filter((line) => line.includes('<anonymous>'));
  return (userFrames.length > 0 ? userFrames : lines).slice(0, 6).join('\n');
}

ctx.addEventListener('message', async (event: MessageEvent<RunRequest>) => {
  const { code, resourcePack: resourceBlob, shaderPack: shaderBlob } = event.data;
  const startedAt = performance.now();
  logs.length = 0;

  try {
    if (!initialized) {
      await init();
      initialized = true;
    }

    const resourcePack = resourceBlob
      ? new Uint8Array(await resourceBlob.arrayBuffer())
      : undefined;
    const shaderPack = shaderBlob ? new Uint8Array(await shaderBlob.arrayBuffer()) : undefined;

    let lastImage: RenderedImage | null = null;
    let lastRenderer: OxgltRenderer | null = null;
    let renderMs = 0;

    class PlaygroundRenderer extends OxgltRenderer {
      constructor(options: RendererOptions = {}) {
        // A pack uploaded in the toolbar acts as the default pack; passing an
        // explicit option in the snippet overrides it.
        super({
          resourcePack: options.resourcePack ?? resourcePack,
          shaderPack: options.shaderPack ?? shaderPack,
        });
        lastRenderer = this;
      }

      render(world: Parameters<OxgltRenderer['render']>[0], options?: RenderOptions) {
        const renderStarted = performance.now();
        const image = super.render(world, options);
        renderMs += performance.now() - renderStarted;
        lastImage = image;
        lastRenderer = this;
        return image;
      }
    }

    const AsyncFunction = Object.getPrototypeOf(async function () {
      /* async function constructor */
    }).constructor as new (
      ...args: string[]
    ) => (...args: unknown[]) => Promise<unknown>;

    const snippet = new AsyncFunction('oxglt', 'console', code);
    const api = { ...oxglt, Renderer: PlaygroundRenderer };
    const returned = await snippet(api, sandboxConsole);

    if (returned instanceof RenderedImage) {
      lastImage = returned;
    }

    if (!lastImage) {
      throw new Error(
        'No image was rendered. Create a Renderer and call renderer.render(world, { ... }).',
      );
    }

    const image: RenderedImage = lastImage;
    const png: Uint8Array = image.png;
    const elapsedMs = performance.now() - startedAt;
    const { shaderName, shaderKind } = shaderInfo(lastRenderer);

    ctx.postMessage(
      {
        type: 'result',
        png,
        width: image.width,
        height: image.height,
        logs,
        elapsedMs,
        renderMs,
        shaderName,
        shaderKind,
      },
      [png.buffer as ArrayBuffer],
    );
  } catch (error) {
    const err = error instanceof Error ? error : new Error(String(error));
    ctx.postMessage({
      type: 'error',
      message: err.message,
      stack: cleanStack(err.stack),
      logs,
      elapsedMs: performance.now() - startedAt,
    });
  }
});
