// Миниатюры витрины Мастерской на canvas: поза манекена со скином (эмоции и танцы) и вещи из кубиков (шляпы,
// причёски, тело, питомцы). Раньше каждая карточка держала свой CSS 3D-манекен (~70 граней с preserve-3d и
// бесконечными анимациями) — на вкладке «Эмоции» это 120 манекенов и ~9000 3D-граней, отсюда лаги. Теперь
// миниатюра — картинка, нарисованная один раз (в простое, с кешем); живой манекен — только у карточки под курсором.
//
// Геометрия повторяет Mannequin.svelte: те же суставы, развёртка скина, порядок трансформов и оси CSS
// (x вправо, y вниз, z к зрителю). Проекция ортогональная (у манекена перспектива 1400 px — почти та же).
// Чистая математика (матрицы, поза кости) — без DOM, её проверяет thumbs.test.ts.

import './dances.css';
import { PARTS, faces, type Cuboid, type FaceName } from '../character/skin';
import { familyOf } from './dances';
import { poseTime, sample, type Clip, type Pose } from './clip';
import type { Box } from './accessories';

/* ---------- матрицы 4×4 по столбцам (как DOMMatrix / matrix3d) ---------- */
export type M4 = number[];
export const I4 = (): M4 => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
export function mul(a: M4, b: M4): M4 {
  const o = new Array<number>(16);
  for (let c = 0; c < 4; c++)
    for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
  return o;
}
export const chain = (...ms: M4[]): M4 => ms.reduce((a, b) => mul(a, b), I4());
export const T = (x: number, y: number, z = 0): M4 => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
export const S = (x: number, y: number, z: number): M4 => [x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1];
const rad = (d: number) => (d * Math.PI) / 180;
/** rotateX/Y/Z ровно по спецификации CSS: rotateX(+) уводит верх от зрителя, низ — к зрителю */
export function RX(d: number): M4 { const c = Math.cos(rad(d)), s = Math.sin(rad(d)); return [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]; }
export function RY(d: number): M4 { const c = Math.cos(rad(d)), s = Math.sin(rad(d)); return [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]; }
export function RZ(d: number): M4 { const c = Math.cos(rad(d)), s = Math.sin(rad(d)); return [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; }
export function ap(m: M4, p: [number, number, number]): [number, number, number] {
  const [x, y, z] = p;
  return [m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]];
}
/** Трансформ вокруг точки (transform-origin) */
const about = (o: [number, number, number], m: M4) => chain(T(o[0], o[1], o[2]), m, T(-o[0], -o[1], -o[2]));

/** Кость клипа → матрица; то же, что cssOf в clip.ts: rotateZ(z) rotateY(−y) rotateX(−x), позиция (x, −y, z). */
export function boneM(b: { r: [number, number, number]; p: [number, number, number] } | undefined): M4 {
  if (!b) return I4();
  const [rx, ry, rz] = b.r, [x, y, z] = b.p;
  return chain(T(x, -y, z), RZ(rz), RY(-ry), RX(-rx));
}

/* ---------- скелет манекена ---------- */
export type Joint = 'root' | 'waist' | 'body' | 'head' | 'armR' | 'armL' | 'legR' | 'legL' | 'hips';
/** Матрицы суставов в пикселях скина; transform-origin и вложенность — как в Mannequin.svelte */
export type Rig = Partial<Record<Joint, M4>>;

/** Поза клипа в момент t → матрицы суставов (гибкий риг сводится к 6 частям: для миниатюры хватает). */
export function rigOfClip(pose: Pose): Rig {
  return {
    root: boneM(pose.root),
    waist: boneM(pose.waist),
    hips: RY(-(pose.waist?.r[1] ?? 0)),
    body: boneM(pose.body),
    head: boneM(pose.head),
    armR: boneM(pose.rightArm),
    armL: boneM(pose.leftArm),
    legR: boneM(pose.rightLeg),
    legL: boneM(pose.leftLeg),
  };
}

const FACE_T: Record<FaceName, (c: Cuboid) => M4> = {
  front: (c) => T(0, 0, c.d / 2),
  back: (c) => mul(RY(180), T(0, 0, c.d / 2)),
  right: (c) => mul(RY(-90), T(0, 0, c.w / 2)),
  left: (c) => mul(RY(90), T(0, 0, c.w / 2)),
  top: (c) => mul(RX(90), T(0, 0, c.h / 2)),
  bottom: (c) => mul(RX(-90), T(0, 0, c.h / 2)),
};

