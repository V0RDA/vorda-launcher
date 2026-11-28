// Значки-награды профиля. Какие выданы и прогресс — говорит сайт (site/lib/profile-badges.mjs: badges, showcase,
// progress в GET profile); здесь — названия, условия и рисунок. Рисунок — пиксель-арт кодом: восьмиугольная медаль 16×16
// с фаской (светлый верх-лево, тёмный низ-право) и значок 10×10 в середине. Никаких картинок-файлов.
// ART — точная копия site/public/shared/badge-art.mjs (сайт рисует те же значки); badges.test.ts сверяет их.
import type { ProfileBadge } from '../bridge';

export type Rarity = 'common' | 'rare' | 'epic' | 'legendary';
export interface BadgeArt {
  /** рамка: обводка, светлая фаска, поле, тёмная фаска */
  frame: [string, string, string, string];
  /** цвета значка: a, b, c, d из сетки */
  ink: Record<'a' | 'b' | 'c' | 'd', string>;
  glyph: string[];
}
export interface BadgeDef {
  id: string;
  title: string;
  /** условие — в подсказке и на странице значков */
  how: string;
  art: BadgeArt;
}

// --- начало копии site/public/shared/badge-art.mjs ---
export const ART: Record<string, { title: string; how: string; frame: [string, string, string, string]; ink: Record<'a' | 'b' | 'c' | 'd', string>; glyph: string[] }> = {
  plus: { title: 'VORDA+', how: 'Подписка VORDA+ действует', frame: ['#ffcf5a', '#5a4214', '#2e220b', '#1a1306'], ink: { a: '#ffd36b', b: '#ff8a3d', c: '#b8741c', d: '#fff2c2' }, glyph: ['..........', '..........', 'd...dd...d', 'a...aa...a', 'aa.aaaa.aa', 'aaaaaaaaaa', 'abaabbaaba', 'aaaaaaaaaa', 'cccccccccc', '..........'] },
  early: { title: 'Первая волна', how: 'Пришёл в VORDA до 2027 года и наиграл час', frame: ['#ff7a59', '#5c2416', '#33140c', '#1c0b06'], ink: { a: '#e8d5c0', b: '#ffffff', c: '#7a5232', d: '#ff7a59' }, glyph: ['..a.......', '..addddd..', '..addddddd', '..addddd..', '..adddddd.', '..a.......', '..a.......', '..a.......', '..a.......', '.ccc......'] },
  hours: { title: 'Часы в игре', how: 'Наиграй 10 часов', frame: ['#d08a52', '#4a2e1a', '#2a1b10', '#160e08'], ink: { a: '#f4f1ea', b: '#ffffff', c: '#2a2f3a', d: '#ff9a4c' }, glyph: ['...aaaa...', '.aaaaaaaa.', '.aaaacaaa.', 'aaaaacaaaa', 'aaaaacaaaa', 'aaaaaccaaa', 'aaaaaaacaa', '.aaaaaaaa.', '.aaaaaaaa.', '...aaaa...'] },
  inviter: { title: 'Позвал друга', how: 'Друг пришёл по твоей ссылке и поиграл', frame: ['#ff8fb1', '#5a2236', '#33131f', '#1c0a11'], ink: { a: '#fff1f5', b: '#ffb3c8', c: '#c4567a', d: '#ff4f7e' }, glyph: ['..........', '..........', 'aaaaaaaaaa', 'abaaaaaaba', 'aabaaaabaa', 'aaabddbaaa', 'aaaaddaaaa', 'aaaaaaaaaa', 'aaaaaaaaaa', '..........'] },
  campfire: { title: 'Хранитель огня', how: '30 дней «Костра» с игрой', frame: ['#ff9a4c', '#5a2c12', '#33190a', '#1c0d05'], ink: { a: '#ff6a2b', b: '#ff9a4c', c: '#6b3f1f', d: '#ffe08a' }, glyph: ['....a.....', '....aa....', '...aaa..a.', '..aabaa.a.', '..abbbaaa.', '.aabdbbaa.', '.abddddba.', '.abddddba.', '..abddba..', 'cccccccccc'] },
  challenger: { title: 'Испытатель', how: 'Пройди испытание VORDA', frame: ['#9cd3ff', '#2a4560', '#172839', '#0c1620'], ink: { a: '#e6f3ff', b: '#9cd3ff', c: '#8a5a2c', d: '#ffd36b' }, glyph: ['........aa', '.......aba', '......aba.', '.....aba..', '.c..aba...', '..caba....', '...cb.....', '..c.c.....', '.d...c....', 'd.........'] },
  builder: { title: 'Сборщик', how: 'Друг принял твою сборку и поиграл', frame: ['#ffb36b', '#55351a', '#30200f', '#1a1108'], ink: { a: '#c98a4b', b: '#e8ab6a', c: '#5a3a1c', d: '#ffd36b' }, glyph: ['..........', '.cccccccc.', 'caaaaaaaac', 'cbbbbbbbbc', 'ccccddcccc', 'caaaddaaac', 'caaaaaaaac', 'caaaaaaaac', 'cccccccccc', '..........'] },
  friends: { title: 'Душа компании', how: '10 друзей, которые играют', frame: ['#6be0c4', '#1d5248', '#112f29', '#091a17'], ink: { a: '#9ff3df', b: '#6be0c4', c: '#1d5248', d: '#ffffff' }, glyph: ['..........', '..bb..aa..', '.bbbbaaaa.', '.bbbbaaaa.', '..bb..aa..', '..........', '.bbbbaaaa.', 'bbbbbaaaaa', 'bbbbbaaaaa', '..........'] },
  quester: { title: 'Искатель', how: '10 заданий недели', frame: ['#e8c38a', '#4e3b22', '#2c2113', '#18120a'], ink: { a: '#f3e2c0', b: '#b98a4e', c: '#6b4a26', d: '#ff7a59' }, glyph: ['..........', '.bbbbbbbb.', 'bcaaaaaacb', '.baaaaaab.', '.bacccaab.', '.baaaaaab.', '.baccddab.', '.baaaaaab.', 'bcaaaaaacb', '.bbbbbbbb.'] },
  veteran: { title: 'Старожил', how: 'Год в VORDA', frame: ['#d9c9a8', '#4a4232', '#29251c', '#16140f'], ink: { a: '#f3dcb0', b: '#ffcf5a', c: '#8a6a3c', d: '#ffffff' }, glyph: ['.cccccccc.', '..aaaaaa..', '..abbbba..', '...abba...', '....aa....', '....aa....', '...a..a...', '..a.bb.a..', '..abbbba..', '.cccccccc.'] },
  telegram: { title: 'Telegram', how: 'Привязал Telegram', frame: ['#5ec8ff', '#1d4a66', '#0f2a3d', '#081723'], ink: { a: '#eaf7ff', b: '#7fd0ff', c: '#3a8fc4', d: '#ffffff' }, glyph: ['..........', '........aa', '......aaba', '....aaabba', '..aaaabbba', 'aaaaabbba.', '..ccabbba.', '...cabba..', '....cba...', '.....c....'] },
  stylist: { title: 'Модник', how: '5 вещей из Мастерской', frame: ['#b79cff', '#3a2a5e', '#211834', '#120d1d'], ink: { a: '#d7c8ff', b: '#ffffff', c: '#6b4fb0', d: '#ffd36b' }, glyph: ['..........', '.aaa..aaa.', 'aaaabbaaaa', 'aaaaaaaaaa', 'aa.aaaa.aa', '...aaaa...', '...acca...', '...aaaa...', '...aaaa...', '..........'] },
  first: { title: 'Новичок', how: 'Пришёл в VORDA', frame: ['#7ff0a8', '#1f5236', '#12301f', '#0a1b11'], ink: { a: '#b7f7c9', b: '#4fd07e', c: '#7a5232', d: '#ffffff' }, glyph: ['..........', '.bb....bb.', 'baab..baab', 'baaab.baab', '.baaabaab.', '..bbbaab..', '....aa....', '....aa....', '..cccccc..', '.cccccccc.'] },
  winter2026: { title: 'Зима 2026', how: 'Участник зимнего события VORDA', frame: ['#bfe6ff', '#2a4a66', '#16283a', '#0b1520'], ink: { a: '#e8f6ff', b: '#ffffff', c: '#7fc4ff', d: '#ffffff' }, glyph: ['....a.....', '.a..a..a..', '..a.a.a...', '...aaa....', 'aaaabaaaa.', '...aaa....', '..a.a.a...', '.a..a..a..', '....a.....', '..........'] },
  discord: { title: 'Discord', how: 'Привязка Discord — скоро', frame: ['#8f9cff', '#2e3470', '#1a1e45', '#0e1028'], ink: { a: '#c9cfff', b: '#5865f2', c: '#1a1e45', d: '#ffffff' }, glyph: ['..........', '..........', '.aaaaaaaa.', 'aaaaaaaaaa', 'aabaaaacaa', 'abbbaacaca', 'aabaaaacaa', 'aaaaaaaaaa', 'aaa....aaa', '.a......a.'] },
};
export const HOURS_FRAME: Record<number, [string, string, string, string]> = {
  10: ['#d08a52', '#4a2e1a', '#2a1b10', '#160e08'],
  50: ['#cfd8e6', '#3c4452', '#222833', '#12151b'],
  100: ['#ffcf5a', '#5a4214', '#2e220b', '#1a1306'],
  500: ['#c59bff', '#40295e', '#241634', '#130b1d'],
};
// --- конец копии ---

