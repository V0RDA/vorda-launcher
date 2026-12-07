<!-- Содержимое сундука, бочки, печи, воронки, раздатчика: вручную по слотам (предметы сборки, количество) или
     готовая таблица добычи игры. В ядре — NBT контейнера, с той же проверкой, что везде (без командных блоков). -->
<script lang="ts">
  import { nameOf } from './api';
  import { banned, containerSlots, FURNACE_SLOTS, LOOT, nameOfState, type SlotItem } from './edits';
  import { fullId, plainName } from './items';
  import KitPicker from './KitPicker.svelte';
  import Slot from './Slot.svelte';

  let {
    slug,
    target,
    items: start = [],
    loot: startLoot = '',
    onsave,
    onclose,
  }: {
    slug: string;
    /** состояние блока-контейнера */
    target: string;
    items?: SlotItem[];
    loot?: string;
    onsave: (items: SlotItem[], loot: string) => void;
    onclose: () => void;
  } = $props();

  const room = $derived(containerSlots(target));
  const block = $derived(nameOfState(target));
  let items = $state<SlotItem[]>([]);
  let loot = $state('');
  let mode = $state<'hand' | 'loot'>('hand');
  let pickAt = $state<number | null>(null);
  let tick = $state(0);
  $effect.pre(() => {
    items = start.map((i) => ({ ...i }));
    loot = startLoot;
    mode = startLoot ? 'loot' : 'hand';
  });

  const at = (slot: number) => items.find((i) => i.slot === slot);
  const label = (id: string) => {
    void tick;
    return nameOf(fullId(id)) ?? plainName(id);
  };
  const cols = $derived(room === 27 ? 9 : room === 9 ? 3 : room);
  const title = $derived(/furnace|smoker/.test(block) ? 'Печь' : /barrel/.test(block) ? 'Бочка' : /hopper/.test(block) ? 'Воронка' : /dispenser|dropper/.test(block) ? 'Раздатчик' : 'Сундук');

  function put(id: string) {
    if (pickAt === null) return;
    const s = pickAt;
    const old = at(s);
    items = [...items.filter((i) => i.slot !== s), { slot: s, id, count: old?.count ?? 1 }].sort((a, b) => a.slot - b.slot);
    pickAt = null;
  }
  function setCount(slot: number, v: string) {
    const n = Math.max(1, Math.min(64, Math.round(Number(v)) || 1));
    items = items.map((i) => (i.slot === slot ? { ...i, count: n } : i));
  }
  const clear = (slot: number) => (items = items.filter((i) => i.slot !== slot));
  function done() {
    onsave(mode === 'loot' ? [] : $state.snapshot(items), mode === 'loot' ? loot : '');
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape' && pickAt === null) onclose();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="sheet" role="dialog" aria-modal="true" aria-label="{title}: содержимое" tabindex="-1" onkeydown={key}>
  <div class="hd">
    <b>{title}: что внутри</b>
    <span class="grow"></span>
    <div class="seg mini" role="radiogroup" aria-label="Как заполнить">
      <button role="radio" aria-checked={mode === 'hand'} class:on={mode === 'hand'} onclick={() => (mode = 'hand')}>Вручную</button>
      <button role="radio" aria-checked={mode === 'loot'} class:on={mode === 'loot'} disabled={room === 3} title={room === 3 ? 'У печи таблицы добычи нет' : ''} onclick={() => (mode = 'loot')}>Таблица добычи</button>
    </div>
  </div>

  {#if mode === 'hand'}
    <div class="grid" style="grid-template-columns: repeat({cols}, 44px)">
      {#each Array.from({ length: room }, (_, i) => i) as s (s)}
        {@const it = at(s)}
        <div class="cell" class:on={pickAt === s} class:full={!!it}>
          <button class="slotbtn" title={it ? `${label(it.id)} × ${it.count}` : room === 3 ? FURNACE_SLOTS[s] : 'Положить предмет'} onclick={() => (pickAt = pickAt === s ? null : s)}>
            {#if it}<Slot {slug} id={it.id} size={40} ontick={() => tick++} />{:else}<span class="empty"></span>{/if}
          </button>
          {#if it}
            <input class="cnt mono" inputmode="numeric" aria-label="Сколько: {label(it.id)}" value={it.count} onchange={(e) => setCount(s, e.currentTarget.value)} />
            <button class="x" aria-label="Убрать {label(it.id)}" onclick={() => clear(s)}>×</button>
          {/if}
          {#if room === 3}<small class="cap">{FURNACE_SLOTS[s]}</small>{/if}
        </div>
      {/each}
    </div>
    {#if pickAt !== null}
      <KitPicker {slug} only={(id) => !banned(id)} placeholder="Хлеб, iron_ingot, факел…" onpick={put} onclose={() => (pickAt = null)} />
    {:else}
      <p class="muted tiny">Клик по слоту — выбрать предмет сборки, число — сколько (1–64). Командные блоки и предметы с командами не кладутся.</p>
    {/if}
    {#if items.length}
      <ul class="list">
        {#each items as it (it.slot)}<li><span class="mono">{it.count}×</span> {label(it.id)}</li>{/each}
      </ul>
    {/if}
  {:else}
    <label class="lt">
      <span class="muted small">Таблица игры — содержимое выпадет случайно, когда сундук впервые откроют</span>
      <select class="input sm" bind:value={loot}>
        <option value="">Выбери…</option>
        {#each LOOT as [id, ru] (id)}<option value={id}>{ru}</option>{/each}
      </select>
    </label>
  {/if}

  <div class="ft">
    <span class="muted tiny">{mode === 'hand' ? `${items.length} из ${room} слотов` : loot ? 'Случайная добыча' : ''}</span>
    <span class="grow"></span>
    <button class="btn sm ghost" onclick={onclose}>Отмена</button>
    <button class="btn sm primary" disabled={mode === 'loot' && !loot} onclick={done}>Готово</button>
  </div>
</div>

<style>
  .sheet {
    position: absolute;
    right: 10px;
    top: 52px;
    width: min(460px, calc(100% - 20px));
    max-height: calc(100% - 64px);
    overflow: auto;
    display: grid;
    gap: 10px;
    padding: 12px;
    border-radius: 12px;
    background: rgba(16, 18, 24, 0.97);
    border: 1px solid var(--line-2);
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.5);
    z-index: 5;
  }
  .hd,
  .ft {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .seg {
    display: flex;
    background: var(--fill);
    border-radius: 10px;
    padding: 3px;
    gap: 2px;
  }
  .seg button {
    padding: 4px 9px;
    border-radius: 7px;
    font-weight: 700;
    font-size: 12px;
    color: var(--ink-3);
    background: none;
    border: 0;
    cursor: pointer;
  }
  .seg button.on {
    background: var(--fill-3);
    color: var(--ink);
  }
  .seg button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .cell.full .slotbtn {
    box-shadow: 0 0 0 2px rgba(255, 210, 122, 0.8);
  }
  .grid {
    display: grid;
    gap: 4px;
    justify-content: start;
    padding: 6px;
    background: #c6c6c6;
    border-radius: 4px;
    width: max-content;
    max-width: 100%;
  }
  .cell {
    position: relative;
    display: grid;
    justify-items: center;
  }
  .slotbtn {
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
    display: block;
  }
  .cell.on .slotbtn {
    outline: 2px solid #ffd27a;
    outline-offset: 1px;
  }
  .empty {
    display: block;
    width: 40px;
    height: 40px;
    background: #8b8b8b;
    border: 2px solid;
    border-color: #373737 #fff #fff #373737;
    box-sizing: border-box;
  }
  .cnt {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 22px;
    height: 16px;
    margin: 0;
    box-sizing: border-box;
    padding: 0 2px;
    font-size: 11px;
    text-align: right;
    color: #fff;
    background: rgba(0, 0, 0, 0.55);
    border: 0;
    border-radius: 3px;
  }
  .x {
    position: absolute;
    right: -4px;
    top: -6px;
    width: 16px;
    height: 16px;
    padding: 0;
    line-height: 14px;
    font-size: 12px;
    border-radius: 50%;
    border: 0;
    background: #2a2d35;
    color: #fff;
    cursor: pointer;
    opacity: 0;
  }
  .cell:hover .x,
  .x:focus-visible {
    opacity: 1;
  }
  .cap {
    font-size: 10.5px;
    color: #333;
    margin-top: 2px;
  }
  .list {
    margin: 0;
    padding-left: 18px;
    font-size: 12.5px;
    display: grid;
    gap: 2px;
  }
  .lt {
    display: grid;
    gap: 6px;
  }
  .small {
    font-size: 12.5px;
  }
  .tiny {
    font-size: 11.5px;
  }
</style>
