<script lang="ts">
  // «Студия вдвоём»: друг сохранил книгу, пока у меня были несохранённые правки. Его правка уже поверх,
  // моя на месте; здесь — только то, что мы оба поменяли по-разному. Пока не выбрано — стоит моё.
  import Icon from '$lib/icons/Icon.svelte';
  import type { BookConflict } from './duomerge';
  import { count } from './logic';

  let { list, pick, onfocus }: { list: BookConflict[]; pick: (c: BookConflict[], mine: boolean) => void; onfocus?: (c: BookConflict) => void } = $props();
  let open = $state(true);
</script>

<div class="cf" role="alert">
  <div class="hd">
    <Icon name="swap" size={16} />
    <b>Вы с другом поменяли одно и то же: {count(list.length, 'место', 'места', 'мест')}</b>
    <span class="mod">Остальная правка друга уже в книге, твоя — на месте</span>
    <button class="btn sm ghost" onclick={() => (open = !open)}>{open ? 'Свернуть' : 'Показать'}</button>
  </div>
  {#if open}
    <div class="rows">
      {#each list as c (c.key)}
        <div class="row">
          <button class="where" onclick={() => onfocus?.(c)} title="Показать на холсте">{c.where} · <i>{c.field}</i></button>
          <div class="two">
            <div class="side"><small>У тебя</small><span class="v">{c.mine}</span></div>
            <div class="side"><small>У друга</small><span class="v">{c.theirs}</span></div>
          </div>
          <div class="act">
            <button class="btn sm primary" onclick={() => pick([c], true)}>Оставить моё</button>
            <button class="btn sm" onclick={() => pick([c], false)}>Взять у друга</button>
          </div>
        </div>
      {/each}
    </div>
    {#if list.length > 1}
      <div class="act all">
        <button class="btn sm" onclick={() => pick(list, true)}>Везде моё</button>
        <button class="btn sm" onclick={() => pick(list, false)}>Везде у друга</button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .cf {
    margin: 0 16px 10px;
    border: 1px solid color-mix(in srgb, var(--warn) 40%, transparent);
    background: color-mix(in srgb, var(--warn) 7%, var(--bg-2));
    border-radius: var(--r2);
    padding: 10px 14px;
    display: grid;
    gap: 10px;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--warn);
    flex-wrap: wrap;
  }
  .hd b {
    color: var(--ink);
    font-weight: 600;
    font-size: 13.5px;
  }
  .mod {
    font-size: 11.5px;
    color: var(--ink-4);
    flex: 1;
    min-width: 0;
  }
  .rows {
    display: grid;
    gap: 8px;
    max-height: 260px;
    overflow: auto;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(140px, 1fr) minmax(0, 2fr) auto;
    gap: 8px;
    align-items: center;
  }
  .where {
    text-align: left;
    font-size: 12.5px;
    color: var(--ink-2);
    background: none;
    border: 0;
    padding: 0;
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  .where i {
    font-style: normal;
    color: var(--ink-4);
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .side {
    background: var(--fill);
    border-radius: var(--r1);
    padding: 6px 10px;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .side small {
    color: var(--ink-4);
    font-size: 11.5px;
  }
  .v {
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .act {
    display: flex;
    gap: 8px;
  }
  .act.all {
    justify-content: flex-end;
  }
  @media (max-width: 900px) {
    .row {
      grid-template-columns: 1fr;
    }
  }
</style>
