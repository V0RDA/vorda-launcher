<script lang="ts">
  // Студия: recipes — мобы: вес появления (чем больше, тем чаще среди своей группы) и размер стаи во всех биомах сразу.
  import Icon from '$lib/icons/Icon.svelte';
  import { Stepper, Segmented } from '$lib/ui';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { SPAWN_CATEGORIES, setSpawn } from './logic';
  import type { Spawn, SpawnEdit } from './types';

  const c = useCtx();
  let cat = $state('monster');
  let text = $state('');
  let rows = $state<Spawn[]>([]);
  let seq = 0;

  async function load() {
    const my = ++seq;
    try {
      const p = await c.query<Spawn>({ what: 'spawns', text, filter: cat, limit: 200 });
      if (my === seq) rows = p.rows;
    } catch {
      rows = [];
    }
  }
  $effect(() => {
    void c.rev;
    void cat;
    void text;
    const t = setTimeout(load, 200);
    return () => clearTimeout(t);
  });

  const ok = $derived(c.o?.fmt.spawns ?? false);
  const edits = $derived(new Map(c.spec.spawns.map((s) => [s.entity, s])));
  const groupTotal = $derived(rows.reduce((a, s) => a + now(s).weight, 0));
  const groupWas = $derived(rows.reduce((a, s) => a + s.weightMax, 0));

  function now(s: Spawn) {
    const e = edits.get(s.entity);
    return { weight: e?.off ? 0 : (e?.weight ?? s.weightMax), min: e?.min ?? s.groupMin, max: e?.max ?? s.groupMax, off: !!e?.off, edited: !!e };
  }
  function change(s: Spawn, patch: Partial<SpawnEdit>) {
    const e: SpawnEdit = { entity: s.entity, weight: null, min: null, max: null, off: false, ...(edits.get(s.entity) ?? {}), ...patch };
    if (e.weight === s.weightMax && s.weightMin === s.weightMax) e.weight = null;
    if (e.min === s.groupMin) e.min = null;
    if (e.max === s.groupMax) e.max = null;
    c.set(setSpawn(c.spec, e));
  }
  const share = (w: number, t: number) => (t > 0 ? `${Math.round((w / t) * 100)} %` : '—');
</script>

{#if !ok}
  <div class="card"><div class="hd"><h3>Мобы</h3></div><p class="pad muted">Появление мобов датапаком меняется с Minecraft 1.19 (биомы и модификаторы Forge/NeoForge). В {c.o?.minecraft} — пока нет.</p></div>
{:else}
  <div class="card">
    <div class="hd">
      <h3>Мобы</h3>
      <span class="grow"></span>
      <div class="search"><Icon name="search" size={15} /><input class="input" bind:value={text} placeholder="Зомби, cow, мод…" /></div>
    </div>
    <div class="cats">
      <Segmented label="Группа мобов" size="sm" value={cat} onchange={(v) => (cat = v)} options={Object.entries(SPAWN_CATEGORIES).map(([k, t]) => ({ value: k, label: t }))} />
    </div>
    <p class="small muted pad">
      Вес — как часто моб выбирается среди своей группы в биоме. Доля — примерно, по всем биомам. Меняется сразу во всех биомах сборки; работает с 1.19.
    </p>
    {#each rows as s (s.entity)}
      {@const n = now(s)}
      <div class="row" class:off={n.off} class:edited={n.edited}>
        <div class="rh">
          <ItemIcon id={`${s.entity}_spawn_egg`} size={30} />
          <div class="nm">
            <b>{c.title('entity', s.entity)}</b>
            <small>{s.biomes} {s.biomes === 1 ? 'биом' : 'биомов'}{s.weightMin !== s.weightMax ? ` · вес от ${s.weightMin} до ${s.weightMax}` : ''}{s.rules.some((r) => r.fileKind === 'modifier') ? ' · есть правила модов' : ''}</small>
          </div>
          <span class="sh" title="Доля среди своей группы, по всем биомам примерно">
            {#if n.off}<b class="down">не появляется</b>{:else if n.edited}<s>{share(s.weightMax, groupWas)}</s><i>→</i><b>{share(n.weight, groupTotal)}</b>{:else}<b>{share(n.weight, groupTotal)}</b>{/if}
          </span>
          <div class="acts">
            {#if n.edited}<button class="btn sm ghost" onclick={() => c.set(setSpawn(c.spec, { entity: s.entity, weight: null, min: null, max: null, off: false }))} aria-label="Как было" title="Как было"><Icon name="undo" size={13} /></button>{/if}
            <button class="btn sm ghost" onclick={() => change(s, { off: !n.off })} title={n.off ? 'Вернуть' : 'Не появляется сам'}><Icon name={n.off ? 'eye' : 'x'} size={13} /></button>
          </div>
        </div>
        {#if !n.off}
          <div class="ctl">
            <Stepper size="sm" label="Вес" value={n.weight} base={s.weightMax} min={0} max={10000} int quick onchange={(v) => change(s, { weight: v })} />
            <Stepper size="sm" label="Стая: от" value={n.min} base={s.groupMin} min={1} max={n.max} int onchange={(v) => change(s, { min: v })} />
            <Stepper size="sm" label="до" value={n.max} base={s.groupMax} min={n.min} max={64} int onchange={(v) => change(s, { max: v })} />
          </div>
        {/if}
      </div>
    {:else}
      <p class="pad muted">В этой группе мобов нет.</p>
    {/each}
  </div>
{/if}

<style>
  .pad {
    padding: 0 16px 10px;
    max-width: 760px;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-3);
  }
  .search .input {
    width: min(200px, 40vw);
  }
  .cats {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 0 16px 10px;
  }
  .row {
    display: grid;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--line);
  }
  .row.edited {
    background: linear-gradient(90deg, var(--ac-soft), transparent 70%);
  }
  .row.off .nm,
  .row.off :global(.item) {
    opacity: 0.4;
  }
  .rh {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) auto auto;
    gap: 10px;
    align-items: center;
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: block;
    font-size: 13.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nm small {
    display: block;
    font-size: 11px;
    color: var(--ink-3);
  }
  .sh {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .sh b {
    font-size: 16px;
    font-weight: 800;
  }
  .sh s,
  .sh i {
    font-size: 12px;
    font-style: normal;
    color: var(--ink-3);
  }
  .sh .down {
    color: var(--warn);
    font-size: 13px;
  }
  .ctl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px 12px;
    padding-left: 40px;
    max-width: 640px;
  }
  @media (max-width: 560px) {
    .ctl {
      padding-left: 0;
    }
  }
  .acts {
    display: flex;
    justify-content: flex-end;
  }
</style>
