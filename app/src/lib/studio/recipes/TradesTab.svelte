<script lang="ts">
  // Студия: recipes — торговля жителей. Данными (датапаком) она задаётся только с Minecraft 26.1; раньше — честное «пока нет».
  import Icon from '$lib/icons/Icon.svelte';
  import { Stepper, Segmented } from '$lib/ui';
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
      <Segmented label="Профессия" size="sm" value={prof} onchange={(v) => (prof = v)} options={[{ value: '', label: 'Все' }, ...profs.map((p) => ({ value: p, label: PROF[p] ?? c.title('profession', p) }))]} />
    </div>
    <p class="small muted pad">Работает с 26.1 и новее. Жители, у которых сделки уже есть, сохранят старые — новые увидят новые жители и новые уровни.</p>

    {#if fresh}
      {@const f = fresh}
      <div class="new">
        <div class="fl">
          <span class="lbl">Кто торгует</span>
          <Segmented size="sm" value={f.profession} onchange={(v) => (f.profession = v)} options={Object.entries(PROF).map(([k, t]) => ({ value: k, label: t }))} />
        </div>
        <div class="fl">
          <span class="lbl">Уровень жителя</span>
          <Segmented size="sm" value={f.level} onchange={(v) => (f.level = v)} options={[1, 2, 3, 4, 5].map((l) => ({ value: l, label: LEVEL[l] }))} />
        </div>
        <div class="deal-ed">
          <div class="side">
            <span class="lbl">Просит</span>
            <button class="slot" onclick={() => (picking = 'wants')} title="Выбрать предмет"><ItemIcon id={f.wants} size={30} count={f.wantsCount} /></button>
            <Stepper size="sm" label="Сколько" value={f.wantsCount} min={1} max={64} int onchange={(v) => (f.wantsCount = v)} />
          </div>
          <Icon name="next" size={18} />
          <div class="side">
            <span class="lbl">Даёт</span>
            <button class="slot" onclick={() => (picking = 'gives')} title="Выбрать предмет">{#if f.gives}<ItemIcon id={f.gives} size={30} count={f.givesCount} />{:else}<small>выбрать</small>{/if}</button>
            <Stepper size="sm" label="Сколько" value={f.givesCount} min={1} max={64} int onchange={(v) => (f.givesCount = v)} />
          </div>
        </div>
        <div class="acts">
          <button class="btn sm ghost" onclick={() => (fresh = null)}>Отмена</button>
          <button class="btn sm primary" disabled={!f.gives} onclick={addNew}>Добавить</button>
        </div>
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
    display: grid;
    gap: 12px;
    padding: 14px 16px;
    border-top: 1px solid var(--line);
    background: var(--ac-soft);
  }
  .fl {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .deal-ed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 18px;
    color: var(--ink-3);
  }
  .side {
    display: grid;
    grid-template-columns: auto 150px;
    grid-template-rows: auto auto;
    gap: 4px 10px;
    align-items: end;
  }
  .side .lbl {
    grid-column: 1 / -1;
  }
  .acts {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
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
  .row {
    display: grid;
    grid-template-columns: minmax(70px, 100px) auto minmax(0, 1fr) 32px;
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
    font-size: 11px;
    color: var(--ink-3);
  }
</style>
