<script lang="ts">
  // Витрина: одинаковые кадры героев каталога (корона, плащ, крылья, броня, питомец, аура) — для сравнения «до/после».
  // ?row=hero — полный рост; ?row=close — крупно; ?yaw=… — поворот; ?still=0 — с анимацией простоя.
  import CssMannequin from '../Mannequin.svelte';
  import GlMannequin from '../gl/GlMannequin.svelte';
  import { buildItems, type CatalogFile, type WItem } from '../catalog';
  import { loadModels, type VModel } from '../vox';
  import { capeTexture } from '../texture';
  import { withProcWings } from '../procWings';
  import RarityReveal from '../RarityReveal.svelte';

  const q = new URLSearchParams(location.search);
  const row = q.get('row') ?? 'hero';
  const still = q.get('still') !== '0';
  const yaw0 = Number(q.get('yaw') ?? -28);
  const Mannequin = q.get('engine') === 'gl' ? GlMannequin : CssMannequin; // ?engine=gl — WebGL2-манекен
  const rev = q.get('reveal'); // ?reveal=0..5 — открытие по редкости поверх первой клетки

  type Cell = { t: string; items: Record<string, string>; cape?: string; yaw?: number; px?: number; dy?: number };
  const HERO: Cell[] = [
    { t: 'Корона · плащ', items: { hat: 'crown' }, cape: 'aurora', yaw: 205 },
    { t: 'Крылья', items: { wings: 'dragon-void' }, yaw: 150 },
    { t: 'Броня', items: { body: 'neon-armor', face: 'star-visor' } },
    { t: 'Питомец', items: { pet: 'dragonling', hair: 'long-sunset' } },
    { t: 'Аура', items: { hat: 'flame-crown', aura: 'soulfire' } },
  ];
  const CLOSE: Cell[] = [
    { t: 'Корона', items: { hat: 'crown' }, px: 20, dy: 150, yaw: -32 },
    { t: 'Огненная корона', items: { hat: 'flame-crown' }, px: 20, dy: 150, yaw: -32 },
    { t: 'Крылья', items: { wings: 'angel-gold' }, yaw: 160, px: 10, dy: 20 },
    { t: 'Шлем', items: { hat: 'astro' }, px: 18, dy: 130, yaw: -32 },
    { t: 'Нагрудник', items: { body: 'obsidian-plate' }, px: 15, dy: -10, yaw: -32 },
    { t: 'Крылья феникса', items: { wings: 'phoenix' }, yaw: 160, px: 10, dy: 20 },
  ];
  const cells = row === 'close' ? CLOSE : HERO;

  let file = $state<CatalogFile | null>(null);
    import('../catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  let raw = $state<Record<string, VModel> | null>(null);
  loadModels().then((m) => (raw = m));
  const all = $derived(file ? buildItems(file, null, 0) : []);
  const byKey = $derived(new Map(all.map((i) => [i.key, i])));
  // ?nomodels=1 — без моделей мода (коробки, SVG-крылья)
  const models = $derived(raw ? (q.get('nomodels') ? {} : withProcWings(raw, all)) : null);
  const itemsOf = (c: Cell) => Object.fromEntries(Object.entries(c.items).map(([s, id]) => [s, byKey.get(s + ':' + id) ?? null])) as Record<string, WItem | null>;
  const capeOf = (c: Cell) => (c.cape ? byKey.get('cape:' + c.cape) : undefined);
</script>

<main class:close={row === 'close'}>
  {#if file && models}
    {#each cells as c, i (i)}
      {@const cape = capeOf(c)}
      <figure>
        <div class="stage" style:--dy="{c.dy ?? 0}px">
          <Mannequin skin="/skins/explorer.png" px={c.px ?? 8.2} yaw={c.yaw ?? yaw0} items={itemsOf(c)} {models} cape={cape ? capeTexture(cape.m, cape.p) : null} capeItem={cape ?? null} {still} />
        </div>
        {#if rev !== null && i === 0}<RarityReveal tier={Number(rev)} name="Кристальная корона" />{/if}
        <figcaption>{c.t}</figcaption>
      </figure>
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
  }
  main {
    display: grid;
    grid-template-columns: repeat(3, 250px);
    gap: 10px;
    padding: 10px 12px;
  }
  figure {
    position: relative;
    margin: 0;
    background: radial-gradient(ellipse at 50% 35%, #1d2733, #0e1218 70%);
    border-radius: 14px;
    overflow: hidden;
  }
  .stage {
    height: 330px;
    display: grid;
    place-items: end center;
    padding-bottom: 18px;
    box-sizing: border-box;
    transform: translateY(var(--dy));
  }
  .close .stage {
    height: 300px;
    align-items: start;
    padding-top: 24px;
  }
  figcaption {
    font: 600 13px/1 system-ui;
    padding: 10px 14px 12px;
    opacity: 0.8;
  }
</style>
