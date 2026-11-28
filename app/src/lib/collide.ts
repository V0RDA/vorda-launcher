// Проверка пересечений рук с головой и корпусом (N10): «рука не проходит сквозь голову» во всех позах персонажа —
// на главной (CSS-эмоции Character.svelte), в Мастерской (семейства dances.css, клипы мода на манекене и гибком риге)
// и в игре (те же клипы мода). Чистые функции, тест — collide.test.ts.
//
// Геометрия: ориентированные коробки (OBB) и теорема о разделяющей оси; «глубина» — наименьшее перекрытие по 15 осям.
// CSS: трансформы разбираются и интерполируются как в браузере (одинаковые списки функций — по аргументам,
// разные — через разложение матриц и сферическую интерполяцию поворота).

export type V3 = [number, number, number];
/** Матрица 3×4 по строкам: R (3×3) и перенос в столбце 3. */
export type M = number[];

export const I = (): M => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0];
export function mul(a: M, b: M): M {
  const r = new Array(12).fill(0);
  for (let i = 0; i < 3; i++) {
    for (let j = 0; j < 3; j++) r[i * 4 + j] = a[i * 4] * b[j] + a[i * 4 + 1] * b[4 + j] + a[i * 4 + 2] * b[8 + j];
    r[i * 4 + 3] = a[i * 4] * b[3] + a[i * 4 + 1] * b[7] + a[i * 4 + 2] * b[11] + a[i * 4 + 3];
  }
  return r;
}
export const T = (x: number, y: number, z: number): M => [1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, z];
export const Rx = (a: number): M => { const c = Math.cos(a), s = Math.sin(a); return [1, 0, 0, 0, 0, c, -s, 0, 0, s, c, 0]; };
export const Ry = (a: number): M => { const c = Math.cos(a), s = Math.sin(a); return [c, 0, s, 0, 0, 1, 0, 0, -s, 0, c, 0]; };
export const Rz = (a: number): M => { const c = Math.cos(a), s = Math.sin(a); return [c, -s, 0, 0, s, c, 0, 0, 0, 0, 1, 0]; };
const D = Math.PI / 180;
/** Поворот ModelPart мода: Rz · Ry · Rx (градусы). */
export const modelRot = (x: number, y: number, z: number): M => mul(mul(Rz(z * D), Ry(y * D)), Rx(x * D));

// ------------------------------------------------------------------ коробки и SAT
export interface Box { m: M; min: V3; max: V3 }
function axesAndCorners(b: Box) {
  const c: V3 = [(b.min[0] + b.max[0]) / 2, (b.min[1] + b.max[1]) / 2, (b.min[2] + b.max[2]) / 2];
  const h: V3 = [(b.max[0] - b.min[0]) / 2, (b.max[1] - b.min[1]) / 2, (b.max[2] - b.min[2]) / 2];
  const m = b.m;
  const center: V3 = [m[0] * c[0] + m[1] * c[1] + m[2] * c[2] + m[3], m[4] * c[0] + m[5] * c[1] + m[6] * c[2] + m[7], m[8] * c[0] + m[9] * c[1] + m[10] * c[2] + m[11]];
  const ax: V3[] = [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]];
  return { center, ax, h };
}
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
/** Глубина взаимного проникновения двух коробок (0 — не пересекаются или только касаются). */
export function depth(a: Box, b: Box): number {
  const A = axesAndCorners(a), B = axesAndCorners(b);
  const d: V3 = [B.center[0] - A.center[0], B.center[1] - A.center[1], B.center[2] - A.center[2]];
  const axes: V3[] = [...A.ax, ...B.ax];
  for (const p of A.ax) for (const q of B.ax) { const c = cross(p, q); const l = Math.hypot(c[0], c[1], c[2]); if (l > 1e-6) axes.push([c[0] / l, c[1] / l, c[2] / l]); }
  let min = Infinity;
  for (const L of axes) {
    const ra = A.h[0] * Math.abs(dot(A.ax[0], L)) + A.h[1] * Math.abs(dot(A.ax[1], L)) + A.h[2] * Math.abs(dot(A.ax[2], L));
    const rb = B.h[0] * Math.abs(dot(B.ax[0], L)) + B.h[1] * Math.abs(dot(B.ax[1], L)) + B.h[2] * Math.abs(dot(B.ax[2], L));
    const o = ra + rb - Math.abs(dot(d, L));
    if (o <= 0) return 0;
    min = Math.min(min, o);
  }
  return min;
}

