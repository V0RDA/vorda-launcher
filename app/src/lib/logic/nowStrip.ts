// Полоса «Сейчас» на главной (волна 3): у каждой карточки — строка «почему это здесь».
// Раньше «Cave Factory — Потянет твой ПК» было непонятно: что это и зачем мне.
import type { Fit, Genre, PackSummary, Quest } from '../bridge/types';
import { GENRES } from './filters';

const FIT_TEXT: Record<Fit, string> = {
  good: 'Потянет твой ПК с запасом',
  maybe: 'Пойдёт, но впритык для твоего ПК',
  bad: 'Тяжеловата для твоего ПК',
  unknown: '',
};

/** Почему VORDA советует эту сборку и потянет ли её ПК */
export function recReason(p: Pick<PackSummary, 'genres' | 'friendsPlaying' | 'phrase' | 'downloads'>, o: { liked: Genre[]; fit: Fit }): { why: string; fit: string } {
  const g = p.genres.find((x) => o.liked.includes(x));
  const label = g ? GENRES.find((x) => x.id === g)?.label : null;
  const why = label
    ? `Совет: ты любишь «${label}»`
    : p.friendsPlaying.length
      ? `Совет: в неё играет ${p.friendsPlaying[0].nick}${p.friendsPlaying.length > 1 ? ` и ещё ${p.friendsPlaying.length - 1}` : ''}`
      : 'Совет: популярная сейчас сборка';
  return { why, fit: FIT_TEXT[o.fit] || p.phrase };
}

/** «3 из 5» — сколько сделано в задании */
export function questLeft(q: Pick<Quest, 'progress' | 'goal'>): string {
  return q.progress >= q.goal ? 'можно забрать награду' : `сделано ${q.progress} из ${q.goal}`;
}
