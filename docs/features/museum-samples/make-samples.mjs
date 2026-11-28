// Образцы VMUS v1 для проверки всех четырёх парсеров (Java в моде, Rust в ядре, TS в лаунчере, JS на сайте).
// Запуск: node docs/features/museum-samples/make-samples.mjs  (из корня проекта). Пишет *.vmus и samples.json.
// Хорошие файлы собирает кодек сайта; «вредные» — вручную, в обход проверок, но с правильным CRC там, где
// проверяется не CRC (иначе парсер отсеял бы их по CRC и до нужной проверки не дошёл).
import { writeFileSync } from 'node:fs';
import { deflateSync } from 'node:zlib';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { encodeVmus, decodeVmus, fingerprint, crc32 } from '../../../site/lib/museum-format.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const out = [];
const save = (file, bytes) => writeFileSync(path.join(here, file), bytes);

// ---------- хорошие ----------
function house() {
  const sx = 9, sy = 7, sz = 9;
  const palette = ['minecraft:air', 'minecraft:cobblestone', 'minecraft:oak_planks', 'minecraft:oak_log[axis=y]', 'minecraft:glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]',
    'minecraft:oak_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]', 'minecraft:oak_stairs[facing=west,half=bottom,shape=straight,waterlogged=false]',
    'minecraft:oak_door[facing=south,half=lower,hinge=left,open=false,powered=false]', 'minecraft:oak_door[facing=south,half=upper,hinge=left,open=false,powered=false]',
    'minecraft:torch', 'minecraft:grass_block[snowy=false]', 'minecraft:poppy', 'minecraft:oak_slab[type=bottom,waterlogged=false]', 'minecraft:oak_sign[rotation=0,waterlogged=false]',
    'minecraft:chest[facing=north,type=single,waterlogged=false]'];
  const id = (s) => palette.indexOf(s);
  const ix = new Uint8Array(sx * sy * sz);
  const set = (x, y, z, v) => { ix[(y * sz + z) * sx + x] = v; };
  for (let x = 0; x < sx; x++) for (let z = 0; z < sz; z++) set(x, 0, z, id('minecraft:grass_block[snowy=false]'));
  for (let x = 1; x < 8; x++) for (let z = 1; z < 8; z++) set(x, 1, z, id('minecraft:cobblestone'));
  for (let y = 2; y < 5; y++) for (let x = 1; x < 8; x++) for (let z = 1; z < 8; z++) {
    const edge = x === 1 || x === 7 || z === 1 || z === 7;
    if (!edge) continue;
    const corner = (x === 1 || x === 7) && (z === 1 || z === 7);
    set(x, y, z, corner ? id('minecraft:oak_log[axis=y]') : y === 3 && (x === 4 || z === 4) ? 4 : 2);
  }
  set(4, 2, 7, id('minecraft:oak_door[facing=south,half=lower,hinge=left,open=false,powered=false]'));
  set(4, 3, 7, id('minecraft:oak_door[facing=south,half=upper,hinge=left,open=false,powered=false]'));
  for (let x = 0; x < 9; x++) for (let z = 1; z < 8; z++) {
    if (x < 4) set(x, 5 + Math.min(x, 1), z, id('minecraft:oak_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]'));
    else if (x > 4) set(x, 5 + Math.min(8 - x, 1), z, id('minecraft:oak_stairs[facing=west,half=bottom,shape=straight,waterlogged=false]'));
    else set(x, 6, z, id('minecraft:oak_slab[type=bottom,waterlogged=false]'));
  }
  set(2, 2, 2, id('minecraft:torch')); set(6, 2, 2, id('minecraft:chest[facing=north,type=single,waterlogged=false]'));
  set(0, 1, 8, id('minecraft:poppy')); set(5, 2, 8, id('minecraft:oak_sign[rotation=0,waterlogged=false]'));
  return { sx, sy, sz, title: 'Домик у реки', mc: '1.21.11', palette, indices: ix };
}
function tower() {
  // 300 записей палитры → индексы u16; есть блоки мода (vorda_test) — для проверки нейтрального цвета.
  const sx = 20, sy = 40, sz = 20, palette = ['minecraft:air'];
  for (let i = 1; i < 300; i++) palette.push(i % 3 ? `vorda_test:block_${i}` : `minecraft:stone_bricks`.replace('stone_bricks', `test_${i}`));
  const ix = new Uint16Array(sx * sy * sz);
  for (let y = 0; y < sy; y++) for (let z = 0; z < sz; z++) for (let x = 0; x < sx; x++) {
    const ring = Math.max(Math.abs(x - 9.5), Math.abs(z - 9.5));
    if (ring > 6 && ring < 9.5) ix[(y * sz + z) * sx + x] = 1 + ((x * 7 + y * 13 + z * 3) % 299);
  }
  return { sx, sy, sz, title: 'Башня', mc: '26.1', palette, indices: ix };
}
function cube() {
  const s = 64, palette = ['minecraft:air', 'minecraft:white_concrete', 'minecraft:black_concrete'];
  const ix = new Uint8Array(s * s * s);
  for (let i = 0; i < ix.length; i++) { const x = i % s, z = Math.floor(i / s) % s, y = Math.floor(i / s / s); ix[i] = (x + y + z) % 5 === 0 ? 0 : 1 + ((x >> 3) + (z >> 3) + (y >> 3)) % 2; }
  return { sx: s, sy: s, sz: s, title: '', mc: '1.20.1', palette, indices: ix };
}

