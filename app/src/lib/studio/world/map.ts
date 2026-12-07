// Студия: world — карта сверху и геометрия: постройка, спавн, взгляд. Без DOM: всё проверяется в vitest.
// Источник рельефа — превью VMUW (тот же формат, что у Витрины Музея: lib/museum/world.ts) — из него же 3D-вид.
import { unify, type WorldPreview } from '$lib/museum/world';
import { colorLook } from '$lib/museum/demo';
import type { WorldConfig } from './types';

/** Вид сверху: цвет верхнего блока и его высота по клеткам; x0/z0 — мировые координаты клетки (0, 0). */
export interface TopMap {
  x0: number;
  z0: number;
  w: number;
  h: number;
  /** 0xRRGGBB; −1 — пусто */
  color: Int32Array;
  height: Int16Array;
}

/** base64 → байты без предела размера (VMUW бывает до 6 МБ; fromBase64 Музея — только для построек). */
export function b64(s: string): Uint8Array {
  const bin = atob(s);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

const AIRS = new Set(['minecraft:air', 'minecraft:cave_air', 'minecraft:void_air']);

/** VMUW → вид сверху. origin — мировые координаты начала области превью. */
export function topMap(w: WorldPreview, origin: [number, number, number]): TopMap {
  const { palette, tiles } = unify(w);
  const look = colorLook(palette);
  const solid = palette.map((s, i) => i !== 0 && !AIRS.has(s.replace(/\[.*$/, '')));
  const color = new Int32Array(w.ax * w.az).fill(-1);
  const height = new Int16Array(w.ax * w.az).fill(-32768);
  for (const t of tiles) {
    const { sx, sy, sz, indices } = t.build;
    const lod = t.lod;
    for (let y = 0; y < sy; y++) {
      const wy = t.oy + y * lod + lod - 1;
      for (let z = 0; z < sz; z++) {
        for (let x = 0; x < sx; x++) {
          const v = indices[(y * sz + z) * sx + x];
          if (!v || !solid[v]) continue;
          for (let dz = 0; dz < lod; dz++) {
            for (let dx = 0; dx < lod; dx++) {
              const cx = t.ox + x * lod + dx;
              const cz = t.oz + z * lod + dz;
              if (cx >= w.ax || cz >= w.az) continue;
              const i = cz * w.ax + cx;
              if (wy > height[i]) {
                height[i] = wy;
                color[i] = look.blocks[v].color;
              }
            }
          }
        }
      }
    }
  }
  for (let i = 0; i < height.length; i++) if (color[i] >= 0) height[i] += origin[1];
  return { x0: origin[0], z0: origin[2], w: w.ax, h: w.az, color, height };
}

/** Картинка вида сверху с отмывкой рельефа (свет с северо-запада). */
export function shade(m: TopMap): Uint8ClampedArray {
  const px = new Uint8ClampedArray(m.w * m.h * 4);
  for (let z = 0; z < m.h; z++) {
    for (let x = 0; x < m.w; x++) {
      const i = z * m.w + x;
      const c = m.color[i];
      if (c < 0) continue;
      const hl = x > 0 && m.color[i - 1] >= 0 ? m.height[i - 1] : m.height[i];
      const hu = z > 0 && m.color[i - m.w] >= 0 ? m.height[i - m.w] : m.height[i];
      const l = Math.max(0.55, Math.min(1.35, 1 + (m.height[i] - hl + m.height[i] - hu) * 0.09));
      px[i * 4] = ((c >> 16) & 255) * l;
      px[i * 4 + 1] = ((c >> 8) & 255) * l;
      px[i * 4 + 2] = (c & 255) * l;
      px[i * 4 + 3] = 255;
    }
  }
  return px;
}

/** Высота поверхности в клетке мира (или null — вне карты/пусто). */
export function surfaceAt(m: TopMap, x: number, z: number): number | null {
  const cx = Math.floor(x) - m.x0;
  const cz = Math.floor(z) - m.z0;
  if (cx < 0 || cz < 0 || cx >= m.w || cz >= m.h) return null;
  const i = cz * m.w + cx;
  return m.color[i] >= 0 ? m.height[i] : null;
}

// ---- Взгляд: как в Minecraft (yaw 0 — на юг, +Z; 90 — на запад, −X; 180 — на север; −90 — на восток)

export function yawFrom(dx: number, dz: number): number {
  const y = (Math.atan2(-dx, dz) * 180) / Math.PI;
  return Math.round(norm(y));
}

export function lookVector(yaw: number): [number, number] {
  const r = (yaw * Math.PI) / 180;
  return [-Math.sin(r), Math.cos(r)];
}

export function norm(yaw: number): number {
  const v = (((yaw + 180) % 360) + 360) % 360 - 180;
  return v === -180 ? 180 : v;
}

export function facing(yaw: number): string {
  const n = norm(yaw);
  const names: [number, string][] = [[0, 'юг'], [45, 'юго-запад'], [90, 'запад'], [135, 'северо-запад'], [180, 'север'], [-180, 'север'], [-135, 'северо-восток'], [-90, 'восток'], [-45, 'юго-восток']];
  let best = names[0];
  for (const c of names) if (Math.abs(c[0] - n) < Math.abs(best[0] - n)) best = c;
  return best[1];
}

// ---- Постройка в мире

/** Размер постройки на земле после поворота: 90/270 меняют местами ширину и длину. */
export function footprint(size: [number, number, number], rotation: number): [number, number] {
  return rotation === 90 || rotation === 270 ? [size[2], size[0]] : [size[0], size[2]];
}

/** Спавн внутри постройки? (для подсказки «на постройке») */
export function insideFootprint(cfg: Pick<WorldConfig, 'place' | 'rotation' | 'source'>, x: number, z: number): boolean {
  const [w, l] = footprint(cfg.source.size, cfg.rotation);
  return x >= cfg.place[0] && x < cfg.place[0] + w && z >= cfg.place[2] && z < cfg.place[2] + l;
}

/** Сдвиг постройки на (dx, dz) — спавн внутри неё едет вместе (автор двигает «постройку со входом»). */
export function moveStructure(cfg: WorldConfig, x: number, z: number): WorldConfig {
  const dx = Math.round(x) - cfg.place[0];
  const dz = Math.round(z) - cfg.place[2];
  const carry = insideFootprint(cfg, cfg.spawn[0], cfg.spawn[2]);
  return {
    ...cfg,
    place: [cfg.place[0] + dx, cfg.place[1], cfg.place[2] + dz],
    spawn: carry ? [cfg.spawn[0] + dx, cfg.spawn[1], cfg.spawn[2] + dz] : cfg.spawn,
  };
}

/** Новая высота постройки — спавн внутри неё поднимается и опускается вместе с ней, иначе окажется в земле или в воздухе. */
export function liftStructure(cfg: WorldConfig, y: number): WorldConfig {
  const dy = Math.round(y) - cfg.place[1];
  const carry = insideFootprint(cfg, cfg.spawn[0], cfg.spawn[2]);
  return {
    ...cfg,
    place: [cfg.place[0], cfg.place[1] + dy, cfg.place[2]],
    spawn: carry ? [cfg.spawn[0], cfg.spawn[1] + dy, cfg.spawn[2]] : cfg.spawn,
  };
}

/** Поворот на месте: центр постройки остаётся, спавн внутри поворачивается вместе с ней (по часовой). */
export function rotateStructure(cfg: WorldConfig, rotation: 0 | 90 | 180 | 270): WorldConfig {
  const [w0, l0] = footprint(cfg.source.size, cfg.rotation);
  const [w1, l1] = footprint(cfg.source.size, rotation);
  const cx = cfg.place[0] + w0 / 2;
  const cz = cfg.place[2] + l0 / 2;
  const place: [number, number, number] = [Math.round(cx - w1 / 2), cfg.place[1], Math.round(cz - l1 / 2)];
  let spawn = cfg.spawn;
  let yaw = cfg.yaw;
  const turns = ((rotation - cfg.rotation) / 90 + 4) % 4;
  if (insideFootprint(cfg, cfg.spawn[0], cfg.spawn[2]) && turns) {
    // по часовой (вид сверху, север вверху): (dx, dz) → (−dz, dx)
    let dx = cfg.spawn[0] + 0.5 - cx;
    let dz = cfg.spawn[2] + 0.5 - cz;
    for (let i = 0; i < turns; i++) [dx, dz] = [-dz, dx];
    spawn = [Math.floor(cx + dx), cfg.spawn[1], Math.floor(cz + dz)];
    yaw = norm(yaw + 90 * turns);
  }
  return { ...cfg, rotation, place, spawn, yaw };
}

/** Проверки до сохранения — понятным текстом; пустой список — можно сохранять. */
export function problems(cfg: WorldConfig, opts: { supportsStructure: boolean; supportsSurface: boolean; mc: string }): string[] {
  const out: string[] = [];
  if (!cfg.source.kind) out.push('Выбери карту: свой мир, постройку из Музея или файл.');
  if (cfg.mode === 'structure' && !opts.supportsStructure) out.push(`Постройка в новом мире работает с Minecraft 1.19 (у сборки ${opts.mc}). Возьми «Мир-шаблон».`);
  if (cfg.mode === 'structure' && cfg.surface && !opts.supportsSurface) out.push(`«На поверхности» работает с 1.19.4 — задай высоту числом.`);
  for (const p of [cfg.place, cfg.spawn]) {
    if (Math.abs(p[0]) > 29_999_000 || Math.abs(p[2]) > 29_999_000 || p[1] < -64 || p[1] > 319) {
      out.push('Координаты вне мира: высота — от −64 до 319.');
      break;
    }
  }
  if (cfg.mode === 'structure' && cfg.place[1] + cfg.source.size[1] > 320 && !cfg.surface) out.push(`Верх постройки выше потолка мира (320): опусти её на ${cfg.place[1] + cfg.source.size[1] - 320}.`);
  for (const k of cfg.kit) if (!/^([a-z0-9_.-]+:)?[a-z0-9_./-]+$/.test(k.id.trim()) || k.count < 1 || k.count > 6400) out.push(`Предмет «${k.id}» задан неверно.`);
  return out;
}

/** Размер в человеческом виде */
export function mb(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} КБ`;
  return `${(bytes / 1024 / 1024).toFixed(bytes < 10 * 1024 * 1024 ? 1 : 0).replace('.', ',')} МБ`;
}
