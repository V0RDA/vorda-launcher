// Собирает просмотр мира Витрины для сайта: src/lib/museum/viewer-site.ts → <сайт>/public/museum/world-viewer.js.
// Один и тот же рендер в лаунчере и на сайте — правки делаются здесь, сайт получает собранный файл.
//   node scripts/build-museum-viewer.mjs ../../vorda-github/vorda-site-cloud
import { rolldown } from 'rolldown';
import { mkdirSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const site = process.argv[2];
if (!site) throw new Error('Укажи папку сайта: node scripts/build-museum-viewer.mjs <site>');
const out = resolve(site, 'public/museum/world-viewer.js');
mkdirSync(dirname(out), { recursive: true });
const bundle = await rolldown({ input: resolve(app, 'src/lib/museum/viewer-site.ts'), platform: 'browser' });
await bundle.write({ file: out, format: 'esm', minify: true, banner: '/* VORDA: просмотр мира Витрины. Источник — лаунчер app/src/lib/museum/viewer-web.ts */' });
console.log('ok', out);
