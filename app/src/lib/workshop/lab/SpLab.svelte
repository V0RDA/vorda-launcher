<script lang="ts">
  // Витрина Skin+ × вещи головы (только dev): ?row=sp — все причёски Skin+ с шляпой/причёской Мастерской крупно.
  // ?hat=tiara-amethyst — шляпа (пусто — без), ?hair=long-sunset — причёска Мастерской, ?looks=a,b — только эти образы,
  // ?yaw=… ?pitch=… ?engine=css — CSS-манекен для сравнения.
  // ?sel={…}&skin=/skins/arcanist.png — один манекен с выбором Skin+ как в config/vorda-skinplus.json (кадр «лаунчер / игра»).
  import GlMannequin from '../gl/GlMannequin.svelte';
  import CssMannequin from '../Mannequin.svelte';
  import { buildItems, type CatalogFile, type WItem } from '../catalog';
  import { loadModels, type VModel } from '../vox';
  import { withProcWings } from '../procWings';
  import { colorsOf, EMPTY, loadCatalog, type Catalog, type Selection } from '../../skins/skinplus';
  import type { SkinPlusView } from '../../skins/SkinPlusLayer.svelte';

  const q = new URLSearchParams(location.search);
  const hat = q.get('hat') ?? 'tiara-amethyst';
  const hair = q.get('hair') ?? '';
  const yaw = Number(q.get('yaw') ?? -30);
  const pitch = Number(q.get('pitch') ?? 0);
  const px = Number(q.get('px') ?? 14);
  const dy = Number(q.get('dy') ?? 30);
  const only = q.get('looks')?.split(',') ?? null;
  const Mannequin = q.get('engine') === 'css' ? CssMannequin : GlMannequin;

  let file = $state<CatalogFile | null>(null);
  import('../catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  let raw = $state<Record<string, VModel> | null>(null);
  loadModels().then((m) => (raw = m));
  let cat = $state<Catalog | null>(null);
  void loadCatalog().then((c) => (cat = c));
  const all = $derived(file ? buildItems(file, null, 0) : []);
  const byKey = $derived(new Map(all.map((i) => [i.key, i])));
  const models = $derived(raw ? withProcWings(raw, all) : null);
  const ears = q.get('ears') ?? '';
  const items = $derived({ hat: hat ? (byKey.get('hat:' + hat) ?? null) : null, hair: hair ? (byKey.get('hair:' + hair) ?? null) : null, ears: ears ? (byKey.get('ears:' + ears) ?? null) : null } as Record<string, WItem | null>);
  const looks = $derived(cat ? Object.keys(cat.looks).filter((k) => !only || only.includes(k)) : []);
  const one = q.get('sel');
  const oneView = $derived.by((): SkinPlusView | null => {
    if (!cat || !one) return null;
    const sel = { ...EMPTY, ...JSON.parse(one) } as Selection;
    return { cat, sel, colors: colorsOf(sel, cat), tex: q.get('skin') ?? '/skins/explorer.png', slim: false, skinTone: null, moving: false, seed: 7 };
  });
  const view = (id: string): SkinPlusView => {
    const L = cat!.looks[id];
    const sel: Selection = { v: 1, look: id, body: L.body, hair: L.hair ?? null, face: L.face ?? null, expr: L.expr ?? 'neutral', acc: L.acc ?? [], colors: {} };
    return { cat: cat!, sel, colors: colorsOf(sel, cat!), tex: `/skinplus/looks/${id}.png`, slim: true, skinTone: null, moving: false, seed: 7 };
  };
</script>

<main>
  {#if oneView && models && file}
    <figure class="one">
      <div class="stage" style:--px="{px}px" style:top="{dy}px">
        <Mannequin skin={oneView.tex} {px} {yaw} {pitch} {items} {models} skinplus={oneView} still />
      </div>
    </figure>
  {:else if cat && models && file}
    {#each looks as id (id)}
      {@const v = view(id)}
      <figure>
        <div class="stage" style:--px="{px}px" style:top="{dy}px">
          <Mannequin skin={v.tex} slim {px} {yaw} {pitch} {items} {models} skinplus={v} still />
        </div>
        <figcaption>{cat.looks[id].name ?? id} · {v.sel.hair}</figcaption>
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
    grid-template-columns: repeat(6, 200px);
    gap: 8px;
    padding: 8px;
  }
  figure.one {
    grid-column: 1 / -1;
    width: 520px;
    height: 640px;
  }
  figure {
    margin: 0;
    background: radial-gradient(ellipse at 50% 35%, #1d2733, #0e1218 70%);
    border-radius: 12px;
    overflow: hidden;
    height: 230px;
    position: relative;
  }
  .stage {
    position: absolute;
    left: 50%;
    top: 30px;
    transform: translateX(-50%);
  }
  figcaption {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    font: 600 11px/1 system-ui;
    padding: 7px 10px;
    background: #0e1218cc;
  }
</style>
