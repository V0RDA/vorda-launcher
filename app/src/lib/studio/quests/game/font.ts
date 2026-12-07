// Студия: quests — шрифт Minecraft для предпросмотра «Как в игре». Берётся из сборки: `minecraft:font/default.json`
// (и всё, на что он ссылается) из ресурспаков, модов и JAR игры; провайдеры `space` и `bitmap`, как в 1.20.1.
// Ширина символа — по крайнему непрозрачному столбцу, шаг = round(ширина × масштаб) + 1; тень — на 1 точку
// вправо-вниз цветом (c & 0xFCFCFC) >> 2; жирный — второй проход со сдвигом 1; курсив — сдвиг верха/низа.
import { type Argb, type Frame, type Tex } from './raster';

export interface Provider {
  type: string;
  id?: string;
  file?: string;
  height?: number;
  ascent?: number;
  chars?: string[];
  advances?: Record<string, number>;
}

interface Glyph {
  tex: Tex;
  /** область в текстуре, точки */
  x: number;
  y: number;
  w: number;
  h: number;
  scale: number;
  /** сдвиг верха от строки, точки GUI */
  up: number;
  adv: number;
}

export interface Style {
  color: number;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
}

export interface Run extends Style {
  text: string;
}

const FMT: Record<string, number> = {
  '0': 0x000000, '1': 0x0000aa, '2': 0x00aa00, '3': 0x00aaaa, '4': 0xaa0000, '5': 0xaa00aa, '6': 0xffaa00, '7': 0xaaaaaa,
  '8': 0x555555, '9': 0x5555ff, a: 0x55ff55, b: 0x55ffff, c: 0xff5555, d: 0xff55ff, e: 0xffff55, f: 0xffffff,
};
export const FORMAT_COLORS = FMT;

/**
 * Текст с кодами `§x` / `&x` (FTB понимает `&`) → куски со стилем. Цвет сбрасывает жирность и прочее, как в игре.
 */
export function parseFormatted(s: string, base: Style): Run[] {
  const out: Run[] = [];
  let st: Style = { ...base };
  let buf = '';
  const flush = () => {
    if (buf) out.push({ ...st, text: buf });
    buf = '';
  };
  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if ((ch === '§' || ch === '&') && i + 1 < s.length && /[0-9a-fk-or]/i.test(s[i + 1])) {
      if (ch === '&' && s[i - 1] === '\\') {
        buf = buf.slice(0, -1) + ch;
        continue;
      }
      flush();
      const c = s[++i].toLowerCase();
      if (c in FMT) st = { color: FMT[c] };
      else if (c === 'l') st = { ...st, bold: true };
      else if (c === 'o') st = { ...st, italic: true };
      else if (c === 'n') st = { ...st, underline: true };
      else if (c === 'm') st = { ...st, strike: true };
      else if (c === 'r') st = { ...base };
      continue;
    }
    buf += ch;
  }
  flush();
  return out;
}

/** Ширина глифа по крайнему непрозрачному столбцу (BitmapProvider.getActualGlyphWidth) */
function actualWidth(t: Tex, x: number, y: number, w: number, h: number): number {
  for (let c = w - 1; c >= 0; c--) {
    for (let r = 0; r < h; r++) if (t.px[((y + r) * t.w + x + c) * 4 + 3] !== 0) return c + 1;
  }
  return 0;
}

export class McFont {
  private glyphs = new Map<number, Glyph | number>();
  /** провайдеры, которые Студия не умеет рисовать (ttf, unihex) */
  readonly unsupported: string[] = [];
  readonly lineHeight = 9;

