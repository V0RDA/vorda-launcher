import { describe, expect, it } from 'vitest';
import { integratedGpu } from './boost';
import type { SystemInfo } from '../bridge/types';

const sys = (p: Partial<SystemInfo>) => ({ ramMb: 16384, cpuName: 'i5', cpuThreads: 4, gpuName: null, disks: [], ...p }) as SystemInfo;

describe('integratedGpu — предупреждение о шейдерах (Natysik53, 03.12)', () => {
  it('Intel Iris Plus 640 без дискретной — встроенная', () => {
    expect(integratedGpu(sys({ gpuName: 'Intel(R) Iris(R) Plus Graphics 640' }))).toBe('Intel(R) Iris(R) Plus Graphics 640');
  });
  it('ноутбук с дискретной картой — не предупреждаем', () => {
    expect(integratedGpu(sys({ gpuName: 'Intel(R) UHD Graphics 630', gpus: [{ name: 'NVIDIA GeForce RTX 3050', vendor: 'NVIDIA', vramMb: 4096, discrete: true }] }))).toBeNull();
    expect(integratedGpu(sys({ gameGpu: { name: 'NVIDIA GeForce GTX 1650', discrete: true, hybrid: true, forced: false, note: '' } }))).toBeNull();
  });
  it('неизвестная или дискретная карта — молчим', () => {
    expect(integratedGpu(sys({ gpuName: 'NVIDIA GeForce RTX 4060' }))).toBeNull();
    expect(integratedGpu(sys({}))).toBeNull();
    expect(integratedGpu(null)).toBeNull();
  });
});
