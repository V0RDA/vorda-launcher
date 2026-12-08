<script lang="ts">
  // Студия: recipes — конструктор рецепта: станция, сетка 3×3 или слоты станции, результат. Клик по слоту — выбор предмета,
  // правый клик — очистить. Машины модов — только простые Create (пресс, дробилка…) и только там, где их формат стабилен.
  import Icon from '$lib/icons/Icon.svelte';
  import { Stepper } from '$lib/ui';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import ItemPicker from './ItemPicker.svelte';
  import { KINDS, gridToPattern, kindInfo, patternToGrid, recipeProblem } from './logic';
  import type { NewRecipe, RecipeKind } from './types';

  let { value, onsave, oncancel }: { value: NewRecipe; onsave: (r: NewRecipe) => void; oncancel: () => void } = $props();

  const c = useCtx();
  // svelte-ignore state_referenced_locally
  let r = $state<NewRecipe>(structuredClone($state.snapshot(value)) as NewRecipe);
  // svelte-ignore state_referenced_locally
  let grid = $state<(string | null)[]>(value.kind === 'shaped' ? patternToGrid(value.pattern, value.key) : padded(value.ingredients, 9));
  let picking = $state<{ slot: number | 'result' } | null>(null);

  function padded(xs: string[], n: number): (string | null)[] {
    return Array.from({ length: n }, (_, i) => xs[i] ?? null);
  }

  const info = $derived(kindInfo(r.kind));
  const mc = $derived(c.o?.minecraft ?? '');
  const createOk = $derived(!!c.o?.create && createVersion(mc));
  const kinds = $derived(KINDS.filter((k) => !k.create || createOk).filter((k) => k.kind !== 'smithing' || smithingOk(mc)));
  const slots = $derived(r.kind === 'shaped' || r.kind === 'shapeless' ? 9 : info.slots);
  const cooking = $derived(['smelting', 'blasting', 'smoking', 'campfire'].includes(r.kind));
  const built = $derived(toRecipe());
  const problem = $derived(recipeProblem(built));
  const smithLabels = ['Шаблон', 'Предмет', 'Материал'];

  function createVersion(v: string) {
    const m = v.match(/^1\.(\d+)(?:\.(\d+))?/);
    if (!m) return false;
    const minor = +m[1];
    const patch = +(m[2] ?? 0);
    return minor >= 18 && (minor < 21 || (minor === 21 && patch <= 1));
  }
  function smithingOk(v: string) {
    const m = v.match(/^1\.(\d+)/);
    return !m || +m[1] >= 16;
  }

  function setKind(k: RecipeKind) {
    const flat = grid.filter(Boolean) as string[];
    r.kind = k;
    grid = k === 'shaped' || k === 'shapeless' ? padded(flat, 9) : padded(flat, kindInfo(k).slots);
    if (['smelting', 'blasting', 'smoking', 'campfire'].includes(k)) r.count = 1;
  }

  function toRecipe(): NewRecipe {
    if (r.kind === 'shaped') {
      const { pattern, key } = gridToPattern(grid);
      return { ...r, pattern, key, ingredients: [] };
    }
    return { ...r, pattern: [], key: {}, ingredients: grid.slice(0, slots).filter(Boolean) as string[] };
  }

  function pick(id: string) {
    if (!picking) return;
    if (picking.slot === 'result') r.result = id;
    else grid[picking.slot] = id;
    void c.need([id]);
    picking = null;
  }

  function clear(e: MouseEvent, i: number) {
    e.preventDefault();
    grid[i] = null;
  }

  const timeHint = $derived(r.kind === 'smelting' ? 200 : r.kind === 'campfire' ? 600 : 100);
</script>

