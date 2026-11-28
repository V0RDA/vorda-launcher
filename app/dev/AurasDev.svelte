<script lang="ts">
  // Смотрины аур (только для разработки: /dev/auras.html на dev-сервере, сессия cosmetics-fx).
  // ?only=soulfire,skulls — выбранные; ?px=12 — размер; ?yaw=-24; ?dance=1 — как в танце; ?still=1 — кадр.
  import Mannequin from '../src/lib/workshop/Mannequin.svelte';
  import { buildItems, type CatalogFile } from '../src/lib/workshop/catalog';
  import file from '../src/lib/workshop/catalog.json';
  import { prefs } from '../src/lib/state/prefs.svelte';

  const q = new URLSearchParams(location.search);
  // смотрины всегда в движении (на машине включено «меньше движения»), ?still=1 — кадр
  if (q.get('still') !== '1') prefs.v.motion = 'full';
  const only = q.get('only')?.split(',');
  const px = Number(q.get('px') ?? 9);
  let yaw = $state(Number(q.get('yaw') ?? -24));
  const all = buildItems(file as unknown as CatalogFile, null, 0);
  // ?wear=hat:wizard,cape:flame — надеть вещи (их эффекты из cosmetic-fx.json) на каждого манекена
  const wear = Object.fromEntries((q.get('wear')?.split(',') ?? []).map((k) => all.find((i) => i.key === k)).filter(Boolean).map((i) => [i!.slot, i!]));
  const items = all.filter((i) => i.slot === 'aura' && (!only || only.includes(i.id)));
</script>

<div class="bar"><label>поворот <input type="range" min="-180" max="180" bind:value={yaw} /></label> {items.length} аур</div>
<div class="grid" style:--w="{px * 34}px" style:--h="{px * 44}px">
  {#each items as it (it.id)}
    <div class="cell">
      <div class="stage"><Mannequin skin="/skins/explorer.png" {px} {yaw} items={{ ...wear, aura: it }} still={q.get('still') === '1'} /></div>
      <span class="name">{it.id} · {it.name}</span>
    </div>
  {/each}
</div>

<style>
  .bar { padding: 8px 12px; position: sticky; top: 0; background: #101018; z-index: 5; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(var(--w), 1fr)); gap: 6px; padding: 8px; }
  .cell { background: radial-gradient(circle at 50% 70%, #262338, #12111a); border-radius: 10px; height: var(--h); position: relative; display: flex; flex-direction: column; align-items: center; justify-content: flex-end; overflow: hidden; }
  .stage { margin-bottom: 26px; }
  .name { position: absolute; top: 6px; left: 8px; font-size: 12px; opacity: 0.8; }
</style>
