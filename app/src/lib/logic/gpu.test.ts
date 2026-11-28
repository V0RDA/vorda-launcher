import { describe, expect, it } from 'vitest';
import { gameGpuView } from './gpu';

const laptop = {
  gpuName: 'NVIDIA GeForce RTX 3050 Laptop GPU',
  gpus: [
    { name: 'AMD Radeon(TM) Graphics', vendor: 'AMD', vramMb: 512, discrete: false },
    { name: 'NVIDIA GeForce RTX 3050 Laptop GPU', vendor: 'NVIDIA', vramMb: 4096, discrete: true },
  ],
  gameGpu: { name: 'NVIDIA GeForce RTX 3050 Laptop GPU', discrete: true, hybrid: true, forced: true, note: '' },
};

describe('L12: видеокарта для игры в карточке совместимости', () => {
  it('скрин 20: ноутбук с двумя видеокартами — показываем дискретную, а не встроенную', () => {
    const v = gameGpuView(laptop, true)!;
    expect(v.name).toBe('NVIDIA GeForce RTX 3050 Laptop GPU');
    expect(v.hybrid && v.discrete).toBe(true);
    expect(v.hint).toMatch(/включит/);
  });
  it('автовыбор выключен — честно: пойдёт на встроенной', () => {
    const v = gameGpuView(laptop, false)!;
    expect(v.name).toBe('AMD Radeon(TM) Graphics');
    expect(v.hint).toMatch(/выключен/);
  });
  it('одна видеокарта — без переключателя; старое ядро — только имя', () => {
    expect(gameGpuView({ gpuName: 'RTX 4070', gameGpu: { name: 'RTX 4070', discrete: true, hybrid: false, forced: false, note: '' } }, true)).toMatchObject({ name: 'RTX 4070', hybrid: false });
    expect(gameGpuView({ gpuName: 'Intel(R) UHD Graphics 620' }, true)).toMatchObject({ name: 'Intel(R) UHD Graphics 620', hybrid: false, hint: '' });
    expect(gameGpuView({ gpuName: null }, true)).toBeNull();
    expect(gameGpuView(null, true)).toBeNull();
  });
});
