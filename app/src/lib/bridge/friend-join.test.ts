// Вход к другу через подставное ядро (invoke) с настоящей формой ответов. 30.11: сборку друга лаунчер узнаёт по
// ФАЙЛАМ модов (SHA-1), а не по названию — у двух разных сборок «Minecraft 1.20.1 · Forge» паспорта совпадали.
import { describe, expect, it, vi, beforeEach } from 'vitest';

// localStorage в node-окружении тестов нет — простая замена (friendPack помнит собранные по рецепту сборки)
const mem = new Map<string, string>();
(globalThis as { localStorage?: unknown }).localStorage = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v), removeItem: (k: string) => void mem.delete(k), clear: () => mem.clear() };
const calls: { cmd: string; args: unknown }[] = [];
let library: unknown = { instances: [] };
let presenceRecipe: unknown = null;
let packLink = 'inherit';
let runningSlug: string | null = null;
let presenceEmpty = false;
let liveJoin = false;
const HOST_ID = { catalogId: 'local-minecraft-1-20-1-fabric', releaseId: 'local', minecraft: '1.20.1', loader: 'fabric-0.16.10', fingerprint: 'f'.repeat(64) };
let ownIdentity: Record<string, unknown> = { ...HOST_ID };
// моды своих сборок гостя (SHA-1) — по ним, а не по названию, лаунчер узнаёт сборку друга
let mods: Record<string, string[]> = {};
const A = 'a'.repeat(40);
const B = 'b'.repeat(40);
const C = 'c'.repeat(40);
const hostRecipe = (files: string[]) => ({ name: 'Строительство', minecraft: '1.20.1', loader: 'fabric-0.16.10', files: files.map((h, i) => ({ path: `mods/m${i}.jar`, sha1: h })) });
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (cmd: string, args: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd === 'vorda_api' && String(args.route).startsWith('presence/')) {
      if (presenceEmpty) return { status: 200, data: {} };
      return { status: 200, data: { server: 'playvorda.ru:25647', slug: 'host-pack', recipe: presenceRecipe, identity: { ...HOST_ID, name: 'Строительство' } } };
    }
    if (cmd === 'vorda_api') return { status: 200, data: {} };
    if (cmd === 'library_list') return library;
    if (cmd === 'pack_identity') return ownIdentity;
    if (cmd === 'pack_mods') return mods[String(args.slug)] ?? [];
    if (cmd === 'pack_replicate') return 'job-sync';
    if (cmd === 'game_launch') return null;
    if (cmd === 'game_join_running') return liveJoin;
    if (cmd === 'library_settings') return { link: packLink };
    if (cmd === 'game_state') return { running: runningSlug ? { slug: runningSlug } : null };
    if (cmd === 'library_create') return { id: 'friend-copy', name: args.name, minecraft: args.minecraft };
    if (cmd === 'catalog_build') return 'job-1';
    return null;
  },
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: async () => () => {} }));

