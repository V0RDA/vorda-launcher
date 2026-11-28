<script lang="ts">
  // Смотрины предметов в танцах (только для разработки: /dev/props.html, сессия cosmetics-fx).
  // ?only=mic-drop,samurai-draw — выбранные движения; ?px=; ?yaw=; ?seek=0.4 — кадр клипа (доля длины) на паузе.
  import Mannequin from '../src/lib/workshop/Mannequin.svelte';
  import { loadClips, type Clip } from '../src/lib/workshop/clip';
  import { loadProps } from '../src/lib/workshop/props';
  import { prefs } from '../src/lib/state/prefs.svelte';

  const q = new URLSearchParams(location.search);
  prefs.v.motion = 'full';
  const only = q.get('only')?.split(',');
  const px = Number(q.get('px') ?? 8);
  const seek = q.get('seek') !== null ? Number(q.get('seek')) : null;
  // ?seeks=0.1,0.5&yaws=0,90 — сетка кадров и ракурсов одного движения (проверка, не проходит ли предмет сквозь тело)
  const seeks = q.get('seeks')?.split(',').map(Number) ?? [seek];
  const yaws = q.get('yaws')?.split(',').map(Number) ?? null;
  let yaw = $state(Number(q.get('yaw') ?? -35));
  let clips = $state<Record<string, Clip>>({});
  let moves = $state<string[]>([]);
  void loadClips().then((c) => (clips = c));
  void loadProps().then((f) => (moves = Object.keys(f?.moves ?? {}).filter((m) => !only || only.includes(m))));
</script>

<div class="bar"><label>поворот <input type="range" min="-180" max="180" bind:value={yaw} /></label> {moves.length} движений</div>
<div class="grid" style:--w="{px * 34}px" style:--h="{px * 46}px">
  {#each moves as id (id)}{#each seeks as sk}{#each yaws ?? [yaw] as yw}
    <div class="cell">
      <div class="stage"><Mannequin skin="/skins/explorer.png" {px} yaw={yw} move={{ id, sub: '' }} clip={clips[id] ?? null} seek={sk} /></div>
      <span class="name">{id}{clips[id] ? '' : ' · нет клипа'}{sk !== null ? ' · ' + sk : ''} · {yw}°</span>
    </div>
  {/each}{/each}{/each}
</div>

<style>
  .bar { padding: 8px 12px; position: sticky; top: 0; background: #101018; z-index: 5; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(var(--w), 1fr)); gap: 6px; padding: 8px; }
  .cell { background: radial-gradient(circle at 50% 70%, #2a2a3a, #12111a); border-radius: 10px; height: var(--h); position: relative; display: flex; flex-direction: column; align-items: center; justify-content: flex-end; overflow: hidden; }
  .stage { margin-bottom: 30px; }
  .name { position: absolute; top: 6px; left: 8px; font-size: 12px; opacity: 0.8; }
</style>
