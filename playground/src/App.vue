<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue';
import CodeEditor from './components/CodeEditor.vue';
import { examples } from './examples';
import type {
  LogEntry,
  PackFile,
  RunMeta,
  RunRequest,
  WorkerResponse,
} from './types';

const RUN_TIMEOUT_MS = 20_000;

const exampleId = ref(examples[0].id);
const code = ref(examples[0].code);
const selectedExample = computed(
  () => examples.find((example) => example.id === exampleId.value) ?? examples[0],
);

const imageUrl = ref<string | null>(null);
const meta = ref<RunMeta | null>(null);
const status = ref<'idle' | 'running' | 'ok' | 'error'>('idle');
const logs = ref<LogEntry[]>([]);
const error = ref<{ message: string; stack: string } | null>(null);
const consoleOpen = ref(true);
const docsOpen = ref(false);

const resourcePack = shallowRef<PackFile | null>(null);
const shaderPack = shallowRef<PackFile | null>(null);
const resourceInput = ref<HTMLInputElement | null>(null);
const shaderInput = ref<HTMLInputElement | null>(null);

const workspaceEl = ref<HTMLDivElement | null>(null);
const split = ref(0.5);
const dragging = ref(false);

const shortcutLabel = /Mac|iPhone|iPad/.test(navigator.userAgent) ? '⌘↵' : 'Ctrl↵';
const running = computed(() => status.value === 'running');
const workspaceStyle = computed(() => ({
  gridTemplateColumns: `${split.value}fr 7px ${1 - split.value}fr`,
}));
const downloadName = computed(() => `oxglt-${exampleId.value}.png`);

let worker: Worker | null = null;
let runId = 0;
let timeoutHandle: number | null = null;
let dragPointerId: number | null = null;

function formatMs(ms: number): string {
  return ms >= 100 ? `${Math.round(ms)} ms` : `${ms.toFixed(1)} ms`;
}

function clearRunTimer() {
  if (timeoutHandle !== null) {
    window.clearTimeout(timeoutHandle);
    timeoutHandle = null;
  }
}

function stopWorker() {
  if (worker) {
    worker.terminate();
    worker = null;
  }
}

function setResultImage(result: Extract<WorkerResponse, { type: 'result' }>) {
  if (imageUrl.value) URL.revokeObjectURL(imageUrl.value);
  const blob = new Blob([result.png as BlobPart], { type: 'image/png' });
  imageUrl.value = URL.createObjectURL(blob);
}

function handleWorkerMessage(message: WorkerResponse) {
  logs.value = message.logs;
  if (message.type === 'result') {
    setResultImage(message);
    error.value = null;
    status.value = 'ok';
    meta.value = {
      width: message.width,
      height: message.height,
      elapsedMs: message.elapsedMs,
      renderMs: message.renderMs,
      shaderName: message.shaderName,
      shaderKind: message.shaderKind,
    };
    if (message.logs.length > 0) consoleOpen.value = true;
  } else {
    error.value = { message: message.message, stack: message.stack };
    status.value = 'error';
    consoleOpen.value = true;
  }
}

function run() {
  stopWorker();
  clearRunTimer();
  const id = ++runId;

  status.value = 'running';
  error.value = null;
  logs.value = [];

  const nextWorker = new Worker(new URL('./render.worker.ts', import.meta.url), {
    type: 'module',
  });
  worker = nextWorker;

  timeoutHandle = window.setTimeout(() => {
    if (id !== runId) return;
    nextWorker.terminate();
    if (worker === nextWorker) worker = null;
    timeoutHandle = null;
    status.value = 'error';
    error.value = {
      message: `Execution timed out after ${RUN_TIMEOUT_MS / 1000} seconds and was stopped.`,
      stack: '',
    };
    consoleOpen.value = true;
  }, RUN_TIMEOUT_MS);

  nextWorker.onmessage = (event: MessageEvent<WorkerResponse>) => {
    if (id !== runId) return;
    clearRunTimer();
    nextWorker.terminate();
    if (worker === nextWorker) worker = null;
    handleWorkerMessage(event.data);
  };

  const fail = (message: string) => {
    if (id !== runId) return;
    clearRunTimer();
    nextWorker.terminate();
    if (worker === nextWorker) worker = null;
    status.value = 'error';
    error.value = { message, stack: '' };
    consoleOpen.value = true;
  };

  nextWorker.onerror = (event) => {
    fail(event.message || 'The render worker failed to start.');
  };
  nextWorker.onmessageerror = () => {
    fail('Could not read the result returned by the render worker.');
  };

  const request: RunRequest = {
    code: code.value,
    resourcePack: resourcePack.value?.file ?? null,
    shaderPack: shaderPack.value?.file ?? null,
  };
  nextWorker.postMessage(request);
}

function loadExample() {
  const example = examples.find((item) => item.id === exampleId.value) ?? examples[0];
  exampleId.value = example.id;
  code.value = example.code;
  run();
}

function pickResource() {
  resourceInput.value?.click();
}

function pickShader() {
  shaderInput.value?.click();
}

function onPackPicked(kind: 'resource' | 'shader', event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file) return;
  const pack = { name: file.name, file };
  if (kind === 'resource') resourcePack.value = pack;
  else shaderPack.value = pack;
  run();
}

function clearPack(kind: 'resource' | 'shader') {
  if (kind === 'resource') resourcePack.value = null;
  else shaderPack.value = null;
  run();
}

