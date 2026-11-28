<script lang="ts">
  // «Друг поделился сборкой» — открылась ссылка playvorda.ru/p/<код> (или vorda://pack/cf-… от лаунчера 2.0.0).
  // 29.11 (жалоба 23d1dc22): понимаем все виды ссылок (своя сборка, CurseForge/Modrinth целиком, ссылки лаунчера 1.x),
  // ставим одной кнопкой и сразу запускаем игру. Окно можно свернуть — установка и запуск продолжатся сами.
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import GenCover from '../components/GenCover.svelte';
  import { app } from '../state/app.svelte';
  import { links } from '../state/links.svelte';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, type SharedPack } from '../bridge';
  import type { BuildProgress } from '../bridge/content';
  import { plural } from '../logic/text';
  import { sharedPackLine } from '../logic/sharedPack';
  import { sfx } from '../sound/audio';

  let { code }: { code: string } = $props();
  let pack = $state.raw<SharedPack | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  /** установка идёт: задание ядра и его вид */
  let job = $state<{ jobId: string; slug: string | null; via: 'install' | 'build' } | null>(null);
  let build = $state.raw<BuildProgress | null>(null);
  $effect(() => {
    const c = code;
    pack = null;
    error = null;
    job = null;
    call('shared_pack_get', { code: c })
      .then((p) => (pack = p))
      .catch((e) => (error = (e as Error).message));
  });

  // Уже стоит такая же (та же карточка каталога или то же имя + версия + загрузчик) — «Играть»
  const have = $derived(pack ? app.library.find((i) => (pack!.catalogId && i.packId === pack!.catalogId) || (!pack!.catalog && !pack!.catalogId && i.name === pack!.name && i.version === pack!.minecraft && i.loader === pack!.loader)) : undefined);
  const line = $derived(pack ? sharedPackLine(pack, plural) : '');

  // Прогресс: установка сборки целиком — из общих загрузок, своя сборка — из событий catalog_build
  const inst = $derived(job?.via === 'install' ? Object.values(app.installs).find((p) => p.jobId === job!.jobId) ?? null : null);
  const frac = $derived(job?.via === 'build' ? (build && build.total ? build.done / build.total : 0) : (inst?.progress ?? 0));
  const stage = $derived(job?.via === 'build' ? (build?.current ? `Ставим ${build.current}` : 'Проверяем совместимость модов') : (inst?.stage ?? 'Готовим установку'));
  $effect(() => {
    if (job?.via !== 'build') return;
    const id = job.jobId;
    let off: (() => void) | undefined;
    let gone = false;
    void import('../bridge/content').then(async ({ contentApi }) => {
      const o = await (await contentApi()).onBuild((p) => {
        if (p.jobId !== id) return;
        build = p;
        if (p.finished) links.share = null; // дальше — app.launchAfterInstall: запуск или подсказка
      });
      if (gone) o();
      else off = o;
    });
    return () => ((gone = true), off?.());
  });
  // установка сборки целиком закончилась — окно закрывается, игру запускает app
  $effect(() => {
    if (job?.via === 'install' && inst?.done) links.share = null;
  });

  function close() {
    links.share = null;
    sfx('close');
  }
  function hide() {
    links.share = null;
    toasts.show({ title: `Ставим «${pack?.name ?? 'сборку'}»`, text: 'Запустим игру сами, когда всё встанет. Прогресс — в центре управления (Tab).', icon: 'download' });
  }
  async function install() {
    busy = true;
    try {
      const r = await call('shared_pack_install', { code });
      job = r;
      app.launchAfterInstall(r.jobId, r.slug, r.via);
      await app.refreshLibrary();
      sfx('select');
    } catch (e) {
      toasts.error('Не получилось поставить', (e as Error).message);
    } finally {
      busy = false;
    }
  }
  function play(slug: string) {
    links.share = null;
    app.selected = slug;
    void app.launch(slug);
  }
</script>

