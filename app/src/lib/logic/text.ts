// Тексты: короткая фраза карточки, проверка на «AI-слоп», числа и время по-русски.

/** Слова и обороты, которых не должно быть в описаниях (ТЗ §3). */
const SLOP = [
  'погрузит',
  'невероятн',
  'эпичн',
  'захватывающ',
  'уникальн',
  'незабываем',
  'потрясающ',
  'окунит',
  'окунуть',
  'бескрайн',
  'волшебный мир приключений',
  'для тех, кому',
  'для тех, кто',
  'есть повод',
];

export function hasSlop(text: string): boolean {
  const t = text.toLowerCase();
  return SLOP.some((w) => t.includes(w));
}

export const PHRASE_MAX = 90;

const TAIL_WORDS = new Set(['и', 'а', 'но', 'или', 'с', 'в', 'на', 'для', 'по', 'к', 'от', 'из', 'за', 'что', 'чтобы', 'это', '—', '-']);

/**
 * Одна фраза до 90 знаков из описания каталога: убираем «Название:»,
 * берём первое предложение, срезаем оборот «для тех, кому…», обрезаем по слову.
 */
export function shortPhrase(description: string, name = ''): string {
  let t = description.trim();
  if (name && t.toLowerCase().startsWith(name.toLowerCase() + ':')) t = t.slice(name.length + 1).trim();
  const first = t.match(/^.+?[.!?](\s|$)/);
  t = (first ? first[0] : t).trim().replace(/[.!?]+$/, '');
  // \b не работает с кириллицей — граница слова задаётся пробелом
  t = t.replace(/\s*(для тех|тем),?\s+(кому|кто)(\s.*)?$/i, '');
  t = t.replace(/,\s*$/, '');
  if (t.length > PHRASE_MAX) {
    const words = t.slice(0, PHRASE_MAX + 1).split(/\s+/);
    words.pop();
    while (words.length > 1 && TAIL_WORDS.has(words[words.length - 1].toLowerCase())) words.pop();
    t = words.join(' ').replace(/[,;:—-]+$/, '');
  }
  return t.charAt(0).toUpperCase() + t.slice(1);
}

/** Склонение: plural(5, ['мод', 'мода', 'модов']) → 'модов'. */
export function plural(n: number, forms: [string, string, string]): string {
  const a = Math.abs(n) % 100;
  const b = a % 10;
  if (a > 10 && a < 20) return forms[2];
  if (b > 1 && b < 5) return forms[1];
  if (b === 1) return forms[0];
  return forms[2];
}

export function nfmt(n: number): string {
  return new Intl.NumberFormat('ru-RU').format(n);
}

/** 1 234 567 → «1,2 млн» */
export function compact(n: number): string {
  if (n >= 1e6) return (Math.round(n / 1e5) / 10).toString().replace('.', ',') + ' млн';
  if (n >= 1e3) return Math.round(n / 1e3) + ' тыс.';
  return String(n);
}

/** Время в игре: 0 → «ещё не играл», 45 → «45 мин», 130 → «2 ч 10 мин», 3000 → «50 ч». */
export function playTime(minutes: number): string {
  if (minutes <= 0) return 'ещё не играл';
  if (minutes < 60) return `${minutes} мин`;
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  if (h >= 20 || m === 0) return `${h} ч`;
  return `${h} ч ${m} мин`;
}

export function relTime(ts: number | null, now = Date.now()): string {
  if (!ts) return 'ещё не запускалась';
  const s = Math.max(0, Math.floor((now - ts) / 1000));
  if (s < 60) return 'только что';
  if (s < 3600) return `${Math.floor(s / 60)} мин назад`;
  if (s < 86400) return `${Math.floor(s / 3600)} ч назад`;
  if (s < 172800) return 'вчера';
  const d = Math.floor(s / 86400);
  return `${d} ${plural(d, ['день', 'дня', 'дней'])} назад`;
}

export function gb(mb: number): string {
  const v = Math.round((mb / 1024) * 10) / 10;
  return `${String(v).replace('.', ',')} ГБ`;
}

export function clock(d: Date, h24 = true): string {
  const h = d.getHours();
  const m = String(d.getMinutes()).padStart(2, '0');
  if (h24) return `${String(h).padStart(2, '0')}:${m}`;
  return `${h % 12 || 12}:${m} ${h < 12 ? 'AM' : 'PM'}`;
}
