// Сканер пересечений (N10) по всем местам, где показывается персонаж: CSS-эмоции главной, CSS-семейства
// Мастерской и клипы мода (public/nexus/*.json). Тест — collide.test.ts; отчёт — tools/collide-report.mjs.
import { type Box, type Fn, type Keyframes, type V3, at, depth, flexHits, keyframes, listMatrix, mul, parse, T, vanillaHits, worst } from './collide';
import { sample, sampleRaw, type Clip } from './workshop/clip';

export const TOL = 0.5;
export interface Fail { where: string; t: number; a: string; b: string; depth: number }

// ------------------------------------------------------------------ CSS
interface Anim { kf: string; dur: number; delay: number; count: number; reverse: boolean; steps: boolean }
interface PartRule { anim?: Anim; still?: Fn[] }
/** Правила вида `.e-wave .a-armR { animation: … }` / `{ transform: … }` → группа → часть → правило. */
export function cssRules(css: string, groupPrefix: string, partPrefix: string, names: Set<string>): Map<string, Map<string, PartRule>> {
  const out = new Map<string, Map<string, PartRule>>();
  const flat = css.replace(/@keyframes\s+[\w-]+\s*\{(?:[^{}]|\{[^{}]*\})*\}/g, '');
  const re = /([^{}]+)\{([^{}]*)\}/g; let m: RegExpExecArray | null;
  while ((m = re.exec(flat))) {
    const decl = m[2];
    const an = /(?:^|;)\s*animation\s*:\s*([^;]+)/.exec(decl), tr = /(?:^|;)\s*transform\s*:\s*([^;]+)/.exec(decl);
    if (!an && !tr) continue;
    for (const sel0 of splitSel(m[1])) {
      const sel = sel0.trim();
      const pm = new RegExp('\\.' + partPrefix + '(armR|armL|head|body|torso)\\b').exec(sel);
      if (!pm) continue;
      const gm = new RegExp('\\.(' + groupPrefix + '[\\w-]+)').exec(sel);
      const group = gm ? gm[1] : (/\.(windup|sit)\b/.exec(sel)?.[1] ?? 'base');
      if (!out.has(group)) out.set(group, new Map());
      const rule: PartRule = {};
      if (an) { const a = anim(an[1], names); if (a) rule.anim = a; else if (/\bnone\b/.test(an[1])) rule.still = []; }
      if (tr) rule.still = parse(tr[1]);
      out.get(group)!.set(pm[1], { ...out.get(group)!.get(pm[1]), ...rule });
    }
  }
  return out;
}
function splitSel(s: string): string[] {
  const r: string[] = []; let d = 0, cur = '';
  for (const ch of s) { if (ch === '(') d++; if (ch === ')') d--; if (ch === ',' && d === 0) { r.push(cur); cur = ''; } else cur += ch; }
  r.push(cur);
  // :is(.d-a, .d-b) .mq-x → по одному селектору на группу
  return r.flatMap((x) => { const m = /:is\(([^)]*)\)(.*)/.exec(x); return m ? m[1].split(',').map((g) => g.trim() + m[2]) : [x]; });
}
function anim(v: string, names: Set<string>): Anim | null {
  const steps = v.includes("steps(");
  const toks = v.replace(/cubic-bezier\([^)]*\)|steps\([^)]*\)|var\([^)]*\)/g, ' ').trim().split(/\s+/);
  const kf = toks.find((t) => names.has(t)); if (!kf) return null;
  const times = toks.filter((t) => /^-?[\d.]+m?s$/.test(t)).map((t) => (t.endsWith('ms') ? parseFloat(t) / 1000 : parseFloat(t)));
  const cnt = toks.find((t) => /^\d+(\.\d+)?$/.test(t) || t === 'infinite');
  return { kf, dur: times[0] ?? 1, delay: times[1] ?? 0, count: !cnt || cnt === 'infinite' ? Infinity : +cnt, reverse: toks.includes('reverse'), steps };
}

/** Геометрия персонажа в CSS (пиксели модели, y вниз, z к зрителю): точка вращения и коробка части. */
/** bodyBox — рука против головы (от 1,5 px ниже сустава), torsoBox — против корпуса (от 3 px: плечевой стык не в счёт). */
export interface Rig { pivot: Record<string, V3>; box: Record<string, [V3, V3]>; bodyBox: Record<string, [V3, V3]>; torsoBox: Record<string, [V3, V3]> }
export const HOME_RIG: Rig = {
  pivot: { head: [0, 8, 0], body: [0, 8, 0], armR: [-6, 9, 0], armL: [6, 9, 0] },
  box: { head: [[-4, -8, -4], [4, 0, 4]], body: [[-4, 0, -2], [4, 12, 2]], armR: [[-2, -1, -2], [2, 11, 2]], armL: [[-2, -1, -2], [2, 11, 2]] },
  bodyBox: { armR: [[-2, 1.5, -2], [2, 11, 2]], armL: [[-2, 1.5, -2], [2, 11, 2]] },
  torsoBox: { armR: [[-2, 3, -2], [2, 11, 2]], armL: [[-2, 3, -2], [2, 11, 2]] },
};
export const WORKSHOP_RIG: Rig = {
  pivot: { head: [0, 8, 0], torso: [0, 8, 0], armR: [-5, 10, 0], armL: [5, 10, 0] },
  box: { head: [[-4, -8, -4], [4, 0, 4]], torso: [[-4, 0, -2], [4, 12, 2]], armR: [[-3, -2, -2], [1, 10, 2]], armL: [[-1, -2, -2], [3, 10, 2]] },
  bodyBox: { armR: [[-3, 1.5, -2], [1, 10, 2]], armL: [[-1, 1.5, -2], [3, 10, 2]] },
  torsoBox: { armR: [[-3, 3, -2], [1, 10, 2]], armL: [[-1, 3, -2], [3, 10, 2]] },
};

