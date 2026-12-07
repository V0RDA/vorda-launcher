// Студия: quests — общее для полей текста книги (RichText): что умеет версия, шрифты сборки, куда можно сослаться,
// свои стили автора (localStorage, на всех сборках) и тема текста книги, применённая последней (по сборке).
import { getContext, setContext } from 'svelte';
import { STYLE_PRESETS, type Style, type StylePreset, type TextCaps } from './text';

export interface LinkTarget {
  id: string;
  name: string;
  kind: 'quest' | 'chapter';
  /** глава квеста (для подписи) */
  where?: string;
}

export interface TextEnv {
  slug: string;
  caps: TextCaps;
  /** шрифты сборки `ns:имя` (null — ещё грузятся или ядро не умеет) */
  fonts: string[] | null;
  links: LinkTarget[];
  /** фон, на котором текст виден в игре (для проверки читаемости) */
  bg: number;
  /** акцент темы текста книги, если тема выбрана */
  accent: StylePreset | null;
  /** свой шрифт добавлен — перечитать список */
  onfont?: (id: string) => void;
}

const KEY = Symbol('quests-text');
const NONE: TextEnv = { slug: '', caps: { hex: true, json: true, fonts: false, links: false }, fonts: null, links: [], bg: 0x212121, accent: null };

export const setTextEnv = (get: () => TextEnv) => setContext(KEY, get);
export const useTextEnv = (): (() => TextEnv) => getContext<(() => TextEnv) | undefined>(KEY) ?? (() => NONE);

// ------------------------------------------------------------------------------------------------ свои стили

const OWN = 'vorda.studio.quests.styles';
const store = () => (typeof localStorage === 'undefined' ? null : localStorage);

function loadOwn(): StylePreset[] {
  try {
    const v = JSON.parse(store()?.getItem(OWN) ?? '[]');
    return Array.isArray(v) ? v.filter((p) => p && typeof p.name === 'string' && p.style && typeof p.style === 'object').map((p) => ({ id: String(p.id), name: p.name, style: p.style as Style, own: true })) : [];
  } catch {
    return [];
  }
}

export const ownStyles = $state<{ list: StylePreset[] }>({ list: loadOwn() });

export function saveOwnStyle(name: string, style: Style): void {
  const st = { ...style };
  delete st.link;
  const p: StylePreset = { id: `own${Date.now().toString(36)}`, name: name.trim().slice(0, 40) || 'Мой стиль', style: st, own: true };
  ownStyles.list = [...ownStyles.list.filter((x) => x.name !== p.name), p];
  store()?.setItem(OWN, JSON.stringify(ownStyles.list));
}

export function dropOwnStyle(id: string): void {
  ownStyles.list = ownStyles.list.filter((x) => x.id !== id);
  store()?.setItem(OWN, JSON.stringify(ownStyles.list));
}

export const allStyles = (env: TextEnv): StylePreset[] => [...STYLE_PRESETS, ...(env.accent ? [env.accent] : []), ...ownStyles.list];

// ------------------------------------------------------------------------------------------------ тема текста книги

const themeKey = (slug: string) => `vorda.studio.quests.texttheme.${slug}`;
const chosen = $state<Record<string, string | null>>({});
/** Тема текста книги, применённая последней в этой сборке (её акцент — в готовых стилях) */
export function textThemeOf(slug: string): string | null {
  return slug in chosen ? chosen[slug] : (store()?.getItem(themeKey(slug)) ?? null);
}
export function rememberTextTheme(slug: string, id: string) {
  chosen[slug] = id;
  store()?.setItem(themeKey(slug), id);
}

// ------------------------------------------------------------------------------------------------ шрифты

/** Ванильные шрифты: id → название по-русски */
export const VANILLA_FONTS: Record<string, string> = {
  'minecraft:uniform': 'Ровный (Unicode)',
  'minecraft:alt': 'Руны стола зачарований',
  'minecraft:illageralt': 'Письмо иллагеров',
};

export const fontName = (id: string) => VANILLA_FONTS[id] ?? id.replace(/^vorda_studio:/, 'свой: ');
