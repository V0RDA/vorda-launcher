<!-- Свои достижения: вкладки (корневые достижения) и дерево внутри. Пишется датапаком vorda_studio:
     KubeJS → kubejs/data (во всех мирах), загрузчик глобальных датапаков, иначе — в каждый мир сборки. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api } from './api';
  import ItemIcon from './ItemIcon.svelte';
  import EntryPicker from './EntryPicker.svelte';
  import ItemPicker from './ItemPicker.svelte';
  import { iconId } from './picture';
  import { nameIn, type Reg } from './registry';
  import { advTree, ns, prettyId, slugId } from './logic';
  import type { AdvCriterion, AdvState, Advancement, AdvTab, ItemRef, ModInfo, RegEntry, RegKind } from './types';

  let {
    slug,
    adv = $bindable(),
    mods,
    names,
    namespaces,
    reg = null,
    canPicture = false,
    onsaved,
  }: {
    slug: string;
    adv: AdvState;
    mods: ModInfo[];
    names: Record<string, string>;
    namespaces: Set<string> | null;
    reg?: Reg | null;
    /** своя картинка-иконка: нужен FTB Quests (предмет ftbquests:custom_icon) и Minecraft до 1.20.5 */
    canPicture?: boolean;
    onsaved: () => void;
  } = $props();

  let tabIdx = $state(0);
  let sel = $state<string | null>(null); // null — корень вкладки
  let saved = $state(JSON.stringify(adv.model));
  let target = $state(adv.target || 'auto');
  let busy = $state(false);
  let error = $state('');
  let picker = $state<{ title: string; initial: ItemRef | null; count: boolean; tags: boolean; picture?: string | null; done: (it: ItemRef) => void } | null>(null);
  let entry = $state<{ kind: RegKind; title: string; initial: string; done: (e: RegEntry) => void } | null>(null);

  const tab = $derived<AdvTab | undefined>(adv.model.tabs[tabIdx]);
  const tree = $derived(tab ? advTree(tab.advs) : []);
  const cur = $derived<Advancement | AdvTab | undefined>(tab && sel ? tab.advs.find((a) => a.id === sel) : tab);
  const isRoot = $derived(!sel);
  const dirty = $derived(JSON.stringify(adv.model) !== saved);
  const where = $derived(
    (target === 'auto' ? (adv.kubejs ? 'kubejs' : adv.global ? 'global' : 'worlds') : target) === 'kubejs'
      ? 'KubeJS — во всех мирах'
      : (target === 'auto' ? (adv.global ? 'global' : 'worlds') : target) === 'global'
        ? `глобальный датапак (${adv.global})`
        : adv.worlds.length
          ? `в миры: ${adv.worlds.length}`
          : 'миров ещё нет',
  );
  const itemName = (id: string) => names[id] ?? prettyId(id);
  const critText = (c: AdvCriterion) =>
    c.type === 'item' ? itemName(c.item ?? '') : c.type === 'kill' ? `убить: ${nameIn(reg, 'entities', c.entity ?? '')}` : c.type === 'dimension' ? nameIn(reg, 'dimensions', c.dimension ?? '') : 'командой';
  const toIcon = (it: ItemRef) => (it.texture ? { id: it.id, texture: it.texture } : { id: it.id });

  function addTab() {
    const id = slugId('Вкладка', adv.model.tabs.map((t) => t.id));
    adv.model.tabs.push({ id, title: 'Новая вкладка', description: '', icon: { id: 'minecraft:book' }, background: 'minecraft:block/stone', advs: [] });
    tabIdx = adv.model.tabs.length - 1;
    sel = null;
  }

  function addAdv(parent: string) {
    if (!tab) return;
    const id = slugId('Достижение', tab.advs.map((a) => a.id));
    tab.advs.push({ id, parent, title: 'Новое достижение', description: '', icon: { id: 'minecraft:book' }, frame: 'task', criteria: [], rewards: {} });
    sel = id;
  }

  function removeCur() {
    if (!tab) return;
    if (isRoot) {
      adv.model.tabs.splice(tabIdx, 1);
      tabIdx = Math.max(0, tabIdx - 1);
      return;
    }
    const gone = sel!;
    const parent = tab.advs.find((a) => a.id === gone)?.parent ?? '';
    tab.advs = tab.advs.filter((a) => a.id !== gone);
    for (const a of tab.advs) if (a.parent === gone) a.parent = parent;
    sel = null;
  }

  function addCrit(type: AdvCriterion['type']) {
    const c = cur;
    if (!c) return;
    c.criteria ??= [];
    if (type === 'item') {
      picker = { title: 'Предмет для условия', initial: null, count: true, tags: true, done: (it) => c.criteria!.push({ type: 'item', item: it.id, count: it.count }) };
      return;
    }
    if (type === 'kill') entry = { kind: 'entities', title: 'Кого убить', initial: '', done: (e) => c.criteria!.push({ type, entity: e.id }) };
    else if (type === 'dimension') entry = { kind: 'dimensions', title: 'В какое измерение', initial: '', done: (e) => c.criteria!.push({ type, dimension: e.id }) };
    else c.criteria.push({ type });
  }

  async function save() {
    busy = true;
    error = '';
    try {
      const r = await api.advSave(slug, $state.snapshot(adv.model), target);
      saved = JSON.stringify(adv.model);
      adv.target = r.target;
      adv.files = r.written;
      toasts.ok('Достижения в сборке', `${r.written.length} файлов · перед записью сделан снимок «Машины времени»`);
      onsaved();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="adv">
  <aside class="tabs">
    <div class="lbl">Вкладки</div>
    {#each adv.model.tabs as t, i (t.id)}
      <button class="ch fx" class:on={i === tabIdx} onclick={() => ((tabIdx = i), (sel = null))}>
        <span class="ico"><ItemIcon {slug} id={iconId(t.icon)} size={20} fallback="trophy" /></span><span class="nm">{t.title || t.id}</span><em>{t.advs.length}</em>
      </button>
    {/each}
    <button class="btn sm ghost fx" onclick={addTab}><Icon name="plus" size={14} />Вкладка</button>
    <span class="grow"></span>
    {#if !adv.supported}<p class="small warnc">Свои достижения — для Minecraft 1.16 и новее.</p>{/if}
  </aside>

  <div class="tree scroll">
    {#if tab}
      <button class="node root fx" class:on={isRoot} onclick={() => (sel = null)}>
        <span class="an goal"><ItemIcon {slug} id={iconId(tab.icon)} size={24} fallback="trophy" /></span>
        <span><b>{tab.title}</b><small>вкладка · открывается сразу</small></span>
      </button>
      {#each tree as { adv: a, depth } (a.id)}
        <button class="node fx" class:on={sel === a.id} style="margin-left:{depth * 26}px" onclick={() => (sel = a.id)}>
          <span class="an {a.frame}"><ItemIcon {slug} id={iconId(a.icon)} size={24} fallback="trophy" /></span>
          <span><b>{a.title}</b><small>{a.criteria.length ? a.criteria.map(critText).join(a.mode === 'any' ? ' или ' : ' и ') : 'выдаётся командой'}{a.parent.includes(':') ? ` · после «${nameIn(reg, 'advancements', a.parent)}»` : ''}</small></span>
        </button>
      {/each}
      <button class="btn sm ghost fx addn" onclick={() => addAdv(sel ?? '')}><Icon name="plus" size={14} />Достижение {sel ? 'после выбранного' : ''}</button>
    {:else}
      <div class="empty muted">Вкладок пока нет. Вкладка — отдельная страница в окне достижений игры.</div>
    {/if}
  </div>

  <div class="form scroll">
    {#if tab && cur}
      <section>
        <div class="row">
          <button class="big fx" title="Иконка" onclick={() => (picker = { title: 'Иконка', initial: null, count: false, tags: false, picture: canPicture ? cur.title || cur.id : null, done: (it) => (cur.icon = toIcon(it)) })}><ItemIcon {slug} id={iconId(cur.icon)} size={30} fallback="trophy" /></button>
          <div class="grow2"><span class="lbl">{isRoot ? 'Вкладка' : 'Достижение'}</span><input class="input mono sm" bind:value={cur.id} title="id: латиница, цифры, _" /></div>
        </div>
        <input class="input" bind:value={cur.title} placeholder="Название" />
        <textarea class="input area" bind:value={cur.description} placeholder="Описание"></textarea>
      </section>
      {#if isRoot}
        <section>
          <span class="lbl">Фон вкладки (текстура)</span>
          <input class="input mono sm" bind:value={tab.background} placeholder="minecraft:block/stone" list="adv-bg" />
          <datalist id="adv-bg">{#each ['minecraft:block/stone', 'minecraft:block/dirt', 'minecraft:block/sand', 'minecraft:block/netherrack', 'minecraft:block/end_stone', 'minecraft:block/oak_planks', 'minecraft:block/deepslate'] as b (b)}<option value={b}></option>{/each}</datalist>
        </section>
      {:else}
        {@const a = cur as Advancement}
        <section>
          <span class="lbl">Вид</span>
          <div class="seg">
            {#each [['task', 'Задача'], ['goal', 'Цель'], ['challenge', 'Испытание']] as [f, t] (f)}<button class:on={a.frame === f} onclick={() => (a.frame = f as Advancement['frame'])}>{t}</button>{/each}
          </div>
          <span class="lbl">После</span>
          <select class="input sm" bind:value={a.parent}>
            <option value="">— начало вкладки —</option>
            {#each tab.advs.filter((x) => x.id !== a.id) as x (x.id)}<option value={x.id}>{x.title}</option>{/each}
            {#if a.parent.includes(':')}<option value={a.parent}>{nameIn(reg, 'advancements', a.parent)} · {a.parent}</option>{/if}
          </select>
          <button class="btn sm ghost fx" onclick={() => (entry = { kind: 'advancements', title: 'После достижения игры или мода', initial: a.parent.includes(':') ? a.parent : '', done: (e) => (a.parent = e.id) })}><Icon name="trophy" size={14} />После достижения игры или мода…</button>
        </section>
        <section>
          <div class="row"><span class="lbl">Условие</span>{#if a.criteria.length > 1}<select class="input sm mode" bind:value={a.mode}><option value="all">все сразу</option><option value="any">любое</option></select>{/if}</div>
          {#each a.criteria as c, i (i)}
            <div class="it" class:bad={c.type === 'item' && !!c.item && !!namespaces && !namespaces.has(ns(c.item))}>
              {#if c.type === 'item'}
                <button class="ic fx" onclick={() => (picker = { title: 'Предмет для условия', initial: { id: c.item ?? '', count: c.count ?? 1 }, count: true, tags: true, done: (it) => ((c.item = it.id), (c.count = it.count)) })}><ItemIcon {slug} id={c.item} size={22} /></button>
                <div class="grow2"><b>В инвентаре: {itemName(c.item ?? '')}</b><small class="mono">{c.item}</small></div>
                <input class="input num mono" type="number" min="1" bind:value={c.count} />
              {:else if c.type === 'kill'}
                {@const e = reg?.get('entities', c.entity ?? '')}
                <button class="ic fx" onclick={() => (entry = { kind: 'entities', title: 'Кого убить', initial: c.entity ?? '', done: (x) => (c.entity = x.id) })}>{#if e?.icon}<ItemIcon {slug} id={e.icon} size={22} />{:else}<Icon name="sword" size={16} />{/if}</button>
                <div class="grow2"><b>Убить: {nameIn(reg, 'entities', c.entity ?? '')}</b><small class="mono">{c.entity}</small></div>
              {:else if c.type === 'dimension'}
                <button class="ic fx" onclick={() => (entry = { kind: 'dimensions', title: 'В какое измерение', initial: c.dimension ?? '', done: (x) => (c.dimension = x.id) })}><Icon name="globe" size={16} /></button>
                <div class="grow2"><b>Войти: {nameIn(reg, 'dimensions', c.dimension ?? '')}</b><small class="mono">{c.dimension}</small></div>
              {:else}
                <span class="ic"><Icon name="terminal" size={16} /></span>
                <div class="grow2"><b>Только командой</b><small class="mono">/advancement grant</small></div>
              {/if}
              <button class="x fx" aria-label="Убрать условие" onclick={() => a.criteria.splice(i, 1)}><Icon name="x" size={14} /></button>
            </div>
          {/each}
          <div class="add">
            <button class="fx" onclick={() => addCrit('item')}>Предмет</button>
            <button class="fx" onclick={() => addCrit('kill')}>Убить моба</button>
            <button class="fx" onclick={() => addCrit('dimension')}>Войти в измерение</button>
          </div>
        </section>
        <section>
          <span class="lbl">Награда</span>
          <div class="it"><span class="ic"><Icon name="sparkles" size={16} /></span><div class="grow2"><b>Опыт</b><small>очки</small></div><input class="input num mono" type="number" min="0" value={a.rewards.xp ?? 0} oninput={(e) => (a.rewards.xp = +e.currentTarget.value || 0)} /></div>
          <input class="input sm mono" value={(a.rewards.loot ?? []).join(', ')} oninput={(e) => (a.rewards.loot = e.currentTarget.value.split(',').map((s) => s.trim()).filter(Boolean))} placeholder="Лут-таблица: minecraft:chests/simple_dungeon" />
          <input class="input sm mono" value={a.rewards.function ?? ''} oninput={(e) => (a.rewards.function = e.currentTarget.value.trim() || undefined)} placeholder="Функция: vorda_studio:приветствие" />
          <div class="flags">
            <label><input type="checkbox" checked={a.toast !== false} onchange={(e) => (a.toast = e.currentTarget.checked)} /> тост</label>
            <label><input type="checkbox" checked={a.chat !== false} onchange={(e) => (a.chat = e.currentTarget.checked)} /> в чат</label>
            <label><input type="checkbox" checked={!!a.hidden} onchange={(e) => (a.hidden = e.currentTarget.checked)} /> скрытое</label>
          </div>
        </section>
      {/if}
      <div class="foot"><span class="grow"></span><button class="btn sm danger fx" onclick={removeCur}><Icon name="trash" size={14} />{isRoot ? 'Удалить вкладку' : 'Удалить'}</button></div>
    {/if}
  </div>

  <div class="abar">
    <span class="small muted">Датапак <b class="mono">vorda_studio</b> · {where}</span>
    <select class="input sm tgt" bind:value={target}>
      <option value="auto">куда лучше</option>
      {#if adv.kubejs}<option value="kubejs">KubeJS</option>{/if}
      {#if adv.global}<option value="global">глобальный датапак</option>{/if}
      <option value="worlds">в каждый мир</option>
    </select>
    {#if error}<span class="small err">{error}</span>{/if}
    <span class="grow"></span>
    <button class="btn primary fx" disabled={busy || !adv.supported || (!dirty && !!adv.files.length)} onclick={save}>{busy ? 'Ставлю…' : 'Поставить в сборку'}</button>
  </div>
</div>

{#if picker}
  {@const p = picker}
  <ItemPicker {slug} {mods} {reg} title={p.title} withCount={p.count} allowTags={p.tags} initial={p.initial} picture={p.picture ?? null} onclose={() => (picker = null)} onpick={(it) => {
      const done = p.done; // {@const} ленивый: после picker = null p уже null
      picker = null;
      done(it);
    }} />
{/if}

{#if entry}
  {@const p = entry}
  <EntryPicker {slug} {reg} kind={p.kind} title={p.title} initial={p.initial} onclose={() => (entry = null)} onpick={(e) => {
      const done = p.done;
      entry = null;
      done(e);
    }} />
{/if}

<style>
  .adv {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr) 340px;
    grid-template-rows: minmax(0, 1fr) auto;
    min-height: 0;
    height: 100%;
  }
  .tabs {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 14px 12px;
    border-right: 1px solid var(--line);
  }
  .ch {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 38px;
    padding: 0 10px;
    border: 0;
    border-radius: 10px;
    background: none;
    color: var(--ink-2);
    font-weight: 650;
    font-size: 13px;
    cursor: pointer;
    text-align: left;
  }
  .ch.on {
    background: rgba(255, 196, 77, 0.12);
    color: var(--ink);
  }
  .ch .nm {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ch em {
    font-style: normal;
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .ico {
    width: 22px;
    display: grid;
    place-items: center;
  }
  .grow {
    flex: 1;
  }
  .tree {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    background-color: #0b0a09;
    background-image: radial-gradient(rgba(255, 255, 255, 0.04) 1px, transparent 1.4px);
    background-size: 24px 24px;
    overflow: auto;
  }
  .node {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 6px;
    border: 0;
    border-radius: 12px;
    background: rgba(29, 27, 23, 0.85);
    color: var(--ink);
    text-align: left;
    cursor: pointer;
    max-width: 520px;
    position: relative;
  }
  .node:not(.root)::before {
    content: '';
    position: absolute;
    left: -16px;
    top: 50%;
    width: 14px;
    border-top: 2px solid rgba(255, 255, 255, 0.18);
  }
  .node.on {
    box-shadow: inset 0 0 0 2px #ffc44d;
  }
  .node b {
    display: block;
    font-size: 13px;
  }
  .node small {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .an {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    background: #2a2720;
    border-radius: 8px;
    box-shadow: inset 0 0 0 2px rgba(255, 255, 255, 0.14);
    flex: none;
  }
  .an.goal {
    border-radius: 50%;
  }
  .an.challenge {
    border-radius: 14px 4px;
    box-shadow: inset 0 0 0 2px rgba(196, 150, 255, 0.6);
    background: #201a28;
  }
  .addn {
    align-self: flex-start;
    margin-top: 6px;
  }
  .empty {
    margin: auto;
    max-width: 320px;
    text-align: center;
  }
  .form {
    border-left: 1px solid var(--line);
    overflow: auto;
  }
  section {
    display: grid;
    gap: 6px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
  }
  .row {
    display: flex;
    gap: 10px;
    align-items: center;
    justify-content: space-between;
  }
  .big {
    width: 46px;
    height: 46px;
    border: 0;
    border-radius: 13px;
    background: #1a1c24;
    display: grid;
    place-items: center;
    cursor: pointer;
    flex: none;
  }
  .grow2 {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 3px;
  }
  .grow2 b {
    font-size: 13px;
  }
  .grow2 small {
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .area {
    min-height: 60px;
    resize: vertical;
    font: inherit;
    font-size: 13px;
  }
  .input.sm {
    height: 30px;
    font-size: 12px;
  }
  .mode {
    width: auto;
  }
  .seg {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: var(--fill-2);
  }
  .seg button {
    height: 30px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-3);
    font-weight: 650;
    font-size: 12.5px;
    cursor: pointer;
  }
  .seg button.on {
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
  }
  .it {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 12px;
    background: var(--fill-2);
  }
  .it.bad {
    box-shadow: inset 0 0 0 1px rgba(255, 107, 107, 0.5);
  }
  .ic {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    background: #1b1d25;
    display: grid;
    place-items: center;
    flex: none;
    color: var(--ink-3);
    border: 0;
  }
  button.ic {
    cursor: pointer;
  }
  .num {
    width: 70px;
    text-align: right;
  }
  .x {
    border: 0;
    background: none;
    color: var(--ink-4);
    cursor: pointer;
  }
  .add {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .add button {
    height: 26px;
    padding: 0 9px;
    border-radius: 8px;
    border: 0;
    background: none;
    font-size: 12px;
    font-weight: 650;
    color: var(--ink-3);
    box-shadow: inset 0 0 0 1px var(--line-2);
    cursor: pointer;
  }
  .flags {
    display: flex;
    gap: 14px;
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .foot {
    display: flex;
    padding: 12px 16px;
  }
  .abar {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-top: 1px solid var(--line);
  }
  .tgt {
    width: auto;
  }
  .err {
    color: #ff9b9b;
  }
  .warnc {
    color: var(--warn);
  }
</style>