/** Одна грань для отрисовки: три угла на экране (0,0), (fw,0), (0,fh), область текстуры и глубина. */
export interface Quad {
  o: [number, number, number];
  u: [number, number, number];
  v: [number, number, number];
  tu: number;
  tv: number;
  fw: number;
  fh: number;
  z: number;
}

function cubeQuads(out: Quad[], m: M4, c: Cuboid, ox: number, oy: number, over: boolean, k: string) {
  const sc: [number, number, number] = k === 'head' ? [1.125, 1.125, 1.125] : [1.125, 1.07, 1.25];
  // кубоид: сдвиг от сустава, слой поверх раздут вокруг центра коробки, грани — от центра
  const box = mul(m, T(ox, oy));
  const center: [number, number, number] = [c.w / 2, c.h / 2, 0];
  const cm = over ? mul(box, about(center, S(sc[0], sc[1], sc[2]))) : box;
  for (const f of faces(c)) {
    const fm = chain(cm, T(center[0], center[1]), FACE_T[f.name](c));
    // видна ли грань: её нормаль (+z грани) смотрит к зрителю
    const nz = fm[10];
    if (nz <= 1e-3) continue;
    const o = ap(fm, [-f.fw / 2, -f.fh / 2, 0]);
    const u = ap(fm, [f.fw / 2, -f.fh / 2, 0]);
    const v = ap(fm, [-f.fw / 2, f.fh / 2, 0]);
    const z = ap(fm, [0, 0, 0])[2] + (over ? 0.01 : 0);
    out.push({ o, u, v, tu: f.tu, tv: f.tv, fw: f.fw, fh: f.fh, z });
  }
}

/**
 * Все видимые грани манекена в позе (пиксели скина, начало — верх фигуры по центру).
 * yaw — поворот фигуры (rotateY у .mq-fig вокруг её центра); breathOrigin — 62,5 % высоты у клипа, иначе центр.
 */
export function mannequinQuads(rig: Rig, slim: boolean, yaw: number, breathOrigin = 16): Quad[] {
  const armW = slim ? 3 : 4;
  const out: Quad[] = [];
  const fig = about([0, 16, 0], RY(yaw));
  const breath = mul(fig, about([0, breathOrigin, 0], rig.root ?? I4()));
  const part = (k: keyof typeof PARTS) => {
    const p = PARTS[k];
    if (!slim || (k !== 'armR' && k !== 'armL')) return p;
    return { base: { ...p.base, w: 3 }, over: { ...p.over, w: 3 } };
  };
  const both = (m: M4, k: keyof typeof PARTS, ox: number, oy: number) => {
    const p = part(k);
    cubeQuads(out, m, p.base, ox, oy, false, k);
    cubeQuads(out, m, p.over, ox, oy, true, k);
  };
  // туловище: сустав шеи (0, 8), waist — наклон от таза (origin y 12 от шеи), body — только туловище
  const upper = chain(breath, T(0, 8), about([0, 12, 0], rig.waist ?? I4()));
  both(mul(upper, rig.body ?? I4()), 'body', -4, 0);
  both(chain(upper, T(0, 0), rig.head ?? I4()), 'head', -4, -8);
  both(chain(upper, T(-5, 2), rig.armR ?? I4()), 'armR', -armW / 2 - (armW / 2 - 1), -2);
  both(chain(upper, T(5, 2), rig.armL ?? I4()), 'armL', -armW / 2 + (armW / 2 - 1), -2);
  const hips = chain(breath, T(0, 20), rig.hips ?? I4());
  both(chain(hips, T(-2, 0), rig.legR ?? I4()), 'legR', -2, 0);
  both(chain(hips, T(2, 0), rig.legL ?? I4()), 'legL', -2, 0);
  return out;
}

/* ---------- кубики вещей (Voxels.svelte) ---------- */
const LIGHT: Record<FaceName, number> = { top: 0.18, front: 0, back: -0.22, left: -0.12, right: -0.12, bottom: -0.35 };

