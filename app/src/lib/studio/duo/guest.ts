// Студия вдвоём, сторона гостя: принять приглашение → своя копия сборки друга (моды качаются у меня, по рецепту
// хозяина; лишнее убирается — та же досинхронизация, что для входа в мир) → канал до хозяина → вкладка «Студия».
import { call, on } from '$lib/bridge';
import { friendPacks, rememberFriendPack } from '$lib/logic/friendPack';
import { app } from '$lib/state/app.svelte';
import { router } from '$lib/state/router.svelte';
import { tauriApi } from './api';
import { acceptInvite, declineInvite, type DuoInvite } from './net';
import { duo } from './store.svelte';

export type Step = { phase: 'copy' | 'connect' | 'done' | 'error'; text: string; progress: number | null };

/** Копия сборки друга у меня: досинхронизировать имеющуюся или собрать по рецепту. Возвращает папку. */
async function prepareCopy(inv: DuoInvite, step: (s: Step) => void): Promise<string> {
  const catalog = typeof inv.identity?.catalogId === 'string' ? inv.identity.catalogId : '';
  const have = catalog ? (friendPacks()[catalog] ?? null) : null;
  step({ phase: 'copy', text: have ? 'Сверяем твою копию сборки с версией друга' : 'Собираем у тебя копию сборки друга', progress: null });
  // у меня та же версия из каталога, а в рецепте только ссылка на каталог — ставить заново нечего (тест 08.12):
  // свои правки хозяина (квесты, конфиги) придут снимком Студии
  const files = (inv.recipe as { files?: unknown } | null)?.files;
  if (have && !Array.isArray(files) && typeof inv.identity?.releaseId === 'string') {
    const mine = await call('pack_identity', { slug: have }).catch(() => null);
    if (mine?.releaseId === inv.identity.releaseId) return have;
  }
  const r = await call('invite_pack_install', { packId: catalog, recipe: inv.recipe, name: inv.pack.name, identity: inv.identity, slug: have });
  if (!r.jobId) {
    if (!r.slug) throw new Error('Сборка друга ставится из каталога — когда установка закончится, прими приглашение ещё раз.');
    return r.slug;
  }
  // сборка из каталога VORDA, CurseForge или Modrinth — обычная установка: ждём её конца, папку узнаём из него (тест 08.12)
  if (!r.slug) {
    const slug = await installed(r.jobId, catalog, step);
    if (catalog) rememberFriendPack(catalog, slug);
    await app.refreshLibrary();
    return slug;
  }
  const slug = r.slug;
  const { contentApi } = await import('$lib/bridge/content');
  const capi = await contentApi();
  await new Promise<void>((done, fail) => {
    let off: () => void = () => {};
    void capi
      .onBuild((b) => {
        if (b.jobId !== r.jobId) return;
        if (!b.finished) return step({ phase: 'copy', text: b.current ? `Ставим «${b.current}» · ${b.done} из ${b.total}` : `Моды: ${b.done} из ${b.total}`, progress: b.total ? b.done / b.total : null });
        off();
        if (b.error) fail(new Error(b.error));
        else done();
      })
      .then((o) => (off = o));
  });
  await app.refreshLibrary();
  return slug;
}

/** Конец установки сборки: папка новой копии. */
function installed(jobId: string, catalog: string, step: (s: Step) => void): Promise<string> {
  return new Promise<string>((done, fail) => {
    let off: () => void = () => {};
    let over = false;
    void on('install-progress', (p) => {
      if (over || (p.jobId !== jobId && (!catalog || p.id !== catalog))) return;
      if (!p.done) return step({ phase: 'copy', text: p.note || p.stage || 'Ставим сборку друга', progress: p.progress });
      over = true;
      off();
      if (p.error) fail(new Error(p.error === 'cancelled' ? 'Установку сборки друга отменили.' : p.error));
      else if (p.slug) done(p.slug);
      else void app.refreshLibrary().then(() => {
        const s = app.library.find((i) => i.packId === p.id)?.slug;
        if (s) done(s);
        else fail(new Error('Сборка друга встала, но лаунчер не нашёл её в библиотеке. Прими приглашение ещё раз.'));
      });
    }).then((o) => (over ? o() : (off = o)));
  });
}

/** Принять приглашение в Студию. */
export async function joinStudio(inv: DuoInvite, step: (s: Step) => void) {
  const acc = app.account;
  if (!acc) throw new Error('Войди в аккаунт VORDA — Студия друга открывается только по нему.');
  try {
    const slug = await prepareCopy(inv, step);
    step({ phase: 'connect', text: `Соединяемся с ${inv.from.nick}`, progress: null });
    const link = await acceptInvite(inv);
    if (!link) throw new Error(`${inv.from.nick} уже закрыл Студию или связь не установилась.`);
    duo.join(slug, { nick: acc.nick, avatar: acc.avatar }, inv.pack, link, tauriApi);
    router.go({ name: 'instance', slug, tab: 'studio' });
    step({ phase: 'done', text: `Ты в Студии ${inv.from.nick}`, progress: 1 });
  } catch (e) {
    step({ phase: 'error', text: (e as Error).message || 'Не получилось войти в Студию друга.', progress: null });
  }
}

export { declineInvite };
