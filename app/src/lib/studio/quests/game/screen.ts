// Студия: quests — экран книги FTB Quests 2001.4.22 (1.20.1), как его рисует игра: QuestScreen, QuestPanel,
// QuestButton, ChapterImageButton, ChapterPanel, OtherButtonsPanel*, ViewQuestPanel и всплывающая подсказка.
// Раскладка и порядок слоёв — по исходнику мода этой версии; рисует в Frame (raster.ts).
import type { Book, Chapter, ChapterImage, Quest, Reward, Task } from '../types';
import { parseLine, rgbOf } from '../text';
import { type McFont, type Run } from './font';
import { type Icon, type IconCtx, type Theme, drawIcon, hollowRect, parseIcon, spriteTexture, themeColor, themeIcon, themeNum, themeRaw, withColor } from './ftb';
import { type Argb, type Frame, type Tex, alphaOf, withAlphaC } from './raster';

export interface Assets {
  font: McFont;
  theme: Theme;
  /** текстура `ns:textures/…png` */
  tex: (id: string) => Tex | null;
  /** иконка предмета (уже загруженная) */
  item: (id: string) => Tex | null;
  /** предмет есть в сборке; null — неизвестно (не проверяем) */
  known: (id: string) => boolean | null;
  /** строка перевода FTB/игры */
  lang: (key: string, fallback: string) => string;
  /** название предмета по id */
  itemName: (id: string) => string;
  /** название мода по пространству имён (для строки мода в подсказке, как у EMI/JEI); null — строки нет */
  modName: (ns: string) => string | null;
}

export interface View {
  chapter: number;
  /** открытый квест (окно квеста) */
  quest: string | null;
  /** мышь в точках GUI */
  mouse: [number, number] | null;
  /** список глав выдвинут */
  chapters: boolean;
  /** как видит игрок: новый (ничего не пройдено) или всё пройдено и забрано */
  done: boolean;
  /** подсказку не рисовать, а только вернуть (окно Студии рисует её поверх готового кадра) */
  deferTooltip?: boolean;
  /** состояние отдельных квестов поверх done: пройден / пройден, награда не забрана */
  state?: Record<string, 'done' | 'claim'>;
  zoom: number;
  /** сдвиг холста от центра, точки GUI */
  pan: [number, number];
}

