<script lang="ts">
  // Студия: recipes — одинаковые материалы из разных модов (медь, олово, свинец…): выбрать главный предмет каждой формы.
  // С Almost Unified — правим его настройки; без него — рецепты и добыча переписываются на главный предмет.
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { DEFAULT_PRIORITY, modOf, setUnify, unifyRule } from './logic';
  import type { Material } from './types';

  const c = useCtx();
  const mats = $derived(c.o?.materials ?? []);
  const au = $derived(c.o?.au ?? null);
  const priority = $derived(c.spec.auPriorities.length ? c.spec.auPriorities : au?.modPriorities.length ? au.modPriorities : DEFAULT_PRIORITY);

  $effect(() => {
    void c.need(mats.flatMap((m) => m.forms.flatMap((f) => f.items)));
  });

  const RU: Record<string, string> = {
    copper: 'Медь', tin: 'Олово', lead: 'Свинец', silver: 'Серебро', nickel: 'Никель', aluminum: 'Алюминий', zinc: 'Цинк', osmium: 'Осмий',
    uranium: 'Уран', iron: 'Железо', gold: 'Золото', bronze: 'Бронза', steel: 'Сталь', electrum: 'Электрум', invar: 'Инвар', constantan: 'Константан',
    platinum: 'Платина', iridium: 'Иридий', brass: 'Латунь', coal: 'Уголь', diamond: 'Алмаз', emerald: 'Изумруд', quartz: 'Кварц', sulfur: 'Сера',
  };
  const FORM: Record<string, string> = {
    ingots: 'Слиток', nuggets: 'Самородок', dusts: 'Пыль', plates: 'Пластина', gears: 'Шестерня', rods: 'Стержень',
    raw_materials: 'Сырьё', storage_blocks: 'Блок', ores: 'Руда', wires: 'Провод',
  };
  const modName = (id: string) => c.o?.mods.find((m) => m[0] === id)?.[1] ?? id;

  function rule(m: Material) {
    return c.spec.unify.find((u) => u.material === m.name) ?? null;
  }
  function toggle(m: Material) {
    c.set(setUnify(c.spec, rule(m) ? null : unifyRule(m), m.name));
  }
  function setMain(m: Material, form: string, item: string) {
    const cur = rule(m);
    const mains = { ...(cur?.main ?? {}), [form]: item };
    c.set(setUnify(c.spec, unifyRule(m, mains, cur ? cur.disableOres.length > 0 : true), m.name));
  }
  function setOres(m: Material, on: boolean) {
    const cur = rule(m);
    c.set(setUnify(c.spec, unifyRule(m, cur?.main ?? {}, on), m.name));
  }
  function move(i: number, d: -1 | 1) {
    const list = [...priority];
    const j = i + d;
    if (j < 0 || j >= list.length) return;
    [list[i], list[j]] = [list[j], list[i]];
    c.set({ ...c.spec, auPriorities: list });
  }
  const installed = $derived(new Set((c.o?.mods ?? []).map((m) => m[0])));
</script>

