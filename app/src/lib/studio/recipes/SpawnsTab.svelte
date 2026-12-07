<script lang="ts">
  // Студия: recipes — мобы: вес появления (чем больше, тем чаще среди своей группы) и размер стаи во всех биомах сразу.
  import Icon from '$lib/icons/Icon.svelte';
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
  const val = (e: Event) => Math.max(0, Math.round(+(e.currentTarget as HTMLInputElement).value || 0));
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
      {#each Object.entries(SPAWN_CATEGORIES) as [k, t] (k)}
        <button class="chip" class:on={cat === k} onclick={() => (cat = k)}>{t}</button>
      {/each}
    </div>
    <p class="small muted pad">
      Вес — как часто моб выбирается среди своей группы в биоме. Доля — примерно, по всем биомам. Меняется сразу во всех биомах сборки; работает с 1.19.
    </p>
    <div class="head small muted"><span></span><span>Моб</span><span>Вес</span><span>Доля</span><span>Стая</span><span></span></div>
    {#each rows as s (s.entity)}
      {@const n = now(s)}
      <div class="row" class:off={n.off} class:edited={n.edited}>
        <ItemIcon id={`${s.entity}_spawn_egg`} size={28} />
        <div class="nm">
          <b>{c.title('entity', s.entity)}</b>
          <small>{s.biomes} {s.biomes === 1 ? 'биом' : 'биомов'}{s.weightMin !== s.weightMax ? ` · вес от ${s.weightMin} до ${s.weightMax}` : ''}{s.rules.some((r) => r.fileKind === 'modifier') ? ' · есть правила модов' : ''}</small>
        </div>
        <div class="w">
          <input class="range" type="range" min="0" max={Math.max(200, s.weightMax * 2)} value={n.weight} disabled={n.off} oninput={(e) => change(s, { weight: val(e) })} aria-label="Вес" />
          <input class="input n" type="number" min="0" max="10000" value={n.weight} disabled={n.off} onchange={(e) => change(s, { weight: val(e) })} aria-label="Вес" />
        </div>
        <span class="sh">
          {#if n.edited}<s>{share(s.weightMax, groupWas)}</s> {/if}<b>{n.off ? 'нет' : share(n.weight, groupTotal)}</b>
        </span>
        <span class="grp">
          <input class="input n" type="number" min="1" max="64" value={n.min} disabled={n.off} onchange={(e) => change(s, { min: val(e) })} aria-label="Стая от" />–<input class="input n" type="number" min="1" max="64" value={n.max} disabled={n.off} onchange={(e) => change(s, { max: val(e) })} aria-label="Стая до" />
        </span>
        <div class="acts">
          {#if n.edited}<button class="btn sm ghost" onclick={() => c.set(setSpawn(c.spec, { entity: s.entity, weight: null, min: null, max: null, off: false }))} aria-label="Как было"><Icon name="undo" size={13} /></button>{/if}
          <button class="btn sm ghost" onclick={() => change(s, { off: !n.off })} title={n.off ? 'Вернуть' : 'Не появляется сам'}><Icon name={n.off ? 'eye' : 'x'} size={13} /></button>
        </div>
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
    width: 200px;
  }
  .cats {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 0 16px 10px;
  }
  .head,
  .row {
    display: grid;
    grid-template-columns: 28px minmax(150px, 1fr) minmax(170px, 240px) 92px 128px 64px;
    gap: 10px;
    align-items: center;
    padding: 6px 16px;
  }
  .head {
    border-top: 1px solid var(--line);
    padding-top: 8px;
    font-weight: 700;
  }
  .row {
    border-top: 1px solid var(--line);
  }
  .row.edited {
    background: linear-gradient(90deg, var(--ac-soft), transparent 70%);
  }
  .row.off .nm,
  .row.off :global(.item) {
    opacity: 0.4;
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: block;
    font-size: 13.5px;
  }
  .nm small {
    display: block;
    font-size: 11px;
    color: var(--ink-3);
  }
  .w {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .range {
    flex: 1;
    min-width: 0;
    accent-color: var(--ac);
  }
  .input.n {
    width: 56px;
    padding-left: 6px;
    padding-right: 4px;
  }
  .sh {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .sh s {
    color: var(--ink-3);
  }
  .grp {
    display: flex;
    align-items: center;
    gap: 2px;
    color: var(--ink-3);
  }
  .acts {
    display: flex;
    justify-content: flex-end;
  }
</style>
