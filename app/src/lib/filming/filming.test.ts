import { describe, expect, it, vi } from 'vitest';
import { filmingMock, filmingTauri, FILMING_SLUG, FILMING_WORLD, type FilmingStatus } from '../bridge/filming';
import { filmingUi, progress, shaderName } from './state.svelte';

describe('VORDA Съёмка: интерфейс', () => {
  it('ссылка открывает окно (и режим второго ПК)', () => {
    filmingUi.show(true);
    expect(filmingUi.open && filmingUi.friend).toBe(true);
    filmingUi.close();
    expect(filmingUi.open).toBe(false);
    filmingUi.show();
    expect(filmingUi.friend).toBe(false);
    filmingUi.close();
  });

  it('имя шейдеров и счёт частей', () => {
    expect(shaderName('ComplementaryReimagined_r5.4.zip')).toBe('Complementary Reimagined r5.4');
    expect(shaderName('MakeUp-UltraFast-9.3.zip')).toBe('MakeUp Ultra Fast');
    expect(shaderName('BSL_v8.4.zip')).toBe('BSL_v8.4');
    expect(progress([{ id: 'a', title: '', status: 'ok', detail: '' }, { id: 'b', title: '', status: 'running', detail: '' }])).toEqual({ done: 1, total: 2 });
  });

  it('команды Tauri передают параметры как ждёт ядро', async () => {
    const calls: [string, unknown][] = [];
    const h = filmingTauri(async (cmd, args) => {
      calls.push([cmd, args]);
      return null as never;
    });
    await h.filming_start({ friend: true });
    await h.filming_status(undefined);
    await h.filming_cancel(undefined);
    await h.filming_dress({ on: true });
    await h.filming_dressed(undefined);
    expect(calls).toEqual([
      ['filming_start', { friend: true }],
      ['filming_status', undefined],
      ['filming_cancel', undefined],
      ['filming_dress', { on: true }],
      ['filming_dressed', undefined],
    ]);
  });

  it('мок ставит сборку, шейдеры и мир; повтор во время установки не начинает заново', async () => {
    vi.useFakeTimers();
    try {
      const m = filmingMock(100);
      const first = await m.filming_start({ friend: false });
      expect(first.slug).toBe(FILMING_SLUG);
      expect(first.world).toBe(FILMING_WORLD);
      expect(first.parts.map((p) => p.id)).toEqual(['pack', 'P7dR8mSH', 'AANobbMI', 'YL57xq9U', 'TQTTVgYE', 'HVnmMxH1', 'izsIPI7a', 'world']);
      await vi.advanceTimersByTimeAsync(150);
      expect((await m.filming_start({ friend: true })).friend).toBe(false);
      let st = (await m.filming_status(undefined)) as FilmingStatus;
      for (let i = 0; i < 50 && st.state === 'running'; i++) {
        await vi.advanceTimersByTimeAsync(100);
        st = (await m.filming_status(undefined)) as FilmingStatus;
      }
      expect(st.state).toBe('done');
      expect(st.parts.every((p) => p.status === 'ok')).toBe(true);
      expect(st.shader).toMatch(/^Complementary/);
      // второй ПК — лёгкие шейдеры
      await m.filming_start({ friend: true });
      for (let i = 0; i < 50 && st.state !== 'done'; i++) await vi.advanceTimersByTimeAsync(100);
      await vi.advanceTimersByTimeAsync(1000);
      st = (await m.filming_status(undefined)) as FilmingStatus;
      expect(st.friend).toBe(true);
      expect(st.shader).toMatch(/^MakeUp/);
    } finally {
      vi.useRealTimers();
    }
  });

  it('«Нарядить» и «Вернуть мой образ» (мок)', async () => {
    const m = filmingMock();
    expect(await m.filming_dressed(undefined)).toBe(false);
    expect((await m.filming_dress({ on: true })).dressed).toBe(true);
    expect(await m.filming_dressed(undefined)).toBe(true);
    expect((await m.filming_dress({ on: false })).dressed).toBe(false);
    expect(await m.filming_dressed(undefined)).toBe(false);
  });

  it('отмена останавливает установку', async () => {
    vi.useFakeTimers();
    try {
      const m = filmingMock(100);
      await m.filming_start({ friend: false });
      expect(await m.filming_cancel(undefined)).toBe(true);
      await vi.advanceTimersByTimeAsync(500);
      const st = (await m.filming_status(undefined)) as FilmingStatus;
      expect(st.state).toBe('canceled');
      expect(await m.filming_cancel(undefined)).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });
});
