<script lang="ts">
  // «Друг поделился сборкой» — открылась ссылка playvorda.ru/p/<код>: что за сборка и «Установить» (или «Открыть»).
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import GenCover from '../components/GenCover.svelte';
  import { app } from '../state/app.svelte';
  import { links } from '../state/links.svelte';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, type SharedPack } from '../bridge';
  import { plural } from '../logic/text';
  import { sfx } from '../sound/audio';

  let { code }: { code: string } = $props();
  let pack = $state.raw<SharedPack | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  $effect(() => {
    const c = code;
    pack = null;
    error = null;
    call('shared_pack_get', { code: c })
      .then((p) => (pack = p))
      .catch((e) => (error = (e as Error).message));
  });

  // Уже стоит такая же (та же карточка каталога или то же имя + версия + загрузчик) — «Открыть»
  const have = $derived(pack ? app.library.find((i) => (pack!.catalogId && i.packId === pack!.catalogId) || (i.name === pack!.name && i.version === pack!.minecraft && i.loader === pack!.loader)) : undefined);
  const mods = $derived(pack ? pack.items.filter((i) => i.kind === 'mod').length : 0);

  function close() {
    links.share = null;
    sfx('close');
  }
  async function install() {
    busy = true;
    try {
      const r = await call('shared_pack_install', { code });
      await app.refreshLibrary();
      toasts.ok(`Ставим «${pack!.name}»`, 'Прогресс — на карточке и в центре управления (Tab). Перед запуском лаунчер проверит моды.');
      links.share = null;
      go({ name: 'instance', slug: r.slug });
    } catch (e) {
      toasts.error('Не получилось поставить', (e as Error).message);
    } finally {
      busy = false;
    }
  }
</script>

<div class="veil" onpointerdown={() => !busy && close()} aria-hidden="true"></div>
<div class="sp panel" role="dialog" aria-modal="true" aria-labelledby="sp-t" use:layer={{ close, modal: true, canDismiss: () => !busy }}>
  {#if error}
    <div class="hd pad">
      <span class="ic bad"><Icon name="link" size={22} /></span>
      <div><div class="lbl">Ссылка на сборку</div><h2 id="sp-t" class="disp">Ссылка больше не работает</h2></div>
    </div>
    <p class="muted">{error} Попроси у друга новую ссылку.</p>
    <div class="acts"><button class="btn big fx" onclick={close}>Понятно</button></div>
  {:else if !pack}
    <p class="muted load"><span class="spin"></span>Открываем ссылку…</p>
  {:else}
    <div class="cv"><GenCover name={pack.name} loader={pack.loader} version={pack.minecraft} modCount={mods} /></div>
    <div class="hd">
      <div>
        <div class="lbl">Друг поделился сборкой</div>
        <h2 id="sp-t" class="disp">{pack.name}</h2>
        <p class="muted">Minecraft {pack.minecraft} · {pack.loader} · {mods} {plural(mods, ['мод', 'мода', 'модов'])}</p>
      </div>
    </div>
    {#if pack.items.length}
      <div class="items">
        {#each pack.items.slice(0, 12) as it (it.source + it.projectId)}<span class="tag">{it.name}</span>{/each}
        {#if pack.items.length > 12}<span class="tag">ещё {pack.items.length - 12}</span>{/if}
      </div>
    {/if}
    <div class="acts">
      {#if have}
        <button class="btn big primary fx" onclick={() => ((links.share = null), go({ name: 'instance', slug: have.slug }))}><Icon name="play" />Открыть — уже стоит</button>
      {:else}
        <button class="btn big primary fx" disabled={busy} onclick={install}><Icon name="download" />{busy ? 'Ставим…' : 'Установить'}</button>
      {/if}
      <button class="btn big ghost fx" onclick={close}>Не сейчас</button>
    </div>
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
</style>
