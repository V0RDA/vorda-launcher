import { describe, expect, it } from 'vitest';
import { catalogRef, loaderOf, packLinkIn, parseSharedPack, shareItemRefs, sharedPackLine } from './sharedPack';
import { plural } from './text';

// Ответы сайта GET pack-links/<код> в том виде, в каком их хранит site/lib/service.mjs cleanSharedPack
const custom = { kind: 'custom', name: 'Create + магия', minecraft: '1.20.1', loader: 'forge', items: [
  { projectId: 'LNytGWDc', kind: 'mod', name: 'Create' },
  { projectId: '238222', source: 'curseforge', kind: 'mod', name: 'JEI' },
  { projectId: 'HVnmMxH1', kind: 'shader', name: 'Complementary' },
  { projectId: '../evil', kind: 'mod', name: 'Плохой' },
] };
const recipe1x = { kind: 'recipe', name: 'Старая', recipe: { name: 'Сборка из лаунчера 1.x', minecraft: '1.20.1', loader: 'forge-47.4.0', files: [
  { path: 'mods/create-1.20.1-0.5.1.jar', sha1: 'a'.repeat(40), projectId: 'LNytGWDc' },
  { path: 'mods/jei.jar', sha1: 'b'.repeat(40), projectId: '238222', source: 'curseforge', fileId: 5101366 },
  { path: 'mods/secret.jar', sha1: 'c'.repeat(40) },
] } };

describe('ссылка «Друг поделился сборкой» (29.11, обращение 23d1dc22)', () => {
  it('своя сборка: версия, загрузчик, моды; кривые позиции отброшены', () => {
    const p = parseSharedPack('AbCdEfGhIjKlMnOpQr_-12', custom)!;
    expect([p.minecraft, p.loader, p.catalog, p.catalogId]).toEqual(['1.20.1', 'Forge', null, null]);
    expect(p.items.map((i) => `${i.source}:${i.projectId}:${i.kind}`)).toEqual(['modrinth:LNytGWDc:mod', 'curseforge:238222:mod', 'modrinth:HVnmMxH1:shader']);
    expect(sharedPackLine(p, plural)).toBe('Minecraft 1.20.1 · Forge · 2 мода');
  });

  it('ссылки старого лаунчера 1.x (recipe): моды с проектом ставим, файлы без проекта — «попроси у друга»', () => {
    const p = parseSharedPack('x', recipe1x)!;
    expect([p.name, p.minecraft, p.loader, p.manual]).toEqual(['Сборка из лаунчера 1.x', '1.20.1', 'Forge', 1]);
    expect(p.items.map((i) => i.projectId)).toEqual(['LNytGWDc', '238222']);
    const withCatalog = parseSharedPack('x', { kind: 'recipe', recipe: { ...recipe1x.recipe, catalog: { source: 'curseforge', projectId: 925200, fileId: 5961034 } } })!;
    expect(withCatalog.catalog).toEqual({ source: 'curseforge', projectId: '925200', fileId: '5961034' });
    expect(withCatalog.items).toEqual([]);
  });

  it('сборка целиком: CurseForge/Modrinth и сборка VORDA', () => {
    expect(parseSharedPack('x', { kind: 'catalog', name: 'ATM9', source: 'curseforge', projectId: 715572, fileId: null })!.catalog).toEqual({ source: 'curseforge', projectId: '715572', fileId: null });
    expect(parseSharedPack('x', { kind: 'catalog', name: 'FO', source: 'modrinth', projectId: '1KVo5zza', fileId: 'xYz12345' })!.catalog).toEqual({ source: 'modrinth', projectId: '1KVo5zza', fileId: 'xYz12345' });
    expect(parseSharedPack('x', { kind: 'catalog', name: 'Immortal', source: 'vorda', projectId: '/packs/ru/immortal.mrpack' })!.catalogId).toBe('immortal');
    expect(parseSharedPack('x', { kind: 'catalog', source: 'evil', projectId: 1 })).toBeNull();
    expect(parseSharedPack('x', null)).toBeNull();
    expect(parseSharedPack('x', { kind: 'custom', items: [] })).toBeNull();
  });

  it('vorda://pack/cf-<id> от лаунчера 2.0.0 — сборка CurseForge/Modrinth целиком', () => {
    expect(catalogRef('cf-925200')).toEqual({ source: 'curseforge', projectId: '925200', fileId: null });
    expect(catalogRef('mr-1kvo5zza')?.source).toBe('modrinth');
    expect([catalogRef('immortal'), catalogRef('cf-abc'), catalogRef('local-my-pack')]).toEqual([null, null, null]);
  });

  it('моды → позиции плана ядра без повторов; загрузчик из «forge-47.4.0»', () => {
    const p = parseSharedPack('x', { ...custom, items: [...custom.items, { projectId: 'LNytGWDc', kind: 'mod', name: 'Create ещё раз' }] })!;
    expect(shareItemRefs(p.items)).toEqual([
      { key: 'mr:LNytGWDc', kind: 'mod', title: 'Create' },
      { key: 'cf:238222', kind: 'mod', title: 'JEI' },
      { key: 'mr:HVnmMxH1', kind: 'shader', title: 'Complementary' },
    ]);
    expect([loaderOf('forge-47.4.0'), loaderOf('neoforge'), loaderOf('vanilla'), loaderOf('evil')]).toEqual(['Forge', 'NeoForge', 'Vanilla', null]);
  });

  it('ссылка в сообщении чата → кнопка «Открыть сборку»', () => {
    expect(packLinkIn('Лови сборку «X»: https://playvorda.ru/p/AbCdEfGhIjKlMnOpQr_-12')).toEqual({ kind: 'share', code: 'AbCdEfGhIjKlMnOpQr_-12' });
    expect(packLinkIn('playvorda.ru/discover/immortal')).toEqual({ kind: 'pack', id: 'immortal' });
    expect(packLinkIn('https://playvorda.ru/discover/cf-925200 зацени')).toEqual({ kind: 'share', code: 'cf-925200' });
    expect(packLinkIn('https://evil.example/p/AbCdEfGhIjKlMnOpQr_-12')).toBeNull();
    expect(packLinkIn('привет')).toBeNull();
  });
});