// ------------------------------------------------------------------ CSS-трансформы
export interface Fn { f: string; a: number[] }
const UNIT_PX = (s: string, px: number) => {
  s = s.trim();
  const m = /calc\(\s*var\(--px\)\s*\*\s*(-?[\d.]+)\s*\)/.exec(s);
  if (m) return +m[1];                                   // в пикселях модели
  if (s.endsWith('deg')) return parseFloat(s);
  if (s.endsWith('turn')) return parseFloat(s) * 360;
  if (s.endsWith('rad')) return parseFloat(s) / D;
  if (s.endsWith('px')) return parseFloat(s) / px;
  return parseFloat(s) || 0;
};
/** Разбор `rotateX(10deg) translateY(calc(var(--px) * -1))` → функции; переносы в пикселях модели. */
export function parse(css: string, px = 1): Fn[] {
  if (!css || css.trim() === 'none') return [];
  const out: Fn[] = [];
  const re = /([a-zA-Z0-9]+)\(((?:[^()]|\([^()]*(?:\([^()]*\))*[^()]*\))*)\)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(css))) {
    const args = splitArgs(m[2]).map((s) => UNIT_PX(s, px));
    out.push({ f: m[1], a: args });
  }
  return out;
}
function splitArgs(s: string): string[] {
  const r: string[] = []; let depthP = 0, cur = '';
  for (const ch of s) { if (ch === '(') depthP++; if (ch === ')') depthP--; if (ch === ',' && depthP === 0) { r.push(cur); cur = ''; } else cur += ch; }
  if (cur.trim()) r.push(cur);
  return r;
}
/** Матрица функции в осях CSS (x вправо, y вниз, z к зрителю). */
export function fnMatrix(f: Fn): M {
  const a = f.a;
  switch (f.f) {
    case 'rotateX': return Rx(a[0] * D);
    case 'rotateY': return Ry(a[0] * D);
    case 'rotateZ': case 'rotate': return Rz(a[0] * D);
    case 'translateX': return T(a[0], 0, 0);
    case 'translateY': return T(0, a[0], 0);
    case 'translateZ': return T(0, 0, a[0]);
    case 'translate': return T(a[0], a[1] ?? 0, 0);
    case 'translate3d': return T(a[0], a[1], a[2]);
    case 'scale3d': return [a[0], 0, 0, 0, 0, a[1], 0, 0, 0, 0, a[2], 0];
    case 'scale': return [a[0], 0, 0, 0, 0, a[1] ?? a[0], 0, 0, 0, 0, 1, 0];
    default: return I();
  }
}
export const listMatrix = (l: Fn[]): M => l.reduce((m, f) => mul(m, fnMatrix(f)), I());
const identityOf = (f: Fn): Fn => ({ f: f.f, a: f.f.startsWith('scale') ? f.a.map(() => 1) : f.a.map(() => 0) });

/** Интерполяция двух списков по правилам CSS Transforms 2: одинаковые функции — по аргументам, иначе — матрицы. */
export function interp(a: Fn[], b: Fn[], u: number): M {
  const n = Math.max(a.length, b.length);
  const A = a.length ? a : b.map(identityOf), B = b.length ? b : a.map(identityOf);
  const same = A.length === B.length && A.every((f, i) => f.f === B[i].f);
  if (same || (n === 0)) {
    return A.reduce((m, f, i) => mul(m, fnMatrix({ f: f.f, a: f.a.map((v, k) => v + ((B[i].a[k] ?? v) - v) * u) })), I());
  }
  return slerpM(listMatrix(A), listMatrix(B), u);
}
/** Разложение «перенос + поворот» и сферическая интерполяция (масштаба в позах нет). */
function slerpM(a: M, b: M, u: number): M {
  const qa = quat(a), qb = quat(b);
  let d = qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3];
  if (d < 0) { qb.forEach((v, i) => (qb[i] = -v)); d = -d; }
  let q: number[];
  if (d > .9995) q = qa.map((v, i) => v + (qb[i] - v) * u);
  else { const th = Math.acos(d), s = Math.sin(th); q = qa.map((v, i) => (Math.sin((1 - u) * th) * v + Math.sin(u * th) * qb[i]) / s); }
  const l = Math.hypot(...q); q = q.map((v) => v / l);
  const [x, y, z, w] = q;
  return [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w), a[3] + (b[3] - a[3]) * u,
    2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w), a[7] + (b[7] - a[7]) * u,
    2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y), a[11] + (b[11] - a[11]) * u];
}
function quat(m: M): number[] {
  const t = m[0] + m[5] + m[10];
  if (t > 0) { const s = Math.sqrt(t + 1) * 2; return [(m[9] - m[6]) / s, (m[2] - m[8]) / s, (m[4] - m[1]) / s, s / 4]; }
  if (m[0] > m[5] && m[0] > m[10]) { const s = Math.sqrt(1 + m[0] - m[5] - m[10]) * 2; return [s / 4, (m[1] + m[4]) / s, (m[2] + m[8]) / s, (m[9] - m[6]) / s]; }
  if (m[5] > m[10]) { const s = Math.sqrt(1 + m[5] - m[0] - m[10]) * 2; return [(m[1] + m[4]) / s, s / 4, (m[6] + m[9]) / s, (m[2] - m[8]) / s]; }
  const s = Math.sqrt(1 + m[10] - m[0] - m[5]) * 2; return [(m[2] + m[8]) / s, (m[6] + m[9]) / s, s / 4, (m[4] - m[1]) / s];
}

