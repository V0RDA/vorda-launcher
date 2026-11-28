// L25 (OWNER 22.11, скрин 23): «Подобрать с VORDA AI» без ввода текста. Игрок кликает карточки — во что играть,
// с кем, сложность, размер; ПК учитывается сам. Здесь: варианты карточек, структурированный запрос для VORDA AI
// и ранжирование сборок каталога со значками «почему» (иконки вместо абзацев).
import type { IconName } from '../icons/icons';
import type { AiPick, AiPickAnswers, Genre, PackSummary, SystemInfo } from '../bridge/types';
import { fitFor } from './filters';
import { plural } from './text';

export type PickTheme = AiPickAnswers['play'][number];
export interface PickOption<T extends string> {
  id: T;
  label: string;
  icon: IconName;
  /** Короткая подпись под карточкой */
  hint: string;
  /** Цвет карточки-иконки (с кем / сложность / размер) */
  tone?: string;
}
export interface ThemeOption extends PickOption<PickTheme> {
  /** Тема каталога, к которой ближе всего */
  genre: Genre | null;
  /** Слова в описании сборки, которые говорят «это оно» */
  words: RegExp;
}

export const PICK_THEMES: ThemeOption[] = [
  { id: 'magic', label: 'Магия', icon: 'wand', hint: 'Заклинания и чары', genre: 'rpg', words: /маги|заклин|колду|чар|ars|iron'?s spell/i },
  { id: 'tech', label: 'Техника', icon: 'settings', hint: 'Заводы и механизмы', genre: 'technology', words: /техн|завод|механ|create|mekanism|автомат|индустр/i },
  { id: 'adventure', label: 'Приключения', icon: 'map', hint: 'Подземелья и походы', genre: 'rpg', words: /приключ|подземел|исслед|путеш|данж|руин/i },
  { id: 'bosses', label: 'Боссы', icon: 'sword', hint: 'Сильные противники', genre: 'rpg', words: /босс|cataclysm|рейд|сраж/i },
  { id: 'survival', label: 'Выживание', icon: 'pickaxe', hint: 'Голод, холод, опасность', genre: 'survival', words: /выжив|голод|жажд|сурв/i },
  { id: 'cozy', label: 'Уют', icon: 'mug', hint: 'Ферма, дом, деревня', genre: 'cozy', words: /уют|ферм|деревн|строит|поселен|кулинар/i },
  { id: 'horror', label: 'Хоррор', icon: 'skull', hint: 'Страшно по-настоящему', genre: 'horror', words: /хоррор|страш|ужас|монстр/i },
  { id: 'space', label: 'Космос', icon: 'globe', hint: 'Ракеты и планеты', genre: null, words: /космос|планет|ракет|galacticraft|ad astra|звёзд/i },
  { id: 'skyblock', label: 'Скайблок', icon: 'island', hint: 'Остров в небе', genre: 'skyblock', words: /скай|остров|sky/i },
  { id: 'pokemon', label: 'Покемоны', icon: 'pokeball', hint: 'Лови и собирай', genre: 'pokemon', words: /покемон|pixelmon|cobblemon/i },
];

export const PICK_WITH: PickOption<AiPickAnswers['with']>[] = [
  { id: 'solo', label: 'Один', icon: 'user', hint: 'В своём темпе', tone: '#5b8def' },
  { id: 'duo', label: 'Вдвоём', icon: 'heart', hint: 'С другом или подругой', tone: '#e0679a' },
  { id: 'group', label: 'Компанией', icon: 'friends', hint: '3 и больше', tone: '#3fb68b' },
];

export const PICK_LEVEL: PickOption<AiPickAnswers['difficulty']>[] = [
  { id: 'calm', label: 'Спокойно', icon: 'sun', hint: 'Без нервов', tone: '#e3b341' },
  { id: 'medium', label: 'Средне', icon: 'shield', hint: 'Есть вызов', tone: '#c07a4a' },
  { id: 'hard', label: 'Хардкор', icon: 'fire', hint: 'Каждая ошибка дорогая', tone: '#e5534b' },
];

export const PICK_SIZE: PickOption<AiPickAnswers['size']>[] = [
  { id: 'light', label: 'Лёгкая', icon: 'bolt', hint: 'Быстро грузится, мало модов', tone: '#56b8e6' },
  { id: 'big', label: 'Большая', icon: 'layers', hint: 'Сотни модов, надолго', tone: '#9b7be3' },
];

const MAX_THEMES = 3;
/** Выбор темы: до трёх, повторный клик снимает. */
export function toggleTheme(list: PickTheme[], id: PickTheme): PickTheme[] {
  if (list.includes(id)) return list.filter((x) => x !== id);
  return list.length >= MAX_THEMES ? [...list.slice(1), id] : [...list, id];
}

const label = <T extends string>(list: PickOption<T>[], id: T) => list.find((x) => x.id === id)?.label.toLowerCase() ?? id;

/** Темы каталога для ядра (catalog_recommend) из выбранных карточек. */
export function pickGenres(a: Pick<AiPickAnswers, 'play'>): Genre[] {
  return [...new Set(a.play.map((t) => PICK_THEMES.find((x) => x.id === t)?.genre).filter((g): g is Genre => !!g))];
}

/**
 * Структурированный запрос к VORDA AI из выбранных карточек: блок <pick>{JSON}</pick> + та же мысль словами
 * (сайт разбирает блок — site/lib/pick-request.mjs; старый сервер прочитает фразу).
 */
export function pickPrompt(a: AiPickAnswers, sys?: Pick<SystemInfo, 'ramMb' | 'cpuThreads'> | null): string {
  const pick = { v: 1, play: a.play, with: a.with, difficulty: a.difficulty, size: a.size, ...(sys?.ramMb ? { pc: { ramMb: sys.ramMb, threads: sys.cpuThreads } } : {}), ...(a.note?.trim() ? { note: a.note.trim().slice(0, 300) } : {}) };
  const themes = a.play.map((t) => PICK_THEMES.find((x) => x.id === t)?.label.toLowerCase() ?? t).join(', ');
  const words = `Подбери 3 сборки: ${themes || 'что угодно'}; играть ${label(PICK_WITH, a.with)}; сложность — ${label(PICK_LEVEL, a.difficulty)}; ${a.size === 'light' ? 'лёгкая сборка' : 'большая сборка'}${sys?.ramMb ? `; на ПК ${Math.round(sys.ramMb / 1024)} ГБ памяти` : ''}.${pick.note ? ` ${pick.note}` : ''}`;
  return `<pick>${JSON.stringify(pick)}</pick>\n${words}`;
}

const COOP = /друз|компан|кооп|вместе|сервер|мультипл|вдво/i;
const HARD = /хардкор|одн(ой|у) жизн|сложн|выжив|опасн|парир/i;
const CALM = /уют|спокой|расслаб|ферм|строит|мирн/i;

/** Темы, которые сборка закрывает (по теме каталога и словам в описании). */
function themesOf(p: PackSummary, a: AiPickAnswers): ThemeOption[] {
  const text = `${p.name} ${p.phrase}`;
  return PICK_THEMES.filter((t) => a.play.includes(t.id) && (t.words.test(text) || (t.genre !== null && t.genre !== 'rpg' && p.genres.includes(t.genre))));
}

export function scorePack(p: PackSummary, a: AiPickAnswers, sys: SystemInfo | null): number {
  const text = `${p.name} ${p.phrase}`;
  let s = themesOf(p, a).length * 4;
  if (a.play.some((t) => PICK_THEMES.find((x) => x.id === t)?.genre === 'rpg') && p.genres.includes('rpg')) s += 1;
  if (a.with !== 'solo' && (COOP.test(text) || p.friendsPlaying.length)) s += 2;
  if (a.difficulty === 'hard') s += HARD.test(text) ? 3 : 0;
  if (a.difficulty === 'calm') s += CALM.test(text) ? 2 : HARD.test(text) ? -3 : 0;
  const mods = p.modCount ?? 0;
  if (a.size === 'light') s += mods && mods <= 150 ? 2 : mods > 250 ? -2 : 0;
  if (a.size === 'big') s += mods >= 150 ? 2 : mods && mods < 60 ? -2 : 0;
  const fit = fitFor(p, sys);
  s += fit === 'good' ? 2 : fit === 'maybe' ? 0 : fit === 'bad' ? -6 : 0;
  if (p.installable) s += 1;
  return s;
}

/** Значки «почему» — иконки и 1–2 слова, не абзацы. До четырёх. */
export function badgesFor(p: PackSummary, a: AiPickAnswers, sys: SystemInfo | null): NonNullable<AiPick['badges']> {
  const text = `${p.name} ${p.phrase}`;
  const out: NonNullable<AiPick['badges']> = themesOf(p, a).map((t) => ({ icon: t.icon, label: t.label }));
  if (a.with !== 'solo' && (COOP.test(text) || p.friendsPlaying.length)) out.push({ icon: 'friends', label: p.friendsPlaying.length ? 'Друзья играют' : a.with === 'duo' ? 'Вдвоём' : 'Компанией' });
  if (a.difficulty === 'hard' && HARD.test(text)) out.push({ icon: 'fire', label: 'Хардкор' });
  if (a.difficulty === 'calm' && CALM.test(text)) out.push({ icon: 'sun', label: 'Спокойно' });
  if (p.modCount) out.push(a.size === 'light' && p.modCount <= 150 ? { icon: 'bolt', label: 'Лёгкая' } : { icon: 'layers', label: `${p.modCount} ${plural(p.modCount, ['мод', 'мода', 'модов'])}` });
  const fit = fitFor(p, sys);
  if (fit === 'good') out.push({ icon: 'check', label: 'Потянет ПК' });
  else if (fit === 'maybe') out.push({ icon: 'memory', label: 'Впритык' });
  return out.slice(0, 4);
}

/** Три лучшие сборки под выбор. Тяжёлые для ПК — только если других нет. Без дублей по названию. */
export function rankPicks(packs: PackSummary[], a: AiPickAnswers, sys: SystemInfo | null, limit = 3): AiPick[] {
  const seen = new Set<string>();
  return packs
    .filter((p) => !seen.has(p.name.toLowerCase()) && seen.add(p.name.toLowerCase()))
    .map((p, i) => ({ p, i, s: scorePack(p, a, sys) }))
    .sort((x, y) => y.s - x.s || x.i - y.i)
    .slice(0, limit)
    .map(({ p }) => {
      const badges = badgesFor(p, a, sys);
      return { pack: p, reason: badges.map((b) => b.label).join(' · ') || p.phrase, badges };
    });
}

/** Слова из необязательного «Хочешь уточнить?» → дополнительные темы (как раньше по свободному тексту). */
export function themesFromNote(note: string): PickTheme[] {
  return PICK_THEMES.filter((t) => t.words.test(note)).map((t) => t.id);
}

/** Примеры запросов под полем «опиши словами»: один клик — готовый выбор (владелец 27.11). */
export const PICK_EXAMPLES: { label: string; play: PickTheme[]; with: AiPickAnswers['with']; difficulty: AiPickAnswers['difficulty']; size: AiPickAnswers['size'] }[] = [
  { label: 'Магия и боссы вдвоём', play: ['magic', 'bosses'], with: 'duo', difficulty: 'medium', size: 'big' },
  { label: 'Уютная ферма без нервов', play: ['cozy'], with: 'solo', difficulty: 'calm', size: 'light' },
  { label: 'Хардкор-выживание с друзьями', play: ['survival', 'horror'], with: 'group', difficulty: 'hard', size: 'big' },
  { label: 'Техника и космос', play: ['tech', 'space'], with: 'solo', difficulty: 'medium', size: 'big' },
  { label: 'Скайблок на вечер', play: ['skyblock'], with: 'solo', difficulty: 'calm', size: 'light' },
];

/** Выбор одной строкой: «Магия + Боссы · вдвоём · средне · большая». Пусто — если ничего не выбрано. */
export function pickSummary(a: AiPickAnswers): string {
  const themes = a.play.map((t) => PICK_THEMES.find((x) => x.id === t)?.label ?? t).join(' + ');
  if (!themes && !a.note?.trim()) return '';
  return [themes || `«${a.note!.trim().slice(0, 40)}»`, label(PICK_WITH, a.with), label(PICK_LEVEL, a.difficulty), label(PICK_SIZE, a.size)].join(' · ');
}
