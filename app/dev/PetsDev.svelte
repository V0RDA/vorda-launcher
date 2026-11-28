<script lang="ts">
  // Смотрины питомцев (только для разработки: /dev/pets.html на dev-сервере). Все питомцы, состояния, поворот.
  import Pet3D from '../src/lib/workshop/Pet3D.svelte';
  import { loadPets, type PetState } from '../src/lib/workshop/pets';

  const q = new URLSearchParams(location.search);
  let ids = $state<string[]>([]);
  let st = $state<PetState | null>((q.get('state') as PetState) || null);
  let yaw = $state(Number(q.get('yaw') ?? -30));
  let px = $state(Number(q.get('px') ?? 14));
  let pitch = $state(Number(q.get('pitch') ?? -12));
  const only = q.get('only');
  loadPets().then((b) => (ids = Object.keys(b?.pets ?? {}).filter((i) => !only || only.split(',').includes(i) || only.split(',').includes(b!.pets[i].species))));
</script>

<div class="bar">
  {#each [null, 'idle', 'move', 'sit', 'happy'] as s}<button class:on={st === s} onclick={() => (st = s as PetState | null)}>{s ?? 'авто'}</button>{/each}
  <label>поворот <input type="range" min="-180" max="180" bind:value={yaw} /></label>
  <label>наклон <input type="range" min="-60" max="30" bind:value={pitch} /></label>
  <label>размер <input type="range" min="6" max="30" bind:value={px} /></label>
</div>
<div class="grid" style:--cell={(q.get("cell") ?? 230) + "px"}>
  {#each ids as id (id)}
    <div class="cell">
      <div class="stage" style:transform="rotateX({pitch}deg)"><Pet3D {id} {px} {yaw} force={st} lift={Number(q.get('lift') ?? 0.35)} /></div>
      <span class="name">{id}</span>
    </div>
  {/each}
</div>

<style>
  .bar { position: sticky; top: 0; z-index: 9; display: flex; gap: 8px; padding: 8px; background: #1d1a23; align-items: center; }
  button { background: #2a2631; color: #ddd; border: 1px solid #3a3542; padding: 4px 10px; border-radius: 6px; }
  button.on { background: #6b4bd8; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(var(--cell, 230px), 1fr)); gap: 6px; padding: 8px; }
  .cell { position: relative; height: var(--cell, 230px); background: radial-gradient(circle at 50% 80%, #2b2734, #1a1720); border-radius: 10px; perspective: 900px; overflow: hidden; }
  .stage { position: absolute; left: 50%; top: 72%; width: 0; height: 0; transform-style: preserve-3d; }
  .name { position: absolute; left: 8px; bottom: 6px; opacity: 0.7; font-size: 12px; }
</style>
