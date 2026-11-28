import { describe, expect, it } from 'vitest';
import { memAdvice, memMax, memPlan, memZone, needMb } from './memory';

describe('память', () => {
  it('максимум — RAM−2 ГБ', () => {
    expect(memMax(16384)).toBe(14336);
    expect(memMax(4096)).toBe(2048);
    expect(memMax(131072)).toBe(32768);
  });
  it('нужно сборке — как ядро (need_mb): 21–80 → 4, 81–150 → 6, 151–250 → 8, больше → 10 ГБ', () => {
    expect([20, 21, 80, 81, 150, 151, 250, 251, 400].map((n) => needMb(n) / 1024)).toEqual([3, 4, 4, 6, 6, 8, 8, 10, 10]);
    expect(needMb(null, 'NeoForge', '1.21.1')).toBe(6144);
    expect(needMb(null, 'Forge', '1.12.2')).toBe(5120);
    expect(needMb(null, 'Fabric', '1.20.1')).toBe(4096);
    expect(needMb(null, 'Fabric', '1.20.1', ['performance'])).toBe(3072);
  });
  it('план мока как у ядра: «авто» = нужно сборке, но не больше RAM − 2 ГБ', () => {
    expect(memPlan(250, 32768, null).heapMb).toBe(8192);
    expect(memPlan(400, 8192, null).heapMb).toBe(6144);
    expect(memPlan(null, 16384, null).heapMb).toBe(3072);
    expect(memPlan(261, 16384, null)).toEqual({ mode: 'auto', heapMb: 10240, needMb: 10240, maxHeapMb: 14336, warning: null, minMb: null, source: 'mods' });
    expect(memPlan(261, 16384, null, null, null, { needMb: 12288, minMb: 8192 })).toMatchObject({ heapMb: 12288, minMb: 8192, source: 'catalog' });
    expect(memPlan(400, 8192, null).warning).toMatch(/мало памяти/);
    expect(memPlan(10, 8192, 16384)).toMatchObject({ mode: 'manual', heapMb: 6144 });
  });
  it('рекомендуемая и минимальная память, тяжёлая сборка', () => {
    expect(memAdvice(8192, 16384)).toEqual({ recommended: 8192, minimum: 6144, canGive: 14336, heavy: false, tight: false });
    expect(memAdvice(10240, 8192).heavy).toBe(true);
    expect(memAdvice(8192, 9216)).toMatchObject({ heavy: false, tight: true });
    expect(memAdvice(1024, null)).toMatchObject({ recommended: 2048, minimum: 2048, heavy: false });
    // план ядра важнее своей оценки: минимум из карточки каталога
    expect(memAdvice(4096, 16384, { needMb: 12288, minMb: 10240, maxHeapMb: 14336 })).toMatchObject({ recommended: 12288, minimum: 10240, canGive: 14336, heavy: false, tight: false });
  });
  it('зоны', () => {
    expect(memZone(14336, 16384, 8192)).toBe('tight');
    expect(memZone(4096, 16384, 8192)).toBe('low');
    expect(memZone(8192, 16384, 8192)).toBe('ok');
  });
});
