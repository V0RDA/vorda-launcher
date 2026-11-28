import { describe, expect, it } from 'vitest';
import { countText, etaText, launchTips, overall, rate, speedText, stepIndex, LAUNCH_STEPS } from './launch';

describe('экран запуска (L13)', () => {
  it('этапы ядра раскладываются по шагам экрана, неизвестный — в первый', () => {
    expect(stepIndex('verify')).toBe(0);
    expect(stepIndex('java')).toBe(1);
    expect(stepIndex('libraries')).toBe(2);
    expect(stepIndex('assets')).toBe(3);
    expect(stepIndex('mods')).toBe(4);
    expect(stepIndex('launch')).toBe(LAUNCH_STEPS.length - 1);
    expect(stepIndex('что-то новое')).toBe(0);
    expect(stepIndex(undefined)).toBe(0);
  });

  it('общий процент растёт по этапам и не выходит за 0–1', () => {
    const a = overall('verify', 0, 0);
    const b = overall('libraries', 10, 100);
    const c = overall('assets', 900, 1000);
    const d = overall('launch');
    expect(a).toBe(0);
    expect(b).toBeGreaterThan(a);
    expect(c).toBeGreaterThan(b);
    expect(d).toBeGreaterThan(c);
    expect(d).toBeLessThan(1);
    expect(overall('assets', 5, 0)).toBeGreaterThan(0);
    expect(overall(undefined, 0, 0, 0.4)).toBe(0.4);
    expect(overall('mods', 20, 10)).toBeLessThanOrEqual(1);
  });

  it('скорость — по окну последних секунд; мало точек или стоим — null', () => {
    expect(rate([{ t: 0, v: 0 }])).toBeNull();
    expect(rate([{ t: 0, v: 0 }, { t: 1000, v: 0 }])).toBeNull();
    expect(rate([{ t: 0, v: 0 }, { t: 1000, v: 2048 }])).toBe(2048);
    // старые точки за окном не тянут среднее вниз
    expect(rate([{ t: 0, v: 0 }, { t: 10_000, v: 100 }, { t: 12_000, v: 4100 }])).toBe(2000);
  });

  it('тексты: скорость, «сколько ещё», счётчик', () => {
    expect(speedText(4.2 * 1024 * 1024)).toBe('4,2 МБ/с');
    expect(speedText(850 * 1024)).toBe('850 КБ/с');
    expect(etaText(100, 10)).toBe('≈ 10 с');
    expect(etaText(1000, 5)).toBe('≈ 4 мин');
    expect(etaText(10, null)).toBeNull();
    expect(etaText(1e9, 1)).toBeNull();
    expect(countText(312, 540, false)).toBe('312 из 540 файлов');
    expect(countText(0, 1, false)).toBe('0 из 1 файла');
    expect(countText(1.5 * 1024 * 1024, 30 * 1024 * 1024, true)).toBe('1,5 из 30 МБ');
  });

  it('подсказки — сначала про сборку, без пустых строк', () => {
    const t = launchTips({ name: 'Immortal', loader: 'Forge', version: '1.20.1', modCount: 261, memoryMb: 10240, playMinutes: 0, phrase: 'Качаешь навыки и магию.' });
    expect(t[0]).toBe('Качаешь навыки и магию.');
    // склонение: 261 мод (аудит 27.11 — было «261 модов»)
    expect(t.some((x) => x.includes('261 мод —'))).toBe(true);
    expect(t.some((x) => x.includes('10 ГБ'))).toBe(true);
    expect(t.some((x) => x.startsWith('Первый запуск'))).toBe(true);
    expect(t.every((x) => x.trim().length > 0)).toBe(true);
    const v = launchTips({ name: 'Чистый', loader: 'Vanilla', version: '1.21.1', modCount: null, memoryMb: null, playMinutes: 30 });
    expect(v.some((x) => x.includes('Vanilla'))).toBe(false);
  });
});
