<script lang="ts">
  // Кинематографичная 3D-сцена (vox3d). Живая — только на настоящей видеокарте и без «меньше движения»;
  // иначе один кадр, посчитанный полосами и сохранённый в кэш: при следующем открытии — мгновенно, без WebGL.
  import { onDestroy, untrack } from 'svelte';
  import { Vox3D } from './vox3d/gl';
  import { SCENE3D_BY_ID } from './vox3d/scenes';
  import { getStill, putStill, stillKey } from './vox3d/cache';
  import { perf } from '../state/perf.svelte';
  import { sleep } from '../state/sleep.svelte';
  import { pointer } from '../state/pointer.svelte';

  let { id, live, parallax = true, lift = 0, onfail }: { id: string; live: boolean; parallax?: boolean; lift?: number; onfail: () => void } = $props();

  const quality = $derived(perf.level === 'low' ? 'low' : perf.level === 'beauty' ? 'beauty' : 'balance');
  let host: HTMLDivElement;
  let box: HTMLDivElement;
  let lastSize = '';
  let img = $state<string | null>(null);
  let r: Vox3D | null = null;
  let hidden = $state(typeof document !== 'undefined' && document.hidden);
  let gen = 0;

  function free() {
    if (r) {
      r.canvas.remove();
      r.dispose();
    }
    r = null;
  }

  async function mount() {
    const my = ++gen;
    free();
    const b = host.getBoundingClientRect();
    if (b.width < 2 || b.height < 2) return;
    lastSize = Math.round(b.width) + 'x' + Math.round(b.height);
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const cap = quality === 'low' ? 1600 : quality === 'balance' ? 2560 : 3840;
    const k = Math.max(1, Math.ceil((b.width * dpr) / cap));
    const W = Math.round((b.width * dpr) / k);
    const H = Math.round((b.height * dpr) / k);
    const key = stillKey(id, W, H, lift ? ':l' + lift : '');
    if (!live) {
      const hit = await getStill(key);
      if (my !== gen) return;
      if (hit) {
        setImg(URL.createObjectURL(hit));
        return;
      }
    }
    const sc = SCENE3D_BY_ID[id];
    if (!sc || !box) return onfail();
    // свежий холст на каждое построение: сброшенный WebGL-контекст старого не переиспользуется
    const cv = document.createElement('canvas');
    box.replaceChildren(cv);
    try {
      const world = sc.build();
      if (my !== gen) return;
      const ren = new Vox3D(cv, sc, world, { animate: live, quality, parallax, lift });
      r = ren;
      ren.onlost = () => onfail();
      // готовый статичный кадр — в кэш, а WebGL освобождаем (память)
      ren.ondone = () => {
        if (my !== gen) return;
        cv.toBlob((bl) => {
          if (!bl || my !== gen) return;
          void putStill(key, bl);
          if (!ren.running()) {
            setImg(URL.createObjectURL(bl));
            free();
          }
        }, 'image/webp', 0.95);
      };
      ren.resize(b.width, b.height, dpr);
      if (live && !hidden && !sleep.asleep) ren.start();
    } catch {
      onfail();
    }
  }
  function setImg(u: string) {
    if (img) URL.revokeObjectURL(img);
    img = u;
  }

  $effect(() => {
    void id;
    void live;
    void quality;
    void lift;
    untrack(() => void mount());
  });
  $effect(() => {
    const ro = new ResizeObserver(() => {
      const b = host.getBoundingClientRect();
      const sz = Math.round(b.width) + 'x' + Math.round(b.height);
      if (sz === lastSize) return;
      lastSize = sz;
      clearTimeout(t);
      t = setTimeout(() => void mount(), 250);
    });
    let t: ReturnType<typeof setTimeout>;
    ro.observe(host);
    const vis = () => (hidden = document.hidden);
    document.addEventListener('visibilitychange', vis);
    return () => {
      ro.disconnect();
      clearTimeout(t);
      document.removeEventListener('visibilitychange', vis);
    };
  });
  $effect(() => {
    if (!r || !live) return;
    if (!hidden && !sleep.asleep) r.start();
    else r.stop();
  });
  $effect(() => {
    if (parallax && live) r?.setPointer(pointer.mx, pointer.my);
  });
  onDestroy(() => {
    gen++;
    free();
    if (img) URL.revokeObjectURL(img);
  });
</script>

<div class="b3" bind:this={host} aria-hidden="true">
  {#if img}
    <img src={img} alt="" />
  {/if}
  <div class="cv" class:gone={!!img} bind:this={box}></div>
</div>

<style>
  .b3 {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #07080b;
  }
  .cv {
    position: absolute;
    inset: 0;
  }
  .cv.gone {
    display: none;
  }
  .cv :global(canvas),
  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    animation: fadeIn 0.5s ease both;
  }
</style>