function startDrag(event: PointerEvent) {
  if (window.matchMedia('(max-width: 900px)').matches) return;
  dragging.value = true;
  dragPointerId = event.pointerId;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  document.body.classList.add('dragging-split');
  event.preventDefault();
}

function onDrag(event: PointerEvent) {
  if (!dragging.value || !workspaceEl.value) return;
  const rect = workspaceEl.value.getBoundingClientRect();
  if (rect.width <= 0) return;
  const ratio = (event.clientX - rect.left) / rect.width;
  split.value = Math.min(0.72, Math.max(0.28, ratio));
}

function stopDrag(event: PointerEvent) {
  if (!dragging.value) return;
  dragging.value = false;
  const target = event.currentTarget as HTMLElement;
  if (dragPointerId !== null) {
    try {
      target.releasePointerCapture(dragPointerId);
    } catch {
      // capture may already have been released
    }
    dragPointerId = null;
  }
  document.body.classList.remove('dragging-split');
}

function resetSplit() {
  split.value = 0.5;
}

function onWindowKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && docsOpen.value) {
    docsOpen.value = false;
    return;
  }
  // The editor handles Mod-Enter itself (and prevents the default newline), so
  // don't trigger a second run when the event bubbles up to the window.
  if (event.defaultPrevented) return;
  if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
    event.preventDefault();
    run();
  }
}

onMounted(() => {
  window.addEventListener('keydown', onWindowKeydown);
  run();
});

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onWindowKeydown);
  runId += 1;
  clearRunTimer();
  stopWorker();
  if (imageUrl.value) URL.revokeObjectURL(imageUrl.value);
  document.body.classList.remove('dragging-split');
});
</script>