/** Цвет #rgb / #rrggbb светлее (k > 0) или темнее (k < 0); прочие — как есть. */
export function tone(color: string, k: number): string {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(color.trim());
  if (!m) return color;
  let h = m[1];
  if (h.length === 3) h = [...h].map((x) => x + x).join('');
  const n = parseInt(h, 16);
  const ch = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => Math.round(k >= 0 ? v + (255 - v) * k : v * (1 + k)));
  return `rgb(${ch[0]},${ch[1]},${ch[2]})`;
}

export interface Poly {
  pts: [number, number][];
  z: number;
  col: string;
  glow: boolean;
}

/** Видимые грани кубиков в ракурсе миниатюры (.iso в ItemThumb: rotateX(−22°) rotateY(38°)); перед вещей — −z. */
export function boxPolys(boxes: Box[], pitch = -22, yaw = 38): Poly[] {
  const view = mul(RX(pitch), RY(yaw));
  const out: Poly[] = [];
  for (const b of boxes) {
    const c: Cuboid = { u: 0, v: 0, w: b.w, h: b.h, d: b.d };
    const m = mul(view, T(b.x - b.w / 2, b.y - b.h / 2, -b.z));
    for (const f of faces(c)) {
      const fm = chain(m, T(c.w / 2, c.h / 2), FACE_T[f.name](c));
      if (fm[10] <= 1e-3) continue;
      const pts = ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([sx, sy]) => {
        const p = ap(fm, [(sx * f.fw) / 2, (sy * f.fh) / 2, 0]);
        return [p[0], p[1]] as [number, number];
      });
      out.push({ pts, z: ap(fm, [0, 0, 0])[2], col: tone(b.c, LIGHT[f.name] + (b.glow ? 0.15 : 0)), glow: !!b.glow });
    }
  }
  return out.sort((a, b) => a.z - b.z);
}

/** Размер, в котором рисуется миниатюра: до 80 px — одна картинка 80 (уменьшается в img), крупнее — как есть. */
export const thumbPx = (size: number): number => (size <= 80 ? 80 : Math.ceil(size / 4) * 4);

/* ---------- отрисовка: очередь в простое, кеш картинок ---------- */
const cache = new Map<string, string>();
const pending = new Map<string, Promise<string>>();
/** Готовая картинка из кеша очереди (или null). */
export const cached = (key: string): string | null => cache.get(key) ?? null;
const queue: (() => void)[] = [];
let pumping = false;

function pump() {
  if (pumping) return;
  pumping = true;
  // не больше ~6 мс за раз (одна тяжёлая задача — всё равно целиком), чтобы прокрутка и наведение не ждали
  const run = (deadline?: IdleDeadline) => {
    const until = performance.now() + Math.min(6, deadline && !deadline.didTimeout ? deadline.timeRemaining() : 6);
    let first = true;
    while (queue.length && (first || performance.now() < until)) {
      first = false;
      queue.shift()!();
    }
    if (queue.length) schedule(run);
    else pumping = false;
  };
  schedule(run);
}
function schedule(fn: (d?: IdleDeadline) => void) {
  if ('requestIdleCallback' in window) requestIdleCallback(fn, { timeout: 120 });
  else setTimeout(fn, 16);
}
/** Задание рисуется синхронно внутри слота простоя — так бюджет времени в pump() считает настоящую работу. */
export function enqueue(key: string, job: () => string): Promise<string> {
  const done = cache.get(key);
  if (done) return Promise.resolve(done);
  const hit = pending.get(key);
  if (hit) return hit;
  const p = new Promise<string>((resolve, reject) => {
    queue.push(() => {
      pending.delete(key);
      try {
        const t0 = performance.now();
        const url = job();
        const ms = performance.now() - t0;
        if (import.meta.env.DEV && ms > 40) console.warn(`[thumbs] медленная миниатюра ${key}: ${Math.round(ms)} мс`);
        cache.set(key, url);
        // кеш ограничен: при смене скина старые позы вытесняются
        if (cache.size > 900) cache.delete(cache.keys().next().value!);
        resolve(url);
      } catch (e) {
        reject(e);
      }
    });
    pump();
  });
  pending.set(key, p);
  p.catch(() => pending.delete(key));
  return p;
}

