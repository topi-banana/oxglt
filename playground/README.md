# oxglt playground

A Vue 3 + Vite single-page playground for `oxglt-wasm`: write JavaScript on the
left, see the CPU-rendered image on the right.

## Run

From the repository root (Bun is used as the package manager / runtime):

```sh
bun install
bun run dev        # http://localhost:5173
```

Production build and preview:

```sh
bun run build
bun run preview
```

The prebuilt wasm package is committed under `oxglt-wasm/pkg/`. To regenerate
it after changing the Rust bindings:

```sh
bun run build:wasm
```

## Features

* **CodeMirror 6 editor** with JavaScript highlighting, line wrapping, 2-space
  indentation and dark theme. `Ctrl+Enter` / `⌘+Enter` runs the snippet; the
  same shortcut works anywhere on the page.
* **Preview pane** showing the last image returned by `renderer.render(...)`
  (or returned from the snippet), with dimensions, timing, shader profile and a
  PNG download link. Drag the divider to resize; double-click it to reset.
* **Worker execution** – every run gets a fresh module worker, so the UI stays
  responsive and runaway loops are terminated after 20 seconds.
* **Console panel** capturing `console.log/info/warn/error` plus errors with
  cleaned stack traces.
* **Examples** (flying machine, slime & honey pusher, redstone circuit, block
  gallery, primed TNT entity, glass pane screen, minimal scene) under
  `src/examples/*.js`.
* **Pack uploads** – load a resource pack (`.zip` / client `.jar`) and/or an
  Iris/OptiFine shader pack (`.zip`) from the editor toolbar. Uploaded packs
  become the default for `new Renderer()` in snippets and are applied on the
  next run.
* **API reference** modal with the `oxglt-wasm` surface and block-state syntax.

## Layout

```
src/
  App.vue              layout, toolbar, preview, console, docs modal, splitter
  render.worker.ts     executes the snippet with oxglt-wasm in a worker
  components/
    CodeEditor.vue     CodeMirror 6 wrapper
  examples.ts          example catalog
  examples/*.js        runnable examples (also loaded as raw text)
  types.ts             worker message / UI types
  style.css            global tokens and base styles
```

Snippets are invoked as async functions with `oxglt` and `console` in scope:

```js
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();
world.fill(-4, 0, -4, 4, 0, 4, Blocks.STONE);
world.setBlock(0, 1, 0, 'slime_block');
world.tick(20);

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([6, 5, 7], [0, 1, 0], 50),
});
```

See [`../oxglt-wasm/README.md`](../oxglt-wasm/README.md) for the full package
API.