<template>
  <div class="app">
    <header class="topbar">
      <div class="brand">
        <svg class="brand-mark" viewBox="0 0 32 32" aria-hidden="true">
          <defs>
            <linearGradient id="logo-top" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" stop-color="#bbf7d0" />
              <stop offset="1" stop-color="#34d399" />
            </linearGradient>
            <linearGradient id="logo-left" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" stop-color="#0d9488" />
              <stop offset="1" stop-color="#115e59" />
            </linearGradient>
            <linearGradient id="logo-right" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" stop-color="#059669" />
              <stop offset="1" stop-color="#064e3b" />
            </linearGradient>
          </defs>
          <rect width="32" height="32" rx="8" fill="#0c131b" />
          <path d="M16 4.2 26.4 10v12L16 27.8 5.6 22V10L16 4.2Z" fill="url(#logo-left)" />
          <path d="M16 16 26.4 10v12L16 27.8V16Z" fill="url(#logo-right)" />
          <path d="M16 4.2 26.4 10 16 16 5.6 10 16 4.2Z" fill="url(#logo-top)" />
          <path
            d="M16 4.2 26.4 10 16 16 5.6 10 16 4.2Z"
            fill="none"
            stroke="#ecfdf5"
            stroke-opacity=".35"
            stroke-width=".7"
          />
          <path d="M16 16v11.8" stroke="#0b1016" stroke-opacity=".3" stroke-width=".8" />
        </svg>
        <div class="brand-text">
          <div class="brand-title">oxglt <span>playground</span></div>
          <div class="brand-sub">CPU voxel renderer · WebAssembly</div>
        </div>
      </div>

      <div class="toolbar">
        <label class="example-picker">
          <span class="picker-label">Example</span>
          <span class="select-shell">
            <select v-model="exampleId" aria-label="Example scene" @change="loadExample">
              <option v-for="example in examples" :key="example.id" :value="example.id">
                {{ example.title }}
              </option>
            </select>
            <svg class="select-chevron" viewBox="0 0 16 16" aria-hidden="true">
              <path
                d="m3.5 6 4.5 4.5L12.5 6"
                fill="none"
                stroke="currentColor"
                stroke-width="1.6"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </span>
        </label>

        <button class="ghost-button" type="button" @click="docsOpen = true">
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <path
              d="M2.5 3.5h3.2c1 0 1.8.6 2.3 1.5.5-.9 1.3-1.5 2.3-1.5h3.2v8.2h-3.2c-1 0-1.8.4-2.3 1.1-.5-.7-1.3-1.1-2.3-1.1H2.5V3.5Z"
              fill="none"
              stroke="currentColor"
              stroke-width="1.2"
              stroke-linejoin="round"
            />
            <path d="M8 5v8.3" stroke="currentColor" stroke-width="1.2" />
          </svg>
          <span>API</span>
        </button>

        <button class="run-button" :class="{ running }" type="button" @click="run">
          <span v-if="running" class="spinner" aria-hidden="true"></span>
          <svg v-else class="run-icon" viewBox="0 0 16 16" aria-hidden="true">
            <path
              d="M4.5 3.2v9.6a.6.6 0 0 0 .92.5l7.4-4.8a.6.6 0 0 0 0-1L5.42 2.7a.6.6 0 0 0-.92.5Z"
              fill="currentColor"
            />
          </svg>
          <span>{{ running ? 'Rendering…' : 'Run' }}</span>
          <kbd v-if="!running">{{ shortcutLabel }}</kbd>
        </button>
      </div>
    </header>

    <main ref="workspaceEl" class="workspace" :style="workspaceStyle">
      <section class="pane editor-pane" aria-label="JavaScript editor">
        <div class="pane-header">
          <div class="file-tab">
            <span class="dot js-dot"></span>
            <span>main.js</span>
          </div>
          <div class="pane-actions">
            <div v-if="resourcePack" class="pack-chip-wrap">
              <button
                class="chip active"
                type="button"
                :title="`Resource pack: ${resourcePack.name} (click to replace)`"
                @click="pickResource"
              >
                <svg viewBox="0 0 16 16" aria-hidden="true">
                  <path
                    d="M8 2.2 13.4 5v6L8 13.8 2.6 11V5L8 2.2Z"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.2"
                    stroke-linejoin="round"
                  />
                  <path
                    d="M2.8 5.1 8 7.9l5.2-2.8M8 7.9v5.7"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.2"
                    stroke-linejoin="round"
                  />
                </svg>
                <span class="chip-label">{{ resourcePack.name }}</span>
              </button>
              <button
                class="chip-clear"
                type="button"
                title="Remove resource pack"
                aria-label="Remove resource pack"
                @click="clearPack('resource')"
              >
                ×
              </button>
            </div>
            <button
              v-else
              class="chip"
              type="button"
              title="Load a resource pack (.zip or client .jar)"
              @click="pickResource"
            >
              <svg viewBox="0 0 16 16" aria-hidden="true">
                <path
                  d="M8 2.2 13.4 5v6L8 13.8 2.6 11V5L8 2.2Z"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.2"
                  stroke-linejoin="round"
                />
                <path
                  d="M2.8 5.1 8 7.9l5.2-2.8M8 7.9v5.7"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.2"
                  stroke-linejoin="round"
                />
              </svg>
              <span>Resource pack</span>
            </button>

            <div v-if="shaderPack" class="pack-chip-wrap">
              <button
                class="chip active"
                type="button"
                :title="`Shader pack: ${shaderPack.name} (click to replace)`"
                @click="pickShader"
              >
                <svg viewBox="0 0 16 16" aria-hidden="true">
                  <path
                    d="M8 1.8 9.7 5.6l4.1.5-3 2.8.8 4.1L8 11l-3.6 2 .8-4.1-3-2.8 4.1-.5L8 1.8Z"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.2"
                    stroke-linejoin="round"
                  />
                </svg>
                <span class="chip-label">{{ shaderPack.name }}</span>
              </button>
              <button
                class="chip-clear"
                type="button"
                title="Remove shader pack"
                aria-label="Remove shader pack"
                @click="clearPack('shader')"
              >
                ×
              </button>
            </div>
            <button
              v-else
              class="chip"
              type="button"
              title="Load an Iris/OptiFine shader pack (.zip)"
              @click="pickShader"
            >
              <svg viewBox="0 0 16 16" aria-hidden="true">
                <path
                  d="M8 1.8 9.7 5.6l4.1.5-3 2.8.8 4.1L8 11l-3.6 2 .8-4.1-3-2.8 4.1-.5L8 1.8Z"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.2"
                  stroke-linejoin="round"
                />
              </svg>
              <span>Shader pack</span>
            </button>

            <input
              ref="resourceInput"
              class="hidden-input"
              type="file"
              accept=".zip,.jar,application/zip,application/java-archive"
              @change="onPackPicked('resource', $event)"
            />
            <input
              ref="shaderInput"
              class="hidden-input"
              type="file"
              accept=".zip,application/zip"
              @change="onPackPicked('shader', $event)"
            />
          </div>
        </div>

        <div class="editor-body">
          <CodeEditor v-model="code" @run="run" />
        </div>

        <footer class="pane-footer">
          <span class="footer-hint">{{ selectedExample.description }}</span>
          <span class="footer-shortcut"><kbd>{{ shortcutLabel }}</kbd> to run</span>
        </footer>
      </section>

      <div
        class="splitter"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize editor and preview"
        title="Drag to resize · double-click to reset"
        @pointerdown="startDrag"
        @pointermove="onDrag"
        @pointerup="stopDrag"
        @pointercancel="stopDrag"
        @dblclick="resetSplit"
      ></div>

      <section class="pane preview-pane" aria-label="Render preview">
        <div class="pane-header">
          <div class="file-tab">
            <span class="dot preview-dot"></span>
            <span>preview.png</span>
          </div>
          <div class="pane-actions">
            <span v-if="meta" class="meta">{{ meta.width }}×{{ meta.height }}</span>
            <span
              v-if="meta"
              class="meta"
              :title="`Total ${meta.elapsedMs.toFixed(1)} ms · render ${meta.renderMs.toFixed(1)} ms`"
            >
              {{ formatMs(meta.elapsedMs) }}
            </span>
            <span
              v-if="meta && meta.shaderKind !== 'vanilla'"
              class="meta accent"
              :title="`Shader pack: ${meta.shaderName}`"
            >
              {{ meta.shaderKind }}
            </span>
            <a v-if="imageUrl" class="chip" :href="imageUrl" :download="downloadName">
              <svg viewBox="0 0 16 16" aria-hidden="true">
                <path
                  d="M8 2.5v7.2m0 0 2.8-2.8M8 9.7 5.2 6.9M3 12.8h10"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.4"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </svg>
              <span>PNG</span>
            </a>
          </div>
        </div>

        <div class="preview-stage">
          <img
            v-if="imageUrl"
            :src="imageUrl"
            :alt="`Rendered preview of ${selectedExample.title}`"
          />
          <div v-else class="placeholder">
            <div class="placeholder-icon">
              <svg viewBox="0 0 48 48" aria-hidden="true">
                <path
                  d="M24 6 40 15v18L24 42 8 33V15L24 6Z"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.6"
                  stroke-linejoin="round"
                />
                <path
                  d="M8.5 15.2 24 24l15.5-8.8M24 24v17.6"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.6"
                  stroke-linejoin="round"
                />
              </svg>
            </div>
            <p class="placeholder-title">
              {{ running ? 'Warming up the renderer…' : 'No image yet' }}
            </p>
            <p class="placeholder-text">
              Write JavaScript on the left and press <kbd>{{ shortcutLabel }}</kbd> to render.
            </p>
          </div>
          <div v-if="running" class="render-badge">
            <span class="spinner" aria-hidden="true"></span>
            Rendering in worker…
          </div>
        </div>

        <div class="console-panel" :class="{ collapsed: !consoleOpen }">
          <button
            class="console-header"
            type="button"
            :aria-expanded="consoleOpen"
            @click="consoleOpen = !consoleOpen"
          >
            <span class="console-title">Console</span>
            <span v-if="logs.length" class="console-count">{{ logs.length }}</span>
            <span v-if="error" class="console-error-tag">error</span>
            <span class="console-spacer"></span>
            <span v-if="meta && status !== 'error'" class="console-timing">
              render {{ formatMs(meta.renderMs) }}
            </span>
            <svg
              class="console-chevron"
              :class="{ open: consoleOpen }"
              viewBox="0 0 16 16"
              aria-hidden="true"
            >
              <path
                d="m3.5 6 4.5 4.5L12.5 6"
                fill="none"
                stroke="currentColor"
                stroke-width="1.6"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </button>

          <div v-show="consoleOpen" class="console-body">
            <div v-if="error" class="error-card">
              <div class="error-heading">
                <span class="error-badge">Error</span>
                <span class="error-message">{{ error.message }}</span>
              </div>
              <pre v-if="error.stack" class="error-stack">{{ error.stack }}</pre>
            </div>

            <template v-if="logs.length">
              <div
                v-for="(entry, index) in logs"
                :key="index"
                class="log-line"
                :class="`log-${entry.level}`"
              >
                <span class="log-mark">{{
                  entry.level === 'warn' ? '!' : entry.level === 'error' ? '✕' : '›'
                }}</span>
                <span class="log-text">{{ entry.text }}</span>
              </div>
            </template>

            <p v-if="!logs.length && !error" class="console-empty">No console output.</p>
          </div>
        </div>
      </section>
    </main>

    <Transition name="modal">
      <div v-if="docsOpen" class="docs-backdrop" @click.self="docsOpen = false">
        <section
          class="docs-modal"
          role="dialog"
          aria-modal="true"
          aria-label="oxglt-wasm API reference"
        >
          <header class="docs-head">
            <div>
              <h2>oxglt-wasm API</h2>
              <p>
                Snippets run in a worker as async functions with <code>oxglt</code> and
                <code>console</code> in scope.
              </p>
            </div>
            <button
              class="docs-close"
              type="button"
              aria-label="Close API reference"
              @click="docsOpen = false"
            >
              ×
            </button>
          </header>

          <div class="docs-body">
            <section>
              <h3>Quick start</h3>
              <pre><code>const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();