for (const [file, model] of [['house.vmus', house()], ['tower-u16.vmus', tower()], ['max-cube.vmus', cube()]]) {
  const bytes = await encodeVmus(model);
  const d = await decodeVmus(bytes);
  save(file, bytes);
  out.push({ file, ok: true, sx: d.sx, sy: d.sy, sz: d.sz, palette: d.palette.length, blocks: d.blocks, title: d.title, mc: d.mc, fingerprint: fingerprint(d), size: bytes.length });
}

// ---------- вредные ----------
/** Сборка в обход проверок: любые поля, CRC считается честно (если не просили испортить). */
function raw({ version = 1, flags = 0, sx = 4, sy = 4, sz = 4, title = 'x', mc = '1.21.11', palette = ['minecraft:air', 'minecraft:stone'], data, packed, extra = [], crc = true }) {
  const enc = new TextEncoder();
  const w = palette.length <= 256 ? 1 : 2;
  data ??= new Uint8Array(sx * sy * sz * w).fill(1);
  packed ??= deflateSync(data);
  const t = enc.encode(title), parts = [Uint8Array.of(0x56, 0x4d, 0x55, 0x53, version, flags, sx, sy, sz, palette.length & 0xff, palette.length >> 8, t.length), t, Uint8Array.of(mc.length), enc.encode(mc)];
  for (const s of palette) { const e = enc.encode(s); parts.push(Uint8Array.of(e.length), e); }
  parts.push(Uint8Array.of(packed.length & 0xff, (packed.length >> 8) & 0xff, (packed.length >> 16) & 0xff, packed.length >>> 24), packed, Uint8Array.from(extra));
  const body = Buffer.concat(parts), c = crc32(body), tail = Buffer.alloc(4);
  tail.writeUInt32LE(crc ? c : (c ^ 1) >>> 0);
  return Buffer.concat([body, tail]);
}
const evil = [
  ['bad-crc.vmus', 'crc', raw({ crc: false })],
  ['bad-magic.vmus', 'magic', (() => { const b = raw({}); b[0] = 0x50; return b; })()],
  ['bad-version.vmus', 'version', raw({ version: 2 })],
  ['bad-flags.vmus', 'flags', raw({ flags: 1 })],
  ['too-big.vmus', 'side', raw({ sx: 65 })],
  ['zero-side.vmus', 'side', raw({ sy: 0, data: new Uint8Array(0) })],
  // 64 байта заявлено, а поток раскрывается в 16 МБ нулей (сжатый — ~16 КБ).
  ['bomb.vmus', 'bomb', raw({ packed: deflateSync(Buffer.alloc(16 * 1024 * 1024)) })],
  ['short-data.vmus', 'short', raw({ data: new Uint8Array(10).fill(1) })],
  ['trailing.vmus', 'trailing', raw({ extra: [0x3c, 0x68, 0x74, 0x6d, 0x6c, 0x3e] })],
  ['bad-name-path.vmus', 'name', raw({ palette: ['minecraft:air', 'minecraft:../../evil'] })],
  ['bad-name-quote.vmus', 'name', raw({ palette: ['minecraft:air', 'minecraft:stone[a="x"]'] })],
  ['bad-name-order.vmus', 'name', raw({ palette: ['minecraft:air', 'minecraft:oak_log[b=x,a=y]'] })],
  ['dup-palette.vmus', 'name', raw({ palette: ['minecraft:air', 'minecraft:stone', 'minecraft:stone'] })],
  ['no-air.vmus', 'air', raw({ palette: ['minecraft:stone', 'minecraft:dirt'] })],
  ['bad-index.vmus', 'index', raw({ data: new Uint8Array(64).fill(7) })],
  ['empty.vmus', 'empty', raw({ data: new Uint8Array(64) })],
  ['bad-title.vmus', 'title', raw({ title: 'abc‮def' })],
  ['bad-mc.vmus', 'mc', raw({ mc: '1.21 /../' })],
  ['truncated.vmus', 'short', raw({}).subarray(0, 30)],
  ['broken-zlib.vmus', 'zlib', raw({ packed: Uint8Array.of(0x78, 0x9c, 0xff, 0xff, 0xff, 0xff, 0x00) })],
];
for (const [file, reason, bytes] of evil) {
  let ok = true;
  try { await decodeVmus(new Uint8Array(bytes)); } catch { ok = false; }
  if (ok) throw new Error('вредный образец прошёл разбор: ' + file);
  save(file, bytes);
  out.push({ file, ok: false, reason });
}
writeFileSync(path.join(here, 'samples.json'), JSON.stringify({ format: 'VMUS v1', note: 'Ожидаемые ответы парсеров; fingerprint — FNV-1a по строкам состояний всех блоков (порядок (y*sz+z)*sx+x, после каждой строки байт 0x0A).', samples: out }, null, 1) + '\n');
console.log(`образцов: ${out.length} (хороших ${out.filter((s) => s.ok).length})`);
