import { describe, expect, it } from 'vitest';
import { addReminder, dropReminder, liveReminders, openedTitle, parseReminders, REMIND_MAX, REMIND_MS, type Reminder } from './remind';
import { extrasRefs, extrasText, hostText, includedText, inviteLine, sizeText } from '../bridge/invite-links';

const base = { code: 'Kx7Pq2mWa9', hostId: 'u1', nick: 'Petya', slug: 'aeronautics', worldName: 'Остров', identity: { catalogId: 'aeronautics' }, recipe: null };

describe('«Напомнить, когда откроет»', () => {
  it('один друг — одна запись, свежая сверху, живёт сутки', () => {
    let l: Reminder[] = [];
    l = addReminder(l, base, 1000);
    l = addReminder(l, { ...base, hostId: 'u2', nick: 'Kolya' }, 2000);
    l = addReminder(l, { ...base, code: 'Wt3Pq2mWa7' }, 3000);
    expect(l.map((r) => [r.hostId, r.code])).toEqual([
      ['u1', 'Wt3Pq2mWa7'],
      ['u2', 'Kx7Pq2mWa9'],
    ]);
    expect(l[0].until).toBe(3000 + REMIND_MS);
    expect(liveReminders(l, 2000 + REMIND_MS)).toHaveLength(1);
    expect(dropReminder(l, 'u1').map((r) => r.hostId)).toEqual(['u2']);
  });

  it('не больше 10 ожиданий', () => {
    let l: Reminder[] = [];
    for (let i = 0; i < 15; i++) l = addReminder(l, { ...base, hostId: 'u' + i }, i);
    expect(l).toHaveLength(REMIND_MAX);
    expect(l[0].hostId).toBe('u14');
  });

  it('из хранилища — только целые записи, без подмены id', () => {
    const now = 5000;
    const raw = JSON.stringify([
      { ...base, until: now + 10 },
      { ...base, hostId: '../admin', until: now + 10 },
      { ...base, until: now - 1 },
      { code: 1, hostId: 'u3', nick: 'x', until: now + 10 },
      'мусор',
      { ...base, hostId: 'u4', nick: 'N'.repeat(100), worldName: 'W'.repeat(100), identity: [1], until: now + 10 },
    ]);
    const l = parseReminders(raw, now);
    expect(l.map((r) => r.hostId)).toEqual(['u1', 'u4']);
    expect(l[1].nick).toHaveLength(32);
    expect(l[1].worldName).toHaveLength(40);
    expect(l[1].identity).toBeNull();
    expect(parseReminders('{не json', now)).toEqual([]);
    expect(parseReminders(null, now)).toEqual([]);
  });

  it('заголовок тоста', () => {
    expect(openedTitle(base)).toBe('Мир Petya «Остров» открыт');
    expect(openedTitle({ nick: 'Petya', worldName: null })).toBe('Мир Petya открыт');
  });
});

describe('карточка приглашения: что поставится', () => {
  it('«сборка X · N МБ · OptiFine и шейдер»', () => {
    expect(inviteLine('Celestia', { name: 'Celestia', minecraft: '1.20.1', loader: 'Forge', cover: null, sizeMb: 812, shaders: 1, optifine: true })).toBe('сборка Celestia · 812 МБ · OptiFine и шейдер');
    expect(inviteLine('Celestia', { name: 'Celestia', minecraft: '1.20.1', loader: 'Forge', cover: null })).toBe('сборка Celestia');
    expect(sizeText(2560)).toBe('2,5 ГБ');
    expect(sizeText(null)).toBe('');
    expect(extrasText({ shaders: 2, resourcepacks: 3, optifine: true })).toBe('OptiFine, шейдеры и 3 ресурспака');
    expect(extrasText({ resourcepacks: 1 })).toBe('ресурспак');
    expect(extrasText({ resourcepacks: 5 })).toBe('5 ресурспаков');
    expect(includedText({ mods: 42, shaders: 1, resourcepacks: 0, optifine: false, sizeMb: 900, manual: [] })).toBe('42 мода · шейдер · 900 МБ');
    expect(includedText({ mods: 0, shaders: 0, resourcepacks: 0, optifine: false, sizeMb: null, manual: [] })).toBe('сборка целиком');
  });

  it('шейдеры и ресурспаки → ровно файлы друга с Modrinth, ничего чужого', () => {
    const refs = extrasRefs({
      items: [
        { kind: 'shader', projectId: 'HVnmMxH1', sha1: 'c'.repeat(40), name: 'Complementary' },
        { kind: 'shader', projectId: 'HVnmMxH1', sha1: 'e'.repeat(40), name: 'дубль проекта' },
        { kind: 'mod' as 'shader', projectId: 'LNytGWDc', sha1: 'b'.repeat(40), name: 'мод в обход рецепта' },
        { kind: 'resourcepack', projectId: 'https://evil', sha1: 'd'.repeat(40), name: 'адрес' },
        { kind: 'resourcepack', projectId: 'Faithfu1', sha1: 'NOTSHA', name: 'кривой хеш' },
        { kind: 'resourcepack', projectId: 'Faithfu1', sha1: 'd'.repeat(40), name: 'Faithful' },
      ],
      shader: null,
      resourcePacks: [],
      optifine: false,
    });
    expect(refs).toEqual([
      { key: 'mr:HVnmMxH1', kind: 'shader', title: 'Complementary', sha1: 'c'.repeat(40) },
      { key: 'mr:Faithfu1', kind: 'resourcepack', title: 'Faithful', sha1: 'd'.repeat(40) },
    ]);
    expect(extrasRefs(null)).toEqual([]);
  });

  it('мир закрыт или друг не в игре — понятные слова', () => {
    expect(hostText('playing', 'Petya').title).toBe('Petya в игре, но мир закрыт');
    expect(hostText('online', 'Petya').title).toBe('Petya в лаунчере, но не в игре');
    expect(hostText('offline', 'Petya').title).toBe('Petya сейчас не в сети');
    expect(hostText('open', 'Petya').title).toBe('Мир Petya открыт');
  });
});
