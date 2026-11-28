import { describe, expect, it } from 'vitest';
import { levels, reportLines } from './optimize';

describe('«Оптимизировать»: уровни и отчёт', () => {
  it('рендер-мод по загрузчику, тяжёлые моды — только на «Максимальной»', () => {
    expect(levels('Fabric')[1].changes.join(' ')).toContain('Sodium');
    expect(levels('Forge')[1].changes.join(' ')).toContain('Embeddium');
    expect(levels('Forge').map((l) => l.heavy)).toEqual([false, false, true]);
  });
  it('отчёт ядра — человеческими строками', () => {
    const lines = reportLines({ level: 'max', added: ['FerriteCore'], skipped: ['Embeddium — уже есть OptiFine'], disabled: ['Distant Horizons — тяжёлый'], options: { renderDistance: '8', particles: '2', entityDistanceScaling: '0.75' }, configs: [], jvm: '-XX:+UseG1GC', verdict: null, message: '' });
    expect(lines.map((l) => l.text)).toEqual([
      'Поставлен FerriteCore',
      'Выключен Distant Horizons — тяжёлый',
      'Дальность прорисовки: 8',
      'Частицы: минимум',
      'Видно мобов и предметы: 75%',
      'Java настроена под эту сборку',
      'Пропущено: Embeddium — уже есть OptiFine',
    ]);
  });
});