export type HitKind = 'quest' | 'image' | 'chapter' | 'strip' | 'close' | 'task' | 'reward' | 'view' | 'chapters' | 'tab';
export interface Hit {
  kind: HitKind;
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Drawn {
  hits: Hit[];
  /** подсказка под мышью (строки) */
  tooltip: Run[][] | null;
  /** чего нет в сборке и что нарисовано «как получилось» */
  notes: string[];
}

const DARK_GRAY = 0xff212121;
const WHITE = 0xffffffff;
const BLACK = 0xff000000;
const GRAY = 0xff999999;
const MISSING_TEX = 'ftbquests:textures/item/missing_item.png';

/** Иконка задачи/награды по типу (TaskTypes / RewardTypes FTB 2001) */
const TYPE_ICON: Record<string, string> = {
  'task:custom': 'ftblibrary:icons/color_hsb',
  'task:xp': 'minecraft:item/experience_bottle',
  'task:dimension': 'minecraft:block/nether_portal',
  'task:stat': 'minecraft:item/iron_sword',
  'task:kill': 'minecraft:item/diamond_sword',
  'task:location': 'minecraft:item/compass_00',
  'task:checkmark': 'ftblibrary:icons/accept_gray',
  'task:advancement': 'minecraft:item/wheat',
  'task:observation': 'ftblibrary:icons/art',
  'task:biome': 'minecraft:block/oak_sapling',
  'task:structure': 'minecraft:item/filled_map',
  'task:gamestage': 'ftblibrary:icons/controller',
  'reward:choice': 'ftblibrary:icons/color_rgb',
  'reward:all_table': 'ftblibrary:icons/color_hsb',
  'reward:random': 'ftblibrary:icons/dice',
  'reward:loot': 'ftblibrary:icons/money_bag',
  'reward:command': 'minecraft:block/command_block_back',
  'reward:xp': 'minecraft:item/experience_bottle',
  'reward:xp_levels': 'minecraft:item/experience_bottle',
};

// ---------------------------------------------------------------------------------------- состояние игрока

interface Progress {
  done: (q: Quest) => boolean;
  claim: (q: Quest) => boolean;
  canStart: (q: Quest) => boolean;
}

function progress(all: Map<string, Quest>, done: boolean, state: Record<string, 'done' | 'claim'> = {}): Progress {
  const isDone = (q: Quest) => done || !!state[q.id];
  return {
    done: isDone,
    claim: (q) => state[q.id] === 'claim',
    canStart: (q) => q.deps.every((d) => {
      const dq = all.get(d);
      return !dq || isDone(dq);
    }),
  };
}

// ------------------------------------------------------------------------------------------------- иконки

function itemIcon(a: Assets, id: string): Icon {
  if (a.known(id) === false) return { k: 'image', tex: MISSING_TEX, c: WHITE, tile: 0, u0: 0, v0: 0, u1: 1, v1: 1 };
  return { k: 'item', id };
}

function taskIcon(a: Assets, t: Task): Icon {
  if (t.item?.texture) return parseIcon(t.item.texture);
  if (t.item) return itemIcon(a, t.item.id);
  const s = TYPE_ICON[`task:${t.type}`];
  return s ? parseIcon(s) : { k: 'empty' };
}

function rewardIcon(a: Assets, r: Reward): Icon {
  if (r.item?.texture) return parseIcon(r.item.texture);
  if (r.item) return itemIcon(a, r.item.id);
  const s = TYPE_ICON[`reward:${r.type}`];
  return s ? parseIcon(s) : { k: 'empty' };
}

function questIcon(a: Assets, q: Quest): Icon {
  if (q.icon?.texture) return parseIcon(q.icon.texture);
  if (q.icon) return itemIcon(a, q.icon.id);
  const t = q.tasks[0];
  return t ? taskIcon(a, t) : { k: 'empty' };
}

export function chapterIcon(a: Assets, c: Chapter): Icon {
  if (c.icon?.texture) return parseIcon(c.icon.texture);
  if (c.icon) return itemIcon(a, c.icon.id);
  const q = c.quests.find((x) => !x.deps.length) ?? c.quests[0];
  return q ? questIcon(a, q) : { k: 'empty' };
}

/** Картинка главы как Icon (ImageIcon для `….png`, спрайт атласа иначе) */
function imageIcon(im: ChapterImage): Icon {
  return parseIcon(im.image);
}

// ------------------------------------------------------------------------------------------------- текст

/**
 * Строка книги → куски, как читает FTB Quests (text.ts): `&`-коды (цвет не сбрасывает жирность), `&#RRGGBB`,
 * JSON-текст со шрифтом. Подстановки: ключ перевода — строкой перевода, `{open_url}` — её текстом, картинка и
 * разрыв страницы — не текст.
 */
function T(a: Assets, s: string, color: number): Run[] {
  const base = color & 0xffffff;
  const out: Run[] = [];
  for (const sp of parseLine(s)) {
    let text = sp.text;
    if (sp.raw) {
      const r = sp.raw;
      if (/^\{@pagebreak\}$/i.test(r) || /^\{image:/i.test(r)) continue;
      const url = r.match(/^\{open_url:.*?\btext:(.*)\}$/);
      if (url) text = url[1];
      else if (/^\{[^{}"]*\}$/.test(r)) text = a.lang(r.slice(1, -1), r);
      else text = jsonPlain(a, r);
    }
    out.push({ text, color: sp.color ? rgbOf(sp.color) : base, bold: sp.bold, italic: sp.italic, underline: sp.underline, strike: sp.strike, obf: sp.obf, font: sp.font });
  }
  return out;
}

/** JSON-текст, который Студия не разбирает (наведение, перевод): хотя бы его слова */
function jsonPlain(a: Assets, r: string): string {
  const str = (m: string) => {
    try {
      return JSON.parse(`"${m}"`) as string;
    } catch {
      return m;
    }
  };
  return [...r.matchAll(/"(text|translate)"\s*:\s*"((?:[^"\\]|\\.)*)"/g)].map((m) => (m[1] === 'translate' ? a.lang(str(m[2]), str(m[2])) : str(m[2]))).join('');
}

function questTitle(a: Assets, q: Quest): string {
  const t = (q.shown ?? q.title).trim();
  if (t) return t;
  const it = q.tasks.find((x) => x.item)?.item;
  if (it) return a.itemName(it.id) + (it.count > 1 && q.tasks.length === 1 ? '' : '');
  const k = q.tasks[0];
  if (k) return k.title || a.lang(`ftbquests.task.ftbquests.${k.type}`, k.type);
  return a.lang('ftbquests.unnamed', 'Unnamed');
}

// ----------------------------------------------------------------------------------------------- раскладка

interface Placed {
  q?: Quest;
  im?: ChapterImage;
  /** точки GUI, уже со сдвигом панели */
  x: number;
  y: number;
  w: number;
  h: number;
}

interface Layout {
  panel: { x: number; y: number; w: number; h: number };
  quests: Placed[];
  images: Placed[];
  bs: number;
}

/** QuestPanel.updateMinMax / alignWidgets / resetScroll */
export function layout(f: Frame, a: Assets, ch: Chapter, v: View, showImage: (im: ChapterImage) => boolean): Layout {
  const gw = f.gw, gh = f.gh;
  const panel = { x: 20, y: 1, w: gw - 40, h: gh - 2 };
  const spacing = themeNum(a.theme, 'quest_spacing', 1);
  const bs = (v.zoom * 3) / 2;
  const bp = (v.zoom * spacing) / 4;
  const imgs = (ch.images ?? []).filter(showImage).sort((x, y) => x.order - y.order);
  const pos: { x: number; y: number; w: number; h: number; q?: Quest; im?: ChapterImage }[] = [
    ...imgs.map((im) => ({ x: im.x, y: im.y, w: im.width, h: im.height, im })),
    ...ch.quests.map((q) => ({ x: q.x, y: q.y, w: q.size || 1, h: q.size || 1, q })),
  ];
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const p of pos) {
    minX = Math.min(minX, p.x - p.w / 2);
    minY = Math.min(minY, p.y - p.h / 2);
    maxX = Math.max(maxX, p.x + p.w / 2);
    maxY = Math.max(maxY, p.y + p.h / 2);
  }
  if (minX === Infinity) minX = minY = maxX = maxY = 0;
  minX -= 40;
  minY -= 30;
  maxX += 40;
  maxY += 30;
  const sw = (maxX - minX) * (bs + bp), sh = (maxY - minY) * (bs + bp);
  const scrollX = (sw - panel.w) / 2 - v.pan[0];
  const scrollY = (sh - panel.h) / 2 - v.pan[1];
  const ox = panel.x + Math.trunc(-scrollX), oy = panel.y + Math.trunc(-scrollY);
  const placed = pos.map((p) => {
    const x = (p.x - minX - p.w / 2) * (bs + bp) + bp / 2 + (bp * (p.w - 1)) / 2;
    const y = (p.y - minY - p.h / 2) * (bs + bp) + bp / 2 + (bp * (p.h - 1)) / 2;
    return { q: p.q, im: p.im, x: ox + Math.round(x), y: oy + Math.round(y), w: Math.round(bs * p.w), h: Math.round(bs * p.h) };
  });
  return { panel, quests: placed.filter((p) => p.q), images: placed.filter((p) => p.im), bs };
}

const inside = (m: [number, number] | null, x: number, y: number, w: number, h: number) => !!m && m[0] >= x && m[1] >= y && m[0] < x + w && m[1] < y + h;

// ------------------------------------------------------------------------------------------------- экран

export function render(f: Frame, book: Book, v: View, a: Assets): Drawn {
  const ch = book.chapters[v.chapter];
  const notes: string[] = [];
  const hits: Hit[] = [];
  let tooltip: Run[][] | null = null;
  const th = a.theme;
  const lost = new Set<string>();
  const ctx: IconCtx = { tex: a.tex, item: a.item, missing: (id) => lost.add(id) };
  const gw = f.gw, gh = f.gh;
  const viewing = !!v.quest;
  const mouse = v.mouse;
  // мышь не «видит» то, что под окном квеста
  let mouseScreen = mouse;

  // --- QuestScreen.drawBackground
  drawIcon(f, ctx, themeIcon(th, 'background'), 0, 0, gw, gh);
  const border = themeColor(th, 'widget_border', 0xff1b1d1e);
  const wbg = themeColor(th, 'widget_background', 0x44000000);
  f.rect(19, 1, 1, gh - 2, border);
  f.rect(1, 1, 18, gh - 2, wbg);
  f.rect(gw - 20, 1, 1, gh - 2, border);
  f.rect(gw - 19, 1, 18, gh - 2, wbg);
  if (!ch) {
    hollowRect(f, 0, 0, gw, gh, border, false);
    return { hits, tooltip, notes };
  }

  const all = new Map<string, Quest>();
  for (const c of book.chapters) for (const q of c.quests) all.set(q.id, q);
  const pr = progress(all, v.done, v.state);
  const showImage = (im: ChapterImage) => !im.dev && (!im.dependency || (all.get(im.dependency) ? pr.done(all.get(im.dependency)!) : true));

  // окно квеста раскладываем заранее: мышь над ним не трогает холст
  const vq = v.quest ? all.get(v.quest) ?? null : null;
  const view = vq ? viewLayout(f, a, vq) : null;
  if (view && inside(mouse, view.x, view.y, view.w, view.h)) mouseScreen = null;
  const chW = chapterPanelWidth(a, book, pr);
  const chOpen = v.chapters && !viewing;
  if (chOpen && inside(mouse, 0, 0, chW, gh)) mouseScreen = null;

  // --- QuestPanel
  const L = layout(f, a, ch, v, showImage);
  const P = L.panel;
  const overPanel = inside(mouseScreen, P.x, P.y, P.w, P.h);
  f.pushClip(P.x, P.y, P.w, P.h);
  // слой BACKGROUND: картинки главы
  let hoverImage: ChapterImage | null = null;
  for (const p of L.images) {
    const im = p.im!;
    let icon = imageIcon(im);
    const col = (im.color & 0xffffff) >>> 0;
    if (col !== 0xffffff || im.alpha < 255) icon = withColor(icon, ((im.alpha << 24) | col) >>> 0);
    f.push();
    if (im.corner) {
      f.translate(p.x, p.y);
      f.rotate((im.rotation * Math.PI) / 180);
      f.scaleBy(p.w, p.h);
      drawIcon(f, ctx, icon, 0, 0, 1, 1);
    } else {
      f.translate(Math.trunc(p.x + p.w / 2), Math.trunc(p.y + p.h / 2));
      f.rotate((im.rotation * Math.PI) / 180);
      f.scaleBy(p.w / 2, p.h / 2);
      drawIcon(f, ctx, icon, -1, -1, 2, 2);
    }
    f.pop();
    // FTB видит мышь над картинкой, только если у неё есть щелчок (ChapterImageButton.checkMouseOver)
    if (overPanel && im.click && inside(mouseScreen, p.x, p.y, p.w, p.h)) hoverImage = im;
    hits.push({ kind: 'image', id: String((ch.images ?? []).indexOf(im)), x: p.x, y: p.y, w: p.w, h: p.h });
  }
  // мышь над квестом
  let hoverQuest: Quest | null = null;
  if (overPanel) for (const p of L.quests) if (inside(mouseScreen, p.x, p.y, p.w, p.h)) hoverQuest = p.q!;
  if (hoverQuest) hoverImage = null;

  // линии зависимостей (QuestPanel.drawOffsetBackground)
  const lineId = spriteOrPng(themeRaw(th, 'dependency_line_texture') ?? 'ftbquests:textures/gui/dependency.png');
  const lineTex = a.tex(lineId);
  if (!lineTex && L.quests.some((p) => p.q!.deps.length)) lost.add(lineId);
  const lw = (v.zoom * themeNum(th, 'dependency_line_thickness', 0.17)) / 4 * 3;
  const byId = new Map(L.quests.map((p) => [p.q!.id, p]));
  const hideLines = (q: Quest) => q.hideLines || !!ch.hideLines;
  const selected = vq;
  for (const p of L.quests) {
    const q = p.q!;
    if (hideLines(q) && hoverQuest !== q) continue;
    const unavailable = !pr.canStart(q);
    const complete = !unavailable && pr.done(q);
    let c = complete ? themeColor(th, 'dependency_line_completed_color', 0xff64dc64) : themeColor(th, 'dependency_line_uncompleted_color', 0xb4cca3a3);
    if (unavailable) c = withAlphaC(c, Math.max(30, Math.floor(alphaOf(c) / 2)));
    for (const d of q.deps) {
      const dp = byId.get(d);
      if (!dp || dp.q === selected || q === selected) continue;
      line(f, lineTex, p, dp, lw, c, c, 0);
    }
  }
  for (const p of L.quests) {
    const q = p.q!;
    if (hideLines(q)) continue;
    for (const d of q.deps) {
      const dp = byId.get(d);
      if (!dp) continue;
      if (dp.q === selected || dp.q === hoverQuest) {
        const c = themeColor(th, 'dependency_line_required_for_color', 0xff00c8c8 /* как в теме */);
        line(f, lineTex, p, dp, lw, c, c, 0);
      } else if (q === selected || q === hoverQuest) {
        const c = themeColor(th, 'dependency_line_requires_color', 0xff00c8c8);
        line(f, lineTex, p, dp, lw, c, c, 0);
      }
    }
  }

  // кнопки квестов
  for (const p of L.quests) {
    const q = p.q!;
    drawQuest(f, a, ctx, ch, book, q, p, pr, q === hoverQuest, q === selected, L.bs);
    hits.push({ kind: 'quest', id: q.id, x: p.x, y: p.y, w: p.w, h: p.h });
  }
  f.popClip();

  // --- ChapterPanel
  if (chOpen) {
    f.z = 300; // ChapterPanel.Z_LEVEL
    drawChapters(f, a, ctx, book, v, chW, hits, mouse, pr);
    f.z = 0;
  } else {
    // ExpandChaptersButton
    drawIcon(f, ctx, parseIcon('ftbquests:textures/gui/arrow_collapsed.png'), Math.trunc((20 - 12) / 2), Math.trunc((gh - 12) / 2), 12, 12);
    hits.push({ kind: 'strip', id: '', x: 0, y: 0, w: 20, h: gh });
  }

  // --- OtherButtonsPanelBottom: настройки игрока
  {
    const x = gw - 20, y = gh - 18 - 1;
    tabButton(f, ctx, th, themeIcon(th, 'prefs_icon'), x, y, inside(mouseScreen, x, y, 20, 18));
    hits.push({ kind: 'tab', id: 'prefs', x, y, w: 20, h: 18 });
  }
  // --- OtherButtonsPanelTop: собрать награды, автозакрепление, клавиши, вики
  {
    const icons: Icon[] = [themeIcon(th, 'collect_rewards_icon'), themeIcon(th, 'pin_icon_off'), parseIcon('ftblibrary:icons/info_gray')];
    if ((themeRaw(th, 'wiki_url') ?? '-') !== '-') icons.push(themeIcon(th, 'wiki_icon'));
    icons.forEach((ic, i) => {
      tabButton(f, ctx, th, ic, gw - 20, 1 + i * 18, inside(mouseScreen, gw - 20, 1 + i * 18, 20, 18));
      hits.push({ kind: 'tab', id: String(i), x: gw - 20, y: 1 + i * 18, w: 20, h: 18 });
    });
    // CollectRewardsButton: есть незабранные награды — значок в углу
    if ([...all.values()].some(pr.claim)) {
      f.z = 200;
      drawIcon(f, ctx, themeIcon(th, 'alert_icon'), gw - 20 + 10, 1, 10, 10);
      f.z = 0;
    }
  }

  // --- drawForeground
  hollowRect(f, 0, 0, gw, gh, border, false);

  // --- окно квеста
  if (view) {
    // BaseScreen: модальное окно на z 10, под ним затемнение 0xA0202020; ViewQuestPanel.extraZlevel = 300
    f.z = 9.95;
    f.rect(0, 0, gw, gh, 0xa0202020);
    f.z = 310;
    const t = drawView(f, a, ctx, book, vq!, view, pr, mouse, hits);
    f.z = 0;
    if (t) tooltip = t;
  }

  // --- подсказки
  if (!tooltip) {
    if (hoverQuest) {
      const lines: Run[][] = [];
      for (const s of questTitle(a, hoverQuest).split('\n')) if (s) lines.push(T(a, s, 0xffffff));
      if (hoverQuest.subtitle) lines.push(T(a, hoverQuest.subtitle, 0xaaaaaa).map((r) => (r.color === 0xaaaaaa ? r : r)));
      tooltip = lines;
    } else if (hoverImage && hoverImage.hover.some((l) => l)) {
      tooltip = hoverImage.hover.map((s) => T(a, s, 0xffffff));
    } else if (chOpen && mouse) {
      tooltip = null;
    }
  }
  if (tooltip && mouse && !v.deferTooltip) {
    f.z = 950; // TooltipList.zOffset
    drawTooltip(f, a.font, tooltip, mouse[0], mouse[1]);
    f.z = 0;
  }
  if (a.font.unsupported.length) notes.push(`шрифт: ${[...new Set(a.font.unsupported)].join(', ')}`);
  if (lost.size) notes.push(...[...lost].sort());
  return { hits, tooltip, notes };
}

const spriteOrPng = (s: string) => (s.endsWith('.png') ? s.split(';')[0].trim() : spriteTexture(s.split(';')[0].trim()));

/** QuestPanel.renderConnection: лента от центра квеста к центру зависимости, текстура вдоль, цвет к концу ×3/4 */
function line(f: Frame, tex: Tex | null, from: Placed, to: Placed, s: number, c: Argb, c1: Argb, mu: number) {
  const sx = from.x + from.w / 2, sy = from.y + from.h / 2;
  const ex = to.x + to.w / 2, ey = to.y + to.h / 2;
  const len = Math.hypot(ex - sx, ey - sy);
  if (!len) return;
  const end = (((c1 >>> 24) & 255) << 24 | (Math.floor((((c1 >> 16) & 255) * 3) / 4) << 16) | (Math.floor((((c1 >> 8) & 255) * 3) / 4) << 8) | Math.floor(((c1 & 255) * 3) / 4)) >>> 0;
  f.push();
  f.translate(sx, sy);
  f.rotate(Math.atan2(ey - sy, ex - sx));
  const u = len / s / 2 + mu;
  // вершины: (0,-s) (len,-s) (len,s) (0,s)
  if (tex) f.quad([0, -s, len, -s, len, s, 0, s], [u, 0, mu, 0, mu, 1, u, 1], [c, end, end, c], tex);
  else f.quad([0, -s, len, -s, len, s, 0, s], null, [c, end, end, c], null);
  f.pop();
}

function shapeIcons(name: string) {
  const s = (part: string): Icon => ({ k: 'image', tex: `ftbquests:textures/shapes/${name}/${part}.png`, c: WHITE, tile: 0, u0: 0, v0: 0, u1: 1, v1: 1 });
  return { shape: s('shape'), background: s('background'), outline: s('outline') };
}

export const shapeOf = (book: Book, ch: Chapter, q: Quest) => q.shape || ch.defaultShape || book.defaultShape || 'circle';

/** QuestButton.draw */
function drawQuest(f: Frame, a: Assets, ctx: IconCtx, ch: Chapter, book: Book, q: Quest, p: Placed, pr: Progress, hover: boolean, viewed: boolean, bs: number) {
  const th = a.theme;
  const { x, y, w, h } = p;
  let outline = themeColor(th, 'quest_not_started_color', 0x96ffffff);
  let corner: Icon = { k: 'empty' };
  const canStart = pr.canStart(q);
  if (canStart) {
    if (pr.done(q)) {
      corner = themeIcon(th, pr.claim(q) ? 'alert_icon' : 'check_icon');
      outline = themeColor(th, 'quest_completed_color', 0xc856ff56);
    }
  } else outline = themeColor(th, 'quest_locked_color', 0xff999999);
  const name = shapeOf(book, ch, q);
  const sh = shapeIcons(name);
  const draws = name !== 'none';
  if (draws) {
    drawIcon(f, ctx, withColor(sh.shape, DARK_GRAY), x, y, w, h);
    drawIcon(f, ctx, withColor(sh.background, withAlphaC(WHITE, 150)), x, y, w, h);
    drawIcon(f, ctx, withColor(sh.outline, outline), x, y, w, h);
  }
  const icon = questIcon(a, q);
  if (icon.k !== 'empty') {
    const s = (w * 2) / 3;
    f.push();
    f.translate(x + (w - s) / 2, y + (h - s) / 2);
    f.scaleBy(s, s);
    drawIcon(f, ctx, icon, 0, 0, 1, 1);
    f.pop();
  }
  if (viewed) {
    const col = withAlphaC(WHITE, 190);
    drawIcon(f, ctx, withColor(sh.outline, col), x, y, w, h);
    drawIcon(f, ctx, withColor(sh.background, col), x, y, w, h);
  }
  let lock = false;
  if (!canStart) {
    if (draws) drawIcon(f, ctx, withColor(sh.shape, withAlphaC(BLACK, 100)), x, y, w, h);
    lock = true;
  }
  if (hover) drawIcon(f, ctx, withColor(sh.shape, withAlphaC(WHITE, 100)), x, y, w, h);
  if (corner.k !== 'empty') {
    const s = (w / 8) * 3;
    f.push();
    f.translate(x + w - s, y);
    f.scaleBy(s, s);
    drawIcon(f, ctx, corner, 0, 0, 1, 1);
    f.pop();
  }
  if (lock) {
    const s = Math.trunc((w / 8) * 3);
    drawIcon(f, ctx, themeIcon(th, 'lock_icon'), x + w - s, y + h - 1 - s, s, s);
  }
  void bs;
}

function tabButton(f: Frame, ctx: IconCtx, th: Theme, icon: Icon, x: number, y: number, hover: boolean) {
  drawIcon(f, ctx, icon, x + 2, y + 1, 16, 16);
  if (hover) f.rect(x + 1, y, 18, 18, themeColor(th, 'widget_background', 0x44000000));
}

// ---------------------------------------------------------------------------------------------- список глав

/** ChapterPanel.alignWidgets: ширина по самой длинной строке (ModpackButton +36, глава +20, +7 в группе, +16 под «!») */
function chapterPanelWidth(a: Assets, book: Book, pr: Progress): number {
  let wd = 100;
  const title = book.title || a.lang('ftbquests.file', 'Quests');
  wd = Math.max(wd, a.font.width(T(a, title, 0)) + 36);
  for (const g of book.groups) wd = Math.min(Math.max(wd, a.font.width(T(a, g.shown ?? g.title, 0)) + 20), 800);
  for (const c of book.chapters) {
    const extra = (c.group ? 7 : 0) + (c.quests.some(pr.claim) || !c.quests.length ? 16 : 0);
    wd = Math.min(Math.max(wd, a.font.width(T(a, c.shown ?? c.title, 0)) + 20 + extra), 800);
  }
  return wd;
}

/** QuestObject.getProgressColor главы: всё пройдено / начато / нет */
function chapterColor(th: Theme, c: Chapter, pr: Progress): Argb {
  if (c.quests.length && c.quests.every(pr.done)) return themeColor(th, 'quest_completed_color', 0xff56ff56);
  if (c.quests.some(pr.done)) return themeColor(th, 'quest_started_color', 0xff00ffff);
  return WHITE;
}

function drawChapters(f: Frame, a: Assets, ctx: IconCtx, book: Book, v: View, wd: number, hits: Hit[], mouse: [number, number] | null, pr: Progress) {
  const th = a.theme;
  const gh = f.gh;
  drawIcon(f, ctx, themeIcon(th, 'context_menu'), 0, 0, wd, gh);
  f.pushClip(0, 0, wd, gh);
  let y = 0;
  // ModpackButton
  {
    const h = 18;
    const hov = inside(mouse, 0, y, wd, h);
    if (hov) f.rect(1, y + 1, wd - 2, h - 2, withAlphaC(WHITE, 40));
    drawIcon(f, ctx, themeIcon(th, 'modpack_icon'), 2, y + 3, 12, 12);
    a.font.draw(f, T(a, book.title || a.lang('ftbquests.file', 'Quests'), hov ? 0xffffff : 0xaaaaaa), 16, y + 5, hov ? WHITE : 0xffaaaaaa);
    f.rect(0, y + h - 1, wd, 1, themeColor(th, 'widget_border', 0xff1b1d1e));
    drawIcon(f, ctx, themeIcon(th, 'pin_icon_off'), wd - 16, y + 3, 12, 12);
    y += h;
  }
  const order = [...book.chapters].map((c, i) => ({ c, i })).sort((p, q) => p.c.order - q.c.order);
  const groups = new Map<string, { c: Chapter; i: number }[]>();
  for (const e of order) {
    const g = e.c.group || '';
    if (!groups.has(g)) groups.set(g, []);
    groups.get(g)!.push(e);
  }
  const drawCh = (e: { c: Chapter; i: number }, xOff: number) => {
    const h = 14;
    const hov = inside(mouse, 0, y, wd, h);
    if (e.i === v.chapter) {
      f.gradient(1, y, wd - 2, h, themeColor(th, 'selected_chapter_highlight_1', 0x60999999), themeColor(th, 'selected_chapter_highlight_2', 0x28999999));
      hollowRect(f, 1, y, wd - 2, h, withAlphaC(GRAY, 192), false);
    } else if (hov) f.rect(1, y, wd - 2, h, withAlphaC(WHITE, 40));
    const base = chapterColor(th, e.c, pr);
    const col = hov ? base : dim(base);
    drawIcon(f, ctx, chapterIcon(a, e.c), 2 + xOff, y + 1, 12, 12);
    a.font.draw(f, T(a, e.c.shown ?? e.c.title, col & 0xffffff), 16 + xOff, y + 3, (col | 0xff000000) >>> 0);
    if (e.c.quests.some(pr.claim)) drawIcon(f, ctx, themeIcon(th, 'alert_icon'), wd - 12, y + 3, 8, 8);
    hits.push({ kind: 'chapter', id: String(e.i), x: 0, y, w: wd, h });
    y += h;
  };
  for (const e of groups.get('') ?? []) drawCh(e, 0);
  for (const g of book.groups) {
    const list = groups.get(g.id);
    if (!list?.length) continue;
    const h = 18;
    const hov = inside(mouse, 0, y, wd, h);
    if (hov) f.rect(1, y, wd - 2, h, withAlphaC(WHITE, 40));
    drawIcon(f, ctx, withColor(parseIcon('ftbquests:textures/gui/arrow_expanded.png'), hov ? WHITE : 0xffaaaaaa), 3, y + 5, 8, 8);
    a.font.draw(f, T(a, g.shown ?? g.title, hov ? 0xffffff : 0xaaaaaa), 15, y + 5, hov ? WHITE : 0xffaaaaaa);
    y += h;
    for (const e of list) drawCh(e, 7);
  }
  f.popClip();
  hits.push({ kind: 'chapters', id: '', x: 0, y: 0, w: wd, h: gh });
}

/** Color4I.addBrightness(-0.35) */
function dim(c: Argb): Argb {
  const r = ((c >> 16) & 255) / 255, g = ((c >> 8) & 255) / 255, b = (c & 255) / 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b);
  const v = Math.max(0, mx - 0.35);
  if (mx === 0) return c;
  const k = v / mx;
  void mn;
  const to = (x: number) => Math.floor(x * k * 255 + 0.5);
  return ((c & 0xff000000) | (to(r) << 16) | (to(g) << 8) | to(b)) >>> 0;
}

// ---------------------------------------------------------------------------------------------- окно квеста

interface ViewBox {
  x: number;
  y: number;
  w: number;
  h: number;
  title: Run[][];
  titleH: number;
  contentY: number;
  rows: number;
  tasks: { x: number; y: number; t: Task }[];
  rewards: { x: number; y: number; r: Reward }[];
  noTasks: boolean;
  noRewards: boolean;
  text: { runs: Run[][]; y: number; centered: boolean }[];
  textY: number;
}

/** CompactGridLayout(20): позиции кнопок и высота */
function grid(n: number, size: number): { pos: [number, number][]; h: number } {
  const LAYOUTS = [[1], [2], [3], [4], [3, 2], [3, 3], [4, 3], [4, 4], [3, 3, 3], [3, 4, 3], [4, 3, 4], [4, 4, 4], [4, 3, 3, 3], [3, 4, 4, 3], [4, 4, 4, 3], [4, 4, 4, 4]];
  if (!n) return { pos: [], h: 0 };
  if (n > LAYOUTS.length) return { pos: Array.from({ length: n }, (_, i) => [(i % 4) * size, Math.trunc(i / 4) * size]), h: Math.trunc(n / 4) * size };
  const lay = LAYOUTS[n - 1];
  const max = Math.max(...lay);
  const pos: [number, number][] = [];
  lay.forEach((cnt, l) => {
    const o = cnt % 2 === max % 2 ? 0 : Math.trunc(size / 2);
    for (let i = 0; i < cnt; i++) pos.push([o + i * size, l * size]);
  });
  return { pos, h: lay.length * size };
}

function viewLayout(f: Frame, a: Assets, q: Quest): ViewBox {
  const th = a.theme;
  const font = a.font;
  const titleColor = themeColor(th, 'quest_view_title', 0xffaaaaaa) & 0xffffff;
  const titleRuns = T(a, questTitle(a, q), titleColor);
  const title = font.wrap(titleRuns, 500);
  const titleW = Math.min(500, Math.max(150, ...title.map((l) => font.width(l))));
  const titleH = title.length * 9 - 1;
  let w = Math.max(200, titleW + 54);
  const bsize = 18;
  const noTasks = !q.tasks.length, noRewards = !q.rewards.length;
  let ww = bsize;
  if (noTasks) ww = Math.max(ww, font.width(a.lang('ftbquests.gui.no_tasks', 'No tasks')) + 8);
  if (noRewards) ww = Math.max(ww, font.width(a.lang('ftbquests.gui.no_rewards', 'No rewards')) + 8);
  ww = Math.min(140, Math.max(70, ww));
  w = Math.max(w, ww * 2 + 10);
  if (w % 2 === 0) w++;
  const contentY = Math.max(16, titleH + 8);
  const w2 = Math.trunc(w / 2);
  const pw = w2 - 3;
  const gt = noTasks ? { pos: [[0, 0]] as [number, number][], h: bsize } : grid(q.tasks.length, bsize + 2);
  const gr = noRewards ? { pos: [[0, 0]] as [number, number][], h: bsize } : grid(q.rewards.length, bsize + 2);
  const rows = Math.max(gt.h, gr.h);
  const center = (g: { pos: [number, number][]; h: number }, cw: number) => {
    const cwid = Math.max(...g.pos.map((p) => p[0] + cw));
    const tox = Math.trunc((pw - cwid) / 2);
    const toy = Math.trunc((rows - g.h) / 2);
    return g.pos.map(([x, y]) => [x + tox, y + toy] as [number, number]);
  };
  const tw = noTasks ? font.width(a.lang('ftbquests.gui.no_tasks', 'No tasks')) + 8 : bsize + 2;
  const rw = noRewards ? font.width(a.lang('ftbquests.gui.no_rewards', 'No rewards')) + 8 : bsize + 2;
  const tp = center(gt, tw), rp = center(gr, rw);
  const tasks = noTasks ? [] : q.tasks.map((t, i) => ({ x: 2 + tp[i][0], y: 16 + tp[i][1], t }));
  const rewards = noRewards ? [] : q.rewards.map((r, i) => ({ x: w2 + 2 + rp[i][0], y: 16 + rp[i][1], r }));
  // текст: подзаголовок (курсив, серый, по центру), отступ 7, описание (первая страница)
  const tpw = w - 6;
  const text: ViewBox['text'] = [];
  let ty = 0;
  const add = (runs: Run[][], centered: boolean) => {
    text.push({ runs, y: ty, centered });
    ty += Math.max(1, runs.length) * 9 - 1 + 1; // высота поля + промежуток 1
  };
  if (q.subtitle) {
    add(font.wrap(T(a, q.subtitle, 0xaaaaaa).map((r) => ({ ...r, italic: true })), tpw), true);
    ty += 7 + 1;
  }
  for (const line of q.description) {
    if (/^\{@pagebreak\}$/i.test(line.trim())) break;
    if (/^\{image:/i.test(line.trim())) continue;
    add(font.wrap(T(a, line, 0xffffff), tpw), false);
  }
  const hasText = text.length > 0;
  const textH = hasText ? ty - 1 + 2 : 0;
  const textY = 16 + rows + 12;
  const contentH = hasText ? textY + textH : 16 + rows + 40;
  const h = Math.min(hasText ? contentH + titleH + 12 : contentH, f.gh - 10);
  const x = Math.trunc((f.gw - w) / 2), y = Math.trunc((f.gh - h) / 2);
  return { x, y, w, h, title, titleH, contentY, rows, tasks, rewards, noTasks, noRewards, text, textY };
}

function drawView(f: Frame, a: Assets, ctx: IconCtx, book: Book, q: Quest, b: ViewBox, pr: Progress, mouse: [number, number] | null, hits: Hit[]): Run[][] | null {
  const th = a.theme;
  const font = a.font;
  const { x, y, w, h } = b;
  const border = themeColor(th, 'widget_border', 0xff1b1d1e);
  hits.push({ kind: 'view', id: q.id, x, y, w, h });
  // drawBackground
  drawIcon(f, ctx, themeIcon(th, 'quest_view_background'), x, y, w, h);
  const iconSize = Math.min(16, b.titleH + 2);
  drawIcon(f, ctx, questIcon(a, q), x + 4, y + 4, iconSize, iconSize);
  f.rect(x + 1, y + b.contentY, w - 2, 1, themeColor(th, 'quest_view_border', border));
  f.pushClip(x, y, w, h);
  // заголовок
  const titleW = w - 54;
  b.title.forEach((l, i) => font.draw(f, l, x + 27 + Math.trunc(titleW / 2) - Math.trunc(font.width(l) / 2), y + 4 + i * 9, 0xffaaaaaa));
  // закрыть, закрепить
  const cx = x + w - iconSize - 2, px = x + w - iconSize * 2 - 4;
  drawIcon(f, ctx, themeIcon(th, 'close_icon'), cx + 1, y + 4 + 1, iconSize - 2, iconSize - 2);
  drawIcon(f, ctx, themeIcon(th, 'pin_icon_off'), px + 1, y + 4 + 1, iconSize - 2, iconSize - 2);
  hits.push({ kind: 'close', id: '', x: cx, y: y + 4, w: iconSize, h: iconSize });
  // стрелки зависимостей
  const titleCol = themeColor(th, 'quest_view_title', 0xffaaaaaa);
  const dependants = book.chapters.some((c) => c.quests.some((o) => o.deps.includes(q.id)));
  drawIcon(f, ctx, withColor(parseIcon('ftbquests:textures/gui/arrow_left.png'), q.deps.length ? titleCol : border), x + 2, y + b.contentY + 2 + 2, 8, 8);
  drawIcon(f, ctx, withColor(parseIcon('ftbquests:textures/gui/arrow_right.png'), dependants ? titleCol : border), x + w - 13 + 2, y + b.contentY + 2 + 2, 8, 8);
  // «Задачи» / «Награды»
  const cy = y + b.contentY;
  const w2 = Math.trunc(w / 2);
  const tt = a.lang('ftbquests.tasks', 'Tasks'), rt = a.lang('ftbquests.rewards', 'Rewards');
  font.draw(f, tt, x + 2 + Math.trunc((w2 - 3) / 2) - Math.trunc(font.width(tt) / 2), cy + 2 + 2, themeColor(th, 'tasks_text_color', 0xff5555ff));
  font.draw(f, rt, x + w2 + 2 + Math.trunc((w2 - 3) / 2) - Math.trunc(font.width(rt) / 2), cy + 2 + 2, themeColor(th, 'rewards_text_color', 0xffffaa00));
  let tip: Run[][] | null = null;
  const disabled = themeColor(th, 'disabled_text_color', 0xff999999);
  if (b.noTasks) font.draw(f, a.lang('ftbquests.gui.no_tasks', 'No tasks'), x + 2 + Math.trunc((w2 - 3 - font.width(a.lang('ftbquests.gui.no_tasks', 'No tasks')) - 8) / 2) + 4, cy + 16 + 5, disabled);
  if (b.noRewards) font.draw(f, a.lang('ftbquests.gui.no_rewards', 'No rewards'), x + w2 + 2 + Math.trunc((w2 - 3 - font.width(a.lang('ftbquests.gui.no_rewards', 'No rewards')) - 8) / 2) + 4, cy + 16 + 5, disabled);
  const slot = (bx: number, by: number, icon: Icon, label: string, done: boolean, kind: 'task' | 'reward', id: string): boolean => {
    const hov = inside(mouse, bx, by, 20, 20);
    if (hov) drawIcon(f, ctx, themeIcon(th, 'hover_button'), bx, by, 20, 20);
    drawIcon(f, ctx, icon, bx + 2, by + 2, 16, 16);
    if (done) drawIcon(f, ctx, themeIcon(th, 'check_icon'), bx + 20 - 9, by + 1, 8, 8);
    else if (label) {
      f.push();
      f.translate(bx + 19 - font.width(label) / 2, by + 15);
      f.scaleBy(0.5, 0.5);
      font.draw(f, label, 0, 0, WHITE, true);
      f.pop();
    }
    hits.push({ kind, id, x: bx, y: by, w: 20, h: 20 });
    return hov;
  };
  for (const t of b.tasks) {
    const label = t.t.item && t.t.count > 1 ? String(t.t.count) : t.t.type !== 'item' && t.t.count > 1 ? String(t.t.count) : '';
    if (slot(x + t.x, cy + t.y, taskIcon(a, t.t), label, pr.done(q), 'task', t.t.id)) {
      tip = itemTooltip(a, t.t.item?.id ?? null, t.t.title || a.lang(`ftbquests.task.ftbquests.${t.t.type}`, t.t.type), t.t.count);
      // TaskButton: прогресс «0 / 16» тёмно-зелёным, если задачу уже можно выполнять
      if (pr.canStart(q) && t.t.count > 1) tip.push([{ text: `${pr.done(q) ? t.t.count : 0} / ${t.t.count}`, color: 0x00aa00 }]);
    }
  }
  for (const r of b.rewards) {
    const label = r.r.type === 'xp' || r.r.type === 'xp_levels' ? `+${r.r.count}` : r.r.item && r.r.count > 1 ? String(r.r.count) : '';
    if (slot(x + r.x, cy + r.y, rewardIcon(a, r.r), label, pr.done(q), 'reward', r.r.id)) tip = itemTooltip(a, r.r.item?.id ?? null, r.r.title || a.lang(`ftbquests.reward.ftbquests.${r.r.type}`, r.r.type));
  }
  // разделители
  if (b.text.length) {
    f.rect(x + w2, cy, 1, 16 + b.rows + 6, border);
    f.rect(x + 1, cy + 16 + b.rows + 6, w - 2, 1, border);
  } else f.rect(x + w2, cy, 1, Math.min(b.rows + 40, h - b.contentY), border);
  // текст
  const tx = x + 3, tw = w - 6;
  for (const blk of b.text) {
    blk.runs.forEach((l, i) => {
      const lx = blk.centered ? tx + Math.trunc(tw / 2) - Math.trunc(font.width(l) / 2) : tx;
      font.draw(f, l, lx, cy + b.textY + blk.y + i * 9, WHITE);
    });
  }
  f.popClip();
  return tip;
}

/** Подсказка предмета; count > 1 — заголовок задачи «16x Пшеница» (ItemTask.getAltTitle) */
function itemTooltip(a: Assets, id: string | null, fallback: string, count = 1): Run[][] {
  if (!id) return [T(a, fallback, 0xffffff)];
  const lines: Run[][] = [];
  const n = count > 1 ? `${count}x ` : '';
  if (a.known(id) === false) {
    lines.push(T(a, n + id, 0xffffff));
    lines.push(T(a, a.lang('item.ftbquests.missing_item', 'Missing Item'), 0xff5555));
    const m = a.modName('ftbquests');
    if (m) lines.push([{ text: m, color: 0x5555ff, italic: true }]);
    return lines;
  }
  lines.push(T(a, n + a.itemName(id), 0xffffff));
  const m = a.modName(id.split(':')[0]);
  if (m) lines.push([{ text: m, color: 0x5555ff, italic: true }]);
  return lines;
}

// ------------------------------------------------------------------------------------------------ подсказка

/** Подсказка как у Minecraft 1.20.1 (TooltipRenderUtil + DefaultTooltipPositioner); FTB даёт y ≥ 18 */
export function drawTooltip(f: Frame, font: McFont, lines: Run[][], mx: number, myRaw: number) {
  if (!lines.length) return;
  const my = Math.max(myRaw, 18);
  const w = Math.max(...lines.map((l) => font.width(l)));
  const h = lines.length === 1 ? 8 : 8 + 2 + (lines.length - 1) * 10;
  let x = mx + 12, y = my - 12;
  if (x + w > f.gw) x = Math.max(mx - 12 - w, 4);
  if (y + h + 3 > f.gh) y = f.gh - h - 3;
  const bg = 0xf0100010, b1 = 0x505000ff, b2 = 0x5028007f;
  const i = x - 3, j = y - 3, k = w + 6, l = h + 6;
  f.rect(i, j - 1, k, 1, bg);
  f.rect(i, j + l, k, 1, bg);
  f.rect(i, j, k, l, bg);
  f.rect(i - 1, j, 1, l, bg);
  f.rect(i + k, j, 1, l, bg);
  f.gradient(i, j + 1, 1, l - 2, b1, b2);
  f.gradient(i + k - 1, j + 1, 1, l - 2, b1, b2);
  f.rect(i, j, k, 1, b1);
  f.rect(i, j + l - 1, k, 1, b2);
  let ty = y;
  lines.forEach((ln, n) => {
    font.draw(f, ln, x, ty, WHITE, true);
    ty += n === 0 ? 12 : 10;
  });
}

/** Все id текстур и предметов, нужных экрану (чтобы загрузить заранее) */
export function wanted(book: Book, ch: Chapter | undefined, th: Theme, known: (id: string) => boolean | null): { tex: Set<string>; items: Set<string> } {
  const tex = new Set<string>([MISSING_TEX, 'ftbquests:textures/gui/arrow_collapsed.png', 'ftbquests:textures/gui/arrow_expanded.png', 'ftbquests:textures/gui/arrow_left.png', 'ftbquests:textures/gui/arrow_right.png', 'ftblibrary:textures/icons/info_gray.png', 'ftbquests:textures/gui/dependency.png']);
  const items = new Set<string>();
  const icon = (i: Icon) => {
    if (i.k === 'image') tex.add(i.tex);
    else if (i.k === 'item') items.add(i.id);
    else if (i.k === 'part') icon(i.parent);
    else if (i.k === 'pad') icon(i.icon);
    else if (i.k === 'combo') i.list.forEach(icon);
  };
  for (const k of th.props.keys()) {
    if (/icon|background|button|panel|context_menu|slot|scroll_bar|text_box|texture/.test(k)) icon(themeIcon(th, k));
  }
  const dl = themeRaw(th, 'dependency_line_texture');
  if (dl) tex.add(spriteOrPng(dl));
  const fakeA = { known } as unknown as Assets;
  for (const c of book.chapters) {
    icon(chapterIcon(fakeA, c));
    if (c !== ch) continue;
    for (const s of new Set(c.quests.map((q) => shapeOf(book, c, q)))) if (s !== 'none') for (const p of ['shape', 'background', 'outline']) tex.add(`ftbquests:textures/shapes/${s}/${p}.png`);
    for (const im of c.images ?? []) icon(parseIcon(im.image));
    for (const q of c.quests) {
      icon(questIcon(fakeA, q));
      q.tasks.forEach((t) => icon(taskIcon(fakeA, t)));
      q.rewards.forEach((r) => icon(rewardIcon(fakeA, r)));
    }
  }
  return { tex, items };
}

export { alphaOf };
