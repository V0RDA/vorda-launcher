<script lang="ts">
  // Студия: recipes — торговля жителей. Данными (датапаком) она задаётся только с Minecraft 26.1; раньше — честное «пока нет».
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import ItemPicker from './ItemPicker.svelte';
  import type { Trade, TradeEdit } from './types';

  const c = useCtx();
  let prof = $state('');
  let rows = $state<Trade[]>([]);
  let picking = $state<'wants' | 'gives' | null>(null);
  let fresh = $state<TradeEdit | null>(null);
  let seq = 0;

  const ok = $derived(c.o?.fmt.trades ?? false);
  async function load() {
    const my = ++seq;
    try {
      const p = await c.query<Trade>({ what: 'trades', filter: prof, limit: 300 });
      if (my === seq) rows = p.rows;
    } catch {
      rows = [];
    }
  }
  $effect(() => {
    void c.rev;
    void prof;
    if (ok) void load();
  });

  const PROF: Record<string, string> = {
    'minecraft:farmer': 'Фермер', 'minecraft:fisherman': 'Рыбак', 'minecraft:shepherd': 'Пастух', 'minecraft:fletcher': 'Лучник',
    'minecraft:librarian': 'Библиотекарь', 'minecraft:cartographer': 'Картограф', 'minecraft:cleric': 'Священник', 'minecraft:armorer': 'Бронник',
    'minecraft:weaponsmith': 'Оружейник', 'minecraft:toolsmith': 'Инструментальщик', 'minecraft:butcher': 'Мясник', 'minecraft:leatherworker': 'Кожевник',
    'minecraft:mason': 'Каменщик', 'minecraft:wandering_trader': 'Странствующий торговец',
  };
  const LEVEL = ['', 'Новичок', 'Ученик', 'Подмастерье', 'Эксперт', 'Мастер'];
  const profs = $derived([...new Set(rows.map((t) => t.profession))]);
  // новые — без id или с `new/…`: устойчивый ключ, чтобы «Студия вдвоём» правила сделку отдельно
  const isNew = (t: TradeEdit) => !t.id || t.id.startsWith('new/');
  const edits = $derived(new Map(c.spec.trades.filter((t) => !isNew(t)).map((t) => [t.id as string, t])));
  const added = $derived(c.spec.trades.filter(isNew));

  function toggle(t: Trade) {
    const rest = c.spec.trades.filter((x) => x.id !== t.id);
    const e = edits.get(t.id);
    c.set({ ...c.spec, trades: e?.remove ? rest : [...rest, { id: t.id, profession: t.profession, level: t.level, wants: '', wantsCount: 0, gives: '', givesCount: 0, maxUses: 0, remove: true }] });
  }
  function startNew() {
    fresh = { id: `new/${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`, profession: prof || 'minecraft:farmer', level: 1, wants: 'minecraft:emerald', wantsCount: 1, gives: '', givesCount: 1, maxUses: 12, remove: false };
  }
  function addNew() {
    if (!fresh?.gives) return;
    c.set({ ...c.spec, trades: [...c.spec.trades, fresh] });
    fresh = null;
  }
  function pick(id: string) {
    if (fresh && picking) fresh[picking] = id;
    void c.need([id]);
    picking = null;
  }
</script>

