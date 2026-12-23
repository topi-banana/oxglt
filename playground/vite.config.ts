import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

export default defineConfig({
  base: './',
  plugins: [vue()],
  // `oxglt-wasm` loads its `.wasm` with `new URL(..., import.meta.url)`; keeping
  // it out of the dependency pre-bundler lets Vite emit the asset correctly.
  optimizeDeps: {
    exclude: ['oxglt-wasm'],
  },
  worker: {
    format: 'es',
  },
  build: {
    // CodeMirror + Vue form a single ~600 kB entry chunk; that is expected.
    chunkSizeWarningLimit: 900,
  },
  server: {
    host: true,
    port: 5173,
  },
});