<div class="builder card">
  <div class="hd">
    <h3>{r.replaces ? 'Замена рецепта' : 'Новый рецепт'}</h3>
    {#if r.replaces}<code class="muted small">{r.replaces}</code>{/if}
    <span class="grow"></span>
    <button class="btn sm ghost" onclick={oncancel}>Отмена</button>
  </div>

  <div class="kinds">
    {#each kinds as k (k.kind)}
      <button class="chip" class:on={r.kind === k.kind} onclick={() => setKind(k.kind)}>
        <ItemIcon id={k.station} size={18} />{k.title}
      </button>
    {/each}
  </div>

  <div class="bench">
    <div class="slots" class:g3={slots === 9} class:row={slots > 1 && slots < 9}>
      {#each Array(slots) as _, i (i)}
        <button
          class="slot"
          onclick={() => (picking = { slot: i })}
          oncontextmenu={(e) => clear(e, i)}
          title={grid[i] ? `${c.name(grid[i] ?? '')} — правый клик убирает` : 'Положить предмет'}
        >
          {#if grid[i]}<ItemIcon id={grid[i] ?? ''} size={34} />{:else if r.kind === 'smithing'}<small>{smithLabels[i]}</small>{/if}
        </button>
      {/each}
    </div>
    <div class="arrow">
      <Icon name="next" size={26} />
      {#if cooking}<small>{(r.time || timeHint) / 20} с</small>{/if}
    </div>
    <div class="res">
      <button class="slot big" onclick={() => (picking = { slot: 'result' })} title="Что получится">
        {#if r.result}<ItemIcon id={r.result} size={44} count={r.count} />{:else}<small>Результат</small>{/if}
      </button>
      {#if r.result}<b class="small">{c.name(r.result)}</b>{/if}
    </div>
  </div>

  <div class="opts">
    {#if !cooking}
      <div class="fld"><Stepper size="sm" label="Сколько получится" value={r.count} min={1} max={64} int onchange={(v) => (r.count = v)} /></div>
    {:else}
      <div class="fld"><Stepper size="sm" label="Опыт" value={r.experience} min={0} max={100} step={0.05} onchange={(v) => (r.experience = v)} /></div>
      <div class="fld">
        <Stepper size="sm" label="Время, тиков ({((r.time || timeHint) / 20).toLocaleString('ru-RU')} с)" value={r.time || timeHint} base={timeHint} min={1} max={32000} int step={20} quick onchange={(v) => (r.time = v === timeHint ? 0 : v)} />
      </div>
    {/if}
    {#if r.kind === 'shapeless'}<span class="muted small">Порядок не важен — можно класть куда угодно.</span>{/if}
    {#if r.kind === 'shaped'}<span class="muted small">Форма сжимается к углу: «палка под углём» работает в любой клетке.</span>{/if}
    {#if info.create}<span class="muted small">Формат Create 0.5 (1.18–1.21.1). Шансы и жидкости — пока только в рецептах самого мода.</span>{/if}
    {#if cooking && mc && /^1\.(1[6-9]|20)(\.|$)/.test(mc) && !/^1\.20\.[5-6]/.test(mc)}<span class="muted small">В {mc} печь даёт ровно 1 предмет.</span>{/if}
  </div>

  <div class="ft">
    {#if problem}<span class="muted small">{problem}</span>{/if}
    <span class="grow"></span>
    <button class="btn primary" disabled={!!problem} onclick={() => onsave(built)}><Icon name="check" size={15} />{r.replaces ? 'Заменить' : 'Добавить в изменения'}</button>
  </div>
</div>

{#if picking}
  <ItemPicker title={picking.slot === 'result' ? 'Что даёт рецепт' : 'Что положить'} tags={picking.slot !== 'result'} onpick={pick} onclose={() => (picking = null)} />
{/if}

<style>
  .kinds {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 4px 16px 12px;
  }
  .kinds .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .bench {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 22px;
    margin: 0 16px;
    padding: 22px 16px;
    border-radius: 12px;
    background: #c6c6c6;
    box-shadow:
      inset 3px 3px 0 #fff,
      inset -3px -3px 0 #555;
    color: #3f3f3f;
  }
  .slots {
    display: grid;
    grid-template-columns: 52px;
    gap: 2px;
  }
  .slots.g3 {
    grid-template-columns: repeat(3, 52px);
  }
  .slots.row {
    grid-auto-flow: column;
    grid-template-columns: none;
  }
  .slot {
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    background: #8b8b8b;
    border: 0;
    border-radius: 0;
    box-shadow:
      inset 2px 2px 0 #373737,
      inset -2px -2px 0 #fff;
    cursor: pointer;
    padding: 0;
  }
  .slot:hover {
    background: #a5a5a5;
  }
  .slot small {
    font-size: 10px;
    color: #e6e6e6;
    text-align: center;
    line-height: 1.1;
  }
  .slot.big {
    width: 70px;
    height: 70px;
  }
  .arrow {
    display: grid;
    justify-items: center;
    gap: 4px;
    color: #555;
  }
  .arrow small {
    font-size: 11px;
    font-weight: 700;
  }
  .res {
    display: grid;
    justify-items: center;
    gap: 6px;
    max-width: 140px;
    text-align: center;
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
    padding: 14px 16px 0;
  }
  .fld {
    width: 180px;
  }
  .ft {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px 16px;
  }
</style>
