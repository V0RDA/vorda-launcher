import { describe, expect, it } from 'vitest';
import type { MigrateLauncher, MigratePack, MigrateStatus } from '../bridge/migrate';
import { brandMark, buildItems, bytes, eta, fraction, initialSelection, packBytes, packLine, speed, summary } from './logic';

const GB = 1024 ** 3;

function pack(id: string, extra: Partial<MigratePack> = {}): MigratePack {
  return {
    id,
    name: id,
    gameDir: 'C:\\x',
    minecraft: '1.20.1',
    loader: 'fabric',
    loaderVersion: '0.15.7',
    memoryMb: null,
    icon: null,
    project: null,
    mods: 3,
    worlds: 2,
    sizes: { core: 1 * GB, worlds: 2 * GB, packs: 0.5 * GB, screenshots: 0.25 * GB, files: 100 },
    notes: [],
    guessed: false,
    migrated: null,
    nameTaken: false,
    ...extra,
  };
}

const launchers: MigrateLauncher[] = [
  { id: 'a', brand: 'prism', title: 'Prism Launcher', root: 'C:\\P', packs: [pack('p1'), pack('p2', { migrated: 'p2' }), pack('p3', { minecraft: null, loader: 'vanilla' })] },
];

describe('переезд: экран', () => {
  it('размеры, скорость и оставшееся время по-русски', () => {
    expect(bytes(512)).toBe('512 Б');
    expect(bytes(37 * 1024 * 1024)).toBe('37 МБ');
    expect(bytes(1.44 * GB)).toBe('1,4 ГБ');
    expect(bytes(250 * GB)).toBe('250 ГБ');
    expect(speed(85 * 1024 * 1024)).toBe('85 МБ/с');
    expect(speed(0)).toBe('');
    expect(eta(0.2)).toBe('≈ 1 с');
    expect(eta(170)).toBe('≈ 3 мин');
    expect(eta(3900)).toBe('≈ 1 ч 5 мин');
    expect(eta(null)).toBe('');
  });

  it('миры, паки и скриншоты считаются только когда отмечены', () => {
    const p = pack('x');
    expect(packBytes(p, { worlds: true, packs: true, screenshots: true })).toBe(3.75 * GB);
    expect(packBytes(p, { worlds: false, packs: false, screenshots: false })).toBe(1 * GB);
  });

  it('уже перенесённые не отмечены; итог и «нужна версия»', () => {
    const sel = initialSelection(launchers);
    expect(sel).toEqual({ p1: true, p2: false, p3: true });
    const s = summary(launchers, sel, { worlds: false, packs: true, screenshots: false });
    expect(s.count).toBe(2);
    expect(s.bytes).toBe(3 * GB);
    expect(s.needVersion).toBe(1);
  });

  it('заявка: конфликт по выбору, версия — только для сборок без версии', () => {
    const items = buildItems([pack('p1'), pack('p3', { minecraft: null, loader: 'vanilla' })], { p1: 'skip' }, { p1: '1.19.2', p3: '1.21.1' });
    expect(items).toEqual([
      { id: 'p1', conflict: 'skip' },
      { id: 'p3', conflict: 'rename', minecraft: '1.21.1', loader: 'vanilla' },
    ]);
  });

  it('строка сборки и значок лаунчера', () => {
    expect(packLine(pack('a'))).toEqual(['Minecraft 1.20.1', 'Fabric 0.15.7', '3 мода', '2 мира']);
    expect(packLine(pack('b', { minecraft: null, loader: 'vanilla', mods: 0, worlds: 1 }))).toEqual(['Версия не определена', 'Без модов', '1 мир']);
    expect(brandMark('prism', 'Prism Launcher')).toEqual({ text: 'PL', hue: 150 });
    expect(brandMark('folder', 'Папка').text).toBe('П');
  });

  it('полоса прогресса: копирование, подготовка, готово', () => {
    const s = { stage: 'copy', bytesDone: 1, bytesTotal: 4, filesDone: 0, filesTotal: 0, prepare: null } as unknown as MigrateStatus;
    expect(fraction(s)).toBe(0.25);
    expect(fraction({ ...s, stage: 'prepare', prepare: [3, 6] })).toBe(0.5);
    expect(fraction({ ...s, stage: 'done' })).toBe(1);
    expect(fraction({ ...s, bytesTotal: 0, filesDone: 1, filesTotal: 2 })).toBe(0.5);
  });
});