/** Ключевые кадры @keyframes: [{at 0..1, list}] (стили через запятую разворачиваются). */
export type Keyframes = { at: number; list: Fn[] }[];
export function keyframes(css: string, px = 1): Map<string, Keyframes> {
  const out = new Map<string, Keyframes>();
  const re = /@keyframes\s+([\w-]+)\s*\{/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(css))) {
    let i = re.lastIndex, d = 1; const start = i;
    while (i < css.length && d > 0) { if (css[i] === '{') d++; if (css[i] === '}') d--; i++; }
    const body = css.slice(start, i - 1);
    const frames: Keyframes = [];
    const fr = /([^{}]+)\{([^{}]*)\}/g; let f: RegExpExecArray | null;
    while ((f = fr.exec(body))) {
      const tm = /(?:^|;)\s*transform\s*:\s*([^;]+)/.exec(f[2]);
      if (!tm) continue;
      for (const sel of f[1].split(',')) {
        const s = sel.trim(); const at = s === 'from' ? 0 : s === 'to' ? 1 : parseFloat(s) / 100;
        if (!isNaN(at)) frames.push({ at, list: parse(tm[1], px) });
      }
    }
    frames.sort((a, b) => a.at - b.at);
    if (frames.length) out.set(m[1], frames);
  }
  return out;
}
/** Трансформ анимации в доле цикла u (0..1). Нет ключа 0 % / 100 % — значение «без анимации» (base). */
export function at(k: Keyframes, u: number, base: Fn[] = []): M {
  const ks = [...k];
  if (ks[0].at > 0) ks.unshift({ at: 0, list: base });
  if (ks[ks.length - 1].at < 1) ks.push({ at: 1, list: base });
  let i = 0; while (i + 1 < ks.length - 1 && ks[i + 1].at <= u) i++;
  const a = ks[i], b = ks[i + 1];
  const w = b.at > a.at ? Math.min(1, Math.max(0, (u - a.at) / (b.at - a.at))) : 0;
  return interp(a.list, b.list, w);
}

// ------------------------------------------------------------------ модель игрока (пиксели модели, y вниз, лицо в −z)
/** Коробка части от её точки поворота. */
export const VANILLA = {
  head: { pivot: [0, 0, 0] as V3, min: [-4, -8, -4] as V3, max: [4, 0, 4] as V3 },
  body: { pivot: [0, 0, 0] as V3, min: [-4, 0, -2] as V3, max: [4, 12, 2] as V3 },
  rightArm: { pivot: [-5, 2, 0] as V3, min: [-3, -2, -2] as V3, max: [1, 10, 2] as V3 },
  leftArm: { pivot: [5, 2, 0] as V3, min: [-1, -2, -2] as V3, max: [3, 10, 2] as V3 },
};
/** Части рук, которые проверяются (у плеча — от 1,5 px ниже сустава: плечевой стык не считается проникновением). */
export const ARM_BODY = { min: [-3, 1.5, -2] as V3, max: [1, 10, 2] as V3 };
/** Против корпуса рука считается от 3 px ниже сустава: плечевой стык кубической модели всегда «утоплен». */
export const ARM_TORSO_Y = 3;

