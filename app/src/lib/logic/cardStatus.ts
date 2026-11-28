// Один понятный статус-чип на карточке сборки вместо красной строки внизу (волна 3).
// Порядок важности: ставится → нужна починка → в игре → не запустится → может не запуститься
// → обновление → готова. «Может не запуститься» — только если сборка уже вылетала (L10, 22.11). Для каталога — «потянет ли ПК».
import type { Fit } from '../bridge/types';
import { shownLevel } from './verdict';

/** Начало текста ошибки «закрытые автором моды» (bridge/tauri.ts): чинить нечего — нужно скачать вручную (жалоба игрока, 22.11). */
export const MANUAL_ERROR = 'Скачай вручную';

export type ChipKind = 'ok' | 'warn' | 'bad' | 'busy' | 'info';
export interface StatusChip {
  kind: ChipKind;
  label: string;
  hint: string;
}

export interface CardState {
  status: 'ready' | 'installing' | 'update' | 'error' | 'running' | 'catalog';
  verdict?: 'ok' | 'warning' | 'fatal' | null;
  verdictText?: string | null;
  progress?: number | null;
  error?: string | null;
  fit?: Fit;
  /** L10: эта сборка вылетала (последний свой запуск закончился крашем). Без этого warning не пугает игрока */
  crashed?: boolean;
}

export function cardStatus(s: CardState): StatusChip | null {
  if (s.status === 'installing') return { kind: 'busy', label: `Ставим ${Math.round((s.progress ?? 0) * 100)}%`, hint: 'Скачиваем моды и игру — можно заниматься другим' };
  if (s.status === 'error' && s.error?.startsWith(MANUAL_ERROR)) return { kind: 'bad', label: 'Скачай вручную', hint: s.error };
  if (s.status === 'error') return { kind: 'bad', label: 'Нужна починка', hint: s.error ?? 'Часть файлов не скачалась' };
  if (s.status === 'running') return { kind: 'ok', label: 'В игре', hint: 'Сборка сейчас запущена' };
  // L10: warning без вылета — не «Может не запуститься», а «Готова к запуску» (ни разу не запускали — тоже)
  const quiet = s.verdict === 'warning' && !s.crashed;
  const level = shownLevel(s.verdict, s.crashed);
  if (level === 'fatal') return { kind: 'bad', label: 'Не запустится', hint: s.verdictText ?? 'Ядро нашло проблему с модами' };
  if (level === 'warning') return { kind: 'warn', label: 'Может не запуститься', hint: s.verdictText ? `Игра уже вылетала: ${s.verdictText}` : 'Игра уже вылетала — VORDA AI подскажет, что поправить' };
  if (s.status === 'update') return { kind: 'info', label: 'Есть обновление', hint: 'Автор выпустил новую версию сборки' };
  if (s.status === 'catalog') {
    if (s.fit === 'good') return { kind: 'ok', label: 'Потянет твой ПК', hint: 'Памяти и процессора хватает с запасом' };
    if (s.fit === 'maybe') return { kind: 'warn', label: 'Впритык для ПК', hint: 'Пойдёт, но лучше закрыть браузер перед игрой' };
    if (s.fit === 'bad') return { kind: 'bad', label: 'Тяжело для ПК', hint: 'Памяти может не хватить — будут вылеты' };
    return null;
  }
  if (level === 'ok') return { kind: 'ok', label: 'Готова к запуску', hint: quiet ? 'Есть мелкие замечания — обычно не мешают' : 'Моды на месте, конфликтов нет' };
  return null;
}
