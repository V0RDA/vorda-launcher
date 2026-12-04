import { describe, expect, it, vi } from 'vitest';
import { selftestMock, selftestTauri, SELFTEST_PACKS, type SelftestRun } from '../bridge/selftest';
import { duration, rms, selftestUi, tally } from './state.svelte';

describe('Проверка VORDA: интерфейс', () => {
  it('пункт открывается пятью быстрыми щелчками по версии', () => {
    selftestUi.unlocked = false;
    const t = 1_000_000;
    expect([0, 1, 2, 3].map((i) => selftestUi.tap(t + i * 400))).toEqual([false, false, false, false]);
    expect(selftestUi.tap(t + 1600)).toBe(true);
    expect(selftestUi.unlocked).toBe(true);
    selftestUi.unlocked = false;
    // пауза больше 1,5 с — счёт заново
    for (let i = 0; i < 4; i++) selftestUi.tap(t + 10_000 + i * 400);
    expect(selftestUi.tap(t + 20_000)).toBe(false);
  });

  it('ссылка открывает окно (и гостевой режим)', () => {
    selftestUi.show(true);
    expect(selftestUi.open && selftestUi.guest && selftestUi.unlocked).toBe(true);
    selftestUi.close();
    expect(selftestUi.open).toBe(false);
  });

  it('время, счёт и уровень микрофона', () => {
    expect(duration(42_000)).toBe('42 с');
    expect(duration(65_400)).toBe('1 мин 05 с');
    expect(tally([{ checks: [{ status: 'ok' }, { status: 'warn' }] }, { checks: [{ status: 'fail' }, { status: 'skip' }] }])).toEqual({ ok: 1, warn: 1, fail: 1 });
    expect(rms([])).toBe(0);
    expect(rms([0.5, -0.5])).toBeCloseTo(0.5);
  });

  it('команды Tauri передают параметры как ждёт ядро', async () => {
    const calls: [string, unknown][] = [];
    const h = selftestTauri(async (cmd, args) => {
      calls.push([cmd, args]);
      return null as never;
    });
    await h.selftest_start({ options: { fps: true, friend: false, guest: false, packs: ['challenge'] } });
    await h.selftest_guest({ joined: false });
    expect(calls).toEqual([
      ['selftest_start', { options: { fps: true, friend: false, guest: false, packs: ['challenge'] } }],
      ['selftest_guest', { joined: false, note: null }],
    ]);
  });

  it('мок проходит весь сценарий: компьютер, голос, сборки, гость, отчёт и отправка', async () => {
    vi.useFakeTimers();
    try {
      const m = selftestMock();
      await m.selftest_start({ options: { fps: true, friend: true, guest: true, packs: [] } });
      expect(() => m.selftest_start({ options: { fps: true, friend: false, guest: false, packs: [] } })).toThrow('уже идёт');
      let run = (await m.selftest_status(undefined)) as SelftestRun;
      expect(run.steps.map((s) => s.id)).toEqual(['system', 'voice', ...SELFTEST_PACKS.map((p) => p.id), 'guest']);
      let sawFriend = false;
      for (let i = 0; i < 400 && run.state === 'running'; i++) {
        await vi.advanceTimersByTimeAsync(250);
        run = (await m.selftest_status(undefined)) as SelftestRun;
        if (run.waiting === 'voice') await m.selftest_voice({ result: { mic: 'ok', level: 0.2, rtc: true, devices: 1 } });
        if (run.waiting === 'friend') {
          sawFriend = true;
          await m.selftest_skip(undefined);
        }
        if (run.waiting === 'guest') await m.selftest_guest({ joined: true });
      }
      expect(run.state).toBe('done');
      expect(sawFriend).toBe(true);
      const byId = Object.fromEntries(run.steps.map((s) => [s.id, s]));
      expect(byId.voice.status).toBe('ok');
      expect(byId['forge-optifine'].status).toBe('fail');
      expect(byId['fabric-iris'].checks.find((c) => c.id === 'friend-join')?.status).toBe('skip');
      expect(byId.challenge.fps?.avgFps).toBe(142);
      expect(byId.guest.status).toBe('ok');
      expect(run.report).toMatch(/VORDA-проверка-.*\.zip$/);
      const sent = m.selftest_send(undefined);
      await vi.advanceTimersByTimeAsync(1000);
      expect(await sent).toBe('T-48213');
      expect(await m.selftest_clear(undefined)).toBe(true);
      expect(await m.selftest_status(undefined)).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('прерывание: оставшиеся шаги — «пропущено»', async () => {
    vi.useFakeTimers();
    try {
      const m = selftestMock();
      await m.selftest_start({ options: { fps: false, friend: false, guest: false, packs: ['vanilla-optifine', 'challenge'] } });
      await vi.advanceTimersByTimeAsync(2000);
      await m.selftest_cancel(undefined);
      let run = (await m.selftest_status(undefined)) as SelftestRun;
      for (let i = 0; i < 100 && run.state === 'running'; i++) {
        await vi.advanceTimersByTimeAsync(250);
        run = (await m.selftest_status(undefined)) as SelftestRun;
      }
      expect(run.state).toBe('canceled');
      expect(run.steps.find((s) => s.id === 'challenge')?.status).toBe('skip');
    } finally {
      vi.useRealTimers();
    }
  });
});
