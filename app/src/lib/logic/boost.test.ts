import { describe, expect, it } from 'vitest';
import { benchLine, boostGain, boostLine, boostNews, isWeakPc, measureNote, shouldOfferBoost } from './boost';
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
    expect(boostGain({ before: { avgFps: 58, low1: 31, runs: 2 }, after: { avgFps: 96, low1: 54, runs: 3 } })).toEqual({ before: 58, after: 96, pct: 66, low1: [31, 54], honest: false, capped: null });
    expect(boostGain({ before: null, after: { avgFps: 96, low1: 54, runs: 1 } })).toBeNull();
  });
  it('после игры: замер или откат', () => {
    const before = st({ enabled: true, state: 'measuring', report: { before: { avgFps: 58, low1: 31, runs: 1 }, after: null } });
    const after = st({ enabled: true, state: 'active', report: { before: { avgFps: 58, low1: 31, runs: 1 }, after: { avgFps: 90, low1: 50, runs: 1 } } });
    expect(boostNews(before, after)?.title).toBe('FPS-бустер: было 58 → стало 90 FPS');
    expect(boostNews(after, after)).toBeNull();
    expect(boostNews(after, st({ enabled: true, state: 'disabled', reason: 'slower' }))?.kind).toBe('rollback');
  });
  it('как понимать замер: лимит кадров, честный замер, другие настройки', () => {
    const side = (avgFps: number, runs = 1) => ({ avgFps, low1: avgFps / 2, runs });
    expect(measureNote({ before: side(59), after: side(60), capped: 60 })).toMatch(/лимит 60/);
    expect(measureNote({ before: side(50), after: side(70), kind: 'bench', world: 'Мой мир' })).toMatch(/«Мой мир»/);
    expect(measureNote({ before: null, after: side(70), mismatch: true })).toMatch(/честный замер/);
    expect(measureNote({ before: side(50), after: side(70), kind: 'play', confident: false })).toMatch(/примерно/);
    expect(measureNote({ before: side(50, 3), after: side(70, 3), kind: 'play', confident: true })).toMatch(/медиана/);
    expect(measureNote({ before: null, after: null })).toBeNull();
    expect(boostGain({ before: side(50), after: side(70), kind: 'bench' })?.honest).toBe(true);
  });
  it('честный замер: строка, второй запуск, итог и обрыв', () => {
    expect(benchLine(st())).toBeNull();
    expect(benchLine(st({ bench: { phase: 'before', world: 'Мир', seconds: 30 } }))).toMatch(/1 из 2.*без бустера/);
    expect(benchLine(st({ bench: { phase: 'after', world: 'Мир', seconds: 30 } }))).toMatch(/2 из 2.*с бустером/);
    const running = st({ enabled: true, state: 'active', bench: { phase: 'before', world: 'Мир', seconds: 30 } });
    const second = st({ enabled: true, state: 'active', bench: { phase: 'after', world: 'Мир', seconds: 30 } });
    expect(boostNews(running, second)?.kind).toBe('bench');
    expect(boostNews(second, second)).toBeNull();
    const done = st({ enabled: true, state: 'active', report: { before: { avgFps: 100, low1: 50, runs: 1 }, after: { avgFps: 130, low1: 70, runs: 1 }, kind: 'bench', at: '2026-12-07T03:00:00Z', world: 'Мир' } });
    expect(boostNews(second, done)?.title).toBe('Честный замер: было 100 → стало 130 FPS');
    expect(boostNews(second, st({ enabled: true, state: 'active' }))?.title).toBe('Честный замер прервался');
  });
  it('строка состояния по-человечески', () => {
    expect(boostLine(st({ enabled: true, state: 'disabled', reason: 'crash' }))).toMatch(/вылетела/);
    expect(boostLine(st({ pack: 'off' }))).toMatch(/как у автора/);
  });
});
