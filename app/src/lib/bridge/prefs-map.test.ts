import { describe, expect, it } from 'vitest';
import type { Preferences } from './types';
import { DEFAULT_PREFS_UI } from '../state/defaults';
import { prefsFromCore, prefsToCore } from './prefs-map';

// Каждый контрол раздела «Настройки» и все его значения
const CONTROLS: { [K in keyof Preferences]?: Preferences[K][] } = {
  memoryAuto: [true, false],
  memoryMb: [2048, 4096, 6144, 8192, 12288, 14336],
  closeOnLaunch: [true, false],
  javaPath: [null, 'C:\\Program Files\\Java\\jdk-21\\bin\\javaw.exe'],
  accent: ['copper', 'patina', 'amethyst', 'frost'],
  gfx: ['auto', 'beauty', 'balance', 'low'],
  motion: ['system', 'full', 'reduced'],
  cardEffects: [true, false],
  windowSize: ['1280x720', '1366x768', '1390x930', '1440x900', '1920x1080'],
  keyHints: [true, false],
  clock24: [true, false],
  gameFullscreen: [true, false],
  boost: [true, false],
  discreteGpu: [true, false],
  vordaMod: [true, false],
  autoRussian: [true, false],
  autoOpenWorld: [true, false],
  gameWidth: [640, 1600, 1920, 7680],
  gameHeight: [480, 900, 1080, 4320],
  sleepEnabled: [true, false],
  sfx: [true, false],
  sfxVolume: [0, 1, 50, 99, 100],
  music: [true, false],
  musicVolume: [0, 35, 100],
  dnd: [true, false],
  shareActivity: [true, false],
  storagePath: ['D:\\VORDA', 'C:\\VORDA'],
  onboarded: [true, false],
  likedGenres: [[], ['rpg', 'technology', 'cozy']],
};

const roundTrip = (v: Preferences) => prefsFromCore(prefsToCore(v), { storagePath: v.storagePath, clock24: v.clock24 });

describe('настройки: интерфейс → ядро → интерфейс без потерь', () => {
  for (const [key, values] of Object.entries(CONTROLS) as [keyof Preferences, unknown[]][]) {
    it(`«${key}»: все значения`, () => {
      for (const value of values) {
        const v = { ...DEFAULT_PREFS_UI, [key]: value } as Preferences;
        expect(roundTrip(v)).toEqual(v);
      }
    });
  }
  it('автонастройка и «Для слабых ПК»: все допустимые сочетания', () => {
    for (const [autoTune, lowPcGame] of [
      [true, false],
      [true, true],
      [false, false],
    ] as const) {
      const v = { ...DEFAULT_PREFS_UI, autoTune, lowPcGame };
      expect(roundTrip(v)).toEqual(v);
    }
  });
  it('«Для слабых ПК» без автонастройки ядро не хранит — включается и автонастройка (так же ведут себя переключатели)', () => {
    expect(roundTrip({ ...DEFAULT_PREFS_UI, autoTune: false, lowPcGame: true })).toMatchObject({ autoTune: true, lowPcGame: true });
  });
  it('все поля настроек ядра заполнены', () => {
    const core = prefsToCore(DEFAULT_PREFS_UI);
    for (const [k, val] of Object.entries(core)) expect(val, k).not.toBeUndefined();
  });
});
