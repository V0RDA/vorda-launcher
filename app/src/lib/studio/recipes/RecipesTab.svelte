<script lang="ts">
  // Студия: recipes — все рецепты сборки: поиск, фильтр по станции и моду; свои рецепты сверху.
  // Чужой рецепт можно убрать или заменить своим; машины модов — только посмотреть.
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import Builder from './Builder.svelte';
  import { fromRecipe, kindInfo, newRecipe, ownCells, toggleRemoved, upsertRecipe } from './logic';
  import type { NewRecipe, Recipe } from './types';

  const c = useCtx();
  let text = $state('');
  let group = $state('');
  let mod = $state('');
  let rows = $state<Recipe[]>([]);
  let total = $state(0);
  let busy = $state(false);
  let editing = $state<NewRecipe | null>(null);
  let seq = 0;

  const GROUPS: [string, string][] = [
    ['', 'Все'],
    ['shaped', 'Верстак'],
    ['shapeless', 'Без формы'],
    ['smelting', 'Печь'],
    ['blasting', 'Плавильня'],
    ['stonecutting', 'Камнерез'],
    ['smithing', 'Кузня'],
    ['machine', 'Машины модов'],
  ];

  async function load(more = false) {
    const my = ++seq;
    busy = true;
    try {
      const p = await c.query<Recipe>({ what: 'recipes', text, filter: group || mod, offset: more ? rows.length : 0, limit: 40 });
      if (my !== seq) return;
      rows = more ? [...rows, ...p.rows] : p.rows;
      total = p.total;
    } catch {
      if (!more) rows = [];
    } finally {
      if (my === seq) busy = false;
    }
  }

  $effect(() => {
    void c.rev;
    void text;
    void group;
    void mod;
    const t = setTimeout(() => load(), 200);
    return () => clearTimeout(t);
  });

  const removed = $derived(new Set(c.spec.removed));
  /** Рецепт сборки → рецепт автора, который его заменяет */
  const replaced = $derived(new Map(c.spec.recipes.filter((r) => r.replaces).map((r) => [r.replaces as string, r])));
  const readOnly = $derived(!c.o?.fmt.datapacks && !c.o?.targets.kubejs);

  function save(r: NewRecipe) {
    c.set(upsertRecipe(c.spec, r));
    editing = null;
  }

  function replace(r: Recipe) {
    const n = fromRecipe(r);
    if (n) editing = n;
  }

  function firstOptions(r: Recipe): string[] {
    if (r.pattern && r.key) {
      const w = width(r) > 1 ? 3 : 1;
      return r.pattern.map((p) => p.padEnd(w).slice(0, w)).join('').split('').map((ch) => (ch === ' ' ? '' : (r.key?.[ch]?.options[0] ?? '')));
    }
    return r.inputs.filter((i) => !i.fluid).flatMap((i) => Array(Math.min(i.count, 4)).fill(i.options[0] ?? ''));
  }

  function width(r: Recipe) {
    return r.pattern ? Math.max(...r.pattern.map((p) => p.length)) : 0;
  }
</script>

