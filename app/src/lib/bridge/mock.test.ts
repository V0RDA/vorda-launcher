// Вердикты совместимости на браузерном моке: те же сценарии, что видно в интерфейсе.
import { beforeAll, describe, expect, it } from 'vitest';
import type { BridgeImpl } from './index';
import type * as T from './types';
import { VERDICT_LABEL } from '../logic/verdict';

let bridge: BridgeImpl;
const call = <K extends T.CmdName>(name: K, args: T.CmdArgs<K>) => bridge.call(name, args) as Promise<T.CmdResult<K>>;

beforeAll(async () => {
  // Мок рассчитан на браузер: подставляем минимальные window/localStorage/document
  const store = new Map<string, string>();
  Object.assign(globalThis, {
    window: globalThis,
    document: { hidden: true },
    localStorage: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) },
  });
  bridge = (await import('./mock')).mockBridge;
});

describe('версии загрузчика и память на моке', () => {
  it('Forge 1.20.1: рекомендуемая 47.3.0, последняя 47.4.16; у NeoForge 1.21.1 есть бета; Quilt для 1.12.2 нет', async () => {
    const forge = await call('loader_version_list', { minecraft: '1.20.1', loader: 'Forge' });
    expect(forge.find((v) => v.recommended)?.id).toBe('47.3.0');
    expect(forge.find((v) => v.latest)?.id).toBe('47.4.16');
    const neo = await call('loader_version_list', { minecraft: '1.21.1', loader: 'NeoForge' });
    expect(neo.some((v) => !v.stable)).toBe(true);
    expect(neo.map((v) => v.id)).toContain('21.1.259');
    expect(await call('loader_version_list', { minecraft: '1.12.2', loader: 'Quilt' })).toEqual([]);
  });
  it('своя сборка: слишком старый Forge для Create не применяется, причина видна', async () => {
    const bad = await call('instance_set_loader', { slug: 'moya-create', loaderVersion: '47.2.20' });
    expect(bad.ok).toBe(false);
    expect(bad.verdict?.level).toBe('fatal');
    expect(bad.verdict?.issues[0].detail).toMatch(/Create 0\.5\.1 требует Forge 47\.3/);
    const lib = await call('library_list', undefined as never);
    expect(lib.find((i) => i.slug === 'moya-create')?.loaderVersion).toBe('47.4.10');
    const good = await call('instance_set_loader', { slug: 'moya-create', loaderVersion: '47.4.16' });
    expect(good.ok).toBe(true);
  });
  it('сборка из каталога: версию загрузчика не меняем', async () => {
    expect((await call('instance_set_loader', { slug: 'immortal', loaderVersion: '47.4.16' })).ok).toBe(false);
  });
  it('план памяти как у ядра: Immortal (261 мод) на 16 ГБ — 10 ГБ', async () => {
    expect(await call('instance_memory_plan', { slug: 'immortal' })).toMatchObject({ mode: 'auto', heapMb: 10240, maxHeapMb: 14336 });
  });
  it('сборка из каталога: сменить версию можно только с «отвязать от каталога»', async () => {
    const r = await call('instance_set_loader', { slug: 'tlou', loaderVersion: '47.4.16', unlink: true });
    expect(r.ok).toBe(true);
    expect(r.message).toMatch(/отвязана от каталога/);
    const lib = await call('library_list', undefined as never);
    expect(lib.find((i) => i.slug === 'tlou')).toMatchObject({ packId: null, loaderVersion: '47.4.16' });
  });
  it('обновления: канал не опубликован — честно configured: false', async () => {
    expect(await call('app_check_update', undefined as never)).toMatchObject({ configured: false, latest: null });
  });
});

describe('вердикт сборки на моке', () => {
  it('The Last of Us — «Не запустится»: аддону не хватает EMI', async () => {
    const v = await call('instance_verify', { slug: 'tlou' });
    expect(VERDICT_LABEL[v.level]).toBe('Не запустится');
    expect(v.issues[0].title).toBe('Не хватает мода emi');
    expect(v.issues[0].detail).toMatch(/EMI Loot не запустится без него/);
    expect(v.issues[0].fix?.label).toBe('Поставить emi');
  });
  it('Avaloria — «Может не запуститься»: два файла JEI', async () => {
    const v = await call('instance_verify', { slug: 'avaloria' });
    expect(VERDICT_LABEL[v.level]).toBe('Может не запуститься');
    expect(v.issues[0].title).toBe('Just Enough Items стоит 2 раза');
  });
  it('Immortal — «Готова к запуску»', async () => {
    expect((await call('instance_verify', { slug: 'immortal' })).level).toBe('ok');
  });
  it('исправление из вердикта снимает «Не запустится»', async () => {
    const before = await call('instance_verify', { slug: 'tlou' });
    const r = await call('instance_fix', { slug: 'tlou', fix: before.issues[0].fix! });
    expect(r.ok).toBe(true);
    expect((await call('instance_verify', { slug: 'tlou' })).level).toBe('ok');
  });
  it('мод под чужой загрузчик не ставится и объясняет почему', async () => {
    const r = await call('instance_install_mod', { slug: 'immortal', source: { kind: 'modrinth', projectId: 'sodium' } });
    expect(r.ok).toBe(false);
    expect(r.wrongLoader).toEqual(['Sodium']);
    expect(r.message).toMatch(/Ничего не поставлено/);
    expect((await call('instance_verify', { slug: 'immortal' })).level).toBe('ok');
  });
  it('мод с зависимостями ставится целиком', async () => {
    const r = await call('instance_install_mod', { slug: 'immortal', source: { kind: 'modrinth', projectId: 'irons-spells' } });
    expect(r.ok).toBe(true);
    expect(r.added).toContain("Iron's Lib");
  });
  it('запуск сборки с fatal — reason «mods», а не общий краш', async () => {
    await call('instance_fix', { slug: 'tlou', fix: { kind: 'disable_mod', label: '', file: 'emi.jar' } });
    const states: T.GameState[] = [];
    const off = await bridge.on('game-state', (g) => states.push(g as T.GameState));
    // как у ядра 1.5: команда возвращается сразу, дальше — события (с launchId)
    await call('launch', { slug: 'tlou', world: null });
    await new Promise((r) => setTimeout(r, 900));
    off();
    const last = states[states.length - 1];
    expect((last as { launchId?: string }).launchId).toBeTruthy();
    expect(last).toMatchObject({ state: 'crashed', reason: 'mods', summary: 'Не хватает мода emi' });
  });
});

describe('вход к другу через VORDA Link', () => {
  it('сборку называет ядро; закрытый мир — понятная ошибка', async () => {
    expect(await call('friend_join', { friendId: 'u1' })).toEqual({ slug: 'immortal' });
    await expect(call('friend_join', { friendId: 'u5' })).rejects.toThrow('Друг уже закрыл мир.');
  });
});