world.fill(-4, 0, -4, 4, 0, 4, Blocks.STONE);
world.setBlock(0, 1, 0, "slime_block");
world.tick(20);

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([6, 5, 7], [0, 1, 0], 50),
});</code></pre>
            </section>

            <section class="docs-grid">
              <div>
                <h3>World</h3>
                <ul>
                  <li><code>new World()</code> — y ranges over 0…383</li>
                  <li>
                    <code>world.setBlock(x, y, z, state)</code> — place a block (flags = 3)
                  </li>
                  <li><code>world.getBlock(x, y, z)</code> — canonical state string</li>
                  <li>
                    <code>world.fill(x0,y0,z0,x1,y1,z1,state)</code> — inclusive box, returns changed
                    blocks
                  </li>
                  <li><code>world.tick(n = 1)</code> — advance the simulation</li>
                  <li><code>world.gameTime</code> — ticks simulated so far</li>
                  <li>
                    <code>world.entities</code> — live entity objects (for primed TNT:
                    <code>type</code>, <code>position</code>, <code>fuse</code>,
                    <code>explosionPower</code>, <code>blockState</code>)
                  </li>
                </ul>
              </div>
              <div>
                <h3>Renderer &amp; image</h3>
                <ul>
                  <li><code>new Renderer()</code> — built-in models and fallback textures</li>
                  <li>
                    <code>new Renderer({ resourcePack, shaderPack })</code> — pack bytes as
                    <code>Uint8Array</code> / <code>ArrayBuffer</code>
                  </li>
                  <li>
                    <code>renderer.render(world, { width, height, camera })</code> →
                    <code>RenderedImage</code>
                  </li>
                  <li>
                    <code>image.png</code>, <code>image.rgba</code>, <code>image.width</code>,
                    <code>image.height</code>
                  </li>
                  <li>
                    <code>renderer.shaderName</code>, <code>renderer.shaderKind</code>,
                    <code>renderer.warnings</code>
                  </li>
                </ul>
              </div>
            </section>

            <section>
              <h3>Camera</h3>
              <p>
                <code>lookAt(eye, target, fov = 70)</code> returns
                <code>{ position, yaw, pitch, fov }</code> (degrees). You can also pass the angles
                directly:
              </p>
              <pre><code>camera: { position: [7.2, 5.0, 7.8], yaw: 35, pitch: -15, fov: 45 }</code></pre>
            </section>

            <section>
              <h3>Block states</h3>
              <p>
                Block states use Minecraft-style strings. Properties are optional and default to
                vanilla values; <code>Blocks</code> exports common plain names.
              </p>
              <ul class="block-list">
                <li>
                  <code>stone</code>, <code>oak_planks</code>, <code>bricks</code>,
                  <code>slime_block</code>, <code>honey_block</code>, <code>redstone_block</code>,
                  <code>air</code>
                </li>
                <li>
                  <code>piston</code>, <code>sticky_piston</code>: <code>facing</code> (6 dirs),
                  <code>extended</code>
                </li>
                <li>
                  <code>observer</code>: <code>facing</code> (6 dirs), <code>powered</code>
                </li>
                <li>
                  <code>repeater</code>: <code>facing</code> (horizontal),
                  <code>delay=1..4</code>, <code>locked</code>, <code>powered</code>
                </li>
                <li>
                  <code>comparator</code>: <code>facing</code> (horizontal),
                  <code>mode=compare|subtract</code>, <code>powered</code>,
                  <code>output=0..15</code>
                </li>
                <li>
                  <code>redstone_wire</code>: <code>north|east|south|west=none|side|up</code>,
                  <code>power=0..15</code>
                </li>
                <li>
                  <code>redstone_torch</code>: <code>lit</code>;
                  <code>redstone_wall_torch</code>: <code>facing</code> (horizontal),
                  <code>lit</code>
                </li>
                <li>
                  <code>note_block</code>: <code>instrument</code> (27 instruments),
                  <code>powered</code>, <code>note=0..24</code>; <code>tnt</code>:
                  <code>unstable</code>
                </li>
                <li>
                  <code>glass_pane</code> (alias <code>pane</code>):
                  <code>north</code>, <code>east</code>, <code>south</code>,
                  <code>west</code>, <code>waterlogged</code>; connects automatically to
                  sturdy horizontal neighbours and other panes
                </li>
                <li>
                  <code>piston_head</code>, <code>moving_piston</code>: usually created by pistons
                  (<code>facing</code>, <code>type=normal|sticky</code>, <code>short</code>)
                </li>
              </ul>
            </section>

            <section>
              <h3>Tips</h3>
              <ul>
                <li>
                  The last image produced by <code>renderer.render(...)</code> is displayed (you can
                  also <code>return</code> it). Use <code>console.log</code> to print to the panel
                  below the preview, e.g. <code>console.log(world.entities)</code>.
                </li>
                <li>
                  Packs uploaded in the toolbar become the default for <code>new Renderer()</code>;
                  pass <code>resourcePack</code> / <code>shaderPack</code> explicitly in code to
                  override them.
                </li>
                <li>
                  Slime and honey blocks stick to every adjacent movable block — including the floor.
                  Leave an air gap below them if a piston should push them.
                </li>
                <li>
                  A diode's <code>facing</code> points toward its input (<code>facing=west</code>
                  flows west → east). A piston's <code>facing</code> is its push direction.
                </li>
                <li>Each run gets a fresh worker and is stopped after 20 seconds.</li>
              </ul>
            </section>
          </div>
        </section>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.app {
  height: 100vh;
  height: 100dvh;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background:
    radial-gradient(1100px 520px at 82% -12%, rgba(52, 211, 153, 0.07), transparent 62%),
    radial-gradient(900px 480px at -5% 110%, rgba(56, 189, 248, 0.05), transparent 60%),
    var(--bg);
}

