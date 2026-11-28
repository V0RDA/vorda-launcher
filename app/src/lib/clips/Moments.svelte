<script lang="ts">
  // Галерея «Моменты» в профиле: авто-моменты из игры → ролик 9:16 для TikTok и VK (docs/features/clips.md).
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { clipsApi, type ClipsApi, type ClipsSettings, type ClipsStatus, type MomentItem } from '../bridge/clips';
  import { KIND, bytes, filtered, usage, when, type Filter } from './logic';
  import ClipEditor from './ClipEditor.svelte';
  import ClipSettings from './ClipSettings.svelte';

  let api = $state<ClipsApi | null>(null);
  let items = $state<MomentItem[]>([]);
  let status = $state<ClipsStatus | null>(null);
  let settings = $state<ClipsSettings | null>(null);
  let thumbs = $state<Record<string, string>>({});
  let filter = $state<Filter>('all');
  let loading = $state(true);
  let open = $state<MomentItem | null>(null);
  let settingsOpen = $state(false);

  const shown = $derived(filtered(items, filter));
  const use = $derived(status ? usage(status.usedBytes, status.limitBytes) : null);

  async function load() {
    if (!api) return;
    try {
      [items, status, settings] = await Promise.all([api.list(), api.status(), api.settings()]);
    } catch (e) {
      toasts.error('Моменты не загрузились', (e as Error).message);
    } finally {
      loading = false;
    }
    for (const it of items.slice(0, 24)) {
      if (thumbs[it.id]) continue;
      api.media(it.id, 'thumb').then((u) => (thumbs = { ...thumbs, [it.id]: u })).catch(() => {});
    }
  }

  onMount(() => {
    clipsApi().then((a) => {
      api = a;
      void load();
    });
    return () => Object.values(thumbs).forEach((u) => URL.revokeObjectURL(u));
  });

  async function pin(it: MomentItem) {
    try {
      await api!.pin(it.id, !it.pinned);
      items = items.map((x) => (x.id === it.id ? { ...x, pinned: !x.pinned } : x));
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    }
  }

  async function remove(it: MomentItem) {
    if (!confirm(`Удалить момент «${it.caption}»? Запись и ролик удалятся с диска насовсем.`)) return;
    try {
      await api!.remove(it.id);
      items = items.filter((x) => x.id !== it.id);
      if (status) status = { ...status, usedBytes: Math.max(0, status.usedBytes - it.bytes), count: status.count - 1 };
    } catch (e) {
      toasts.error('Не удалось удалить', (e as Error).message);
    }
  }

  function changed(next: MomentItem) {
    items = items.map((x) => (x.id === next.id ? next : x));
    open = next;
  }
</script>