const images = new Map<string, Promise<HTMLImageElement>>();
function loadImage(src: string): Promise<HTMLImageElement> {
  let p = images.get(src);
  if (!p) {
    p = new Promise((resolve, reject) => {
      const img = new Image();
      img.decoding = 'async';
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error('скин не загрузился: ' + src.slice(0, 60)));
      img.src = src;
    });
    images.set(src, p);
    if (images.size > 64) images.delete(images.keys().next().value!);
  }
  return p;
}

// 2–3×: чётко на любом экране, на обычном — ещё и сглажено сжатием (07.12)
const dpr = () => Math.min(3, Math.max(2, (typeof window !== 'undefined' && window.devicePixelRatio) || 1));

/* Поза CSS-хореографии (движения без клипа мода): один скрытый «щуп» с теми же классами, что у манекена,
   анимации на паузе в нужном кадре — матрицы читаются из вычисленного стиля. Одна поза — одна перерисовка стиля. */
let probe: { root: HTMLElement; fig: HTMLElement; els: Record<'root' | 'waist' | 'body' | 'head' | 'armR' | 'armL' | 'legR' | 'legL', HTMLElement> } | null = null;
function makeProbe() {
  const el = (cls: string, parent: HTMLElement) => {
    const s = document.createElement('span');
    s.className = cls;
    s.style.cssText = 'display:block;position:absolute;left:0;top:0;width:0;height:0';
    parent.appendChild(s);
    return s;
  };
  const root = document.createElement('div');
  root.className = 'mq';
  root.setAttribute('aria-hidden', 'true');
  root.style.cssText = '--px:1px;position:fixed;left:-9999px;top:0;width:16px;height:32px;visibility:hidden;pointer-events:none;contain:strict';
  document.body.appendChild(root);
  const fig = el('mq-fig', root);
  const breath = el('mq-breath', fig);
  const joint = el('mq-joint', breath);
  const body = el('mq-anim mq-body', joint);
  const torso = el('mq-torso', body);
  const head = el('mq-anim mq-head', el('mq-joint', body));
  const armR = el('mq-anim mq-armR', el('mq-joint', body));
  const armL = el('mq-anim mq-armL', el('mq-joint', body));
  const hips = el('mq-hips', breath);
  const legR = el('mq-anim mq-legR', el('mq-joint', hips));
  const legL = el('mq-anim mq-legL', el('mq-joint', hips));
  return { root, fig, els: { root: breath, waist: body, body: torso, head, armR, armL, legR, legL } };
}
const cssRigs = new Map<string, Rig>();
function rigOfCss(fam: string, seek: number): Rig {
  const key = `${fam}|${seek.toFixed(3)}`;
  const hit = cssRigs.get(key);
  if (hit) return hit;
  probe ??= makeProbe();
  probe.fig.className = `mq-fig d-${fam}`;
  for (const a of probe.root.getAnimations({ subtree: true })) {
    a.pause();
    const d = Number(a.effect?.getTiming().duration) || 0;
    a.currentTime = seek * d;
  }
  const rig: Rig = {};
  for (const [k, node] of Object.entries(probe.els)) {
    const t = getComputedStyle(node).transform;
    if (t && t !== 'none') rig[k as Joint] = [...new DOMMatrix(t).toFloat64Array()];
  }
  cssRigs.set(key, rig);
  return rig;
}

export interface PoseThumbArgs {
  skin: string;
  slim?: boolean;
  size: number;
  yaw?: number;
  /** id и подраздел движения — для CSS-хореографии, если клипа нет */
  id: string;
  sub?: string;
  clip?: Clip | null;
  /** кадр 0..1 для CSS-хореографии */
  seek?: number;
}

const poseKey = (a: PoseThumbArgs) => `pose|${a.skin}|${a.slim ? 1 : 0}|${a.size}|${a.yaw ?? -20}|${a.clip ? 'c' : 'f'}|${a.id}|${a.sub ?? ''}|${a.seek ?? 0.3}`;

/** Готовая миниатюра позы из кеша (или null). */
export function cachedPoseThumb(a: PoseThumbArgs): string | null {
  return cache.get(poseKey(a)) ?? null;
}

/** Миниатюра позы: фигура в рамке size×size, как манекен в ItemThumb (px = size/36, ноги у нижнего края). */
export function poseThumb(a: PoseThumbArgs): Promise<string> {
  const key = poseKey(a);
  const hit = cache.get(key);
  if (hit) return Promise.resolve(hit);
  // скин грузится заранее (асинхронно), сама отрисовка — синхронно в слоте очереди
  return loadImage(a.skin).then((img) => enqueue(key, () => drawPose(a, img)));
}