{#if !ok}
  <div class="card">
    <div class="hd"><h3>Торговля жителей</h3></div>
    <p class="pad muted">
      Сделки жителей задаются данными только с Minecraft 26.1. В {c.o?.minecraft} их зашивает код игры — менять пока нельзя (только модом вроде MoreJS, это пока нет).
    </p>
  </div>
{:else}
  <div class="card">
    <div class="hd">
      <h3>Торговля жителей</h3>
      <span class="grow"></span>
      <button class="btn sm primary" onclick={startNew}><Icon name="plus" size={14} />Новая сделка</button>
    </div>
    <div class="cats">
      <button class="chip" class:on={!prof} onclick={() => (prof = '')}>Все</button>
      {#each profs as p (p)}<button class="chip" class:on={prof === p} onclick={() => (prof = p)}>{PROF[p] ?? c.title('profession', p)}</button>{/each}
    </div>
    <p class="small muted pad">Работает с 26.1 и новее. Жители, у которых сделки уже есть, сохранят старые — новые увидят новые жители и новые уровни.</p>

    {#if fresh}
      <div class="new">
        <select class="input" bind:value={fresh.profession}>{#each Object.entries(PROF) as [k, t] (k)}<option value={k}>{t}</option>{/each}</select>
        <select class="input" bind:value={fresh.level}>{#each [1, 2, 3, 4, 5] as l (l)}<option value={l}>{LEVEL[l]}</option>{/each}</select>
        <button class="slot" onclick={() => (picking = 'wants')}><ItemIcon id={fresh.wants} size={26} count={fresh.wantsCount} /></button>
        <input class="input n" type="number" min="1" max="64" bind:value={fresh.wantsCount} aria-label="Сколько просит" />
        <Icon name="next" size={14} />
        <button class="slot" onclick={() => (picking = 'gives')}>{#if fresh.gives}<ItemIcon id={fresh.gives} size={26} count={fresh.givesCount} />{:else}<small>?</small>{/if}</button>
        <input class="input n" type="number" min="1" max="64" bind:value={fresh.givesCount} aria-label="Сколько даёт" />
        <span class="grow"></span>
        <button class="btn sm ghost" onclick={() => (fresh = null)}>Отмена</button>
        <button class="btn sm primary" disabled={!fresh.gives} onclick={addNew}>Добавить</button>
      </div>
    {/if}

    {#each added as t, i (i)}
      <div class="row edited">
        <span class="lv">{LEVEL[t.level]}</span>
        <span class="deal"><ItemIcon id={t.wants} size={24} count={t.wantsCount} /><Icon name="next" size={13} /><ItemIcon id={t.gives} size={24} count={t.givesCount} /></span>
        <span class="nm"><b>{c.name(t.gives)}</b><small>{PROF[t.profession] ?? t.profession} · новая</small></span>
        <button class="btn sm ghost" onclick={() => c.set({ ...c.spec, trades: c.spec.trades.filter((x) => x !== t) })} aria-label="Убрать"><Icon name="trash" size={13} /></button>
      </div>
    {/each}
    {#each rows as t (t.id)}
      {@const gone = edits.get(t.id)?.remove}
      <div class="row" class:off={gone}>
        <span class="lv">{LEVEL[t.level] ?? t.level}</span>
        <span class="deal">
          {#each t.wants as [w, n] (w)}<ItemIcon id={w} size={24} count={n} />{/each}
          <Icon name="next" size={13} />
          <ItemIcon id={t.gives[0]} size={24} count={t.gives[1]} />
        </span>
        <span class="nm"><b>{c.name(t.gives[0])}</b><small>{PROF[t.profession] ?? c.title('profession', t.profession)} · {t.maxUses} раз{t.complex ? ' · с особыми условиями' : ''}</small></span>
        <button class="btn sm ghost" onclick={() => toggle(t)} aria-label={gone ? 'Вернуть' : 'Убрать'}><Icon name={gone ? 'undo' : 'trash'} size={13} /></button>
      </div>
    {:else}
      <p class="pad muted">Сделок не нашлось.</p>
    {/each}
  </div>
{/if}

{#if picking}
  <ItemPicker title={picking === 'wants' ? 'Что просит житель' : 'Что даёт житель'} tags={false} onpick={pick} onclose={() => (picking = null)} />
{/if}

<style>
  .pad {
    padding: 0 16px 10px;
    max-width: 760px;
  }
  .cats {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 0 16px 10px;
  }
  .new {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--line);
    background: var(--ac-soft);
  }
  .grow {
    flex: 1;
  }
  .slot {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    background: #8b8b8b;
    border: 0;
    box-shadow:
      inset 2px 2px 0 #373737,
      inset -2px -2px 0 #fff;
    cursor: pointer;
  }
  .input.n {
    width: 56px;
  }
  .row {
    display: grid;
    grid-template-columns: 100px 150px minmax(0, 1fr) 32px;
    gap: 10px;
    align-items: center;
    padding: 6px 16px;
    border-top: 1px solid var(--line);
  }
  .row.edited {
    background: linear-gradient(90deg, var(--ok-soft), transparent 70%);
  }
  .row.off .deal,
  .row.off .nm {
    opacity: 0.4;
  }
  .lv {
    font-size: 12px;
    color: var(--ink-3);
  }
  .deal {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ink-3);
  }
  .nm b {
    display: block;
    font-size: 13.5px;
  }
  .nm small {
    font-size: 11px;
    color: var(--ink-3);
  }
</style>