/** Порядок — как в каталоге сайта (редкие выше). */
export const BADGES: BadgeDef[] = Object.entries(ART).map(([id, a]) => ({ id, title: a.title, how: a.how, art: { frame: a.frame, ink: a.ink, glyph: a.glyph } }));
const BY_ID = new Map(BADGES.map((b) => [b.id, b]));
export const RARITY: Record<Rarity, string> = { common: 'Обычный', rare: 'Редкий', epic: 'Эпический', legendary: 'Легендарный' };

/** Значок с учётом ступени (часы: рамка бронза → серебро → золото → аметист). */
export function badgeView(def: BadgeDef, got: ProfileBadge | undefined): BadgeDef {
  if (def.id !== 'hours' || !got?.tier) return def;
  const t = got.tier;
  return { ...def, title: `${t} часов`, how: `Наиграл ${t} ч`, art: { ...def.art, frame: HOURS_FRAME[t] ?? HOURS_FRAME[10] } };
}

export interface BadgeRow {
  def: BadgeDef;
  got: ProfileBadge | undefined;
  rarity: Rarity;
  /** прогресс «ещё N» (только свой профиль) */
  have?: number;
  need?: number;
  soon?: boolean;
  closed?: boolean;
}

/** Все значки: свой профиль — полученные сначала, потом остальные с прогрессом; друг — только полученные. */
export function badgeList(p: { badges: ProfileBadge[]; progress?: ProfileBadgeProgress[] }, self: boolean): BadgeRow[] {
  const got = new Map(p.badges.map((b) => [b.id, b]));
  const prog = new Map((p.progress ?? []).map((x) => [x.id, x]));
  const rows: BadgeRow[] = [];
  for (const d of BADGES) {
    const g = got.get(d.id), x = prog.get(d.id);
    if (!g && !self) continue;
    if (!g && self && !x && d.id === 'winter2026') continue; // событие показываем, только если выдано
    if (!g && self && x?.closed) continue; // «Первая волна» уже недоступна
    rows.push({ def: badgeView(d, g), got: g, rarity: (g?.rarity ?? x?.rarity ?? 'common') as Rarity, have: x?.have, need: x?.need, soon: x?.kind === 'soon' || (d.id === 'discord' && !x), closed: x?.closed });
  }
  const rank: Record<Rarity, number> = { legendary: 0, epic: 1, rare: 2, common: 3 };
  return [...rows.filter((r) => r.got).sort((a, b) => rank[a.rarity] - rank[b.rarity]), ...rows.filter((r) => !r.got)];
}