export interface Hit { a: string; b: string; depth: number }
/** Пересечения рук ванильной модели: углы частей (градусы ModelPart) → худшие пары. */
export function vanillaHits(r: Partial<Record<'head' | 'body' | 'rightArm' | 'leftArm', V3>>, slim = false): Hit[] {
  const part = (k: keyof typeof VANILLA, min = VANILLA[k].min, max = VANILLA[k].max): Box => {
    const a = r[k] ?? [0, 0, 0], p = VANILLA[k].pivot;
    return { m: mul(T(p[0], p[1], p[2]), modelRot(a[0], a[1], a[2])), min, max };
  };
  const out: Hit[] = [];
  const head = part('head'), body = part('body');
  for (const k of ['rightArm', 'leftArm'] as const) {
    const slimMin: V3 = slim && k === 'rightArm' ? [-2, -2, -2] : VANILLA[k].min, slimMax: V3 = slim && k === 'leftArm' ? [2, 10, 2] : VANILLA[k].max;
    const armLow = part(k, [slimMin[0], ARM_BODY.min[1], -2], [slimMax[0], 10, 2]);
    const armTorso = part(k, [slimMin[0], ARM_TORSO_Y, -2], [slimMax[0], 10, 2]);
    out.push({ a: k, b: 'head', depth: depth(armLow, head) }, { a: k, b: 'body', depth: depth(armTorso, body) });
  }
  return out;
}

// ------------------------------------------------------------------ гибкий риг (core/FlexRig)
export const FLEX_PIVOT: Record<string, V3> = {
  belly: [0, 12, 0], body: [0, -6, 0], head: [0, -6, 0],
  rightArm: [-5, -4, 0], rightForearm: [-1, 4, 0], rightHand: [0, 4, 0],
  leftArm: [5, -4, 0], leftForearm: [1, 4, 0], leftHand: [0, 4, 0],
};
const FLEX_PARENT: Record<string, string | null> = { belly: null, body: 'belly', head: 'body', rightArm: 'body', rightForearm: 'rightArm', rightHand: 'rightForearm', leftArm: 'body', leftForearm: 'leftArm', leftHand: 'leftForearm' };
const FLEX_BOX: Record<string, [V3, V3]> = {
  belly: [[-4, -6, -2], [4, 0, 2]], body: [[-4, -6, -2], [4, 0, 2]], head: [[-4, -8, -4], [4, 0, 4]],
  rightArm: [[-3, 1.5, -2], [1, 4, 2]], rightForearm: [[-2, -.6, -2], [2, 4, 2]], rightHand: [[-1.5, -.5, -2.5], [1.5, 3.6, 2.5]],
  leftArm: [[-1, 1.5, -2], [3, 4, 2]], leftForearm: [[-2, -.6, -2], [2, 4, 2]], leftHand: [[-1.5, -.5, -2.5], [1.5, 3.6, 2.5]],
};
/** Мировые матрицы верхней половины гибкого рига: r[кость] — углы (градусы) как в клипе. Корень не нужен: пары внутри тела. */
export function flexMats(r: Partial<Record<string, V3>>): Record<string, M> {
  const out: Record<string, M> = {};
  for (const k of Object.keys(FLEX_PIVOT)) {
    const a = r[k] ?? [0, 0, 0], p = FLEX_PIVOT[k], par = FLEX_PARENT[k];
    const local = mul(T(p[0], p[1], p[2]), modelRot(a[0], a[1], a[2]));
    out[k] = par ? mul(out[par], local) : local;
  }
  return out;
}
export function flexHits(r: Partial<Record<string, V3>>): Hit[] {
  const m = flexMats(r), box = (k: string): Box => ({ m: m[k], min: FLEX_BOX[k][0], max: FLEX_BOX[k][1] });
  const out: Hit[] = [];
  for (const side of ['right', 'left']) {
    for (const seg of ['Arm', 'Forearm', 'Hand']) {
      const k = side + seg;
      out.push({ a: k, b: 'head', depth: depth(box(k), box('head')) });
      if (seg !== 'Arm') { out.push({ a: k, b: 'chest', depth: depth(box(k), box('body')) }, { a: k, b: 'belly', depth: depth(box(k), box('belly')) }); }
    }
  }
  return out;
}

