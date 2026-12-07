import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createMock } from './mock';

describe('мок перевода — превью ведёт себя как ядро', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('перевод не теряет строки: всего столько же, на английском — только не прошедшие проверку', async () => {
    const m = createMock();
    const before = await m.scan('x');
    await m.run('x', { ai: true });
    await vi.advanceTimersByTimeAsync(650 * 20);
    const st = await m.status('x');
    const after = await m.scan('x');
    expect(st.running).toBe(false);
    expect(after.counts.total).toBe(before.counts.total);
    expect(after.counts.none).toBe(st.failed);
    expect(after.counts.ai).toBeGreaterThan(before.counts.ai);
  });

  it('правка, отметка «проверено», фильтр ошибок кодов', async () => {
    const m = createMock();
    const id = 'mod:ars_nouveau-1.21.1-5.3.jar\u001fars_nouveau.glyph_desc.summon';
    await m.edit('x', [{ id, ru: 'Призывает на {1} с.' }]);
    const bad = await m.rows('x', { filter: 'problems', search: '', offset: 0, limit: 10 });
    expect(bad.rows.map((r) => r.problem)).toEqual(['нет {0}']);
    await m.edit('x', [{ id, ru: 'Призывает {0} на {1} с.' }, { id, ru: null, ok: true }]);
    const page = await m.rows('x', { filter: 'manual', search: 'summon', offset: 0, limit: 10 });
    expect(page.rows[0]).toMatchObject({ origin: 'manual', ok: true, problem: null });
  });

  it('поставить и откатить', async () => {
    const m = createMock();
    const r = await m.apply('x');
    expect(r.changed).toContain('resourcepacks/vorda_studio_ru');
    expect((await m.summary('x')).applied).toBe(true);
    expect(await m.undo('x')).toBe(r.snapshotId);
    expect((await m.summary('x')).applied).toBe(false);
  });
});