{#if editing}
  <Builder value={editing} onsave={save} oncancel={() => (editing = null)} />
{:else}
  <div class="card">
    <div class="hd">
      <h3>Рецепты</h3>
      <span class="muted small">{c.o?.counts.recipes ?? 0} в сборке</span>
      <span class="grow"></span>
      <button class="btn sm primary" disabled={readOnly} onclick={() => (editing = newRecipe())}><Icon name="plus" size={14} />Новый рецепт</button>
    </div>
    {#if readOnly}
      <p class="note small">В {c.o?.minecraft} нет датапаков — рецепты пока только посмотреть. Для правок нужен CraftTweaker или KubeJS.</p>
    {/if}

    {#if c.spec.recipes.length}
      <div class="own">
        <span class="lbl">Свои рецепты</span>
        {#each c.spec.recipes as r (r.name)}
          <div class="line">
            <ItemIcon id={r.result} size={24} count={r.count} />
            <div>
              <b>{c.name(r.result)}</b>
              <small>{kindInfo(r.kind).title}{r.replaces ? ` · вместо ${r.replaces}` : ''}</small>
            </div>
            <div class="acts">
              <button class="btn sm ghost" onclick={() => (editing = structuredClone($state.snapshot(r)) as NewRecipe)}><Icon name="wrench" size={13} />Изменить</button>
              <button class="btn sm ghost" onclick={() => c.set(toggleRemoved(c.spec, `vorda_studio:${r.name}`))} aria-label="Удалить свой рецепт"><Icon name="trash" size={13} /></button>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    <div class="qbar">
      <div class="search"><Icon name="search" size={15} /><input class="input" bind:value={text} placeholder="Что получается: «кирка», iron_ingot…" /></div>
      <select class="input" bind:value={mod} onchange={() => (group = '')}>
        <option value="">Все моды</option>
        {#each c.o?.mods ?? [] as [id, name] (id)}<option value={id}>{name}</option>{/each}
      </select>
    </div>
    <div class="groups">
      {#each GROUPS as [g, t] (g)}
        <button class="chip" class:on={group === g} onclick={() => ((group = g), (mod = ''))}>{t}</button>
      {/each}
    </div>

    <div class="list" class:busy>
      {#each rows as r (r.id)}
        {@const gone = removed.has(r.id)}
        {@const swap = replaced.get(r.id)}
        {#if swap}
          {@const own = ownCells(swap)}
          {@const info = kindInfo(swap.kind)}
          <div class="rec swapped">
            <div class="sh">
              <div class="txt">
                <b>{c.name(r.outputs[0]?.item ?? r.id)}</b>
                <small><code>{r.id}</code> · {r.source}</small>
              </div>
              <span class="pill swap" title="Рецепт сборки уберётся, вместо него — твой">заменён</span>
              <div class="acts">
                <button class="btn sm ghost" onclick={() => (editing = structuredClone($state.snapshot(swap)) as NewRecipe)}><Icon name="wrench" size={13} />Изменить</button>
                <button class="btn sm ghost" onclick={() => c.set(toggleRemoved(c.spec, `vorda_studio:${swap.name}`))}><Icon name="undo" size={13} />Вернуть как было</button>
              </div>
            </div>
            <div class="pair">
              <div class="side was">
                <span class="lbl">Было</span>
                <div class="craft">
                  <div class="ins" class:g3={width(r) > 1 || (!r.pattern && r.inputs.length > 1)}>
                    {#each firstOptions(r).slice(0, 9) as id, i (i)}
                      <span class="cell">{#if id}<ItemIcon {id} size={20} />{/if}</span>
                    {/each}
                  </div>
                  <span class="to">
                    {#if r.station}<ItemIcon id={r.station} size={18} />{/if}
                    <Icon name="next" size={14} />
                  </span>
                  <div class="outs">
                    {#each r.outputs.slice(0, 3) as o, i (i)}
                      <ItemIcon id={o.item} size={28} count={o.count} />
                    {/each}
                  </div>
                </div>
              </div>
              <span class="arrow" aria-hidden="true"><Icon name="next" size={20} /></span>
              <div class="side now">
                <span class="lbl">Стало · {info.title}{swap.time ? ` · ${(swap.time / 20).toLocaleString('ru-RU')} с` : ''}</span>
                <div class="craft">
                  <div class="ins" class:g3={own.wide}>
                    {#each own.cells as id, i (i)}
                      <span class="cell">{#if id}<ItemIcon {id} size={20} />{/if}</span>
                    {/each}
                  </div>
                  <span class="to">
                    <ItemIcon id={info.station} size={18} />
                    <Icon name="next" size={14} />
                  </span>
                  <div class="outs">
                    {#if swap.result}<ItemIcon id={swap.result} size={28} count={swap.count} title={`${c.name(swap.result)} × ${swap.count}`} />{/if}
                  </div>
                </div>
              </div>
            </div>
          </div>
        {:else}
        <div class="rec" class:gone>
          <div class="ins" class:g3={width(r) > 1 || (!r.pattern && r.inputs.length > 1)}>
            {#each firstOptions(r).slice(0, 9) as id, i (i)}
              <span class="cell">{#if id}<ItemIcon {id} size={20} />{/if}</span>
            {/each}
          </div>
          <span class="to">
            {#if r.station}<ItemIcon id={r.station} size={18} />{/if}
            <Icon name="next" size={14} />
          </span>
          <div class="outs">
            {#each r.outputs.slice(0, 3) as o, i (i)}
              <ItemIcon id={o.item} size={28} count={o.count} title={`${c.name(o.item)}${o.chance < 1 ? ` — ${Math.round(o.chance * 100)} %` : ''}`} />
            {/each}
          </div>
          <div class="txt">
            <b>{c.name(r.outputs[0]?.item ?? r.id)}</b>
            <small><code>{r.id}</code> · {r.source}</small>
          </div>
          <div class="acts">
            {#if gone}
              <span class="pill bad">будет убран</span>
              <button class="btn sm ghost" onclick={() => c.set(toggleRemoved(c.spec, r.id))}><Icon name="undo" size={13} />Вернуть</button>
            {:else if r.group === 'machine' || r.group === 'special'}
              <span class="pill" title="Формат машин у каждого мода свой и меняется от версии к версии — правка пока только через сам мод.">только посмотреть</span>
              {#if !readOnly}<button class="btn sm ghost" onclick={() => c.set(toggleRemoved(c.spec, r.id))}><Icon name="trash" size={13} />Убрать</button>{/if}
            {:else if !readOnly}
              <button class="btn sm ghost" onclick={() => replace(r)}><Icon name="swap" size={13} />Заменить</button>
              <button class="btn sm ghost" onclick={() => c.set(toggleRemoved(c.spec, r.id))}><Icon name="trash" size={13} />Убрать</button>
            {/if}
          </div>
        </div>
        {/if}
      {:else}
        <p class="empty">{busy ? 'Читаю рецепты…' : c.progress ? 'В прочитанных модах не нашлось — читаю остальные…' : 'Ничего не нашлось.'}</p>
      {/each}
      {#if rows.length < total}
        <button class="btn sm ghost more" disabled={busy} onclick={() => load(true)}>Ещё {Math.min(40, total - rows.length)} из {total - rows.length}</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .note {
    margin: 0 16px 10px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--warn-soft);
    color: var(--ink-2);
  }
  .own {
    padding: 4px 0 8px;
  }
  .own .lbl {
    display: block;
    padding: 4px 16px 6px;
  }
  .qbar {
    display: flex;
    gap: 8px;
    padding: 8px 16px 6px;
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-3);
  }
  .search .input {
    flex: 1;
  }
  select.input {
    width: 190px;
  }
  .groups {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 4px 16px 10px;
  }
  .list.busy {
    opacity: 0.7;
  }
  .rec {
    display: grid;
    grid-template-columns: auto auto auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 8px 16px;
    border-top: 1px solid var(--line);
  }
  .rec.gone .ins,
  .rec.gone .outs,
  .rec.gone .txt b {
    opacity: 0.45;
    text-decoration: line-through;
  }
  /* заменённый рецепт: «было → стало», без зачёркивания */
  .rec.swapped {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    background: color-mix(in srgb, var(--ac) 5%, transparent);
  }
  .sh {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
  }
  .sh .txt {
    flex: 1 1 220px;
  }
  .pill.swap {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .pair {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
  }
  .side {
    display: grid;
    gap: 4px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid var(--line);
  }
  .side.now {
    border-color: color-mix(in srgb, var(--ac) 45%, var(--line));
  }
  .side .lbl {
    font-size: 10.5px;
  }
  .craft {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .arrow {
    color: var(--ac);
    display: grid;
  }
  .ins {
    display: grid;
    grid-template-columns: 24px;
    gap: 1px;
    width: 74px;
    justify-content: center;
  }
  .ins.g3 {
    grid-template-columns: repeat(3, 24px);
  }
  .cell {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    background: var(--fill);
    border-radius: 3px;
  }
  .to {
    display: grid;
    justify-items: center;
    gap: 2px;
    color: var(--ink-3);
  }
  .outs {
    display: flex;
    gap: 6px;
    min-width: 34px;
  }
  .txt {
    min-width: 0;
  }
  .txt b {
    display: block;
    font-size: 13.5px;
  }
  .txt small {
    display: block;
    color: var(--ink-3);
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  code {
    font-family: var(--f-mono);
  }
  .acts {
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .pill {
    font-size: 11px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 99px;
    background: var(--fill-2);
    color: var(--ink-3);
    white-space: nowrap;
  }
  .pill.bad {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .empty {
    padding: 28px 16px;
    color: var(--ink-3);
    text-align: center;
  }
  .more {
    margin: 8px 16px 14px;
  }
</style>