  /**
   * providers — уже раскрытые (reference заменены содержимым), в порядке приоритета: первый, у кого есть символ, рисует.
   * tex — текстура по id `ns:textures/…png`.
   */
  constructor(providers: Provider[], tex: (id: string) => Tex | null) {
    for (const p of providers) {
      if (p.type === 'space') {
        for (const [k, v] of Object.entries(p.advances ?? {})) {
          const cp = k.codePointAt(0)!;
          if (!this.glyphs.has(cp)) this.glyphs.set(cp, v);
        }
      } else if (p.type === 'bitmap' && p.file && p.chars?.length) {
        const [ns, path] = p.file.includes(':') ? p.file.split(':') : ['minecraft', p.file];
        const t = tex(`${ns}:textures/${path}`);
        if (!t) {
          this.unsupported.push(p.file);
          continue;
        }
        const rows = p.chars.map((r) => [...r]);
        const cols = Math.max(...rows.map((r) => r.length));
        const cw = Math.floor(t.w / cols), ch = Math.floor(t.h / rows.length);
        const height = p.height ?? 8;
        const scale = height / ch;
        const ascent = p.ascent ?? 7;
        rows.forEach((row, ry) =>
          row.forEach((c, rx) => {
            const cp = c.codePointAt(0)!;
            if (cp === 0 || this.glyphs.has(cp)) return;
            const w = actualWidth(t, rx * cw, ry * ch, cw, ch);
            this.glyphs.set(cp, { tex: t, x: rx * cw, y: ry * ch, w, h: ch, scale, up: 7 - ascent, adv: Math.floor(0.5 + w * scale) + 1 });
          }),
        );
      } else if (p.type !== 'reference') {
        this.unsupported.push(p.type);
      }
    }
  }

  private glyph(cp: number): Glyph | number | undefined {
    return this.glyphs.get(cp);
  }

  advance(cp: number, bold = false): number {
    const g = this.glyph(cp);
    const a = typeof g === 'number' ? g : g ? g.adv : 6; // нет символа — «пустой» глиф игры шириной 6
    return a + (bold && typeof g !== 'number' ? 1 : 0);
  }

  width(runs: Run[] | string): number {
    const rs = typeof runs === 'string' ? parseFormatted(runs, { color: 0xffffff }) : runs;
    let w = 0;
    for (const r of rs) for (const ch of r.text) w += this.advance(ch.codePointAt(0)!, r.bold);
    return w;
  }

  /** Перенос по ширине (StringSplitter.splitLines): по словам, длинное слово — по символам, `\n` — новая строка. */
  wrap(runs: Run[], max: number): Run[][] {
    const lines: Run[][] = [];
    let line: Run[] = [];
    let lw = 0;
    // точка возможного переноса: после пробела
    let cut: { runs: Run[]; w: number; rest: Run[] } | null = null;
    const push = (r: Run, ch: string) => {
      const last = line[line.length - 1];
      if (last && sameStyle(last, r)) last.text += ch;
      else line.push({ ...r, text: ch });
    };
    for (const r of runs) {
      for (const ch of r.text) {
        if (ch === '\n') {
          lines.push(line);
          line = [];
          lw = 0;
          cut = null;
          continue;
        }
        const a = this.advance(ch.codePointAt(0)!, r.bold);
        if (lw + a > max && line.length) {
          if (cut) {
            lines.push(cut.runs);
            line = cut.rest.map((x) => ({ ...x }));
            lw = this.width(line);
          } else {
            lines.push(line);
            line = [];
            lw = 0;
          }
          cut = null;
          if (ch === ' ' && !line.length) continue;
        }
        push(r, ch);
        lw += a;
        if (ch === ' ') cut = { runs: line.map((x) => ({ ...x })), w: lw, rest: [] };
        else if (cut) {
          const last = cut.rest[cut.rest.length - 1];
          if (last && sameStyle(last, r)) last.text += ch;
          else cut.rest.push({ ...r, text: ch });
        }
      }
    }
    lines.push(line);
    // пробел в конце строки при переносе игра не рисует
    for (const l of lines) {
      const last = l[l.length - 1];
      if (last) last.text = last.text.replace(/ +$/, '');
    }
    return lines;
  }

  /**
   * Строка в точке (x, y) GUI. color — ARGB (альфа 0 → непрозрачный, как в игре), shadow — тень.
   * Возвращает x после строки.
   */
  draw(f: Frame, runs: Run[] | string, x: number, y: number, color: Argb, shadow = false): number {
    let base = color >>> 0;
    if ((base & 0xfc000000) === 0) base = (base | 0xff000000) >>> 0;
    const rs = typeof runs === 'string' ? parseFormatted(runs, { color: base & 0xffffff }) : runs;
    if (shadow) this.pass(f, rs, x + 1, y + 1, base, true);
    return this.pass(f, rs, x, y, base, false);
  }

