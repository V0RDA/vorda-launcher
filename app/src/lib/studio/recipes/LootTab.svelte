<script lang="ts">
  // Студия: recipes — добыча: таблицы сундуков, мобов и блоков. Вес и количество каждого элемента, «было → стало» сразу.
  import Icon from '$lib/icons/Icon.svelte';
  import { Stepper } from '$lib/ui';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import ItemPicker from './ItemPicker.svelte';
  import { LOOT_KINDS, pct, poolChance, putLoot, setLootEntry } from './logic';
  import type { Loot, LootAdd, LootEdit, LootEntry, LootEntryEdit } from './types';

  const c = useCtx();
  let text = $state('');
  let kind = $state('chest');
  let rows = $state<Loot[]>([]);
  let total = $state(0);
  let sel = $state<Loot | null>(null);
  let adding = $state<number | null>(null);
  let seq = 0;

  async function load(more = false) {
    const my = ++seq;
    try {
      const p = await c.query<Loot>({ what: 'loot', text, filter: kind, offset: more ? rows.length : 0, limit: 50 });
      if (my !== seq) return;
      rows = more ? [...rows, ...p.rows] : p.rows;
      total = p.total;
      if (!sel && rows[0]) sel = rows[0];
    } catch {
      if (!more) rows = [];
    }
  }
  $effect(() => {
    void c.rev;
    void text;
    void kind;
    const t = setTimeout(() => load(), 200);
    return () => clearTimeout(t);
  });

  const edit = $derived<LootEdit | null>(sel ? (c.spec.loot.find((l) => l.table === sel?.id) ?? null) : null);
  const pools = $derived(sel ? [...new Set(sel.entries.map((e) => e.pool))].sort((a, b) => a - b) : []);
  const editedTables = $derived(new Set(c.spec.loot.map((l) => l.table)));

  function editOf(e: LootEntry): LootEntryEdit | undefined {
    return edit?.entries.find((x) => x.pool === e.pool && x.entry === e.entry);
  }
  function weightNow(e: LootEntry): number {
    const x = editOf(e);
    return x?.remove ? 0 : (x?.weight ?? e.weight);
  }
  function rolls(pool: number): number {
    const r = sel?.rolls[pool] ?? [1, 1];
    return (r[0] + r[1]) / 2;
  }
  function chances(pool: number, now: boolean): Map<string, number> {
    const list = sel?.entries.filter((e) => e.pool === pool) ?? [];
    const adds = now ? (edit?.add ?? []).filter((a) => a.pool === pool) : [];
    const ws = [...list.map((e) => (now ? weightNow(e) : e.weight)), ...adds.map((a) => a.weight)];
    const m = new Map<string, number>();
    list.forEach((e, i) => m.set(`${e.pool}:${e.entry}`, poolChance(ws, i, rolls(pool))));
    adds.forEach((a, i) => m.set(`add:${a.item}`, poolChance(ws, list.length + i, rolls(pool))));
    return m;
  }

  function change(e: LootEntry, patch: Partial<LootEntryEdit>) {
    if (!sel) return;
    const cur = editOf(e) ?? { pool: e.pool, entry: e.entry, weight: null, min: null, max: null, remove: false };
    const next = { ...cur, ...patch };
    if (next.weight === e.weight) next.weight = null;
    if (next.min === e.min) next.min = null;
    if (next.max === e.max) next.max = null;
    c.set(setLootEntry(c.spec, sel.id, next));
  }

  function add(item: string) {
    if (!sel || adding == null) return;
    const cur = edit ?? { table: sel.id, entries: [], add: [] };
    const a: LootAdd = { pool: adding, item, weight: 10, min: 1, max: 1 };
    c.set(putLoot(c.spec, { ...cur, add: [...cur.add.filter((x) => !(x.pool === a.pool && x.item === a.item)), a] }));
    adding = null;
  }
  function changeAdd(a: LootAdd, patch: Partial<LootAdd> | null) {
    if (!edit) return;
    const add = patch ? edit.add.map((x) => (x === a ? { ...x, ...patch } : x)) : edit.add.filter((x) => x !== a);
    c.set(putLoot(c.spec, { ...edit, add }));
  }
  function reset() {
    if (sel) c.set(putLoot(c.spec, { table: sel.id, entries: [], add: [] }));
  }
  let width = $state(0);
</script>

