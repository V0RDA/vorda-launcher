<script lang="ts">
  // Проверка «карточка = примерка» по картинкам (правка владельца 06.12, только dev): ?row=pets
  // Для каждого питомца: было (старая карточка — воксельная модель или куб), стало (ItemThumb) и надето (мини-манекен
  // с питомцем; пиксели питомца — разница кадров с ним и без него). Сравнение — гистограммы оттенков (12 корзин по
  // насыщенности + серые по яркости): пересечение < 0,5 — карточка «не похожа на себя». Итог — window.__shot
  // (node tools/lab-shot.mjs … "window.__shot" печатает его последней строкой).
  import ItemThumb from '../ItemThumb.svelte';
  import GlThumb from '../gl/GlThumb.svelte';
  import { buildItems, type CatalogFile, type WItem } from '../catalog';
  import { loadModels, thumbOf, type VModel } from '../vox';
  import { boxThumb } from '../thumbs';
  import { petBoxes, withRarity } from '../accessories';
  import { withProcWings } from '../procWings';
  import { untrack } from 'svelte';

  const q = new URLSearchParams(location.search);
  const only = q.get('pets')?.split(',') ?? null;
  const S = 96;
  let file = $state<CatalogFile | null>(null);
  import('../catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  let raw = $state<Record<string, VModel> | null>(null);
  loadModels().then((m) => (raw = m));
  const all = $derived(file ? buildItems(file, null, 0) : []);
  const models = $derived(raw ? withProcWings(raw, all) : null);
  const list = $derived(all.filter((i) => i.slot === 'pet' && (!only || only.includes(i.id))));
  // старая карточка: модель мода картинкой или коробки petBoxes(…, false), как ItemThumb до 06.12
  const old = new Map<string, string>();
  let oldReady = $state(0);
  $effect(() => {
    if (!models || !list.length) return;
    const ms = models, ls = list;
    // только models/list: счётчик oldReady пишется из промисов — без untrack эффект перезапускал бы сам себя
    untrack(() => {
      for (const i of ls) {
        const m = ms[i.key];
        if (m) old.set(i.id, thumbOf(i.key, m, S));
        else void boxThumb('old|' + i.key, withRarity(petBoxes(i.m, i.p, false), i.rarity, i.p, 'ginger'), S / 14, 0.72, S).then((u) => (old.set(i.id, u), oldReady++));
      }
      oldReady++;
    });
  });

  type Hist = number[];
  function hist(px: Uint8ClampedArray, mask: ((i: number) => boolean) | null): Hist | null {
    const h = new Array(16).fill(0);
    let n = 0;
    for (let i = 0; i < px.length; i += 4) {
      if (px[i + 3] < 128 || (mask && !mask(i))) continue;
      const r = px[i] / 255, g = px[i + 1] / 255, b = px[i + 2] / 255, mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
      if (d < 0.12 || mx < 0.12) h[12 + Math.min(3, Math.floor(mx * 4))]++;
      else {
        let hue = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
        if (hue < 0) hue += 6;
        h[Math.floor(hue * 2) % 12]++;
      }
      n++;
    }
    return n < 30 ? null : h.map((v) => v / n);
  }
  const overlap = (a: Hist, b: Hist) => a.reduce((s, v, i) => s + Math.min(v, b[i]), 0);
  function pixels(el: Element | null, w = S, h = S): Uint8ClampedArray | null {
    if (!el) return null;
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    const x = c.getContext('2d', { willReadFrequently: true })!;
    try {
      x.drawImage(el as CanvasImageSource, 0, 0, w, h);
    } catch {
      return null;
    }
    return x.getImageData(0, 0, w, h).data;
  }
  const rows: Record<string, { was?: number; now?: number }> = $state({});
  function measure() {
    let pending = 0;
    for (const i of list) {
      const row = document.querySelector(`[data-pet="${i.id}"]`);
      if (!row) continue;
      const W = 160, H = 160;
      const on = pixels(row.querySelector('.worn canvas'), W, H), off = pixels(row.querySelector('.bare canvas'), W, H);
      const now = pixels(row.querySelector('.now canvas, .now img.model'));
      const was = pixels(row.querySelector('.was img'));
      const diff = on && off ? (k: number) => Math.abs(on[k] - off[k]) + Math.abs(on[k + 1] - off[k + 1]) + Math.abs(on[k + 2] - off[k + 2]) + Math.abs(on[k + 3] - off[k + 3]) > 24 : null;
      const hw = on && diff ? hist(on, diff) : null, hn = now ? hist(now, null) : null, ho = was ? hist(was, null) : null;
      if (!hw || !hn || !ho) {
        pending++;
        continue;
      }
      rows[i.id] = { was: +overlap(ho, hw).toFixed(2), now: +overlap(hn, hw).toFixed(2) };
    }
    return pending;
  }
  let tries = 0;
  $effect(() => {
    if (!models || !list.length || !oldReady) return;
    const t = setInterval(() => {
      const left = measure();
      if (left && ++tries < 90) return;
      clearInterval(t);
      const v = Object.entries(rows);
      (window as unknown as { __shot: unknown }).__shot = {
        pets: v.length,
        unmeasured: left,
        badNow: v.filter(([, r]) => (r.now ?? 0) < 0.5).map(([id, r]) => `${id} ${r.now}`),
        badWas: v.filter(([, r]) => (r.was ?? 0) < 0.5).map(([id, r]) => `${id} ${r.was}`),
        minNow: Math.min(...v.map(([, r]) => r.now ?? 1)),
      };
    }, 1000);
    return () => clearInterval(t);
  });
  const pet = (i: WItem) => ({ pet: i }) as Record<string, WItem | null>;
</script>

<main>
  {#if models}
    <header><b>Питомец</b><span>было</span><span>стало</span><span>надето</span></header>
    {#each list as i (i.id)}
      {@const r = rows[i.id]}
      <section data-pet={i.id}>
        <b>{i.name}<small>{r ? `${r.was} → ${r.now}` : '…'}</small></b>
        <span class="was">{#if oldReady && old.get(i.id)}<img src={old.get(i.id)} alt="" width={S} height={S} />{/if}</span>
        <span class="now"><ItemThumb item={i} size={S} model={models[i.key] ?? null} /></span>
        <span class="worn"><GlThumb skin="/skins/explorer.png" px={2.6} yaw={-24} items={pet(i)} {models} /></span>
        <span class="bare" hidden><GlThumb skin="/skins/explorer.png" px={2.6} yaw={-24} items={{}} {models} /></span>
      </section>
    {/each}
  {:else}
    <p>Загрузка…</p>
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    background: #0b0e13;
    color: #cfd8e3;
    font: 12px/1.2 system-ui;
  }
  main {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 4px 14px;
    padding: 8px;
  }
  header {
    display: none;
  }
  section {
    display: grid;
    grid-template-columns: 92px 96px 96px 1fr;
    align-items: center;
    gap: 6px;
    background: #121821;
    border-radius: 10px;
    padding: 2px 6px;
    height: 118px;
    overflow: hidden;
  }
  section b small {
    display: block;
    font-weight: 400;
    opacity: 0.7;
    margin-top: 4px;
  }
  .worn {
    height: 112px;
    overflow: hidden;
    display: grid;
    place-items: center;
  }
  .bare[hidden] {
    display: block !important;
    position: absolute;
    left: -9999px;
  }
</style>
