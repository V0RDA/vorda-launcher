<script lang="ts">
  // Обложка сборки с запасным путём (OWNER-22-11, L17): превью → полная обложка → обложка из packs/covers.json →
  // иконка проекта на сгенерированной сцене → сгенерированная плашка с названием. Картинка проявляется после
  // загрузки, поэтому значок «битой картинки» не виден никогда. Заполняет родителя целиком (родитель задаёт размер).
  import GenCover from './GenCover.svelte';
  import { COVER_OVERRIDES } from '../logic/cover-overrides';
  import { coverCandidates, coverSrcset, markFailed, markLoaded, wasLoaded } from '../logic/covers';

  let {
    src,
    name,
    loader = '',
    version = '',
    modCount = null,
    id = null,
    extra = null,
    compact = true,
    eager = false,
    width = 640,
    height = 360,
    shown = $bindable(false),
  }: {
    src: string | null | undefined;
    name: string;
    loader?: string;
    version?: string;
    modCount?: number | null;
    /** id карточки каталога — обложка и иконка из packs/covers.json */
    id?: string | null;
    /** ещё один адрес на крайний случай (например, первый скриншот) */
    extra?: string | null;
    compact?: boolean;
    eager?: boolean;
    width?: number;
    height?: number;
    /** true — показана настоящая картинка (а не сгенерированная) */
    shown?: boolean;
  } = $props();

  const ov = $derived(id ? COVER_OVERRIDES[id] : undefined);
  const list = $derived(coverCandidates(src, [ov?.cover, extra]));
  let errs = $state<string[]>([]);
  const url = $derived(list.find((u) => !errs.includes(u)) ?? null);
  let ready = $state(false);

  $effect(() => {
    shown = !!url;
  });
  $effect.pre(() => {
    ready = !!url && wasLoaded(url);
  });

  function fail(u: string) {
    markFailed(u);
    errs = [...errs, u];
  }
  function load(u: string) {
    markLoaded(u);
    ready = true;
  }
</script>

{#if url}
  {#key url}
    <img
      class="cvr"
      class:ready
      src={url}
      srcset={coverSrcset(url) ?? undefined}
      sizes={eager ? '(min-width: 1px) 100vw' : 'auto'}
      alt=""
      {width}
      {height}
      loading={eager ? 'eager' : 'lazy'}
      decoding="async"
      onload={() => load(url)}
      onerror={() => fail(url)}
    />
  {/key}
{:else}
  <GenCover {name} {loader} {version} {modCount} {compact} icon={ov?.icon} credit={ov?.icon && !compact ? [ov.author, ov.source].filter(Boolean).join(' · ') : null} />
{/if}

<style>
  .cvr {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transition: opacity var(--t-el) var(--ease);
    background: var(--bg-3);
  }
  .cvr.ready {
    opacity: 1;
  }
  :global(:root[data-gfx='low']) .cvr {
    transition: none;
  }
</style>
