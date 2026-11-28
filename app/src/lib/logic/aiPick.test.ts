import { describe, expect, it } from 'vitest';
import type { AiPickAnswers, PackSummary, SystemInfo } from '../bridge/types';
import { PICK_EXAMPLES, PICK_THEMES, badgesFor, pickGenres, pickPrompt, pickSummary, rankPicks, themesFromNote, toggleTheme } from './aiPick';

const pack = (id: string, phrase: string, extra: Partial<PackSummary> = {}): PackSummary => ({
  id,
  name: id,
  phrase,
  genres: [],
  loader: 'Forge',
  version: '1.20.1',
  versions: ['1.20.1'],
  modCount: 200,
  ru: true,
  cover: null,
  author: '',
  downloads: null,
  effect: 'none' as PackSummary['effect'],
  minRamMb: 6144,
  installable: true,
  friendsPlaying: [],
  fit: 'good',
  ...extra,
});
const sys = { ramMb: 16384, cpuThreads: 12 } as SystemInfo;
const answers = (a: Partial<AiPickAnswers> = {}): AiPickAnswers => ({ play: ['magic'], with: 'solo', difficulty: 'medium', size: 'big', ...a });

describe('L25: подбор карточками', () => {
  it('до трёх тем, повторный клик снимает', () => {
    expect(toggleTheme([], 'magic')).toEqual(['magic']);
    expect(toggleTheme(['magic'], 'magic')).toEqual([]);
    expect(toggleTheme(['magic', 'tech', 'cozy'], 'space')).toEqual(['tech', 'cozy', 'space']);
  });

  it('запрос к AI собран из карточек: блок <pick> и та же мысль словами, с ПК', () => {
    const q = pickPrompt(answers({ play: ['magic', 'bosses'], with: 'duo', difficulty: 'hard', note: '  без OptiFine ' }), sys);
    const json = JSON.parse(/<pick>(.*)<\/pick>/.exec(q)![1]);
    expect(json).toEqual({ v: 1, play: ['magic', 'bosses'], with: 'duo', difficulty: 'hard', size: 'big', pc: { ramMb: 16384, threads: 12 }, note: 'без OptiFine' });
    expect(q).toMatch(/магия, боссы; играть вдвоём; сложность — хардкор; большая сборка; на ПК 16 ГБ/);
  });

  it('темы каталога для ядра и темы из необязательного текста', () => {
    expect(pickGenres({ play: ['magic', 'bosses', 'tech', 'space'] })).toEqual(['rpg', 'technology']);
    expect(themesFromNote('хочу космос и заводы')).toEqual(['tech', 'space']);
  });

  it('подбор: подходящее по теме выше, тяжёлое для ПК — ниже, три без дублей', () => {
    const list = [
      pack('Farm', 'Уютная ферма и деревня', { genres: ['cozy'], modCount: 90 }),
      pack('Mage', 'Колдуешь и бьёшь боссов'),
      pack('Heavy Mage', 'Магия и заклинания', { fit: 'bad' }),
      pack('Tech', 'Заводы на Create', { genres: ['technology'] }),
      pack('Mage', 'Дубль по названию'),
    ];
    const r = rankPicks(list, answers({ play: ['magic', 'bosses'] }), sys);
    expect(r.map((x) => x.pack.name)).toEqual(['Mage', 'Tech', 'Farm']);
    expect(r[0].badges!.map((b) => b.label)).toEqual(['Магия', 'Боссы', '200 модов', 'Потянет ПК']);
    expect(r[0].reason).toBe('Магия · Боссы · 200 модов · Потянет ПК');
  });

  it('значки: вдвоём, хардкор, лёгкая, впритык — коротко и не больше четырёх', () => {
    const p = pack('Wild', 'Хардкор с друзьями на одну жизнь', { modCount: 80, fit: 'maybe', genres: ['survival'] });
    const b = badgesFor(p, answers({ play: ['survival'], with: 'duo', difficulty: 'hard', size: 'light' }), sys);
    expect(b.map((x) => x.label)).toEqual(['Выживание', 'Вдвоём', 'Хардкор', 'Лёгкая']);
    expect(b.every((x) => x.label.split(' ').length <= 2)).toBe(true);
  });

  it('спокойно — хардкорные сборки уходят вниз', () => {
    const r = rankPicks([pack('Hard', 'Хардкор и выживание'), pack('Calm', 'Уютное строительство')], answers({ play: [], difficulty: 'calm' }), sys, 2);
    expect(r[0].pack.name).toBe('Calm');
  });
});

describe('экран подбора одной страницей (владелец 27.11)', () => {
  it('примеры под полем — настоящие темы; выбор одной строкой; пусто — пустая строка', () => {
    const ids = PICK_THEMES.map((t) => t.id);
    for (const ex of PICK_EXAMPLES) {
      expect(ex.play.length).toBeGreaterThan(0);
      expect(ex.play.every((t) => ids.includes(t)), ex.label).toBe(true);
    }
    expect(pickSummary({ play: ['magic', 'bosses'], with: 'duo', difficulty: 'medium', size: 'big' })).toBe('Магия + Боссы · вдвоём · средне · большая');
    expect(pickSummary({ play: [], with: 'solo', difficulty: 'calm', size: 'light', note: 'хочу драконов' })).toBe('«хочу драконов» · один · спокойно · лёгкая');
    expect(pickSummary({ play: [], with: 'solo', difficulty: 'calm', size: 'light' })).toBe('');
  });
});
