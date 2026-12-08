<script lang="ts">
  // Студия: recipes — конфликты: одна и та же раскладка в разных модах даёт разные предметы, игра берёт случайный.
  // «Оставить этот» убирает остальные; «Решить все» оставляет рецепт главного мода.
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { DEFAULT_PRIORITY, keptOf, modOf, pickKeep, resolveConflict } from './logic';
  import type { Conflict } from './types';

  const c = useCtx();
  const own = $derived(c.report?.conflicts ?? []);
  const all = $derived([...own, ...(c.o?.conflicts ?? [])]);
  const priority = $derived(c.o?.au?.modPriorities.length ? c.o.au.modPriorities : DEFAULT_PRIORITY);
  const open = $derived(all.filter((x) => !keptOf(c.spec, x)).length);
  const modName = (id: string) => c.o?.mods.find((m) => m[0] === modOf(id))?.[1] ?? modOf(id);

  $effect(() => {
    void c.need(all.flatMap((x) => x.outputs));
  });

  const GROUP: Record<string, string> = { shaped: 'Верстак', shapeless: 'Верстак без формы', smelting: 'Печь', blasting: 'Плавильня', smoking: 'Коптильня', campfire: 'Костёр', stonecutting: 'Камнерез' };

  function keep(x: Conflict, id: string) {
    c.set(resolveConflict(c.spec, x, id));
  }
  function reset(x: Conflict) {
    c.set({ ...c.spec, removed: c.spec.removed.filter((id) => !x.recipes.includes(id)) });
  }
  function all_() {
    let s = c.spec;
    for (const x of all) if (!keptOf(s, x)) s = resolveConflict(s, x, pickKeep(x, priority));
    c.set(s);
  }
</script>

<div class="card">
  <div class="hd">
    <h3>Конфликты рецептов</h3>
    <span class="muted small">{open ? `${open} не решено` : all.length ? 'все решены' : ''}</span>
    <span class="grow"></span>
    {#if open > 1}
      <button class="btn sm primary" onclick={all_}><Icon name="check" size={14} />Решить все по главному моду</button>
    {/if}
  </div>
  <p class="intro small muted">
    Одинаковая раскладка в двух модах даёт разные предметы — игра молча выберет один, и игрок не поймёт, почему из 9 слитков олова вышел «не тот» блок.
    Оставь один рецепт, остальные уберутся.
  </p>

  {#each all as x (x.recipes.join('|'))}
    {@const kept = keptOf(c.spec, x)}
    <div class="conf" class:done={!!kept} class:mine={own.includes(x)}>
      <div class="ch">
        <span class="lbl">{GROUP[x.group] ?? x.group}</span>
        {#if own.includes(x)}<span class="pill warn">твой рецепт</span>{/if}
        <span class="grow"></span>
        {#if kept}
          <span class="pill ok"><Icon name="check" size={12} />остаётся {modName(kept)}</span>
          <button class="btn sm ghost" onclick={() => reset(x)}><Icon name="undo" size={13} />Вернуть как было</button>
        {/if}
      </div>
      <div class="opts">
        {#each x.recipes as id, i (id)}
          {@const out = x.outputs[i] ?? x.outputs[0]}
          {@const isKept = kept === id}
          <div class="opt" class:kept={isKept} class:lost={!!kept && !isKept} title={id}>
            <ItemIcon id={out} size={36} />
            <div class="t">
              <b>{c.name(out)}</b>
              <small>{modName(id)}</small>
            </div>
            {#if !kept}
              <button class="btn sm" class:primary={id === pickKeep(x, priority)} onclick={() => keep(x, id)}>Оставить этот</button>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  {:else}
    {#if c.progress}
      <div class="none"><Icon name="loader" size={22} /><b>Посчитаю, когда дочитаю моды</b><span class="muted small">Конфликт — это пара рецептов из разных модов, поэтому нужна вся сборка.</span></div>
    {:else if c.analyzing}
      <div class="none"><Icon name="loader" size={22} /><b>Считаю…</b><span class="muted small">Сравниваю раскладки всех модов — рецепты и поиск уже работают.</span></div>
    {:else}
      <div class="none"><Icon name="check" size={22} /><b>Конфликтов нет</b><span class="muted small">Ни одна раскладка не повторяется в разных модах.</span></div>
    {/if}
  {/each}
</div>

<style>
  .intro {
    padding: 0 16px 12px;
    max-width: 760px;
  }
  .conf {
    border-top: 1px solid var(--line);
    padding: 12px 16px 14px;
  }
  .conf.mine {
    background: linear-gradient(90deg, var(--warn-soft), transparent 60%);
  }
  .ch {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  .opts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr));
    gap: 8px;
  }
  .opt {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--fill);
    border: 1px solid transparent;
    transition: opacity var(--t-el, 0.2s);
  }
  .opt.kept {
    border-color: var(--ok);
    background: var(--ok-soft);
  }
  .opt.lost {
    opacity: 0.45;
  }
  .opt.lost b {
    text-decoration: line-through;
  }
  .t {
    min-width: 0;
  }
  .t b {
    display: block;
    font-size: 13.5px;
  }
  .t small {
    display: block;
    font-size: 11.5px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 99px;
  }
  .pill.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .pill.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .none {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 36px 16px 40px;
    border-top: 1px solid var(--line);
    color: var(--ok);
  }
  .none b {
    color: var(--ink);
  }
</style>