/** Худшее пересечение из списка. */
export const worst = (h: Hit[]) => h.reduce((w, x) => (x.depth > w.depth ? x : w), { a: '', b: '', depth: 0 });

// ------------------------------------------------------------------ страж рук (N10)
/**
 * Самая малая заметная правка, при которой рука (у гибкого рига — и предплечье с кистью) выходит из головы и корпуса.
 * Кандидаты: поворот плеча (наружу/внутрь, вперёд/назад, развести вынесенную руку, сочетания; шаг 6° до 90°) и у
 * гибкого рига — разгиб локтя на 15–60 %. Цена: градусы плеча (вниз/назад — в 1,3 раза дороже: опускать поднятую
 * руку заметнее всего) плюс 0,6° за каждый процент разгиба. Побеждает самая дешёвая, затем уточняется до 1°.
 * Тот же алгоритм, что в ядре мода (core/ArmGuard): Мастерская и игра показывают одну позу.
 * `r` — углы костей клипа в градусах, меняется на месте; возвращает поправки плеч [rx, ry, rz, lx, ly, lz].
 */
export function guard(r: Record<string, V3 | undefined>, flex: boolean): number[] {
  const out = [0, 0, 0, 0, 0, 0];
  const pen = (side: 'right' | 'left') => {
    const h = flex ? flexHits(r as Record<string, V3>) : vanillaHits(r as Record<'head' | 'body' | 'rightArm' | 'leftArm', V3>);
    return h.filter((x) => x.a.startsWith(side)).reduce((m, x) => Math.max(m, x.depth), 0);
  };
  (['right', 'left'] as const).forEach((side, si) => {
    const k = side + 'Arm', fk = side + 'Forearm';
    const a0 = (r[k] ?? [0, 0, 0]).slice() as V3;
    if (pen(side) <= TOL_TRIGGER) return;
    const f0 = r[fk];
    const o = side === 'right' ? 1 : -1, yIn = a0[1] === 0 ? o : -Math.sign(a0[1]);
    const dirs: V3[] = [[0, 0, 0], [0, 0, o], [0, yIn, 0], [-1, 0, 0], [1, 0, 0], [0, 0, -o], [0, -yIn, 0],
      [-.7, 0, .7 * o], [0, .7 * yIn, .7 * o], [-.7, .7 * yIn, 0], [.7, 0, .7 * o], [.7, .7 * yIn, 0], [-.58, .58 * yIn, .58 * o]];
    const at = (d: V3, m: number): V3 => [a0[0] + d[0] * m, a0[1] + d[1] * m, a0[2] + d[2] * m];
    const weightOf = (d: V3) => (d[0] > 0 ? 1.3 : 1);
    const opens = flex && f0 ? [1, .85, .7, .55, .4] : [1];
    let best: { d: V3; m: number; open: number; cost: number } | null = null;
    for (const open of opens) {
      if (f0) r[fk] = [f0[0] * open, f0[1], f0[2]];
      const extra = (1 - open) * 60;
      if (best && extra >= best.cost) break;
      for (const d of dirs) {
        const isZero = d[0] === 0 && d[1] === 0 && d[2] === 0;
        for (let m = isZero ? 0 : 6; m <= (isZero ? 0 : 90); m += 6) {
          const cost = extra + m * weightOf(d);
          if (best && cost >= best.cost) break;
          r[k] = at(d, m);
          if (pen(side) <= TOL_GUARD) {
            let mm = m;
            for (let f = Math.max(isZero ? 0 : 1, m - 5); f < m; f++) { r[k] = at(d, f); if (pen(side) <= TOL_GUARD) { mm = f; break; } }
            best = { d, m: mm, open, cost: extra + mm * weightOf(d) };
            break;
          }
        }
      }
    }
    if (best) {
      r[k] = at(best.d, best.m);
      if (f0) r[fk] = [f0[0] * best.open, f0[1], f0[2]];
      for (let j = 0; j < 3; j++) out[si * 3 + j] = best.d[j] * best.m;
    } else { r[k] = a0; if (f0) r[fk] = f0; }
  });
  return out;
}
/** Остаток проникновения после стража (px): поправка оставляет не больше этого. */
export const TOL_GUARD = 0.2;
/** Страж вмешивается только при проникновении глубже допуска тестов: касание тела — не проникновение (кисть с реквизитом у груди не трогается). */
export const TOL_TRIGGER = 0.5;