function drawPose(a: PoseThumbArgs, img: HTMLImageElement): string {
  {
    const clip = a.clip ?? null;
    const rig = clip ? rigOfClip(sample(clip, poseTime(clip))) : rigOfCss(familyOf(a.id, a.sub ?? ''), a.seek ?? 0.3);
    const quads = mannequinQuads(rig, !!a.slim, a.yaw ?? -20, clip ? 20 : 16).sort((p, q) => p.z - q.z);
    const r = dpr(), size = a.size;
    // развёртка 64×64 (как background-size у манекена); HD-скин 128×128 — те же клетки, вдвое крупнее
    const k = (img.naturalWidth || 64) / 64;
    const cv = document.createElement('canvas');
    cv.width = cv.height = Math.round(size * r);
    const x = cv.getContext('2d', { willReadFrequently: true })!;
    x.imageSmoothingEnabled = false;
    const px = size / 36;
    // ноги манекена (y 32) — у нижнего края с отступом 4 px, как .mv в ItemThumb
    const ox = size / 2, oy = size - 4 - 32 * px;
    for (const q of quads) {
      // аффинная карта: тексель (s, t) грани → экран; грань чуть шире, чтобы не было щелей между гранями
      const g = 1.012;
      const ux = ((q.u[0] - q.o[0]) / q.fw) * px, uy = ((q.u[1] - q.o[1]) / q.fw) * px;
      const vx = ((q.v[0] - q.o[0]) / q.fh) * px, vy = ((q.v[1] - q.o[1]) / q.fh) * px;
      const e = ox + q.o[0] * px - ((g - 1) / 2) * (ux * q.fw + vx * q.fh);
      const f = oy + q.o[1] * px - ((g - 1) / 2) * (uy * q.fw + vy * q.fh);
      x.setTransform(r * ux * g, r * uy * g, r * vx * g, r * vy * g, r * e, r * f);
      x.drawImage(img, q.tu * k, q.tv * k, q.fw * k, q.fh * k, 0, 0, q.fw, q.fh);
    }
    return cv.toDataURL('image/png');
  }
}

/** Любой CSS-цвет (имя, rgb, hsl) → #rrggbb через canvas, чтобы tone() мог его осветлить или затемнить. */
let scratch: CanvasRenderingContext2D | null = null;
function norm(color: string): string {
  scratch ??= document.createElement('canvas').getContext('2d');
  if (!scratch) return color;
  scratch.fillStyle = '#000';
  scratch.fillStyle = color;
  return String(scratch.fillStyle);
}

/** Миниатюра вещи из кубиков: та же раскладка, что раньше давал .iso (left 50 %, top = size·dy). */
export function boxThumb(key: string, boxes: Box[], px: number, dy: number, size: number): Promise<string> {
  const ck = `box|${key}|${size}`;
  const hit = cache.get(ck);
  if (hit) return Promise.resolve(hit);
  return enqueue(ck, () => {
    const polys = boxPolys(boxes.map((b) => ({ ...b, c: norm(b.c) })));
    const r = dpr();
    const cv = document.createElement('canvas');
    cv.width = cv.height = Math.round(size * r);
    const x = cv.getContext('2d', { willReadFrequently: true })!;
    x.setTransform(r, 0, 0, r, 0, 0);
    const ox = size / 2, oy = size * dy;
    x.lineJoin = 'round';
    for (const p of polys) {
      x.beginPath();
      p.pts.forEach(([a, b], i) => (i ? x.lineTo(ox + a * px, oy + b * px) : x.moveTo(ox + a * px, oy + b * px)));
      x.closePath();
      x.fillStyle = p.col;
      x.shadowBlur = p.glow ? 6 * r : 0;
      x.shadowColor = p.glow ? p.col : 'transparent';
      x.fill();
      // тонкая обводка тем же цветом закрывает щели между соседними гранями
      x.shadowBlur = 0;
      x.strokeStyle = p.col;
      x.lineWidth = 0.6;
      x.stroke();
    }
    return cv.toDataURL('image/png');
  });
}

export function cachedBoxThumb(key: string, size: number): string | null {
  return cache.get(`box|${key}|${size}`) ?? null;
}
