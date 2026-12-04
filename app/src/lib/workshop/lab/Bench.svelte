<script lang="ts" module>
  // Замер манекена (cosmetics-hd, WebGL2): полный образ — одежда, крылья, питомец, аура, шляпа, волосы — и танец.
  // Кадр (среднее и 95-й процентиль интервала rAF), DOM-узлы, элементы с transform, память JS — в window.__bench.
  export interface BenchResult {
    frames: number;
    meanMs: number;
    p95Ms: number;
    maxMs: number;
    dom: number;
    transformed: number;
    heapMB: number | null;
    longTasks: number;
  }
  export function measure(root: Element, seconds = 4): Promise<BenchResult> {
    return new Promise((done) => {
      const gaps: number[] = [];
      let last = performance.now(), long = 0;
      const po = typeof PerformanceObserver !== 'undefined' ? new PerformanceObserver((l) => (long += l.getEntries().length)) : null;
      try {
        po?.observe({ entryTypes: ['longtask'] });
      } catch {
        /* нет longtask */
      }
      const end = last + seconds * 1000;
      const tick = (now: number) => {
        gaps.push(now - last);
        last = now;
        if (now < end) requestAnimationFrame(tick);
        else {
          po?.disconnect();
          const s = [...gaps].sort((a, b) => a - b);
          const all = root.querySelectorAll('*');
          let tf = 0;
          for (const e of all) if (getComputedStyle(e).transform !== 'none') tf++;
          const mem = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
          done({
            frames: gaps.length,
            meanMs: +(gaps.reduce((a, b) => a + b, 0) / gaps.length).toFixed(2),
            p95Ms: +s[Math.floor(s.length * 0.95)].toFixed(2),
            maxMs: +s[s.length - 1].toFixed(2),
            dom: all.length,
            transformed: tf,
            heapMB: mem ? +(mem.usedJSHeapSize / 1048576).toFixed(1) : null,
            longTasks: long,
          });
        }
      };
      requestAnimationFrame(tick);
    });
  }
</script>

<script lang="ts">
  import Mannequin from '../Mannequin.svelte';
  import GlMannequin from '../gl/GlMannequin.svelte';
  import { buildItems, type CatalogFile, type WItem } from '../catalog';
  import { loadModels, type VModel } from '../vox';
  import { withProcWings } from '../procWings';
  import { loadClips, type Clip } from '../clip';

  const q = new URLSearchParams(location.search);
  const engine = q.get('engine') ?? 'css';
  const dance = q.get('dance') ?? 'liquid-arms';
  const LOOK: Record<string, string> = { hat: 'crown', hair: 'long-sunset', body: 'neon-armor', wings: 'dragon-void', pet: 'dragonling', aura: 'soulfire' };

  let file = $state<CatalogFile | null>(null);
  let raw = $state<Record<string, VModel> | null>(null);
  let clips = $state<Record<string, Clip> | null>(null);
  import('../catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  loadModels().then((m) => (raw = m));
  loadClips().then((c) => (clips = c));
  const all = $derived(file ? buildItems(file, null, 0) : []);
  const byKey = $derived(new Map(all.map((i) => [i.key, i])));
  const models = $derived(raw ? withProcWings(raw, all) : null);
  const items = $derived(Object.fromEntries(Object.entries(LOOK).map(([s, id]) => [s, byKey.get(s + ':' + id) ?? null])) as Record<string, WItem | null>);
  const clip = $derived(clips?.[dance] ?? null);
  let host = $state<HTMLElement>();
  let result = $state<BenchResult | null>(null);
  $effect(() => {
    if (!host || !models || !clip) return;
    const id = setTimeout(() => void measure(host!).then((r) => ((result = r), ((window as unknown as { __bench: BenchResult }).__bench = r))), 2500);
    return () => clearTimeout(id);
  });
</script>

<main bind:this={host}>
  {#if file && models && clip}
    {#if engine === 'gl'}
      <GlMannequin skin="/skins/explorer.png" px={13} yaw={-28} {items} {models} {clip} move={{ id: dance, sub: '' }} />
    {:else}
      <Mannequin skin="/skins/explorer.png" px={13} yaw={-28} {items} {models} {clip} move={{ id: dance, sub: '' }} />
    {/if}
  {/if}
  <pre class="res">{engine} · {dance}{result ? '\n' + JSON.stringify(result, null, 1) : '\nзамер…'}</pre>
</main>

<style>
  main {
    position: relative;
    height: 700px;
    display: grid;
    place-items: center;
    background: radial-gradient(ellipse at 50% 35%, #1d2733, #0e1218 70%);
  }
  .res {
    position: absolute;
    left: 8px;
    top: 4px;
    margin: 0;
    font: 11px/1.3 monospace;
    color: #9fb3c8;
  }
</style>
