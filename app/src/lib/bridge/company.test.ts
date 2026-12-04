import { describe, expect, it } from 'vitest';
import { companyMock, expiresIn, worldLine, type CompanyWorld } from './company';

const base: CompanyWorld = { id: 'a'.repeat(32), name: 'Северяне', mc: '1.20.1', host: null, mode: 'idle', online: 0, members: [], lastHost: 'Lisa', active: 0, expires: 0, stored: true, bytes: 0, why: null };

describe('Мир компании: карточка', () => {
  it('срок копии словами', () => {
    expect(expiresIn(31 * 3600e3 + 5, 0)).toBe('ещё 31 ч');
    expect(expiresIn(40 * 60e3, 0)).toBe('ещё 40 мин');
    expect(expiresIn(-5, 0)).toBe('ещё 1 мин');
  });
  it('строка состояния', () => {
    expect(worldLine({ ...base, host: 'Bob', online: 3, mode: 'live' })).toBe('Хостит Bob · в мире 3');
    expect(worldLine({ ...base, mode: 'handover' })).toBe('Хост меняется…');
    expect(worldLine({ ...base, expires: Date.now() + 2 * 3600e3 + 1000 })).toMatch(/^Никого нет · копия у VORDA ещё 2 ч$/);
    expect(worldLine({ ...base, stored: false, why: 'too_big' })).toContain('больше лимита');
  });
  it('мок: хостящий мир — вход, пустой — запуск', async () => {
    const m = companyMock();
    const { worlds } = await m.company_list();
    expect((await m.company_continue({ id: worlds[0].id })).action).toBe('join');
    expect((await m.company_continue({ id: worlds[1].id })).action).toBe('launch');
  });
});
