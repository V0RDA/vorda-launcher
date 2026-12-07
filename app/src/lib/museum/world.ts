// Мир на Витрине Музея: VMUW v1 — плитки VMUS с местом в области вокруг спавна и LOD (docs/features/cloud-worlds.md §4).
// Те же правила, что у сайта (site/lib/museum-world-format.mjs) и ядра (src-tauri/src/world_preview.rs). Плитки
// сводятся в одну общую палитру — так один «вид» (текстуры с ПК или нейтральные цвета) красит весь мир, а геометрия
// каждой плитки строится тем же mesher'ом Музея и ставится на место: позиция × lod + сдвиг.
import { decodeVmus, crc32, VmusError, type Build } from './vmus';
import { buildMesh, FLOATS, type Mesh, type Tile } from './mesh';
import type { Look } from './api';

export const VMUW = { version: 1, maxBytes: 6_000_000, maxTiles: 128, maxSide: 1024, maxHeight: 384, lods: [1, 2, 4] } as const;
const BROKEN = 'Превью мира повреждено — обнови лаунчер.';

export interface WorldTile {
  ox: number;
  oy: number;
  oz: number;
  lod: number;
  build: Build;
}
export interface WorldPreview {
  ax: number;
  ay: number;
  az: number;
  spawn: [number, number, number];
  tiles: WorldTile[];
}

const bad = (m = BROKEN): never => {
  throw new VmusError(m);
};

export async function decodeVmuw(b: Uint8Array): Promise<WorldPreview> {
  if (b.length < 24 || b.length > VMUW.maxBytes) bad('Превью мира пустое или больше 6 МБ.');
  const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
  if (String.fromCharCode(b[0], b[1], b[2], b[3]) !== 'VMUW') bad();
  if (b[4] !== VMUW.version) bad('Новая версия превью мира — обнови лаунчер.');
  const end = b.length - 4;
  if (b[5] !== 0 || dv.getUint32(end, true) !== crc32(b, end)) bad();
  const [ax, ay, az, sx, sy, sz, n] = [6, 8, 10, 12, 14, 16, 18].map((o) => dv.getUint16(o, true));
  if (!ax || !ay || !az || ax > VMUW.maxSide || az > VMUW.maxSide || ay > VMUW.maxHeight) bad('Слишком большая область мира для превью.');
  if (sx >= ax || sy >= ay || sz >= az || n < 1 || n > VMUW.maxTiles) bad();
  const tiles: WorldTile[] = [];
  let o = 20;
  for (let i = 0; i < n; i++) {
    if (o + 11 > end) bad();
    const ox = dv.getUint16(o, true), oy = dv.getUint16(o + 2, true), oz = dv.getUint16(o + 4, true), lod = b[o + 6], len = dv.getUint32(o + 7, true);
    o += 11;
    if (!(VMUW.lods as readonly number[]).includes(lod) || len < 1 || o + len > end) bad();
    const build = await decodeVmus(b.subarray(o, o + len));
    o += len;
    if (ox + build.sx * lod > ax || oy + build.sy * lod > ay || oz + build.sz * lod > az) bad('Плитка превью выходит за область мира.');
    tiles.push({ ox, oy, oz, lod, build });
  }
  if (o !== end) bad();
  return { ax, ay, az, spawn: [sx, sy, sz], tiles };
}

/** Общая палитра всех плиток (0 — воздух) и плитки, перенумерованные в неё. */
export function unify(w: WorldPreview): { palette: string[]; tiles: WorldTile[] } {
  const palette = ['minecraft:air'];
  const ids = new Map<string, number>([['minecraft:air', 0]]);
  const tiles = w.tiles.map((t) => {
    const map = t.build.palette.map((s) => {
      let v = ids.get(s);
      if (v === undefined) {
        v = palette.length;
        palette.push(s);
        ids.set(s, v);
      }
      return v;
    });
    const indices = new Uint16Array(t.build.indices.length);
    for (let i = 0; i < indices.length; i++) indices[i] = map[t.build.indices[i]];
    return { ...t, build: { ...t.build, palette, indices } };
  });
  return { palette, tiles };
}

/** Самое большое поле одного LOD, которое сливаем в одну сетку (Uint16: 16M клеток ≈ 32 МБ). */
const MERGE_CELLS = 16_000_000;

/** Плитки одного LOD — одной сеткой: без лишних граней на стыках (вода и стены не «режутся» по швам плиток).
 *  Не сливаются плитки, чьё место не делится на lod, и слишком большие поля — те остаются отдельными. */
export function mergeTiles(tiles: WorldTile[]): WorldTile[] {
  const out: WorldTile[] = [];
  const byLod = new Map<number, WorldTile[]>();
  for (const t of tiles) {
    if (t.ox % t.lod || t.oy % t.lod || t.oz % t.lod) out.push(t);
    else byLod.set(t.lod, [...(byLod.get(t.lod) ?? []), t]);
  }
  for (const [lod, group] of byLod) {
    if (group.length === 1) {
      out.push(group[0]);
      continue;
    }
    const lo = [Math.min(...group.map((t) => t.ox)), Math.min(...group.map((t) => t.oy)), Math.min(...group.map((t) => t.oz))].map((v) => v / lod);
    const hi = [Math.max(...group.map((t) => t.ox / lod + t.build.sx)), Math.max(...group.map((t) => t.oy / lod + t.build.sy)), Math.max(...group.map((t) => t.oz / lod + t.build.sz))];
    const [sx, sy, sz] = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    if (sx * sy * sz > MERGE_CELLS) {
      out.push(...group);
      continue;
    }
    const indices = new Uint16Array(sx * sy * sz);
    for (const t of group) {
      const [bx, by, bz] = [t.ox / lod - lo[0], t.oy / lod - lo[1], t.oz / lod - lo[2]];
      const b = t.build;
      for (let y = 0; y < b.sy; y++)
        for (let z = 0; z < b.sz; z++) {
          const src = (y * b.sz + z) * b.sx;
          const dst = ((by + y) * sz + bz + z) * sx + bx;
          for (let x = 0; x < b.sx; x++) {
            const v = b.indices[src + x];
            if (v) indices[dst + x] = v;
          }
        }
    }
    out.push({ ox: lo[0] * lod, oy: lo[1] * lod, oz: lo[2] * lod, lod, build: { ...group[0].build, sx, sy, sz, indices, blocks: group.reduce((s, t) => s + t.build.blocks, 0) } });
  }
  return out;
}

/** Геометрия мира: плитки (слитые по LOD) — обычный меш Музея, перенесённый на своё место и растянутый на lod. */
export function worldMesh(w: WorldPreview, look: Look, atlas: Tile[]): Mesh {
  const tiles = mergeTiles(unify(w).tiles);
  const parts = tiles.map((t) => ({ t, m: buildMesh(t.build, look, atlas) }));
  const place = (key: 'solid' | 'glass') => {
    const out = new Float32Array(parts.reduce((s, p) => s + p.m[key].length, 0));
    let at = 0;
    for (const { t, m } of parts) {
      const src = m[key];
      out.set(src, at);
      for (let v = at; v < at + src.length; v += FLOATS) {
        out[v] = out[v] * t.lod + t.ox;
        out[v + 1] = out[v + 1] * t.lod + t.oy;
        out[v + 2] = out[v + 2] * t.lod + t.oz;
      }
      at += src.length;
    }
    return out;
  };
  return { solid: place('solid'), glass: place('glass'), size: [w.ax, w.ay, w.az], quads: parts.reduce((s, p) => s + p.m.quads, 0), saved: parts.reduce((s, p) => s + p.m.saved, 0) };
}