<section class="card panel moments">
  <header class="ch">
    <h2 class="lbl">Моменты{items.length ? ` · ${items.length}` : ''}</h2>
    <span class="tools">
      {#if items.length}
        <span class="seg3" role="radiogroup" aria-label="Показать">
          {#each [['all', 'Все'], ['ready', 'Ролики'], ['pinned', 'Избранное']] as [id, label] (id)}<button role="radio" aria-checked={filter === id} class:on={filter === id} onclick={() => (filter = id as Filter)}>{label}</button>{/each}
        </span>
      {/if}
      <button class="ibtn" title="Настройки Киноленты" aria-label="Настройки Киноленты" onclick={() => (settingsOpen = true)} disabled={!settings}><Icon name="sliders" size={16} /></button>
    </span>
  </header>

  {#if status && !status.ready}
    <p class="warn small"><Icon name="alert" size={14} />{status.reason}</p>
  {:else if settings && !settings.enabled}
    <p class="muted small">Запись моментов выключена. Включи её в настройках Киноленты.</p>
  {/if}

  {#if loading}
    <div class="grid" aria-busy="true">{#each [0, 1, 2] as i (i)}<div class="tile skel"></div>{/each}</div>
  {:else if !items.length}
    <div class="empty">
      <Icon name="camera" size={22} />
      <p><b>Моментов пока нет.</b> Сохранить — <kbd>F8</kbd> в игре.</p>
    </div>
  {:else if !shown.length}
    <p class="muted small">{filter === 'ready' ? 'Готовых роликов пока нет' : 'В избранном пусто'}</p>
  {:else}
    <div class="grid">
      {#each shown as it (it.id)}
        {@const k = KIND[it.type]}
        <article class="tile">
          <button class="shot fx" style:background-image={thumbs[it.id] ? `url(${thumbs[it.id]})` : undefined} onclick={() => (open = it)} aria-label="Смонтировать: {it.caption}">
            <span class="kind t-{k.tone}"><Icon name={k.icon} size={12} />{k.label}</span>
            {#if it.rendered}<span class="done"><Icon name="play" size={12} />{it.rendered.seconds.toFixed(0)} с</span>{/if}
          </button>
          <div class="info">
            <b title={it.caption}>{it.caption}</b>
            <span class="muted small">{when(it.at)} · {bytes(it.bytes)}</span>
          </div>
          <div class="acts">
            <button class="ibtn sm" class:on={it.pinned} title={it.pinned ? 'Убрать из избранного' : 'В избранное — не удалится при чистке'} aria-pressed={it.pinned} onclick={() => pin(it)}><Icon name="star" size={14} /></button>
            <button class="ibtn sm" title="Удалить" aria-label="Удалить момент" onclick={() => remove(it)}><Icon name="trash" size={14} /></button>
          </div>
        </article>
      {/each}
    </div>
  {/if}

  {#if use && items.length}
    <footer class="foot muted small">
      <span class="bar" aria-hidden="true"><i style:transform="scaleX({use.share})"></i></span>
      {use.text} · только на этом ПК
    </footer>
  {/if}
</section>

{#if open && api && settings}
  <ClipEditor item={open} {api} {settings} onclose={() => (open = null)} onchange={changed} />
{/if}
{#if settingsOpen && api && settings}
  <ClipSettings {api} {settings} {status} onclose={() => (settingsOpen = false)} onchange={(s) => (settings = s)} />
{/if}

<style>
  .moments {
    padding: 18px;
    display: grid;
    gap: 12px;
  }
  .ch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .seg3 {
    display: inline-flex;
    padding: 2px;
    border-radius: 10px;
    background: var(--fill);
  }
  .seg3 button {
    padding: 4px 10px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .seg3 button.on {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .ibtn {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    color: var(--ink-3);
    background: var(--fill);
  }
  .ibtn.sm {
    width: 28px;
    height: 28px;
    background: transparent;
  }
  .ibtn:hover {
    color: var(--ink);
  }
  .ibtn.on {
    color: var(--warn);
  }
  .small {
    font-size: 12px;
  }
  .warn {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--warn);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 12px;
  }
  .tile {
    display: grid;
    gap: 8px;
    min-width: 0;
  }
  .skel {
    aspect-ratio: 16 / 9;
    border-radius: var(--r2);
    background: var(--fill);
    animation: pulse 1.2s ease-in-out infinite alternate;
  }
  @keyframes pulse {
    to {
      opacity: 0.5;
    }
  }
  .shot {
    position: relative;
    aspect-ratio: 16 / 9;
    border-radius: var(--r2);
    background: var(--bg-3) center / cover;
    overflow: hidden;
    outline-offset: 2px;
  }
  .shot:hover {
    filter: brightness(1.08);
  }
  .kind,
  .done {
    position: absolute;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 750;
    background: rgb(0 0 0 / 0.55);
    color: #fff;
  }
  .kind {
    left: 6px;
    top: 6px;
  }
  .done {
    right: 6px;
    bottom: 6px;
    background: var(--ac);
    color: var(--ac-ink);
  }
  .t-warn {
    color: var(--warn);
  }
  .t-danger {
    color: var(--bad);
  }
  .t-ok {
    color: var(--ok);
  }
  .t-accent {
    color: var(--ac);
  }
  .info {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .info b {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acts {
    display: flex;
    gap: 2px;
    margin-top: -6px;
  }
  .empty {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--fill);
    color: var(--ink-2);
    font-size: 13px;
    line-height: 1.5;
  }
  kbd {
    padding: 1px 6px;
    border-radius: 6px;
    background: var(--fill-2);
    font-family: var(--f-mono);
    font-size: 12px;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .bar {
    flex: 0 0 90px;
    height: 4px;
    border-radius: 2px;
    background: var(--fill);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
  }
</style>
