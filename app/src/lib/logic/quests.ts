// Задания недели: что показать первым и куда вести игрока, чтобы выполнить задание.
import type { Quest } from '../bridge/types';
import type { IconName } from '../icons/icons';

export type QuestState = 'ready' | 'active' | 'done';

export function questState(q: Quest): QuestState {
  if (q.claimed) return 'done';
  return q.progress >= q.goal ? 'ready' : 'active';
}

/** Порядок: можно забрать → ближе к концу → получено */
export function sortQuests(list: Quest[]): Quest[] {
  const rank = { ready: 0, active: 1, done: 2 } as const;
  return list.slice().sort((a, b) => rank[questState(a)] - rank[questState(b)] || b.progress / b.goal - a.progress / a.goal);
}

/** Куда вести, чтобы выполнить: по смыслу задания (сайт отдаёт только название) */
export interface QuestGo {
  label: string;
  icon: IconName;
  to: 'play' | 'friends' | 'workshop' | 'packs' | 'worlds' | 'party';
}
export function questGo(title: string): QuestGo {
  const t = title.toLowerCase();
  if (/друг|позов|пригла/.test(t)) return { label: 'Позвать друга', icon: 'userPlus', to: 'friends' };
  if (/пати/.test(t)) return { label: 'Создать пати', icon: 'party', to: 'party' };
  if (/мастерск|примерь|скин|плащ|надень/.test(t)) return { label: 'В Мастерскую', icon: 'shirt', to: 'workshop' };
  if (/установ|постав|сборк[уи] из каталога|новую сборку/.test(t)) return { label: 'Выбрать сборку', icon: 'packs', to: 'packs' };
  if (/мир vorda|сервер|миры/.test(t)) return { label: 'Открыть миры', icon: 'worlds', to: 'worlds' };
  return { label: 'Играть', icon: 'play', to: 'play' };
}

/** Сколько ещё можно получить на этой неделе */
export function rewardLeft(list: Quest[]): number {
  const sum = list.filter((q) => !q.claimed).reduce((s, q) => s + q.reward, 0);
  // все задания недели платят из общего недельного лимита (сайт: QUEST_WEEKLY_CAP, в ответе — solo.left):
  // «можно получить ещё 177», когда лимита осталось 2, — обещание, которого сайт не выполнит
  const cap = list.find((q) => q.solo)?.solo;
  return cap && Number.isFinite(cap.left) ? Math.min(sum, Math.max(0, cap.left)) : sum;
}

/** Через сколько дней обновятся (понедельник 00:00) */
export function daysToReset(now = new Date()): number {
  return 7 - ((now.getDay() + 6) % 7);
}

/** Уровни каталога заданий (docs/quests/README.md): подпись и цвет */
export const TIER: Record<NonNullable<Quest['tier']>, { name: string; color: string }> = {
  common: { name: 'Лёгкое', color: '#9aa4b2' },
  rare: { name: 'Обычное', color: '#5bb8ff' },
  epic: { name: 'Сложное', color: '#b07cff' },
  legendary: { name: 'Эпическое', color: '#ffb547' },
  mythic: { name: 'Испытание', color: '#ff6b5b' },
};

/** Значки правил мира задания — чтобы до старта было видно, во что ввязываешься */
export function questRules(q: Quest): { icon: IconName; label: string; hint: string }[] {
  const r = q.rules ?? {};
  const out: { icon: IconName; label: string; hint: string }[] = [];
  if (r.hardcore) out.push({ icon: 'fire', label: 'Хардкор', hint: 'Одна жизнь: умер — мир заново' });
  if (r.difficulty === 'hard') out.push({ icon: 'shield', label: 'Сложно', hint: 'Сложность «сложно» с начала' });
  if (r.maxMinutes) out.push({ icon: 'clock', label: r.maxMinutes >= 60 && r.maxMinutes % 60 === 0 ? `${r.maxMinutes / 60} ч` : `${r.maxMinutes} мин`, hint: 'Таймер идёт с создания мира, по часам сервера' });
  if (r.deaths === 0) out.push({ icon: 'heart', label: 'Без смертей', hint: 'Ни одной смерти в мире задания' });
  if (r.flags?.includes('noArmor')) out.push({ icon: 'lock', label: 'Без брони', hint: 'Ни разу не надевать броню' });
  if (r.forbid?.length) out.push({ icon: 'lock', label: 'С запретом', hint: 'Что-то нельзя использовать — смотри описание' });
  if (r.preset === 'amplified') out.push({ icon: 'globe', label: 'Горы', hint: 'Мир «Увеличенный»' });
  else if (r.preset === 'large_biomes') out.push({ icon: 'globe', label: 'Большие биомы', hint: 'Биомы в 16 раз больше' });
  else if (r.preset === 'superflat') out.push({ icon: 'globe', label: 'Плоский мир', hint: 'Суперплоский мир' });
  if (q.coop || (r.players ?? 0) >= 2) out.push({ icon: 'friends', label: `Вместе · ${Math.max(2, r.players ?? 2)}`, hint: 'Нужны друзья в одном мире (VORDA Link)' });
  return out;
}

/** Прогресс для показа: расстояния — в км, остальное как есть */
export function questNumbers(q: Quest): { cur: string; goal: string } {
  const d = q.show && q.show > 1 ? q.show : 1;
  const f = (n: number) => (d > 1 ? (Math.round((n / d) * 10) / 10).toString().replace('.', ',') : String(n));
  return { cur: f(Math.min(q.progress, q.goal)), goal: f(q.goal) + (q.unit ? ` ${q.unit}` : '') };
}