<div class="split" class:narrow={width > 0 && width < 720} bind:clientWidth={width}>
  <div class="card side">
    <div class="hd"><h3>Добыча</h3><span class="muted small">{c.o?.counts.loot ?? 0}</span></div>
    <div class="search"><Icon name="search" size={15} /><input class="input" bind:value={text} placeholder="Сундук, моб или предмет — можно с опечаткой" /></div>
    <div class="kinds">
      {#each Object.entries(LOOT_KINDS) as [k, t] (k)}
        <button class="chip" class:on={kind === k} onclick={() => (kind = k)}>{t}</button>
      {/each}
    </div>
    <div class="tables">
      {#each rows as l (l.id)}
        <button class="tb" class:on={sel?.id === l.id} onclick={() => (sel = l)}>
          <span class="ics">{#each l.drops.slice(0, 3) as d (d.item)}<ItemIcon id={d.item} size={18} />{/each}</span>
          <span class="nm"><b>{c.title('loot', l.id)}</b><small>{l.source} · {l.id}</small></span>
          {#if editedTables.has(l.id)}<i class="mark" title="Есть правки"></i>{/if}
        </button>
      {:else}
        <p class="empty small muted">{c.progress ? 'В прочитанных модах не нашлось — читаю остальные…' : 'Ничего не нашлось.'}</p>
      {/each}
      {#if rows.length < total}<button class="btn sm ghost more" onclick={() => load(true)}>Ещё</button>{/if}
    </div>
  </div>

  <div class="card main">
    {#if sel}
      <div class="hd">
        <h3>{c.title('loot', sel.id)}</h3>
        <span class="muted small">{sel.source} · <code>{sel.id}</code></span>
        <span class="grow"></span>
        {#if edit}<button class="btn sm ghost" onclick={reset}><Icon name="undo" size={13} />Как было</button>{/if}
      </div>
      <p class="small muted pad">Шанс — что предмет выпадет хотя бы раз за одно открытие. Работает во всех версиях с датапаками; папку (loot_tables или loot_table) Студия выберет сама.</p>
      {#each pools as p (p)}
        {@const was = chances(p, false)}
        {@const now = chances(p, true)}
        <div class="pool">
          <span class="lbl">Набор {p + 1} · {sel.rolls[p]?.[0] === sel.rolls[p]?.[1] ? sel.rolls[p]?.[0] : `${sel.rolls[p]?.[0]}–${sel.rolls[p]?.[1]}`} {sel.rolls[p]?.[1] === 1 ? 'попытка' : 'попытки'}</span>
          {#each sel.entries.filter((e) => e.pool === p) as e (e.entry)}
            {@const ed = editOf(e)}
            {@const k = `${e.pool}:${e.entry}`}
            {@const w = was.get(k) ?? 0}
            {@const n = now.get(k) ?? 0}
            <div class="row" class:off={ed?.remove} class:changed={!!ed}>
              <div class="rh">
                {#if e.kind === 'item'}<ItemIcon id={e.name} size={30} />{:else if e.kind === 'tag'}<ItemIcon id={`#${e.name.replace(/^#/, '')}`} size={30} />{:else}<span class="blank">{e.kind === 'empty' ? '∅' : '↳'}</span>{/if}
                <div class="nm">
                  <b>{e.kind === 'empty' ? 'Пусто' : e.kind === 'item' ? c.name(e.name) : e.kind === 'tag' ? c.name(`#${e.name.replace(/^#/, '')}`) : e.name ? `Таблица: ${c.title('loot', e.name)}` : 'Вложенный набор'}</b>
                  <small>{e.min === e.max && !ed?.min && !ed?.max ? e.max : `${ed?.min ?? e.min}–${ed?.max ?? e.max}`} шт.{e.player ? ' · только от игрока' : ''}</small>
                </div>
                <span class="ch" title="Шанс выпасть хотя бы раз за открытие">
                  {#if Math.abs(n - w) > 0.004 || ed?.remove}<s>{pct(w)}</s><i>→</i><b class:up={n > w} class:down={n < w}>{ed?.remove ? 'убрано' : pct(n)}</b>{:else}<b>{pct(w)}</b>{/if}
                </span>
                <button class="btn sm ghost" onclick={() => change(e, { remove: !ed?.remove })} aria-label={ed?.remove ? 'Вернуть' : 'Убрать'} title={ed?.remove ? 'Вернуть' : 'Убрать из добычи'}><Icon name={ed?.remove ? 'undo' : 'trash'} size={13} /></button>
              </div>
              {#if !ed?.remove && e.kind !== 'nested'}
                <div class="ctl">
                  <Stepper size="sm" label="Вес" value={weightNow(e)} base={e.weight} min={0} int quick onchange={(v) => change(e, { weight: v })} />
                  {#if e.kind === 'item'}
                    <Stepper size="sm" label="Сколько: от" value={ed?.min ?? e.min} base={e.min} min={0} max={ed?.max ?? e.max} int onchange={(v) => change(e, { min: v })} />
                    <Stepper size="sm" label="до" value={ed?.max ?? e.max} base={e.max} min={Math.max(1, ed?.min ?? e.min)} max={64} int onchange={(v) => change(e, { max: v })} />
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
          {#each (edit?.add ?? []).filter((a) => a.pool === p) as a (a.item)}
            <div class="row changed added">
              <div class="rh">
                <ItemIcon id={a.item} size={30} />
                <div class="nm"><b>{c.name(a.item)}</b><small>новое · {a.min === a.max ? a.min : `${a.min}–${a.max}`} шт.</small></div>
                <span class="ch"><s>—</s><i>→</i><b class="up">{pct(now.get(`add:${a.item}`) ?? 0)}</b></span>
                <button class="btn sm ghost" onclick={() => changeAdd(a, null)} aria-label="Убрать" title="Убрать"><Icon name="trash" size={13} /></button>
              </div>
              <div class="ctl">
                <Stepper size="sm" label="Вес" value={a.weight} min={0} int quick onchange={(v) => changeAdd(a, { weight: v })} />
                <Stepper size="sm" label="Сколько: от" value={a.min} min={1} max={a.max} int onchange={(v) => changeAdd(a, { min: v })} />
                <Stepper size="sm" label="до" value={a.max} min={a.min} max={64} int onchange={(v) => changeAdd(a, { max: v })} />
              </div>
            </div>
          {/each}
          <button class="btn sm ghost addbtn" onclick={() => (adding = p)}><Icon name="plus" size={13} />Добавить предмет</button>
        </div>
      {/each}
    {:else}
      <p class="empty muted">Выбери таблицу слева.</p>
    {/if}
  </div>
</div>

{#if adding != null}
  <ItemPicker title="Что добавить в добычу" tags={false} onpick={add} onclose={() => (adding = null)} />
{/if}

<style>
  .split {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 12px;
    align-items: start;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 16px 8px;
    color: var(--ink-3);
  }
  .search .input {
    flex: 1;
    min-width: 0;
  }
  .kinds {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 0 16px 10px;
  }
  .tables {
    max-height: 560px;
    overflow-y: auto;
    border-top: 1px solid var(--line);
  }
  .tb {
    width: 100%;
    display: grid;
    grid-template-columns: 58px minmax(0, 1fr) auto;
    gap: 8px;
    align-items: center;
    padding: 7px 16px;
    background: none;
    border: 0;
    text-align: left;
    cursor: pointer;
    color: inherit;
  }
  .tb:hover {
    background: var(--fill);
  }
  .tb.on {
    background: var(--ac-soft);
  }
  .ics {
    display: flex;
    gap: 1px;
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: block;
    font-size: 13px;
    text-transform: capitalize;
  }
  .row .nm b {
    text-transform: none;
  }
  .nm small {
    display: block;
    font-size: 11px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mark {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ac);
  }
  .pad {
    padding: 0 16px 6px;
    max-width: 720px;
  }
  .pool {
    border-top: 1px solid var(--line);
    padding: 10px 16px 8px;
  }
  .row {
    display: grid;
    gap: 8px;
    padding: 8px 0;
    border-bottom: 1px solid var(--line);
  }
  .row:last-of-type {
    border-bottom: 0;
  }
  .row.changed {
    background: color-mix(in srgb, var(--ac) 5%, transparent);
    margin: 0 -10px;
    padding: 8px 10px;
    border-radius: 10px;
  }
  .rh {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) auto 30px;
    gap: 10px;
    align-items: center;
  }
  .rh .nm b {
    font-size: 13.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row.off .nm,
  .row.off :global(.item) {
    opacity: 0.45;
  }
  .row.added .nm b {
    color: var(--ok);
  }
  .blank {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: var(--fill);
    color: var(--ink-3);
  }
  .ctl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px 12px;
    padding-left: 40px;
    max-width: 640px;
  }
  .ch {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .ch b {
    font-size: 18px;
    font-weight: 800;
  }
  .ch s,
  .ch i {
    font-size: 13px;
    font-style: normal;
    color: var(--ink-3);
  }
  .ch .up {
    color: var(--ok);
  }
  .ch .down {
    color: var(--warn);
  }
  .addbtn {
    margin-top: 4px;
  }
  .empty {
    padding: 28px 16px;
    text-align: center;
  }
  .more {
    margin: 6px 12px 10px;
  }
  .split.narrow {
    grid-template-columns: 1fr;
  }
  .split.narrow .tables {
    max-height: 240px;
  }
  @media (max-width: 560px) {
    .ctl {
      padding-left: 0;
    }
  }
</style>