<div class="veil" onpointerdown={() => !busy && !job && close()} aria-hidden="true"></div>
<div class="sp panel" role="dialog" aria-modal="true" aria-labelledby="sp-t" use:layer={{ close: job ? hide : close, modal: true, canDismiss: () => !busy }}>
  {#if error}
    <div class="hd pad">
      <span class="ic bad"><Icon name="link" size={22} /></span>
      <div><div class="lbl">Ссылка на сборку</div><h2 id="sp-t" class="disp">Ссылка не открылась</h2></div>
    </div>
    <p class="muted">{error}</p>
    <div class="acts"><button class="btn big fx" onclick={close}>Понятно</button></div>
  {:else if !pack}
    <p class="muted load"><span class="spin"></span>Открываем ссылку…</p>
  {:else}
    <div class="cv"><GenCover name={pack.name} loader={pack.loader ?? ''} version={pack.minecraft} modCount={pack.items.length || null} /></div>
    <div class="hd">
      <div>
        <div class="lbl">Друг поделился сборкой</div>
        <h2 id="sp-t" class="disp">{pack.name}</h2>
        <p class="muted">{line}</p>
      </div>
    </div>
    {#if pack.items.length && !job}
      <div class="items">
        {#each pack.items.slice(0, 12) as it (it.source + it.projectId)}<span class="tag">{it.name}</span>{/each}
        {#if pack.items.length > 12}<span class="tag">ещё {pack.items.length - 12}</span>{/if}
      </div>
    {/if}
    {#if pack.manual && !job}
      <p class="note muted"><Icon name="info" size={14} />{pack.manual} {plural(pack.manual, ['мод друг добавил', 'мода друг добавил', 'модов друг добавил'])} файлом — {pack.manual === 1 ? 'его' : 'их'} попроси у друга, остальное поставим сами.</p>
    {/if}
    {#if job}
      <div class="run" aria-live="polite">
        <span class="bar"><i style:transform="scaleX({Math.max(0.03, frac)})"></i></span>
        <span class="muted small">{stage}{job.via === 'build' && build?.total ? ` · ${build.done} из ${build.total}` : ''}</span>
        <span class="muted small">Когда всё встанет, игра запустится сама.</span>
      </div>
      <div class="acts"><button class="btn big ghost fx" onclick={hide}>Свернуть — поставим в фоне</button></div>
    {:else}
      <div class="acts">
        {#if have}
          <button class="btn big primary fx" onclick={() => play(have.slug)}><Icon name="play" />Играть — уже стоит</button>
          <button class="btn big ghost fx" onclick={() => ((links.share = null), go({ name: 'instance', slug: have.slug }))}>Открыть сборку</button>
        {:else}
          <button class="btn big primary fx" disabled={busy} onclick={install}><Icon name="download" />{busy ? 'Начинаем…' : 'Установить и играть'}</button>
          <button class="btn big ghost fx" onclick={close}>Не сейчас</button>
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(3, 4, 6, 0.72);
    animation: fadeIn var(--t-el) both;
  }
  .sp {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(560px, calc(100vw - 32px));
    max-height: calc(100vh - 64px);
    overflow: auto;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 14px;
    padding: 0 0 22px;
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7);
    animation: fadeIn var(--t-panel) both;
  }
  .sp > :not(.cv) {
    margin-left: 22px;
    margin-right: 22px;
  }
  .pad {
    margin-top: 22px;
  }
  .cv {
    height: 180px;
    overflow: hidden;
    border-radius: var(--r3) var(--r3) 0 0;
  }
  .hd {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .hd > div {
    display: grid;
    gap: 4px;
  }
  h2 {
    font-size: 22px;
    font-weight: 700;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r2);
    flex: none;
  }
  .ic.bad {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .items {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .load {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 30px 0 8px;
  }
  .acts {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid var(--fill-3);
    border-top-color: var(--ac);
    animation: spin 0.8s linear infinite;
  }
  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-size: 12.5px;
  }
  .run {
    display: grid;
    gap: 6px;
  }
  .small {
    font-size: 12.5px;
  }
</style>
