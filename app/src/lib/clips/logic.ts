// Галерея «Моменты»: чистые функции для карточек и окна монтажа (тесты — logic.test.ts).
import type { IconName } from '../icons/icons';
import type { BeatStyle, MomentItem, MomentKind } from '../bridge/clips';

export const KIND: Record<MomentKind, { label: string; icon: IconName; tone: string }> = {
  boss: { label: 'Босс', icon: 'crown', tone: 'warn' },
  rare_kill: { label: 'Трофей', icon: 'trophy', tone: 'accent' },
  death: { label: 'Эпичная смерть', icon: 'fire', tone: 'danger' },
  find: { label: 'Находка', icon: 'sparkles', tone: 'ok' },
  advancement: { label: 'Испытание', icon: 'star', tone: 'accent' },
  record: { label: 'Рекорд', icon: 'gauge', tone: 'ok' },
  manual: { label: 'Момент', icon: 'camera', tone: 'muted' },
};

export const STYLES: { id: BeatStyle; label: string; hint: string }[] = [
  { id: 'auto', label: 'Авто', hint: 'по типу момента' },
  { id: 'pulse', label: 'Пульс', hint: '128 BPM' },
  { id: 'drift', label: 'Дрейф', hint: '100 BPM, мягкий' },
  { id: 'epic', label: 'Эпик', hint: '140 BPM, плотный' },
];

/** 1536 → «1,5 КБ», 3_400_000 → «3,2 МБ». */
export function bytes(n: number): string {
  if (!Number.isFinite(n) || n < 1024) return `${Math.max(0, Math.round(n || 0))} Б`;
  const units = ['КБ', 'МБ', 'ГБ'];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toLocaleString('ru-RU', { maximumFractionDigits: v < 10 ? 1 : 0 })} ${units[i]}`;
}

/** «сегодня, 18:45», «вчера, 09:03», «12 ноября». */
export function when(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  const time = d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(now) - day(d)) / 86_400_000);
  if (diff === 0) return `сегодня, ${time}`;
  if (diff === 1) return `вчера, ${time}`;
  return d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', ...(d.getFullYear() !== now.getFullYear() ? { year: 'numeric' } : {}) });
}

/** Доля занятого места 0..1 и подпись «1,2 ГБ из 2 ГБ». */
export function usage(used: number, limit: number): { share: number; text: string } {
  const share = limit > 0 ? Math.min(1, used / limit) : 0;
  return { share, text: `${bytes(used)} из ${bytes(limit)}` };
}

export type Filter = 'all' | 'ready' | 'pinned';

export function filtered(items: MomentItem[], f: Filter): MomentItem[] {
  if (f === 'ready') return items.filter((i) => i.rendered);
  if (f === 'pinned') return items.filter((i) => i.pinned);
  return items;
}

/** Подпись для ролика: одна строка, до 60 знаков, без управляющих символов. */
export function cleanCaption(text: string): string {
  return text
    .replace(/[\u0000-\u001f\u007f]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 60);
}

/** Код «Приглашения по ссылке»: 10 знаков из букв и цифр (UUID старых приглашений не подходит). */
export function validInvite(code: string | null | undefined): code is string {
  return !!code && /^[A-Za-z0-9_-]{4,16}$/.test(code);
}

export function footerText(code: string | null | undefined): string {
  return validInvite(code) ? `playvorda.ru/i/${code}` : 'playvorda.ru';
}