/** Все эмоции/семейства CSS: каждую часть по её анимации, худшее пересечение рук с головой и корпусом. */
export function scanCss(css: string, groupPrefix: string, partPrefix: string, rig: Rig, where: string): Fail[] {
  const kfs = keyframes(css);
  const rules = cssRules(css, groupPrefix, partPrefix, new Set(kfs.keys()));
  const base = rules.get('base') ?? new Map<string, PartRule>();
  const fails: Fail[] = [];
  const bodyKey = rig.pivot.torso ? 'torso' : 'body';
  for (const [group, parts] of rules) {
    if (group === 'base') continue;
    const get = (k: string) => parts.get(k) ?? (group === 'windup' || group === 'sit' ? base.get(k) : base.get(k));
    const all = ['armR', 'armL', 'head', bodyKey].map((k) => [k, get(k)] as const);
    const span = Math.max(1, ...all.map(([, r]) => (r?.anim ? r.anim.delay + r.anim.dur * Math.min(r.anim.count, 2) : 0)));
    let worstHere: Fail | null = null;
    for (let i = 0; i <= Math.round(span * 60); i++) {
      const t = i / 60;
      const mats: Record<string, ReturnType<typeof listMatrix>> = {};
      for (const [k, r] of all) {
        let m = listMatrix([]);
        if (r?.anim && kfs.has(r.anim.kf)) {
          const a = r.anim, local = t - a.delay;
          let u = local < 0 ? 0 : local >= a.dur * a.count ? 1 : (local % a.dur) / a.dur;
          if (a.reverse) u = 1 - u;
          // steps(1): без промежуточных положений — поза ключа до следующего
          if (a.steps) { const ks = kfs.get(a.kf) as Keyframes; let st = 0; for (const k of ks) if (k.at <= u + 1e-9) st = k.at; u = st; }
          m = at(kfs.get(a.kf) as Keyframes, u, r.still ?? []);
        } else if (r?.still) m = listMatrix(r.still);
        const p = rig.pivot[k];
        mats[k] = mul(T(p[0], p[1], p[2]), m);
      }
      const box = (k: string, b = rig.box[k]): Box => ({ m: mats[k], min: b[0], max: b[1] });
      for (const arm of ['armR', 'armL']) {
        for (const [target, b] of [['head', rig.bodyBox[arm]], [bodyKey, rig.torsoBox[arm]]] as const) {
          const d = depth(box(arm, b), box(target));
          if (d > TOL && (!worstHere || d > worstHere.depth)) worstHere = { where: `${where} ${group}`, t: +t.toFixed(3), a: arm, b: target, depth: +d.toFixed(2) };
        }
      }
    }
    if (worstHere) fails.push(worstHere);
  }
  return fails;
}

// ------------------------------------------------------------------ клипы мода
const V = (x?: [number, number, number]): V3 => (x ? [x[0], x[1], x[2]] : [0, 0, 0]);
/** Худшее пересечение клипа по кадрам 30 к/с (у гибких клипов — локти и кисти тоже). */
export function scanClip(id: string, c: Clip, shown = true): Fail | null {
  const flex = !!c.flex || !!(c.b as Record<string, unknown>).rightForearm || !!(c.b as Record<string, unknown>).belly;
  let w: Fail | null = null;
  for (let i = 0; i <= Math.round(c.len * 30); i++) {
    const t = i / 30;
    const pose = (shown ? sample : sampleRaw)(c, t) as Record<string, { r: [number, number, number] } | undefined>;
    const r = (k: string) => V(pose[k]?.r);
    const hits = flex
      ? flexHits({ belly: r('belly'), body: r('body'), head: r('head'), rightArm: r('rightArm'), rightForearm: r('rightForearm'), rightHand: r('rightHand'), leftArm: r('leftArm'), leftForearm: r('leftForearm'), leftHand: r('leftHand') })
      : vanillaHits({ head: r('head'), body: r('body'), rightArm: r('rightArm'), leftArm: r('leftArm') });
    const h = worst(hits);
    if (h.depth > TOL && (!w || h.depth > w.depth)) w = { where: id, t: +t.toFixed(3), a: h.a, b: h.b, depth: +h.depth.toFixed(2) };
  }
  return w;
}
export function scanClips(all: Record<string, Clip>, shown = true): Fail[] {
  const out: Fail[] = [];
  for (const [id, c] of Object.entries(all)) { const f = scanClip(id, c, shown); if (f) out.push(f); }
  return out;
}