/* -- Top bar --------------------------------------------------------------- */

.topbar {
  height: 58px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 0 18px;
  background: rgba(11, 16, 22, 0.88);
  border-bottom: 1px solid var(--border);
  backdrop-filter: blur(14px);
  z-index: 5;
}

.brand {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
}

.brand-mark {
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  filter: drop-shadow(0 4px 12px rgba(52, 211, 153, 0.25));
}

.brand-text {
  display: flex;
  flex-direction: column;
  line-height: 1.25;
  min-width: 0;
}

.brand-title {
  font-size: 14.5px;
  font-weight: 700;
  letter-spacing: -0.015em;
  color: #f1f5f9;
  white-space: nowrap;
}

.brand-title span {
  font-weight: 550;
  color: #6ee7b7;
  margin-left: 2px;
}

.brand-sub {
  font-size: 10.5px;
  color: var(--faint);
  letter-spacing: 0.02em;
  white-space: nowrap;
}

.toolbar {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.example-picker {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.picker-label {
  font-size: 10.5px;
  font-weight: 650;
  letter-spacing: 0.09em;
  text-transform: uppercase;
  color: var(--faint);
}

.select-shell {
  position: relative;
  display: inline-flex;
  min-width: 0;
}

.select-shell select {
  appearance: none;
  -webkit-appearance: none;
  background: #111923;
  border: 1px solid var(--border);
  border-radius: 8px;
  color: var(--text);
  font-size: 12.5px;
  font-weight: 550;
  padding: 7px 30px 7px 11px;
  cursor: pointer;
  outline: none;
  max-width: 190px;
  width: 100%;
  transition:
    border-color 0.15s ease,
    background 0.15s ease;
}

.select-shell select:hover {
  border-color: var(--border-strong);
  background: #141e2b;
}

.select-shell select:focus-visible {
  border-color: rgba(52, 211, 153, 0.55);
  box-shadow: 0 0 0 3px rgba(52, 211, 153, 0.12);
}

.select-shell option {
  background: #111923;
  color: var(--text);
}

.select-chevron {
  position: absolute;
  right: 9px;
  top: 50%;
  width: 13px;
  height: 13px;
  transform: translateY(-50%);
  color: var(--muted);
  pointer-events: none;
}

.ghost-button,
.run-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 34px;
  border-radius: 8px;
  cursor: pointer;
  white-space: nowrap;
  transition:
    transform 0.15s ease,
    background 0.15s ease,
    border-color 0.15s ease,
    box-shadow 0.15s ease;
}

.ghost-button {
  padding: 0 11px;
  border: 1px solid var(--border);
  background: rgba(148, 163, 184, 0.05);
  color: #b6c2d2;
  font-size: 12.5px;
  font-weight: 600;
}

.ghost-button svg {
  width: 14px;
  height: 14px;
}

.ghost-button:hover {
  color: #fff;
  border-color: var(--border-strong);
  background: rgba(148, 163, 184, 0.11);
}

.run-button {
  height: 36px;
  padding: 0 13px;
  border: 1px solid rgba(52, 211, 153, 0.5);
  background: linear-gradient(180deg, #4ade80 0%, #10b981 100%);
  color: #04291e;
  font-size: 13px;
  font-weight: 700;
  letter-spacing: -0.005em;
  box-shadow: 0 10px 24px -12px rgba(52, 211, 153, 0.75);
}

.run-button:hover {
  transform: translateY(-1px);
  box-shadow: 0 14px 28px -12px rgba(52, 211, 153, 0.85);
  filter: brightness(1.04);
}

.run-button:active {
  transform: translateY(0);
}

.run-button.running {
  border-color: rgba(251, 191, 36, 0.55);
  background: linear-gradient(180deg, #fcd34d 0%, #f59e0b 100%);
  color: #3a2404;
  box-shadow: 0 10px 24px -12px rgba(251, 191, 36, 0.7);
  cursor: progress;
}

.run-button kbd {
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 700;
  padding: 2px 5px;
  border-radius: 5px;
  background: rgba(6, 78, 59, 0.16);
  border: 1px solid rgba(6, 78, 59, 0.22);
  color: #064e3b;
}

.run-icon {
  width: 13px;
  height: 13px;
}

.spinner {
  width: 13px;
  height: 13px;
  flex-shrink: 0;
  border-radius: 50%;
  border: 2px solid currentColor;
  border-top-color: transparent;
  animation: spin 0.7s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

/* -- Workspace ------------------------------------------------------------- */

.workspace {
  flex: 1;
  min-height: 0;
  display: grid;
}

.pane {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  overflow: hidden;
}

.editor-pane {
  background: #0e141c;
}

.preview-pane {
  background: var(--panel-deep);
}

.pane-header {
  height: 38px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 12px;
  background: #0c1219;
  border-bottom: 1px solid var(--border);
  min-width: 0;
}

.file-tab {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-shrink: 0;
  font-size: 12px;
  font-weight: 600;
  color: #cbd5e1;
  letter-spacing: 0.01em;
}

.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.js-dot {
  background: #f7df1e;
  box-shadow: 0 0 9px rgba(247, 223, 30, 0.5);
}

.preview-dot {
  background: var(--accent);
  box-shadow: 0 0 9px rgba(52, 211, 153, 0.55);
}

.pane-actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.pack-chip-wrap {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 25px;
  padding: 0 9px;
  border-radius: 7px;
  border: 1px solid var(--border);
  background: rgba(148, 163, 184, 0.055);
  color: #94a3b8;
  font-size: 11.5px;
  font-weight: 550;
  cursor: pointer;
  white-space: nowrap;
  min-width: 0;
  max-width: 190px;
  overflow: hidden;
  text-decoration: none;
  transition:
    color 0.15s ease,
    border-color 0.15s ease,
    background 0.15s ease;
}

.chip svg {
  width: 13px;
  height: 13px;
  flex-shrink: 0;
  opacity: 0.85;
}

.chip:hover {
  color: #e6edf5;
  border-color: var(--border-strong);
  background: rgba(148, 163, 184, 0.12);
}

.chip.active {
  color: #a7f3d0;
  border-color: rgba(52, 211, 153, 0.36);
  background: rgba(52, 211, 153, 0.09);
}

.chip-label {
  overflow: hidden;
  text-overflow: ellipsis;
}

.chip-clear {
  width: 21px;
  height: 21px;
  flex-shrink: 0;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--faint);
  font-size: 15px;
  line-height: 1;
  cursor: pointer;
  transition:
    color 0.15s ease,
    background 0.15s ease;
}

.chip-clear:hover {
  color: #fca5a5;
  background: rgba(248, 113, 113, 0.12);
}

.hidden-input {
  display: none;
}

.meta {
  display: inline-flex;
  align-items: center;
  height: 23px;
  padding: 0 7px;
  border-radius: 6px;
  border: 1px solid rgba(148, 163, 184, 0.08);
  background: rgba(148, 163, 184, 0.06);
  color: #93a4b8;
  font-family: var(--font-mono);
  font-size: 10.5px;
  white-space: nowrap;
}

.meta.accent {
  color: #6ee7b7;
  border-color: rgba(52, 211, 153, 0.22);
  background: rgba(52, 211, 153, 0.08);
}

.editor-body {
  flex: 1;
  min-height: 0;
  position: relative;
}

.pane-footer {
  height: 29px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 14px;
  background: #0c1219;
  border-top: 1px solid var(--border);
  color: var(--faint);
  font-size: 11.5px;
}

.footer-hint {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.footer-shortcut {
  flex-shrink: 0;
  white-space: nowrap;
}

.pane-footer kbd,
.placeholder-text kbd {
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 600;
  color: #9fb0c4;
  background: rgba(148, 163, 184, 0.1);
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 1px 5px;
}

/* -- Splitter -------------------------------------------------------------- */

.splitter {
  position: relative;
  width: 7px;
  cursor: col-resize;
  background: var(--border);
  touch-action: none;
  transition: background 0.15s ease;
}

.splitter::after {
  content: '';
  position: absolute;
  top: 50%;
  left: 50%;
  width: 3px;
  height: 34px;
  border-radius: 99px;
  background: rgba(148, 163, 184, 0.35);
  transform: translate(-50%, -50%);
  transition:
    background 0.15s ease,
    height 0.15s ease;
}

.splitter:hover,
:global(body.dragging-split) .splitter {
  background: rgba(52, 211, 153, 0.3);
}

.splitter:hover::after,
:global(body.dragging-split) .splitter::after {
  background: #6ee7b7;
  height: 56px;
}

/* -- Preview --------------------------------------------------------------- */

.preview-stage {
  position: relative;
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
  overflow: hidden;
  background:
    radial-gradient(circle at 50% 38%, rgba(56, 189, 248, 0.06), transparent 58%),
    repeating-conic-gradient(#0d131b 0% 25%, #0a0f15 0% 50%) 50% / 26px 26px;
}

.preview-stage img {
  display: block;
  max-width: 100%;
  max-height: 100%;
  width: auto;
  height: auto;
  border-radius: 8px;
  background: #000;
  box-shadow:
    0 26px 60px -22px rgba(0, 0, 0, 0.85),
    0 0 0 1px rgba(148, 163, 184, 0.18);
}

.placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  max-width: 320px;
  padding: 24px;
}

.placeholder-icon {
  width: 74px;
  height: 74px;
  display: grid;
  place-items: center;
  margin-bottom: 16px;
  border-radius: 20px;
  border: 1px solid rgba(52, 211, 153, 0.22);
  background: radial-gradient(circle at 50% 30%, rgba(52, 211, 153, 0.18), rgba(52, 211, 153, 0.03));
  color: #6ee7b7;
  box-shadow: 0 18px 40px -22px rgba(52, 211, 153, 0.55);
}

.placeholder-icon svg {
  width: 42px;
  height: 42px;
}

.placeholder-title {
  margin: 0 0 6px;
  font-size: 14.5px;
  font-weight: 600;
  color: #dbe4ee;
}

.placeholder-text {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.65;
  color: var(--muted);
}

.render-badge {
  position: absolute;
  top: 12px;
  right: 12px;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 6px 11px;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: rgba(9, 13, 18, 0.82);
  color: #a7f3d0;
  font-size: 11.5px;
  font-weight: 550;
  backdrop-filter: blur(8px);
  box-shadow: 0 10px 26px -14px rgba(0, 0, 0, 0.8);
}

.render-badge .spinner {
  width: 11px;
  height: 11px;
  border-width: 1.5px;
}

/* -- Console --------------------------------------------------------------- */

.console-panel {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  background: #0b1016;
  border-top: 1px solid var(--border);
}

.console-header {
  height: 35px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 0 12px;
  border: 0;
  background: #0c1219;
  color: #8b9bb0;
  font-size: 10.5px;
  font-weight: 650;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  cursor: pointer;
  text-align: left;
  transition:
    color 0.15s ease,
    background 0.15s ease;
}

.console-header:hover {
  color: #dbe4ee;
  background: #0e151d;
}

.console-title {
  white-space: nowrap;
}

.console-count {
  min-width: 18px;
  height: 17px;
  display: inline-grid;
  place-items: center;
  padding: 0 5px;
  border-radius: 99px;
  background: rgba(148, 163, 184, 0.14);
  color: #b6c2d2;
  font-size: 9.5px;
  letter-spacing: 0;
}

.console-error-tag {
  padding: 1px 6px;
  border-radius: 4px;
  background: rgba(248, 113, 113, 0.14);
  color: #fca5a5;
  font-size: 9.5px;
  letter-spacing: 0.02em;
}

.console-spacer {
  flex: 1;
}

.console-timing {
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 500;
  letter-spacing: 0;
  text-transform: none;
  color: var(--faint);
  white-space: nowrap;
}

.console-chevron {
  width: 13px;
  height: 13px;
  flex-shrink: 0;
  transition: transform 0.18s ease;
}

.console-chevron.open {
  transform: rotate(180deg);
}

.console-body {
  height: 146px;
  overflow: auto;
  padding: 9px 14px 14px;
  border-top: 1px solid var(--border);
  background: #090e14;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.65;
}

.console-empty {
  margin: 2px 0;
  font-family: var(--font-sans);
  font-size: 12px;
  color: var(--faint);
}

.log-line {
  display: flex;
  gap: 8px;
  padding: 1px 0;
}

.log-mark {
  flex-shrink: 0;
  width: 12px;
  text-align: center;
  color: #5eead4;
  opacity: 0.8;
}

.log-text {
  white-space: pre-wrap;
  word-break: break-word;
  color: #cbd5e1;
}

.log-warn .log-text,
.log-warn .log-mark {
  color: #fcd34d;
}

.log-error .log-text,
.log-error .log-mark {
  color: #fca5a5;
}

.log-info .log-mark {
  color: #7dd3fc;
}

.error-card {
  margin: 2px 0 10px;
  padding: 9px 11px;
  border-radius: 8px;
  border: 1px solid rgba(248, 113, 113, 0.3);
  background: rgba(248, 113, 113, 0.07);
}

.error-heading {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}

.error-badge {
  flex-shrink: 0;
  margin-top: 1px;
  padding: 1px 6px;
  border-radius: 4px;
  background: rgba(248, 113, 113, 0.18);
  color: #fecaca;
  font-family: var(--font-sans);
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.error-message {
  color: #fecaca;
  font-size: 12px;
  font-weight: 600;
  word-break: break-word;
}

.error-stack {
  margin: 7px 0 0;
  padding: 0;
  white-space: pre-wrap;
  word-break: break-word;
  color: #b4a0a5;
  font-family: var(--font-mono);
  font-size: 10.5px;
  line-height: 1.55;
}

/* -- Docs modal ------------------------------------------------------------ */

.docs-backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(3, 7, 11, 0.72);
  backdrop-filter: blur(6px);
}

.docs-modal {
  width: min(860px, 100%);
  max-height: min(86vh, 920px);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: #0f161f;
  border: 1px solid var(--border-strong);
  border-radius: 16px;
  box-shadow: 0 44px 120px -32px rgba(0, 0, 0, 0.95);
}

.docs-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding: 20px 24px 16px;
  border-bottom: 1px solid var(--border);
  background: linear-gradient(180deg, rgba(52, 211, 153, 0.06), transparent);
}

.docs-head h2 {
  margin: 0 0 4px;
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.015em;
  color: #f1f5f9;
}

.docs-head p {
  margin: 0;
  font-size: 12.5px;
  color: var(--muted);
}

.docs-close {
  width: 30px;
  height: 30px;
  flex-shrink: 0;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: rgba(148, 163, 184, 0.05);
  color: var(--muted);
  font-size: 19px;
  line-height: 1;
  cursor: pointer;
  transition:
    color 0.15s ease,
    background 0.15s ease;
}

.docs-close:hover {
  color: #fff;
  background: rgba(148, 163, 184, 0.14);
}

.docs-body {
  overflow: auto;
  padding: 20px 24px 26px;
  display: flex;
  flex-direction: column;
  gap: 20px;
}

.docs-body h3 {
  margin: 0 0 8px;
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.09em;
  text-transform: uppercase;
  color: #6ee7b7;
}

.docs-body p {
  margin: 0 0 8px;
  font-size: 12.5px;
  line-height: 1.65;
  color: #a7b4c5;
}

.docs-body code {
  font-family: var(--font-mono);
  font-size: 0.9em;
  color: #c7f9e5;
  background: rgba(52, 211, 153, 0.08);
  border: 1px solid rgba(52, 211, 153, 0.1);
  border-radius: 4px;
  padding: 1px 5px;
}

.docs-body pre {
  margin: 0;
  padding: 12px 14px;
  overflow: auto;
  background: #0a1017;
  border: 1px solid var(--border);
  border-radius: 10px;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.65;
  color: #cbd5e1;
}

.docs-body pre code {
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  font-size: inherit;
}

.docs-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 22px;
}

.docs-body ul {
  margin: 0;
  padding-left: 17px;
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 12.5px;
  line-height: 1.6;
  color: #a7b4c5;
}

.docs-body li::marker {
  color: var(--accent);
}

.docs-body .block-list li {
  line-height: 1.75;
}

.modal-enter-active,
.modal-leave-active {
  transition: opacity 0.16s ease;
}

.modal-enter-from,
.modal-leave-to {
  opacity: 0;
}

/* -- Responsive ------------------------------------------------------------ */

@media (max-width: 980px) {
  .picker-label {
    display: none;
  }

  .brand-sub {
    display: none;
  }

  .chip {
    max-width: 140px;
  }
}

@media (max-width: 900px) {
  .topbar {
    height: auto;
    padding: 9px 12px;
    flex-wrap: wrap;
    gap: 8px 12px;
  }

  .toolbar {
    margin-left: 0;
    width: 100%;
  }

  .example-picker {
    flex: 1;
  }

  .select-shell {
    flex: 1;
  }

  .select-shell select {
    max-width: none;
  }

  .ghost-button {
    padding: 0 9px;
  }

  .ghost-button span {
    display: none;
  }

  .run-button kbd {
    display: none;
  }

  .workspace {
    display: flex;
    flex-direction: column;
  }

  .splitter {
    display: none;
  }

  .editor-pane,
  .preview-pane {
    flex: 1 1 50%;
  }

  .editor-pane {
    border-bottom: 1px solid var(--border);
  }

  .preview-stage {
    padding: 12px;
  }

  .console-body {
    height: 112px;
  }

  .footer-hint {
    display: none;
  }

  .pane-footer {
    justify-content: flex-end;
  }

  .docs-backdrop {
    padding: 10px;
  }

  .docs-grid {
    grid-template-columns: 1fr;
    gap: 18px;
  }
}
</style>
