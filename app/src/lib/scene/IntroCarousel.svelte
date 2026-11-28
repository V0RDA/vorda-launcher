<script lang="ts">
  // Живая карусель сборок — фон вводных экранов (вход, регистрация, «Что любишь?», загрузка),
  // пока своя сборка ещё не выбрана. Обложки медленно проплывают с параллаксом и кроссфейдом,
  // у активной — название и фраза. Только transform и opacity; во сне всё на паузе.
  import { fade } from 'svelte/transition';
  import { SHOWCASE } from './showcase';
  import { perf } from '../state/perf.svelte';
  import { pointer } from '../state/pointer.svelte';
  import { sleep } from '../state/sleep.svelte';

  let { caption = true, only = null }: { caption?: boolean; only?: string | null } = $props();

  const list = $derived(only ? SHOWCASE.filter((p) => p.id === only) : SHOWCASE);
  let cur = $state(0);
  const active = $derived(list[cur % list.length] ?? SHOWCASE[0]);
  const live = $derived(perf.rich && perf.motion);

  // Один таймер; во сне и при «Уменьшить движение» снят
  $effect(() => {
    if (sleep.asleep || list.length < 2) return;
    const t = setInterval(() => (cur = (cur + 1) % list.length), live ? 7000 : 12000);
    return () => clearInterval(t);
  });

  const strip = $derived([...SHOWCASE, ...SHOWCASE]);
  const par = (k: number, ky: number) => (live ? `translate3d(${(-pointer.mx * k).toFixed(1)}px,${(-pointer.my * ky).toFixed(1)}px,0)` : 'none');
</script>

<div class="intro" class:live aria-hidden="true">
  {#key active.id}
    <div class="bg" in:fade={{ duration: live ? 1600 : 0 }} out:fade={{ duration: live ? 1600 : 0 }}>
      <div class="pan" style:transform={par(18, 10)}>
        <img src="/covers/{active.id}.webp" alt="" decoding="async" />
      </div>
    </div>
  {/key}
  <div class="shade"></div>

  {#if !only}
    <div class="strip-wrap" style:transform={par(40, 14)}>
      <div class="strip">
        {#each strip as p, i (p.id + i)}
          <div class="thumb" class:on={p.id === active.id}>
            <img src="/covers/thumb/{p.id}.webp" srcset="/covers/thumb/{p.id}.webp 384w, /covers/{p.id}.webp 1200w" sizes="auto" alt="" loading="lazy" decoding="async" width="384" height="216" />
            {#if p.id === active.id}<span class="tn">{p.name}</span>{/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if caption}
    {#key active.id}
      <div class="cap" in:fade={{ duration: 600, delay: live ? 500 : 0 }}>
        <span class="lbl">Сборки VORDA</span>
        <b class="disp">{active.name}</b>
        <span class="ph">{active.phrase}</span>
      </div>
    {/key}
  {/if}
</div>

<style>
  .intro {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: var(--bg);
    z-index: var(--z-scene);
  }
  .bg {
    position: absolute;
    inset: 0;
  }
  .pan {
    position: absolute;
    inset: -40px;
    transition: transform 1.4s var(--ease);
  }
  .pan img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0.62;
  }
  .live .pan img {
    animation: ken 9s ease-out both;
  }
  .shade {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(ellipse 46% 60% at 50% 46%, rgba(6, 7, 10, 0.72), rgba(6, 7, 10, 0.2) 75%),
      linear-gradient(180deg, rgba(6, 7, 10, 0.55) 0%, rgba(6, 7, 10, 0) 30%, rgba(6, 7, 10, 0.35) 70%, rgba(6, 7, 10, 0.92) 100%);
  }
  .strip-wrap {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 26px;
    transition: transform 1.4s var(--ease);
  }
  .strip {
    display: flex;
    gap: 16px;
    width: max-content;
  }
  .live .strip {
    animation: drift 140s linear infinite;
  }
  .thumb {
    position: relative;
    width: 176px;
    height: 99px;
    border-radius: var(--r2);
    overflow: hidden;
    opacity: 0.45;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    transition:
      opacity 1.2s var(--ease),
      transform 1.2s var(--ease);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .thumb.on {
    opacity: 1;
    transform: translateY(-10px) scale(1.08);
    box-shadow:
      0 0 0 2px var(--ac),
      0 18px 40px rgba(0, 0, 0, 0.6);
  }
  .tn {
    position: absolute;
    left: 8px;
    right: 8px;
    bottom: 6px;
    font-size: 12px;
    font-weight: 800;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.9);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cap {
    position: absolute;
    left: 40px;
    bottom: 160px;
    display: grid;
    gap: 4px;
    max-width: 380px;
    text-shadow: 0 2px 16px rgba(0, 0, 0, 0.7);
  }
  .cap b {
    font-size: 26px;
    font-weight: 700;
    line-height: 1.1;
  }
  .ph {
    font-size: 14px;
    color: var(--ink-2);
  }
  @keyframes ken {
    from {
      transform: scale(1.1) translate3d(1.5%, 0, 0);
    }
    to {
      transform: scale(1.02);
    }
  }
  @keyframes drift {
    from {
      transform: translate3d(0, 0, 0);
    }
    to {
      transform: translate3d(-50%, 0, 0);
    }
  }
  @media (max-width: 1100px) {
    .cap {
      display: none;
    }
  }
</style>
