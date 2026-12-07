// Студия: quests — тема FTB Quests 2001 и иконки FTB Library для предпросмотра «Как в игре».
// Повторяет ThemeLoader/QuestTheme (слои ftb_quests_theme.txt, `{{переменные}}`) и Icon.getIcon
// (цвет, hollow_rectangle, part, картинка с color/tile_size, спрайт, «a + b», padding).
import { type Argb, type Frame, type Tex, argbOf } from './raster';

// ------------------------------------------------------------------------------------------------ тема

export interface Theme {
  /** свойства селектора `[*]` после всех слоёв */
  props: Map<string, string>;
}

/** Разобрать слои темы (от слабого к сильному). Селекторы, кроме `*`, Студия пока не применяет. */
export function parseTheme(layers: string[]): Theme {
  const props = new Map<string, string>();
  for (const text of layers) {
    let star = false;
    for (const raw of text.split(/\r?\n/)) {
      const l = raw.trim();
      if (!l || l.startsWith('//')) continue;
      if (l.startsWith('[') && l.endsWith(']')) {
        star = l.slice(1, -1).split(/\s*,\s*|\s+/).includes('*');
        continue;
      }
      const i = l.indexOf(':');
      if (!star || i < 0) continue;
      props.set(l.slice(0, i).trim(), l.slice(i + 1).trim());
    }
  }
  return { props };
}

/** Значение свойства с подставленными `{{переменными}}` (до 30 проходов, как QuestTheme.replaceVariables) */
export function themeRaw(t: Theme, key: string): string | null {
  let v: string | undefined = t.props.get(key);
  if (v == null) return null;
  for (let i = 0; i < 30; i++) {
    const n: string = v.replace(/\{\{([a-z0-9_]+)\}\}/g, (m: string, k: string) => t.props.get(k) ?? m);
    if (n === v) break;
    v = n;
  }
  return v;
}

