// Цвет ника с сайта (hex палитры NICK_COLORS) → id палитры мода для config/vorda-owned.json.
import { describe, expect, it } from 'vitest';
import { modNick, NICKS, ownedFile } from './look';

const SITE = ['#8ff5ae', '#5ee2ff', '#7aa2ff', '#c9a6ff', '#ff8fcf', '#ff9b4a', '#ffcb45', '#ff5468'];

describe('цвет ника: сайт → мод', () => {
  it('каждый цвет сайта превращается в цвет мода', () => {
    for (const hex of SITE) expect(NICKS).toContain(modNick(hex));
    expect(modNick('#8ff5ae')).toBe('mint');
    expect(modNick('#ffcb45')).toBe('gold');
    expect(modNick('#ff9b4a')).toBe('copper');
    expect(modNick('#c9a6ff')).toBe('amethyst');
  });
  it('id мода проходит как есть, мусор отбрасывается', () => {
    expect(modNick('patina')).toBe('patina');
    expect(modNick(null)).toBeNull();
    expect(modNick('red')).toBeNull();
    expect(modNick('#zzzzzz')).toBeNull();
  });
  it('hex с сайта попадает в vorda-owned.json', () => {
    const f = ownedFile([], { active: true, endsAt: null, nick: '#8ff5ae' });
    expect(f.plus?.nick).toBe('mint');
    expect(ownedFile([], { active: false, endsAt: null, nick: '#8ff5ae' }).plus).toBeUndefined();
  });
});
