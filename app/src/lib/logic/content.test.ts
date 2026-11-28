import { describe, expect, it } from 'vitest';
import type { ContentItem } from '../bridge/types';
import { toggleCheck, toggleMessage } from './content';

const m = (id: string, enabled: boolean, requires: string[] = [], conflicts: string[] = []): ContentItem => ({
  id, kind: 'mod', name: id.toUpperCase(), file: id + '.jar', enabled, requires, conflicts,
});

describe('зависимости модов', () => {
  const items = [m('api', true), m('create', true, ['api']), m('sodium', false, [], ['optifine']), m('optifine', true), m('addon', false, ['lib'])];
  it('нельзя выключить то, от чего зависят', () => {
    const r = toggleCheck(items, 'api', false);
    expect(r.ok).toBe(false);
    expect(toggleMessage(r)).toMatch(/CREATE/);
  });
  it('конфликт при включении', () => {
    expect(toggleCheck(items, 'sodium', true)).toEqual({ ok: false, reason: 'conflict', with: ['OPTIFINE'] });
  });
  it('не хватает зависимости', () => expect(toggleCheck(items, 'addon', true).ok).toBe(false));
  it('обычное переключение', () => expect(toggleCheck(items, 'create', false).ok).toBe(true));
});