/** Color4I.fromString: `#RRGGBB` (непрозрачный) или `#AARRGGBB`; пусто — null */
export function colorOf(s: string | null | undefined): Argb | null {
  if (!s) return null;
  const h = s.trim().replace(/^#/, '');
  if (/^[0-9a-f]{6}$/i.test(h)) return (0xff000000 | parseInt(h, 16)) >>> 0;
  if (/^[0-9a-f]{8}$/i.test(h)) return parseInt(h, 16) >>> 0;
  return null;
}

export function themeColor(t: Theme, key: string, def: Argb): Argb {
  return colorOf(themeRaw(t, key)) ?? def;
}

export function themeNum(t: Theme, key: string, def: number): number {
  const v = parseFloat(themeRaw(t, key) ?? '');
  return Number.isFinite(v) ? v : def;
}

// ----------------------------------------------------------------------------------------------- иконки

export type Icon =
  | { k: 'empty' }
  | { k: 'color'; c: Argb }
  | { k: 'hollow'; c: Argb; round: boolean }
  | { k: 'image'; tex: string; c: Argb; tile: number; u0: number; v0: number; u1: number; v1: number }
  | { k: 'part'; parent: Icon; x: number; y: number; w: number; h: number; corner: number; tw: number; th: number }
  | { k: 'pad'; p: number; icon: Icon }
  | { k: 'combo'; list: Icon[] }
  | { k: 'check'; out: Argb; in: Argb }
  | { k: 'item'; id: string };

const EMPTY: Icon = { k: 'empty' };

/** Путь текстуры спрайта атласа: `ns:item/x` → `ns:textures/item/x.png` */
export const spriteTexture = (id: string) => {
  const [ns, p] = id.includes(':') ? id.split(':', 2) : ['minecraft', id];
  return `${ns}:textures/${p}.png`;
};

export function parseIcon(s: string | null | undefined): Icon {
  if (!s) return EMPTY;
  const id = s.trim();
  if (!id || id === 'none') return EMPTY;
  const comb = id.split(' + ');
  if (comb.length > 1) return { k: 'combo', list: comb.map(parseIcon) };
  const ids = id.split('; ').map((x) => x.trim());
  let icon = icon0(ids[0]);
  if (ids.length > 1 && icon.k !== 'empty') {
    const props = new Map<string, string>();
    for (const p of ids.slice(1)) {
      const [k, v] = p.split('=', 2);
      props.set(k, v ?? '1');
    }
    icon = setProps(icon, props);
    const pad = parseInt(props.get('padding') ?? '0', 10);
    if (pad) icon = { k: 'pad', p: pad, icon };
    const c = colorOf(props.get('color'));
    if (c != null) icon = withColor(icon, c);
  }
  return icon;
}

function icon0(id: string): Icon {
  if (!id || id === 'none') return EMPTY;
  const col = colorOf(id);
  if (col != null) return { k: 'color', c: col };
  const i = id.indexOf(':');
  if (i > 0) {
    const [a, b] = [id.slice(0, i), id.slice(i + 1)];
    if (a === 'color') return { k: 'color', c: colorOf(b) ?? 0 };
    if (a === 'item') return { k: 'item', id: b };
    if (a === 'hollow_rectangle') return { k: 'hollow', c: colorOf(b) ?? 0, round: false };
    if (a === 'part') return { k: 'part', parent: parseIcon(b), x: 0, y: 0, w: 256, h: 256, corner: 6, tw: 256, th: 256 };
  }
  if (id.endsWith('.png') || id.endsWith('.jpg')) return { k: 'image', tex: id, c: 0xffffffff, tile: 0, u0: 0, v0: 0, u1: 1, v1: 1 };
  return { k: 'image', tex: spriteTexture(id), c: 0xffffffff, tile: 0, u0: 0, v0: 0, u1: 1, v1: 1 };
}

function setProps(icon: Icon, p: Map<string, string>): Icon {
  const num = (k: string, d: number) => {
    const v = parseFloat(p.get(k) ?? '');
    return Number.isFinite(v) ? v : d;
  };
  if (icon.k === 'image') return { ...icon, u0: num('u0', icon.u0), v0: num('v0', icon.v0), u1: num('u1', icon.u1), v1: num('v1', icon.v1), tile: num('tile_size', icon.tile) };
  if (icon.k === 'hollow') return { ...icon, round: p.has('round_edges') ? p.get('round_edges') !== 'false' && p.get('round_edges') !== '0' : icon.round };
  if (icon.k === 'part') {
    const n = { ...icon, x: num('x', icon.x), y: num('y', icon.y), h: num('height', icon.h), corner: num('corner', icon.corner), tw: num('texture_w', icon.tw), th: num('texture_h', icon.th) };
    n.w = num('width', icon.h); // как в PartIcon.setProperties
    const pos = (p.get('pos') ?? '').split(',').map((x) => parseInt(x, 10));
    if (pos.length === 4 && pos.every(Number.isFinite)) [n.x, n.y, n.w, n.h] = pos;
    return n;
  }
  return icon;
}

export function withColor(icon: Icon, c: Argb): Icon {
  switch (icon.k) {
    case 'color':
      return { k: 'color', c };
    case 'hollow':
    case 'image':
      return { ...icon, c };
    case 'part':
      return { ...icon, parent: withColor(icon.parent, c) };
    case 'pad':
      return { ...icon, icon: withColor(icon.icon, c) };
    case 'combo':
      return { k: 'combo', list: icon.list.map((x) => withColor(x, c)) };
    case 'check':
      return icon;
    default:
      return icon;
  }
}

/** Icon.withTint: умножение цвета */
export function tint(c: Argb, t: Argb): Argb {
  const m = (sh: number) => Math.round((((c >>> sh) & 255) * ((t >>> sh) & 255)) / 255);
  return argbOf(m(24), m(16), m(8), m(0));
}

export interface IconCtx {
  tex: (id: string) => Tex | null;
  item: (id: string) => Tex | null;
  /** файла нет в сборке (или ещё не загружен) — рисуем нейтрально и отмечаем */
  missing?: (id: string) => void;
}

/** Нейтральная заглушка вместо того, чего нет локально: полупрозрачный прямоугольник с рамкой */
function neutral(f: Frame, x: number, y: number, w: number, h: number) {
  f.rect(x, y, w, h, 0x30ffffff);
  hollowRect(f, x, y, w, h, 0x60ffffff, false);
}

/** Нарисовать иконку FTB в прямоугольнике GUI */
export function drawIcon(f: Frame, ctx: IconCtx, icon: Icon, x: number, y: number, w: number, h: number) {
  switch (icon.k) {
    case 'empty':
      return;
    case 'color':
      f.rect(x, y, w, h, icon.c);
      return;
    case 'hollow':
      hollowRect(f, x, y, w, h, icon.c, icon.round);
      return;
    case 'image': {
      const t = ctx.tex(icon.tex);
      if (!t) {
        ctx.missing?.(icon.tex);
        neutral(f, x, y, w, h);
        return;
      }
      if (icon.tile > 0) f.image(t, x, y, w, h, icon.c, x / icon.tile, y / icon.tile, (x + w) / icon.tile, (y + h) / icon.tile);
      else f.image(t, x, y, w, h, icon.c, icon.u0, icon.v0, icon.u1, icon.v1);
      return;
    }
    case 'part': {
      const part = (px: number, py: number, pw: number, ph: number): Icon =>
        icon.parent.k === 'image' ? { ...icon.parent, u0: (icon.x + px) / icon.tw, v0: (icon.y + py) / icon.th, u1: (icon.x + px + pw) / icon.tw, v1: (icon.y + py + ph) / icon.th } : icon.parent;
      if (w === icon.w && h === icon.h) return drawIcon(f, ctx, part(0, 0, icon.w, icon.h), x, y, w, h);
      const c = icon.corner, mw = w - c * 2, mh = h - c * 2, iw = icon.w - c * 2, ih = icon.h - c * 2;
      drawIcon(f, ctx, part(c, 0, iw, c), x + c, y, mw, c);
      drawIcon(f, ctx, part(icon.w - c, c, c, ih), x + w - c, y + c, c, mh);
      drawIcon(f, ctx, part(c, icon.h - c, iw, c), x + c, y + h - c, mw, c);
      drawIcon(f, ctx, part(0, c, c, ih), x, y + c, c, mh);
      drawIcon(f, ctx, part(0, 0, c, c), x, y, c, c);
      drawIcon(f, ctx, part(0, icon.h - c, c, c), x, y + h - c, c, c);
      drawIcon(f, ctx, part(icon.w - c, 0, c, c), x + w - c, y, c, c);
      drawIcon(f, ctx, part(icon.w - c, icon.h - c, c, c), x + w - c, y + h - c, c, c);
      drawIcon(f, ctx, part(c, c, iw, ih), x + c, y + c, mw, mh);
      return;
    }
    case 'pad':
      drawIcon(f, ctx, icon.icon, x + icon.p, y + icon.p, w - icon.p * 2, h - icon.p * 2);
      return;
    case 'combo':
      for (const i of icon.list) drawIcon(f, ctx, i, x, y, w, h);
      return;
    case 'check':
      checkIcon(f, x, y, w, h, icon.out, icon.in);
      return;
    case 'item': {
      const t = ctx.item(icon.id);
      // ItemIcon: translate(…, 100) — предмет «над» плоскими слоями того же экрана
      const z = f.z;
      f.z += 100;
      if (t) f.image(t, x, y, w, h);
      else {
        ctx.missing?.(icon.id);
        neutral(f, x + w / 8, y + h / 8, (w * 3) / 4, (h * 3) / 4);
      }
      f.z = z;
      return;
    }
  }
}

/** GuiHelper.drawHollowRect */
export function hollowRect(f: Frame, x: number, y: number, w: number, h: number, c: Argb, round: boolean) {
  if (w <= 1 || h <= 1) {
    f.rect(x, y, w, h, c);
    return;
  }
  f.rect(x, y + 1, 1, h - 2, c);
  f.rect(x + w - 1, y + 1, 1, h - 2, c);
  if (round) {
    f.rect(x + 1, y, w - 2, 1, c);
    f.rect(x + 1, y + h - 1, w - 2, 1, c);
  } else {
    f.rect(x, y, w, 1, c);
    f.rect(x, y + h - 1, w, 1, c);
  }
}

/** ThemeProperties.CheckIcon — галочка из двух четырёхугольников */
function checkIcon(f: Frame, x: number, y: number, w: number, h: number, out: Argb, inn: Argb) {
  const dw = w / 16, dh = h / 16;
  const q = (pts: number[], c: Argb) => f.quad(pts, null, [c, c, c, c], null);
  q([x, y + dh * 8, x + dw * 6, y + dh * 14, x + dw * 6, y + dh * 8, x + dw * 3, y + dh * 5], out);
  q([x + dw * 6, y + dh * 8, x + dw * 6, y + dh * 14, x + dw * 16, y + dh * 4, x + dw * 13, y + dh * 1], out);
  q([x + dw, y + dh * 8, x + dw * 6, y + dh * 13, x + dw * 6, y + dh * 9, x + dw * 3, y + dh * 6], inn);
  q([x + dw * 6, y + dh * 9, x + dw * 6, y + dh * 13, x + dw * 15, y + dh * 4, x + dw * 13, y + dh * 2], inn);
}

/** Свойство-иконка темы; `builtin` у галочки — встроенная галочка FTB */
export function themeIcon(t: Theme, key: string): Icon {
  const v = themeRaw(t, key);
  if (key === 'check_icon' && (!v || v === 'builtin')) return { k: 'check', out: themeColor(t, 'symbol_out', 0xff408300), in: themeColor(t, 'symbol_in', 0xff9bc600) };
  if (v === 'builtin') return EMPTY;
  return parseIcon(v);
}

/** Все текстуры, которые нужны иконке */
export function iconTextures(icon: Icon, out: Set<string> = new Set()): Set<string> {
  if (icon.k === 'image') out.add(icon.tex);
  else if (icon.k === 'part') iconTextures(icon.parent, out);
  else if (icon.k === 'pad') iconTextures(icon.icon, out);
  else if (icon.k === 'combo') icon.list.forEach((i) => iconTextures(i, out));
  return out;
}
