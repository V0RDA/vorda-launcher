<script lang="ts">
  // Горизонтальная лента: стрелки по краям при наведении, мягкое затухание краёв, листание мышью и колесом.
  // Использование: <Ribbon>{#snippet children(track)}<div class="car" use:track>…</div>{/snippet}</Ribbon>
  // Сам трек остаётся в разметке страницы (её стили, роли, bind:this) — Ribbon только подключает поведение.
  import type { Snippet } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { hscroll } from '../actions/hscroll';
  import { perf } from '../state/perf.svelte';
  import { sfx } from '../sound/audio';

  let { children, label = 'Лента' }: { children: Snippet<[(node: HTMLElement) => { destroy(): void; update?(): void }]>; label?: string } = $props();

  let el: HTMLElement | null = null;
  let left = $state(false);
  let right = $state(false);

  function track(node: HTMLElement) {
    el = node;
    const a = hscroll(node, { onedges: (e) => ((left = e.left), (right = e.right)), reduced: !perf.motion });
    return {
      update: () => a.update({ onedges: (e) => ((left = e.left), (right = e.right)), reduced: !perf.motion }),
      destroy: () => {
        a.destroy();
        el = null;
      },
    };
  }

  function page(dir: -1 | 1) {
    if (!el) return;
    el.scrollBy({ left: dir * el.clientWidth * 0.8, behavior: perf.motion ? 'smooth' : 'auto' });
    sfx('move');
  }
</script>

<div class="rb" class:fl={left} class:fr={right} role="group" aria-label={label}>
  {@render children(track)}
  {#if left}<button class="ar l" tabindex="-1" onclick={() => page(-1)} aria-label="Листать влево"><Icon name="back" size={18} /></button>{/if}
  {#if right}<button class="ar r" tabindex="-1" onclick={() => page(1)} aria-label="Листать вправо"><Icon name="next" size={18} /></button>{/if}
</div>

<style>
  .rb {
    position: relative;
    min-width: 0;
  }
  /* затухание краёв: только с той стороны, куда есть что листать */
  .rb > :global(.hscroll) {
    --fl: 0px;
    --fr: 0px;
    -webkit-mask-image: linear-gradient(90deg, transparent 0, #000 var(--fl), #000 calc(100% - var(--fr)), transparent 100%);
    mask-image: linear-gradient(90deg, transparent 0, #000 var(--fl), #000 calc(100% - var(--fr)), transparent 100%);
    cursor: grab;
    user-select: none;
  }
  .rb.fl > :global(.hscroll) {
    --fl: 48px;
  }
  .rb.fr > :global(.hscroll) {
    --fr: 64px;
  }
  .rb > :global(.hscroll.grabbing) {
    cursor: grabbing;
  }
  .rb > :global(.hscroll.grabbing *) {
    cursor: grabbing;
    pointer-events: none;
  }
  .ar {
    position: absolute;
    top: 50%;
    z-index: 2;
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    margin-top: -19px;
    border-radius: 50%;
    background: rgba(12, 13, 18, 0.86);
    border: 1px solid var(--line-2);
    color: #fff;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
    opacity: 0;
    transform: scale(0.9);
    transition:
      opacity var(--t-el),
      transform var(--t-el) var(--ease);
  }
  .ar.l {
    left: 4px;
  }
  .ar.r {
    right: 8px;
  }
  .rb:hover .ar,
  .rb:focus-within .ar {
    opacity: 1;
    transform: none;
  }
  .ar:hover {
    background: var(--ac);
    color: var(--ac-ink);
  }
</style>