describe('вход к другу (friend_join)', () => {
  beforeEach(() => {
    calls.length = 0;
    localStorage.clear();
    mods = {};
    presenceRecipe = null;
    ownIdentity = { ...HOST_ID };
  });

  it('ядро отдаёт {instances} — своя сборка с теми же модами находится, и игра запускается к другу', async () => {
    library = { instances: [{ id: 'my-copy', name: 'Строительство', minecraft: '1.20.1' }] };
    presenceRecipe = hostRecipe([A, B]);
    mods = { 'my-copy': [B, A] };
    const { tauriBridge } = await import('./tauri');
    const r = (await tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never)) as { slug: string };
    expect(r.slug).toBe('my-copy');
    expect(calls.find((c) => c.cmd === 'game_launch')?.args).toMatchObject({ slug: 'my-copy', options: { server: 'playvorda.ru:25647', linkHost: 'host-id' } });
  });

  it('владелец 30.11: две сборки с ОДИНАКОВЫМ названием — берётся та, у которой моды как у друга, а не первая', async () => {
    library = { instances: [{ id: 'minecraft-1-20-1-fabric', name: 'Строительство', minecraft: '1.20.1' }, { id: 'minecraft-1-20-1-fabric-2', name: 'Строительство', minecraft: '1.20.1' }] };
    presenceRecipe = hostRecipe([A, C]);
    mods = { 'minecraft-1-20-1-fabric': [A, B], 'minecraft-1-20-1-fabric-2': [A, C] };
    const { tauriBridge } = await import('./tauri');
    const r = (await tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never)) as { slug: string };
    expect(r.slug).toBe('minecraft-1-20-1-fabric-2');
    // ни одна не совпадает по модам — не «первая похожая», а сборка копии друга
    mods = { 'minecraft-1-20-1-fabric': [A, B], 'minecraft-1-20-1-fabric-2': [B, C] };
    const err = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e)) as { code?: string };
    expect(err.code).toBe('no_pack');
  });

  it('паспорт своей сборки совпал (то же имя папки), а моды другие — это НЕ сборка друга', async () => {
    library = { instances: [{ id: 'minecraft-1-20-1-fabric', name: 'Minecraft 1.20.1 · Fabric', minecraft: '1.20.1' }] };
    presenceRecipe = hostRecipe([A]);
    mods = { 'minecraft-1-20-1-fabric': [B] };
    const { tauriBridge } = await import('./tauri');
    const err = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e)) as { code?: string };
    expect(err.code).toBe('no_pack');
  });

  it('своя копия этого друга есть, но он поменял моды — досинхронизировать её (prune), а не собирать новую', async () => {
    library = { instances: [{ id: 'friend-copy', name: 'Строительство', minecraft: '1.20.1' }] };
    localStorage.setItem('vorda.friendPacks', JSON.stringify({ 'local-minecraft-1-20-1-fabric': 'friend-copy' }));
    presenceRecipe = hostRecipe([A, C]);
    mods = { 'friend-copy': [A, B] };
    const { tauriBridge } = await import('./tauri');
    const err = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e)) as { code?: string; pack?: { slug?: string } };
    expect(err.code).toBe('no_pack');
    expect(err.pack?.slug).toBe('friend-copy');
    calls.length = 0;
    const r = (await tauriBridge.call('invite_pack_install' as never, { packId: '', name: 'Строительство', recipe: presenceRecipe, identity: null, slug: 'friend-copy' } as never)) as { jobId: string; slug: string };
    expect(r).toEqual({ jobId: 'job-sync', slug: 'friend-copy' });
    expect(calls.find((c) => c.cmd === 'pack_replicate')?.args).toMatchObject({ slug: 'friend-copy', prune: true });
    expect(calls.some((c) => c.cmd === 'library_create')).toBe(false);
    // после синхронизации вход — именно в неё (trust), без новой сверки
    const ok = (await tauriBridge.call('friend_join' as never, { friendId: 'host-id', invite: { trust: 'friend-copy' } } as never)) as { slug: string };
    expect(ok.slug).toBe('friend-copy');
  });

  it('сборки нет — понятный отказ с кодом no_pack (лаунчер соберёт по рецепту), а не «r.map is not a function»', async () => {
    library = { instances: [] };
    const { tauriBridge } = await import('./tauri');
    const err = await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e);
    expect((err as { code?: string }).code).toBe('no_pack');
    expect(String((err as Error).message)).not.toMatch(/is not a function/);
  });

  it('сборки нет, но у друга в присутствии рецепт — отказ несёт рецепт, чтобы собрать и зайти (владелец 30.11)', async () => {
    library = { instances: [] };
    presenceRecipe = { name: 'Minecraft 1.21.1 · Forge', minecraft: '1.21.1', loader: 'forge-52.1.0', files: [] };
    const { tauriBridge } = await import('./tauri');
    const err = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e)) as { code?: string; pack?: { recipe?: unknown } };
    expect(err.code).toBe('no_pack');
    expect(err.pack?.recipe).toEqual(presenceRecipe);
  });

  it('скрин владельца 30.11: у хозяина нет рецепта — сборка всё равно ставится по паспорту (версия + загрузчик)', async () => {
    library = { instances: [] };
    const { tauriBridge } = await import('./tauri');
    const err = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e)) as { code?: string; pack?: { recipe?: unknown; identity?: unknown } };
    expect(err.code).toBe('no_pack');
    expect(err.pack?.recipe).toEqual({ name: 'Строительство', minecraft: '1.20.1', loader: 'fabric-0.16.10', files: [] });
    calls.length = 0;
    // приглашение без рецепта — тоже: та же версия и тот же загрузчик (52.1.20), без «Друг прислал приглашение без состава»
    const r = (await tauriBridge.call('invite_pack_install' as never, { packId: 'local-minecraft-1-21-1-forge', name: 'Minecraft 1.21.1 · Forge', recipe: null, identity: { catalogId: 'local-minecraft-1-21-1-forge', minecraft: '1.21.1', loader: 'forge-52.1.20', name: 'Minecraft 1.21.1 · Forge' } } as never)) as { jobId: string | null; slug: string };
    expect(r).toEqual({ jobId: null, slug: 'friend-copy' });
    expect(calls.find((c) => c.cmd === 'library_create')?.args).toMatchObject({ minecraft: '1.21.1', loader: 'forge', loaderVersion: '52.1.20' });
  });

  it('совсем старый хозяин без паспорта — версия и загрузчик из имени папки', async () => {
    const { identityFromSlug, recipeFromIdentity } = await import('./tauri');
    expect(identityFromSlug('minecraft-1.21.1-forge-2')).toEqual({ minecraft: '1.21.1', loader: 'forge' });
    expect(identityFromSlug('minecraft-26.3')).toEqual({ minecraft: '26.3', loader: 'vanilla' });
    expect(identityFromSlug('vorda-edenium')).toBeNull();
    expect(recipeFromIdentity({ minecraft: '1.20.1', loader: 'bad loader!' })).toEqual({ name: 'Minecraft 1.20.1', minecraft: '1.20.1', loader: 'vanilla', files: [] });
  });

  it('как в 1.x: присутствие хозяина пустое — вход по адресу и составу из самого приглашения', async () => {
    presenceEmpty = true;
    library = { instances: [{ id: 'my-copy', name: 'Строительство', minecraft: '1.20.1' }] };
    mods = { 'my-copy': [A] };
    const { tauriBridge } = await import('./tauri');
    const invite = { address: 'playvorda.ru:25688', identity: { ...HOST_ID, name: 'Строительство' }, recipe: hostRecipe([A]) };
    const r = (await tauriBridge.call('friend_join' as never, { friendId: 'host-id', invite } as never)) as { slug: string };
    expect(r.slug).toBe('my-copy');
    expect(calls.find((c) => c.cmd === 'game_launch')?.args).toMatchObject({ options: { server: 'playvorda.ru:25688', linkHost: 'host-id' } });
    // моды разные — отказ несёт рецепт из приглашения
    const recipe = hostRecipe(['d'.repeat(40)]);
    const err = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id', invite: { ...invite, recipe } } as never) as Promise<unknown>).catch((e) => e)) as { code?: string; pack?: { recipe?: unknown } };
    expect(err.code).toBe('no_pack');
    expect(err.pack?.recipe).toEqual(recipe);
    presenceEmpty = false;
  });

  it('сборка, поставленная по ссылке «Поделиться» (свой паспорт, другое имя) — узнаётся по тем же модам', async () => {
    library = { instances: [{ id: 'shared-copy', name: 'Другое имя', minecraft: '1.20.1' }] };
    ownIdentity = { catalogId: 'local-shared-copy', releaseId: 'local', minecraft: '1.20.1', loader: 'fabric-0.16.14', fingerprint: 'e'.repeat(64) };
    presenceRecipe = hostRecipe([A, B]);
    mods = { 'shared-copy': [A, B] };
    const { tauriBridge } = await import('./tauri');
    const r = (await tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never)) as { slug: string };
    expect(r.slug).toBe('shared-copy');
  });

  it('настоящий путь интерфейса (call из bridge/index): no_pack и рецепт доходят — гость собирает сборку, а не видит «нет сборки»', async () => {
    vi.resetModules();
    (globalThis as { window?: unknown }).window = { __TAURI_INTERNALS__: {} };
    library = { instances: [] };
    presenceRecipe = { name: 'Create Мастерская', minecraft: '1.20.1', loader: 'forge-47.4.28', files: [{ path: 'mods/a.jar', sha1: A, projectId: 'AANobbMI' }] };
    const { call } = await import('./index');
    const err = (await (call('friend_join', { friendId: 'host-id' }) as Promise<unknown>).catch((e) => e)) as { code?: string; pack?: { recipe?: unknown } };
    expect(err.code).toBe('no_pack');
    expect(err.pack?.recipe).toEqual(presenceRecipe);
    delete (globalThis as { window?: unknown }).window;
  });

  it('сборка друга без модов — создаётся сразу (та же версия и загрузчик), собирать нечего', async () => {
    const { tauriBridge } = await import('./tauri');
    const r = (await tauriBridge.call('invite_pack_install' as never, { packId: 'local-minecraft-1-21-1-forge', name: 'Minecraft 1.21.1 · Forge', recipe: { name: 'Minecraft 1.21.1 · Forge', minecraft: '1.21.1', loader: 'forge-52.1.0', files: [] }, identity: { catalogId: 'local-minecraft-1-21-1-forge' } } as never)) as { jobId: string | null; slug: string };
    expect(r).toEqual({ jobId: null, slug: 'friend-copy' });
    expect(calls.find((c) => c.cmd === 'library_create')?.args).toMatchObject({ minecraft: '1.21.1' });
    expect(calls.some((c) => c.cmd === 'catalog_build')).toBe(false);
  });

  it('03.12 (B4): идёт та же сборка — вход без перезапуска; мод не смог или другая сборка — game_running, без запуска', async () => {
    library = { instances: [{ id: 'my-copy', name: 'Строительство', minecraft: '1.20.1' }] };
    presenceRecipe = hostRecipe([A]);
    mods = { 'my-copy': [A] };
    const { tauriBridge } = await import('./tauri');
    runningSlug = 'my-copy';
    liveJoin = true;
    const r = (await tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never)) as { slug: string; live?: boolean };
    expect(r).toEqual({ slug: 'my-copy', live: true });
    expect(calls.find((c) => c.cmd === 'game_join_running')?.args).toEqual({ slug: 'my-copy', server: 'playvorda.ru:25647', linkHost: 'host-id' });
    expect(calls.some((c) => c.cmd === 'game_launch')).toBe(false);
    // мод ответил busy / не ответил — интерфейс закроет игру и позовёт снова
    calls.length = 0;
    liveJoin = false;
    const busy = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e)) as { code?: string };
    expect(busy.code).toBe('game_running');
    expect(calls.some((c) => c.cmd === 'game_launch')).toBe(false);
    // идёт другая сборка — мод даже не спрашиваем
    calls.length = 0;
    runningSlug = 'other';
    const other = (await (tauriBridge.call('friend_join' as never, { friendId: 'host-id' } as never) as Promise<unknown>).catch((e) => e)) as { code?: string };
    expect(other.code).toBe('game_running');
    expect(calls.some((c) => c.cmd === 'game_join_running' || c.cmd === 'game_launch')).toBe(false);
    runningSlug = null;
  });

  it('VORDA Link у кнопки «Играть»: не спрашивали — inherit; включение сохраняется и сразу действует в идущей игре', async () => {
    const { tauriBridge } = await import('./tauri');
    packLink = 'inherit';
    expect(await tauriBridge.call('link_pack_get' as never, { slug: 'p1' } as never)).toBe('inherit');
    packLink = 'on';
    expect(await tauriBridge.call('link_pack_get' as never, { slug: 'p1' } as never)).toBe('on');
    calls.length = 0;
    runningSlug = 'p1';
    await tauriBridge.call('link_pack_set' as never, { slug: 'p1', on: true } as never);
    expect(calls.find((c) => c.cmd === 'library_save_settings')?.args).toEqual({ slug: 'p1', patch: { link: 'on' } });
    expect(calls.find((c) => c.cmd === 'link_auto_open')?.args).toEqual({ on: true });
    calls.length = 0;
    runningSlug = 'other';
    await tauriBridge.call('link_pack_set' as never, { slug: 'p1', on: false } as never);
    expect(calls.some((c) => c.cmd === 'link_auto_open')).toBe(false);
    runningSlug = null;
  });
});