  private pass(f: Frame, rs: Run[], x: number, y: number, base: Argb, shadow: boolean): number {
    const a = base >>> 24;
    for (const r of rs) {
      let rgb = r.color ?? base & 0xffffff;
      if (shadow) rgb = (rgb & 0xfcfcfc) >> 2;
      const c = ((a << 24) | rgb) >>> 0;
      const x0 = x;
      for (const ch of r.text) {
        const cp = ch.codePointAt(0)!;
        const g = this.glyph(cp);
        if (g && typeof g !== 'number') {
          for (let b = 0; b < (r.bold ? 2 : 1); b++) this.glyphQuad(f, g, x + b, y, c, !!r.italic);
        } else if (g === undefined && cp !== 32) {
          // нет символа ни в одном шрифте — рамка 5×8, как «missing» у игры
          f.rect(x, y, 5, 1, c);
          f.rect(x, y + 7, 5, 1, c);
          f.rect(x, y + 1, 1, 6, c);
          f.rect(x + 4, y + 1, 1, 6, c);
        }
        x += this.advance(cp, r.bold);
      }
      if (r.underline) f.rect(x0 - 1, y + 8, x - x0 + 1, 1, c);
      if (r.strike) f.rect(x0 - 1, y + 3.5, x - x0 + 1, 1, c);
    }
    return x;
  }

  private glyphQuad(f: Frame, g: Glyph, x: number, y: number, c: Argb, italic: boolean) {
    if (!g.w) return;
    const w = g.w * g.scale, h = g.h * g.scale;
    const top = y + g.up, bot = top + h;
    const st = italic ? 1 - 0.25 * g.up : 0;
    const sb = italic ? 1 - 0.25 * (g.up + h) : 0;
    const u0 = g.x / g.tex.w, u1 = (g.x + g.w) / g.tex.w, v0 = g.y / g.tex.h, v1 = (g.y + g.h) / g.tex.h;
    f.quad([x + st, top, x + w + st, top, x + w + sb, bot, x + sb, bot], [u0, v0, u1, v0, u1, v1, u0, v1], [c, c, c, c], g.tex);
  }
}

const sameStyle = (a: Style, b: Style) => a.color === b.color && !!a.bold === !!b.bold && !!a.italic === !!b.italic && !!a.underline === !!b.underline && !!a.strike === !!b.strike;

/**
 * Раскрыть `minecraft:font/default.json` всех слоёв (от слабого к сильному) в один список провайдеров.
 * Игра складывает провайдеры слоёв: сильный слой — первым. reference грузится через json(id).
 */
export function expandProviders(layers: string[], json: (id: string) => string | null): Provider[] {
  const out: Provider[] = [];
  const seen = new Set<string>();
  const add = (list: Provider[]) => {
    for (const p of list) {
      if (p.type === 'reference' && p.id) {
        if (seen.has(p.id)) continue;
        seen.add(p.id);
        const [ns, path] = p.id.includes(':') ? p.id.split(':') : ['minecraft', p.id];
        const t = json(`${ns}:font/${path}.json`);
        if (t) {
          try {
            add(JSON.parse(t).providers ?? []);
          } catch {
            /* битый файл — как будто нет */
          }
        }
      } else out.push(p);
    }
  };
  for (const l of [...layers].reverse()) {
    try {
      add(JSON.parse(l).providers ?? []);
    } catch {
      /* пропустить */
    }
  }
  return out;
}

/** Нужные файлы шрифта: id текстур bitmap-провайдеров */
export const fontTextures = (ps: Provider[]) =>
  ps.filter((p) => p.type === 'bitmap' && p.file).map((p) => {
    const [ns, path] = p.file!.includes(':') ? p.file!.split(':') : ['minecraft', p.file!];
    return `${ns}:textures/${path}`;
  });
