import { describe, expect, it } from 'vitest';
import { boostGain, boostLine, boostNews, isWeakPc, shouldOfferBoost } from './boost';
import type { BoostStatus, SystemInfo } from '../bridge/types';

const sys = (gpuName: string | null, ramMb = 16384, cpuThreads = 12): SystemInfo => ({ gpuName, ramMb, cpuThreads, cpuName: 'CPU', disks: [] });
const st = (o: Partial<BoostStatus> = {}): BoostStatus => ({ global: false, pack: 'inherit', enabled: false, state: 'off', reason: null, mods: [], skipped: [], report: { before: null, after: null }, ...o });

describe('FPS-бустер', () => {
  it('слабый ПК — по правилам pc-classes', () => {
    expect(isWeakPc(sys('Intel(R) UHD Graphics 620'))).toBe(true);
    expect(isWeakPc(sys('AMD Radeon(TM) Graphics'))).toBe(true);
    expect(isWeakPc(sys('NVIDIA GeForce RTX 3060'))).toBe(false);
    expect(isWeakPc(sys('NVIDIA GeForce RTX 3060', 6144))).toBe(true);
    expect(isWeakPc(sys('NVIDIA GeForce GTX 1650', 16384, 2))).toBe(true);
    expect(isWeakPc(sys(null))).toBe(true);
    expect(isWeakPc(sys('Microsoft Basic Render Driver'))).toBe(true);
  });
  it('предлагаем только раз, на тяжёлой сборке и слабом ПК, если бустер не включён и не выключен руками', () => {
    const weak = sys('Intel(R) HD Graphics 520', 8192, 4);
    expect(shouldOfferBoost(weak, { modCount: 260 }, st(), false)).toBe(true);
    expect(shouldOfferBoost(weak, { modCount: 260 }, st(), true)).toBe(false);
    expect(shouldOfferBoost(weak, { modCount: 40 }, st(), false)).toBe(false);
    expect(shouldOfferBoost(weak, { modCount: 260 }, st({ enabled: true }), false)).toBe(false);
    expect(shouldOfferBoost(weak, { modCount: 260 }, st({ pack: 'off' }), false)).toBe(false);
    expect(shouldOfferBoost(sys('NVIDIA GeForce RTX 4060'), { modCount: 260 }, st(), false)).toBe(false);
  });
  it('было / стало', () => {
    expect(boostGain({ before: { avgFps: 58, low1: 31, runs: 2 }, after: { avgFps: 96, low1: 54, runs: 3 } })).toEqual({ before: 58, after: 96, pct: 66, low1: [31, 54] });
    expect(boostGain({ before: null, after: { avgFps: 96, low1: 54, runs: 1 } })).toBeNull();
  });
  it('после игры: замер или откат', () => {
    const before = st({ enabled: true, state: 'measuring', report: { before: { avgFps: 58, low1: 31, runs: 1 }, after: null } });
    const after = st({ enabled: true, state: 'active', report: { before: { avgFps: 58, low1: 31, runs: 1 }, after: { avgFps: 90, low1: 50, runs: 1 } } });
    expect(boostNews(before, after)?.title).toBe('FPS-бустер: было 58 → стало 90 FPS');
    expect(boostNews(after, after)).toBeNull();
    expect(boostNews(after, st({ enabled: true, state: 'disabled', reason: 'slower' }))?.kind).toBe('rollback');
  });
  it('строка состояния по-человечески', () => {
    expect(boostLine(st({ enabled: true, state: 'disabled', reason: 'crash' }))).toMatch(/вылетела/);
    expect(boostLine(st({ pack: 'off' }))).toMatch(/как у автора/);
  });
});
