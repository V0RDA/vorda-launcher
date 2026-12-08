// Цвета для ColorPick: '#RRGGBB' и '#AARRGGBB' (темы FTB Quests пишут прозрачность первой).

export interface Color {
  /** '#rrggbb' */
  rgb: string;
  /** 0–255, null — в значении прозрачности не было */
  a: number | null;
  /** для CSS: rgba() */
  css: string;
}

export function splitColor(v: string): Color | null {
  const s = v.trim().toLowerCase();
  let m = /^#?([0-9a-f]{6})$/.exec(s);
  if (m) return { rgb: `#${m[1]}`, a: null, css: `#${m[1]}` };
  m = /^#?([0-9a-f]{2})([0-9a-f]{6})$/.exec(s);
  if (!m) return null;
  const a = parseInt(m[1], 16);
  const n = parseInt(m[2], 16);
  return { rgb: `#${m[2]}`, a, css: `rgba(${n >> 16}, ${(n >> 8) & 255}, ${n & 255}, ${+(a / 255).toFixed(3)})` };
}

/** Собрать в формате прежнего значения: было 8 знаков — останется 8 (с прозрачностью), было 6 — 6 */
export function joinColor(rgb: string, a: number | null, prev: string): string | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(rgb.trim());
  if (!m) return null;
  const hex = m[1].toLowerCase();
  const long = a !== null || /^#?[0-9a-f]{8}$/i.test(prev.trim());
  if (!long) return `#${hex}`;
  const aa = Math.max(0, Math.min(255, Math.round(a ?? 255)));
  const up = /[A-F]/.test(prev);
  const out = `#${aa.toString(16).padStart(2, '0')}${hex}`;
  return up ? out.toUpperCase() : out;
}