/** Витрина в шапке: выбранные игроком; если не выбирал — 3 самых редких. */
export function showcaseOf(p: { badges: ProfileBadge[]; showcase?: string[] }): BadgeRow[] {
  const all = badgeList(p, false);
  if (p.showcase?.length) return p.showcase.map((id) => all.find((r) => r.def.id === id)).filter((r): r is BadgeRow => !!r);
  return all.slice(0, 3);
}

export interface ProfileBadgeProgress {
  id: string;
  rarity?: string;
  kind?: string;
  have?: number;
  need?: number;
  closed?: boolean;
}

export const badgeDef = (id: string) => BY_ID.get(id);

/** Пиксели медали 16×16: [x, y, цвет]. Рамка-восьмиугольник с фаской, значок 10×10 со сдвигом 3. */
export function badgePixels(art: BadgeArt): [number, number, string][] {
  const N = 16;
  const inside = (x: number, y: number) => {
    if (x < 0 || y < 0 || x >= N || y >= N) return false;
    const cx = Math.min(x, N - 1 - x), cy = Math.min(y, N - 1 - y);
    return cx + cy >= 3; // срезанные углы по 3 клетки
  };
  const edge = (x: number, y: number) => inside(x, y) && (!inside(x - 1, y) || !inside(x + 1, y) || !inside(x, y - 1) || !inside(x, y + 1));
  const out: [number, number, string][] = [];
  const [edgeC, hi, base, lo] = art.frame;
  for (let y = 0; y < N; y++)
    for (let x = 0; x < N; x++) {
      if (!inside(x, y)) continue;
      let c = base;
      if (edge(x, y)) c = edgeC;
      else if (edge(x - 1, y) || edge(x, y - 1)) c = hi;
      else if (edge(x + 1, y) || edge(x, y + 1)) c = lo;
      out.push([x, y, c]);
    }
  art.glyph.forEach((row, gy) =>
    [...row].forEach((ch, gx) => {
      if (ch !== '.') out.push([gx + 3, gy + 3, art.ink[ch as 'a' | 'b' | 'c' | 'd']]);
    }),
  );
  return out;
}
