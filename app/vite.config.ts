import { defineConfig } from 'vitest/config';
import type { Plugin } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import fs from 'node:fs';
import path from 'node:path';

// В сборке для Tauri браузерный мок-каталог не нужен — каталог отдаёт Rust.
function dropMock(): Plugin {
  let outDir = path.resolve(import.meta.dirname, 'dist');
  return {
    name: 'vorda-drop-mock',
    apply: 'build',
    configResolved(c) {
      outDir = path.resolve(c.root, c.build.outDir);
    },
    closeBundle() {
      if (process.env.VORDA_KEEP_MOCK) return;
      fs.rmSync(path.join(outDir, 'mock'), { recursive: true, force: true });
    },
  };
}

// В сборке (её берёт установщик) браузерные моки не нужны: в Tauri мост идёт в ядро. Раньше их код (mock.ts с
// hosting/shop-mock, content-mock, clips-mock, моки серверов и Музея — ~380 КБ, 134 КБ gzip) всё равно лежал в
// установщике: выбор `isTauri ? … : import('./mock')` — во время работы, а не сборки (рекомендация N7, аудит 27.11).
// Здесь каждый модуль-мок из src/lib подменяется пустой заглушкой. Превью (vite dev) и тесты — с настоящими моками;
// собрать dist с моками для браузера — VORDA_KEEP_MOCK=1.
function stubMocks(): Plugin {
  const STUB = '\0vorda-mock-stub';
  return {
    name: 'vorda-stub-mocks',
    apply: (_, env) => env.command === 'build' && !process.env.VORDA_KEEP_MOCK && !process.env.VITEST,
    enforce: 'pre',
    async resolveId(source, importer) {
      if (!importer || !/(^|\/)([a-z]+-)?mock(\.ts)?$/.test(source)) return null;
      const r = await this.resolve(source, importer, { skipSelf: true });
      return r && /[\\/]src[\\/]lib[\\/](.+[\\/])?([a-z]+-)?mock\.ts$/.test(r.id) ? STUB : null;
    },
    load(id) {
      // Модули Студии берут мок через `createMock()` и зовут его только вне Tauri — в установщике он не нужен.
      return id === STUB ? 'export default {}; export function createMock() { throw new Error("мок не входит в сборку"); }' : null;
    },
  };
}
export default defineConfig({
  plugins: [svelte(), dropMock(), stubMocks()],
  clearScreen: false,
  resolve: { alias: { $lib: path.resolve(import.meta.dirname, 'src/lib') } },
  server: { host: '127.0.0.1', port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    target: 'es2022',
    cssCodeSplit: true,
    modulePreload: { polyfill: false },
    reportCompressedSize: true,
    chunkSizeWarningLimit: 300,
  },
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
  },
});
