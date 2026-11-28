<script lang="ts">
  // Выбранный игроком фон вместо сцены сборок: живая сцена, готовое фото или свой файл.
  // calm — на остальных страницах: один статичный кадр под плотным затемнением.
  import { untrack } from 'svelte';
  import Backdrop from './Backdrop.svelte';
  import { homeBg, loadCustom, type CustomBg } from './homeBg.svelte';
  import { PHOTO_LIST, SCENE_BY_ID } from './scenes';
  import { perf } from '../state/perf.svelte';
  import { sleep } from '../state/sleep.svelte';

  // frozen — идёт игра: статичный кадр без затемнения «calm», без анимаций и видео
  let { calm = false, frozen = false }: { calm?: boolean; frozen?: boolean } = $props();

  const c = $derived(homeBg.choice);
  const photo = $derived(c.kind === 'photo' ? PHOTO_LIST.find((p) => p.id === c.id) ?? null : null);
  const isCustom = $derived(c.kind === 'custom');
  const moving = $derived(perf.motion && !calm && !frozen && !sleep.asleep);

  let custom = $state<CustomBg | null>(null);
  let url = $state<string | null>(null);
  let still = $state<string | null>(null);
  let video = $state<HTMLVideoElement | null>(null);

  // свой файл: прочитать из IndexedDB, отдать object URL, освободить при смене
  $effect(() => {
    void homeBg.rev;
    if (!isCustom) return;
    let alive = true;
    let made: string | null = null;
    let madeStill: string | null = null;
    void loadCustom().then(async (f) => {
      if (!alive) return;
      if (!f) {
        homeBg.set({ kind: 'packs', dim: untrack(() => homeBg.choice.dim) });
        return;
      }
      made = URL.createObjectURL(f.blob);
      custom = f;
      url = made;
      // GIF при «меньше движения» — первый кадр
      if (f.kind === 'gif') {
        try {
          const bmp = await createImageBitmap(f.blob);
          const cv = document.createElement('canvas');
          cv.width = bmp.width;
          cv.height = bmp.height;
          cv.getContext('2d')!.drawImage(bmp, 0, 0);
          bmp.close();
          const b = await new Promise<Blob | null>((r) => cv.toBlob(r, 'image/png'));
          cv.width = 0;
          if (b && alive) madeStill = still = URL.createObjectURL(b);
        } catch {
          /* останется анимированный */
        }
      }
    });
    return () => {
      alive = false;
      if (made) URL.revokeObjectURL(made);
      if (madeStill) URL.revokeObjectURL(madeStill);
      url = still = null;
      custom = null;
    };
  });

  // видео: играет только когда есть движение
  $effect(() => {
    const v = video;
    if (!v) return;
    if (moving) void v.play().catch(() => {});
    else v.pause();
  });

  const crop = $derived(custom?.crop ?? { x: 0.5, y: 0.5, z: 1 });
  const mediaStyle = $derived(`object-position:${(crop.x * 100).toFixed(1)}% ${(crop.y * 100).toFixed(1)}%;transform-origin:${(crop.x * 100).toFixed(1)}% ${(crop.y * 100).toFixed(1)}%;transform:scale(${crop.z})`);
</script>

<div class="hb" class:calm aria-hidden="true">
  {#if c.kind === 'scene'}
    <Backdrop scene={SCENE_BY_ID[c.id ?? ''] ?? SCENE_BY_ID.meadow} still={calm || frozen} lift={0.1} live={!!c.live} />
  {:else if photo}
    {#if photo.kind === 'video'}
      <video bind:this={video} class="m" src={photo.src} poster={photo.poster} muted loop playsinline preload="auto"></video>
    {:else}
      <img class="m" src={photo.src} alt="" decoding="async" />
    {/if}
  {:else if custom && url}
    {#if custom.kind === 'video'}
      <video bind:this={video} class="m" src={url} style={mediaStyle} muted loop playsinline preload="auto"></video>
    {:else}
      <img class="m" src={custom.kind === 'gif' && !moving && still ? still : url} alt="" decoding="async" style={mediaStyle} />
    {/if}
  {/if}
  <div class="veil d{c.dim}"></div>
</div>

<style>
  .hb {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: var(--bg);
    z-index: var(--z-scene);
    animation: fadeIn 0.6s ease both;
  }
  .m {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  /* затемнение под текст: слева — под заголовок, снизу — под «Мои сборки» */
  .veil {
    position: absolute;
    inset: 0;
    pointer-events: none;
    transition: background var(--t-page) var(--ease);
  }
  .veil.d0 {
    background:
      linear-gradient(90deg, rgba(6, 7, 10, 0.55) 0%, rgba(6, 7, 10, 0.12) 42%, rgba(6, 7, 10, 0) 66%),
      linear-gradient(180deg, rgba(6, 7, 10, 0.4) 0%, rgba(6, 7, 10, 0) 20%, rgba(6, 7, 10, 0) 62%, rgba(6, 7, 10, 0.7) 100%);
  }
  .veil.d1 {
    background:
      linear-gradient(90deg, rgba(6, 7, 10, 0.74) 0%, rgba(6, 7, 10, 0.24) 46%, rgba(6, 7, 10, 0) 70%),
      linear-gradient(180deg, rgba(6, 7, 10, 0.5) 0%, rgba(6, 7, 10, 0) 22%, rgba(6, 7, 10, 0) 58%, rgba(6, 7, 10, 0.86) 100%);
  }
  .veil.d2 {
    background:
      linear-gradient(90deg, rgba(6, 7, 10, 0.86) 0%, rgba(6, 7, 10, 0.45) 50%, rgba(6, 7, 10, 0.2) 75%),
      linear-gradient(180deg, rgba(6, 7, 10, 0.6) 0%, rgba(6, 7, 10, 0.15) 25%, rgba(6, 7, 10, 0.15) 55%, rgba(6, 7, 10, 0.92) 100%);
  }
  .calm .veil {
    background: rgba(6, 7, 10, 0.82);
  }
</style>
