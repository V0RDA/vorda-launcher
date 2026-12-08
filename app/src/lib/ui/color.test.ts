import { describe, expect, it } from 'vitest';
import { joinColor, splitColor } from './color';

describe('цвета ColorPick', () => {
  it('#AARRGGBB как в теме FTB', () => {
    expect(splitColor('#80FF0000')).toEqual({ rgb: '#ff0000', a: 128, css: 'rgba(255, 0, 0, 0.502)' });
    expect(splitColor('#5bc6fa')?.a).toBeNull();
    expect(splitColor('red')).toBeNull();
  });
  it('формат и регистр прежнего значения сохраняются', () => {
    expect(joinColor('#00ff00', null, '#FF101010')).toBe('#FF00FF00');
    expect(joinColor('#00ff00', 64, '#ff101010')).toBe('#4000ff00');
    expect(joinColor('#00ff00', null, '#101010')).toBe('#00ff00');
    expect(joinColor('zz', null, '#101010')).toBeNull();
  });
});
