import { describe, expect, it } from 'vitest';
import { recReason, questLeft } from './nowStrip';

const base = { genres: ['rpg' as const], friendsPlaying: [], phrase: 'Фраза', downloads: 1 };

describe('полоса «Сейчас»: почему это здесь', () => {
  it('по любимому жанру', () => {
    expect(recReason(base, { liked: ['rpg'], fit: 'good' })).toEqual({ why: 'Совет: ты любишь «RPG»', fit: 'Потянет твой ПК с запасом' });
  });
  it('по друзьям, если жанр не совпал', () => {
    const r = recReason({ ...base, friendsPlaying: [{ id: 'u', nick: 'lisichka', avatar: 'fox' }] }, { liked: [], fit: 'maybe' });
    expect(r.why).toBe('Совет: в неё играет lisichka');
    expect(r.fit).toBe('Пойдёт, но впритык для твоего ПК');
  });
  it('без оценки ПК — фраза сборки', () => {
    expect(recReason(base, { liked: [], fit: 'unknown' }).fit).toBe('Фраза');
  });
  it('задание', () => {
    expect(questLeft({ progress: 2, goal: 5 })).toBe('сделано 2 из 5');
    expect(questLeft({ progress: 5, goal: 5 })).toBe('можно забрать награду');
  });
});
