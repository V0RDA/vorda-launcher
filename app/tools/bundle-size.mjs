// Размер начального бандла (ТЗ §2: начальный JS ≤ 200 КБ gzip).
// Считает то, что index.html грузит до первого кадра: модуль-вход, modulepreload и CSS.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const dist = path.resolve(import.meta.dirname, '..', 'dist');
const html = fs.readFileSync(path.join(dist, 'index.html'), 'utf8');
const refs = [...html.matchAll(/(?:src|href)="\/(assets\/[^"]+\.(?:js|css))"/g)].map((m) => m[1]);
const gz = (f) => zlib.gzipSync(fs.readFileSync(path.join(dist, f)), { level: 9 }).length;
const kb = (n) => (n / 1024).toFixed(1) + ' КБ';

let js = 0;
let css = 0;
for (const f of new Set(refs)) {
  const n = gz(f);
  if (f.endsWith('.js')) js += n;
  else css += n;
  console.log(`  ${f.padEnd(48)} ${kb(n)} gzip`);
}
const lazy = fs
  .readdirSync(path.join(dist, 'assets'))
  .filter((f) => f.endsWith('.js') && !refs.includes('assets/' + f))
  .map((f) => [f, gz('assets/' + f)])
  .sort((a, b) => b[1] - a[1]);
console.log(`\nНачальный JS: ${kb(js)} gzip (бюджет 200 КБ) — ${js <= 200 * 1024 ? 'OK' : 'ПРЕВЫШЕН'}`);
console.log(`Начальный CSS: ${kb(css)} gzip`);
console.log(`Ленивых чанков: ${lazy.length}, крупнейшие:`);
for (const [f, n] of lazy.slice(0, 8)) console.log(`  ${f.padEnd(48)} ${kb(n)} gzip`);
process.exit(js <= 200 * 1024 ? 0 : 1);