<div class="wrap">
  <div class="card">
    <div class="hd">
      <h3>Одинаковые материалы</h3>
      <span class="muted small">{mats.length} {mats.length === 1 ? 'материал' : 'материалов'} в нескольких модах</span>
    </div>
    <p class="intro small muted">
      {#if au}
        Стоит <b>Almost Unified</b> — он сам заменяет предметы в рецептах и добыче. Здесь выбираешь, чей предмет главный: изменения лягут в его настройки
        (<code>{au.file}</code>).
      {:else}
        Выбери главный предмет — рецепты и добыча будут вести к нему, а лишние руды можно выключить, чтобы в шахте не было трёх видов олова.
      {/if}
    </p>

    {#each mats as m (m.name)}
      {@const r = rule(m)}
      <div class="mat" class:on={!!r}>
        <div class="mh">
          <b>{RU[m.name] ?? m.name}</b>
          <span class="muted small">{m.mods.map(modName).join(' · ')} · {m.recipes} рецептов</span>
          <span class="grow"></span>
          <label class="sw">
            <input type="checkbox" checked={!!r} onchange={() => toggle(m)} />
            <span>Объединить</span>
          </label>
        </div>
        <div class="forms">
          {#each m.forms as f (f.form)}
            {@const main = r?.main[f.form] ?? f.main}
            <div class="form">
              <span class="lbl">{FORM[f.form] ?? f.form}</span>
              <div class="items">
                {#each f.items as it (it)}
                  <button class="it" class:main={it === main} onclick={() => setMain(m, f.form, it)} title={`${c.name(it)} — ${modName(modOf(it))}`}>
                    <ItemIcon id={it} size={28} />
                    <small>{modName(modOf(it))}</small>
                  </button>
                {/each}
              </div>
            </div>
          {/each}
        </div>
        {#if m.ores.length && (c.o?.fmt.ores ?? false)}
          <label class="ores small">
            <input type="checkbox" checked={r ? r.disableOres.length > 0 : true} disabled={!r} onchange={(e) => setOres(m, e.currentTarget.checked)} />
            Выключить руды других модов ({m.ores.length}) — только новые чанки
          </label>
        {/if}
      </div>
    {:else}
      {#if c.progress}
        <div class="none"><Icon name="loader" size={22} /><b>Посчитаю, когда дочитаю моды</b><span class="muted small">Чтобы найти один материал в разных модах, нужна вся сборка.</span></div>
      {:else if c.analyzing}
        <div class="none"><Icon name="loader" size={22} /><b>Считаю…</b><span class="muted small">Ищу один материал в разных модах — рецепты и поиск уже работают.</span></div>
      {:else}
        <div class="none"><Icon name="check" size={22} /><b>Повторов нет</b><span class="muted small">Каждый материал есть только в одном моде.</span></div>
      {/if}
    {/each}
  </div>

  {#if au}
    <div class="card prio">
      <div class="hd"><h4>Чей предмет главнее</h4></div>
      <p class="small muted pad">Порядок модов в Almost Unified: выше — главнее. Действует на всё, что не выбрано вручную.</p>
      {#each priority as id, i (id)}
        <div class="pl" class:absent={!installed.has(id)}>
          <span class="n">{i + 1}</span>
          <span class="grow">{modName(id)}</span>
          <button class="btn sm ghost" disabled={i === 0} onclick={() => move(i, -1)} aria-label="Выше"><Icon name="up" size={13} /></button>
          <button class="btn sm ghost" disabled={i === priority.length - 1} onclick={() => move(i, 1)} aria-label="Ниже"><Icon name="down" size={13} /></button>
        </div>
      {/each}
      {#if c.spec.auPriorities.length}
        <button class="btn sm ghost reset" onclick={() => c.set({ ...c.spec, auPriorities: [] })}><Icon name="undo" size={13} />Как было</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .wrap {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    align-items: start;
  }
  .intro {
    padding: 0 16px 12px;
    max-width: 760px;
  }
  code {
    font-family: var(--f-mono);
    font-size: 12px;
  }
  .mat {
    border-top: 1px solid var(--line);
    padding: 12px 16px 14px;
  }
  .mat.on {
    background: linear-gradient(90deg, var(--ac-soft), transparent 70%);
  }
  .mh {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin-bottom: 10px;
  }
  .mh b {
    font-size: 15px;
  }
  .sw {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }
  .forms {
    display: flex;
    flex-wrap: wrap;
    gap: 14px 22px;
  }
  .form {
    display: grid;
    gap: 6px;
  }
  .items {
    display: flex;
    gap: 4px;
  }
  .it {
    display: grid;
    justify-items: center;
    gap: 3px;
    width: 74px;
    padding: 6px 4px 4px;
    border-radius: 10px;
    background: var(--fill);
    border: 1px solid transparent;
    cursor: pointer;
    color: var(--ink-3);
  }
  .it small {
    font-size: 10.5px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .it:hover {
    background: var(--fill-2);
  }
  .it.main {
    border-color: var(--ac);
    background: var(--ac-soft);
    color: var(--ink);
  }
  .ores {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
    color: var(--ink-2);
  }
  .prio {
    width: 260px;
    padding-bottom: 10px;
  }
  .pad {
    padding: 0 16px 8px;
  }
  .pl {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px 4px 16px;
    font-size: 13px;
  }
  .pl.absent {
    color: var(--ink-4);
  }
  .n {
    width: 18px;
    color: var(--ink-3);
    font-weight: 700;
  }
  .reset {
    margin: 6px 12px 0;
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
  @media (max-width: 1100px) {
    .wrap {
      grid-template-columns: 1fr;
    }
    .prio {
      width: auto;
    }
  }
</style>
