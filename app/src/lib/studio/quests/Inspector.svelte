<!-- Свойства выбранного квеста: тексты, форма, задачи, награды, связи. Правит квест на месте (bind:quest). -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import ItemPicker from './ItemPicker.svelte';
  import { isTemp, ns, plain, prettyId, questName, tempId } from './logic';
  import { REWARD_NAMES, SHAPE_NAMES, SHAPES, TASK_NAMES, type Book, type ItemRef, type ModInfo, type Quest, type Reward, type Task } from './types';

  let {
    slug,
    quest = $bindable(),
    book,
    chapterTitle,
    names,
    mods,
    namespaces,
    readOnly = false,
    onfocus,
    onclone,
    onremove,
  }: {
    slug: string;
    quest: Quest;
    book: Book;
    chapterTitle: string;
    names: Record<string, string>;
    mods: ModInfo[];
    namespaces: Set<string> | null;
    readOnly?: boolean;
    onfocus: (id: string) => void;
    onclone: () => void;
    onremove: () => void;
  } = $props();

  let picker = $state<{ title: string; initial: ItemRef | null; withCount: boolean; tags: boolean; done: (it: ItemRef) => void } | null>(null);

  const ENTITIES = ['minecraft:zombie', 'minecraft:skeleton', 'minecraft:creeper', 'minecraft:spider', 'minecraft:enderman', 'minecraft:blaze', 'minecraft:wither_skeleton', 'minecraft:ender_dragon', 'minecraft:wither', 'minecraft:warden'];
  const DIMS = ['minecraft:overworld', 'minecraft:the_nether', 'minecraft:the_end'];

  const all = $derived(new Map(book.chapters.flatMap((c) => c.quests.map((q) => [q.id, [c, q]] as const))));
  const desc = $derived(quest.description.join('\n'));
  const itemName = (id: string) => names[id] ?? prettyId(id);
  const missing = (id: string) => !!namespaces && !namespaces.has(ns(id));

  function pick(title: string, initial: ItemRef | null, done: (it: ItemRef) => void, withCount = true, tags = false) {
    picker = { title, initial, withCount, tags, done };
  }

  function addTask(type: string) {
    const t: Task = { id: tempId('t'), type, known: true, item: null, count: 1, target: '', title: '' };
    if (type === 'item') {
      pick('Предмет для задачи', null, (it) => {
        t.item = { id: it.id, count: 1 };
        t.count = it.count;
        quest.tasks.push(t);
      }, true, true);
      return;
    }
    if (type === 'kill') t.target = 'minecraft:zombie';
    if (type === 'dimension') t.target = 'minecraft:the_nether';
    quest.tasks.push(t);
  }

  function addReward(type: string) {
    const r: Reward = { id: tempId('r'), type, known: true, item: null, count: type === 'xp' ? 100 : 1, command: '', table: '', title: '' };
    if (type === 'item') {
      pick('Предмет в награду', null, (it) => {
        r.item = { id: it.id, count: 1 };
        r.count = it.count;
        quest.rewards.push(r);
      });
      return;
    }
    if (type === 'loot') r.table = book.tables[0]?.id ?? '';
    quest.rewards.push(r);
  }

  const targetLabel: Record<string, string> = { kill: 'Кого', dimension: 'Куда', advancement: 'Достижение (id)', structure: 'Структура (id или #тег)', biome: 'Биом (id или #тег)' };
</script>

<div class="ins">
  <div class="hd">
    <button class="big fx" disabled={readOnly} title="Иконка квеста (без неё — предмет первой задачи)" onclick={() => pick('Иконка квеста', quest.icon, (it) => (quest.icon = { id: it.id, count: 1 }), false)}>
      <ItemIcon {slug} id={quest.icon?.id ?? quest.tasks.find((t) => t.item)?.item?.id} size={30} />
    </button>
    <div class="who">
      <h4 class="disp">{questName(quest, names)}</h4>
      <div class="sub">Глава «{chapterTitle}» · {isTemp(quest.id) ? 'новый' : `id ${quest.id}`}</div>
    </div>
  </div>

  <section>
    <div class="row"><span class="lbl">Название</span><span class="lbl hintc" title="&6 — цвет, &l — жирный, как в игре">&amp;6 цвет</span></div>
    <input class="input" disabled={readOnly} bind:value={quest.title} placeholder={questName({ ...quest, title: '', shown: null }, names)} />
    <input class="input" disabled={readOnly} bind:value={quest.subtitle} placeholder="Подзаголовок" />
    <textarea class="input area" disabled={readOnly} value={desc} oninput={(e) => (quest.description = e.currentTarget.value.split('\n'))} placeholder="Описание (каждая строка — абзац)"></textarea>
    {#if quest.shown && quest.shown !== quest.title}<p class="small muted">В игре: «{plain(quest.shown)}» (ключ перевода)</p>{/if}
  </section>

  <section>
    <div class="row"><span class="lbl">Форма и размер</span><span class="mono small">× {quest.size.toFixed(2).replace('.', ',')}</span></div>
    <div class="shapes">
      <button class="shp fx" class:on={!quest.shape} disabled={readOnly} onclick={() => (quest.shape = '')} title={SHAPE_NAMES['']}>авто</button>
      {#each SHAPES as s (s)}
        <button class="shp fx" class:on={quest.shape === s} disabled={readOnly} onclick={() => (quest.shape = s)} title={SHAPE_NAMES[s]}><i class={s}></i></button>
      {/each}
    </div>
    <input type="range" min="0.5" max="3" step="0.05" disabled={readOnly} bind:value={quest.size} />
    <div class="flags">
      <label><input type="checkbox" disabled={readOnly} bind:checked={quest.optional} /> необязательный</label>
      <label><input type="checkbox" disabled={readOnly} bind:checked={quest.hideLines} /> без линий связей</label>
    </div>
  </section>

  <section>
    <div class="row"><span class="lbl">Задачи</span><span class="small muted">все сразу</span></div>
    {#each quest.tasks as t, i (t.id)}
      <div class="it" class:bad={!!t.item && missing(t.item.id)}>
        {#if t.type === 'item' && t.item}
          <button class="ic fx" disabled={readOnly} onclick={() => pick('Предмет для задачи', { id: t.item!.id, count: t.count }, (it) => ((t.item = { id: it.id, count: 1 }), (t.count = it.count)), true, true)}><ItemIcon {slug} id={t.item.id} size={22} missing={missing(t.item.id)} /></button>
          <div class="grow"><b>{TASK_NAMES.item}</b><small>{itemName(t.item.id)}{missing(t.item.id) ? ` · мода «${ns(t.item.id)}» нет` : ''}{t.item.nbt ? ' · с NBT' : ''}{t.more ? ` · и ещё ${t.more} (их Студия не меняет)` : ''}</small></div>
          <input class="input num mono" type="number" min="1" disabled={readOnly} bind:value={t.count} title="Сколько" />
        {:else if t.known === false}
          <span class="ic"><Icon name="puzzle" size={16} /></span>
          <div class="grow"><b>{prettyId(t.type)}</b><small>задача другого мода — сохранится как есть</small></div>
        {:else}
          <span class="ic"><Icon name={t.type === 'kill' ? 'sword' : t.type === 'checkmark' ? 'check' : t.type === 'dimension' ? 'globe' : 'flag'} size={16} /></span>
          <div class="grow">
            <b>{TASK_NAMES[t.type] ?? prettyId(t.type)}</b>
            {#if targetLabel[t.type]}
              <input class="input sm mono" disabled={readOnly} bind:value={t.target} placeholder={targetLabel[t.type]} list={t.type === 'kill' ? 'qs-ent' : t.type === 'dimension' ? 'qs-dim' : undefined} />
            {/if}
          </div>
          {#if t.type === 'kill' || t.type === 'xp'}<input class="input num mono" type="number" min="1" disabled={readOnly} bind:value={t.count} />{/if}
        {/if}
        {#if !readOnly}<button class="x fx" aria-label="Убрать задачу" onclick={() => quest.tasks.splice(i, 1)}><Icon name="x" size={14} /></button>{/if}
      </div>
    {/each}
    {#if !readOnly}
      <div class="add">
        {#each ['item', 'kill', 'advancement', 'dimension', 'checkmark'] as k (k)}<button class="fx" onclick={() => addTask(k)}>+ {k === 'item' ? 'Предмет' : k === 'kill' ? 'Убить' : k === 'advancement' ? 'Достижение' : k === 'dimension' ? 'Измерение' : 'Галочка'}</button>{/each}
      </div>
    {/if}
  </section>

  <section>
    <div class="row"><span class="lbl">Награды</span></div>
    {#each quest.rewards as r, i (r.id)}
      <div class="it" class:bad={!!r.item && missing(r.item.id)}>
        {#if r.type === 'item' && r.item}
          <button class="ic fx" disabled={readOnly} onclick={() => pick('Предмет в награду', { id: r.item!.id, count: r.count }, (it) => ((r.item = { id: it.id, count: 1 }), (r.count = it.count)))}><ItemIcon {slug} id={r.item.id} size={22} missing={missing(r.item.id)} /></button>
          <div class="grow"><b>{REWARD_NAMES.item}</b><small>{itemName(r.item.id)}</small></div>
          <input class="input num mono" type="number" min="1" disabled={readOnly} bind:value={r.count} />
        {:else if r.type === 'xp' || r.type === 'xp_levels'}
          <span class="ic"><Icon name="sparkles" size={16} /></span>
          <div class="grow"><b>{REWARD_NAMES[r.type]}</b><small>{r.type === 'xp' ? 'очки опыта' : 'уровни'}</small></div>
          <input class="input num mono" type="number" min="0" disabled={readOnly} bind:value={r.count} />
        {:else if r.type === 'command'}
          <span class="ic"><Icon name="terminal" size={16} /></span>
          <div class="grow"><b>{REWARD_NAMES.command}</b><input class="input sm mono" disabled={readOnly} bind:value={r.command} placeholder="/give @p minecraft:diamond" /></div>
        {:else if r.known !== false && ['random', 'loot', 'choice', 'all_table'].includes(r.type)}
          <span class="ic"><Icon name="chest" size={16} /></span>
          <div class="grow">
            <b>{REWARD_NAMES[r.type]}</b>
            <select class="input sm" disabled={readOnly} bind:value={r.table}>
              {#each book.tables as tb (tb.id)}<option value={tb.id}>{plain(tb.shown ?? tb.title) || tb.id} · {tb.size}</option>{/each}
              {#if !book.tables.some((tb) => tb.id === r.table)}<option value={r.table}>{r.table || 'нет таблиц в книге'}</option>{/if}
            </select>
          </div>
        {:else if r.note}
          <span class="ic"><Icon name="chest" size={16} /></span>
          <div class="grow"><b>{REWARD_NAMES[r.type] ?? prettyId(r.type)}</b><small>{r.note}</small></div>
        {:else}
          <span class="ic"><Icon name="puzzle" size={16} /></span>
          <div class="grow"><b>{prettyId(r.type)}</b><small>награда другого мода — сохранится как есть</small></div>
        {/if}
        {#if !readOnly}<button class="x fx" aria-label="Убрать награду" onclick={() => quest.rewards.splice(i, 1)}><Icon name="x" size={14} /></button>{/if}
      </div>
    {/each}
    {#if !readOnly}
      <div class="add">
        <button class="fx" onclick={() => addReward('item')}>+ Предмет</button>
        <button class="fx" onclick={() => addReward('xp')}>+ Опыт</button>
        <button class="fx" onclick={() => addReward('command')}>+ Команда</button>
        {#if book.tables.length}<button class="fx" onclick={() => addReward('loot')}>+ Лут-таблица</button>{/if}
      </div>
    {/if}
  </section>

  <section>
    <div class="row"><span class="lbl">Открывается после</span></div>
    <div class="deps">
      {#each quest.deps as d (d)}
        {@const e = all.get(d)}
        <span class="chip" class:badc={!e}>
          <button class="lnk" onclick={() => e && onfocus(d)}>{e ? questName(e[1], names) : `удалённый ${d}`}{e && e[0].quests !== book.chapters.find((c) => c.quests.includes(quest))?.quests ? ` · ${plain(e[0].shown ?? e[0].title)}` : ''}</button>
          {#if !readOnly}<button class="lnk" aria-label="Убрать связь" onclick={() => (quest.deps = quest.deps.filter((x) => x !== d))}>×</button>{/if}
        </span>
      {:else}
        <span class="small muted">ни от чего не зависит — открыт сразу</span>
      {/each}
    </div>
    {#if !readOnly}<p class="small muted">Связь: Shift + протяжка от квеста к квесту на холсте.</p>{/if}
  </section>

  {#if (quest.extra ?? 0) > 0}<p class="small muted pad">Ещё {quest.extra} настроек от других модов или версий — Студия их не трогает.</p>{/if}

  {#if !readOnly}
    <div class="foot">
      <button class="btn sm ghost fx" onclick={onclone}><Icon name="copy" size={14} />Копия</button>
      <span class="grow"></span>
      <button class="btn sm danger fx" onclick={onremove}><Icon name="trash" size={14} />Удалить квест</button>
    </div>
  {/if}
</div>

<datalist id="qs-ent">{#each ENTITIES as e (e)}<option value={e}></option>{/each}</datalist>
<datalist id="qs-dim">{#each DIMS as e (e)}<option value={e}></option>{/each}</datalist>

{#if picker}
  {@const p = picker}
  <ItemPicker {slug} {mods} title={p.title} initial={p.initial} withCount={p.withCount} allowTags={p.tags} onclose={() => (picker = null)} onpick={(it) => {
      const done = p.done; // {@const} ленивый: после picker = null p уже null
      picker = null;
      done(it);
    }} />
{/if}

<style>
  .ins {
    display: grid;
    align-content: start;
    min-height: 0;
    overflow: auto;
  }
  .hd {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
  }
  .big {
    width: 46px;
    height: 46px;
    border-radius: 13px;
    border: 0;
    background: #1a1c24;
    display: grid;
    place-items: center;
    cursor: pointer;
    flex: none;
  }
  .who {
    min-width: 0;
  }
  h4 {
    margin: 0;
    font-size: 15px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    color: var(--ink-3);
    font-size: 12px;
  }
  section {
    display: grid;
    gap: 6px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .hintc {
    color: var(--ink-4);
  }
  .area {
    min-height: 74px;
    resize: vertical;
    font: inherit;
    font-size: 13px;
    line-height: 1.4;
  }
  .shapes {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
  }
  .shp {
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: 9px;
    background: var(--fill-2);
    display: grid;
    place-items: center;
    color: var(--ink-3);
    font-size: 10px;
    font-weight: 700;
    cursor: pointer;
  }
  .shp.on {
    box-shadow: inset 0 0 0 1.5px #ffc44d;
    color: #ffc44d;
  }
  .shp i {
    width: 15px;
    height: 15px;
    background: currentColor;
    border-radius: 50%;
  }
  .shp i.square {
    border-radius: 2px;
  }
  .shp i.rsquare,
  .shp i.heart {
    border-radius: 4px;
  }
  .shp i.hexagon {
    border-radius: 0;
    clip-path: polygon(25% 4%, 75% 4%, 100% 50%, 75% 96%, 25% 96%, 0 50%);
  }
  .shp i.diamond {
    border-radius: 0;
    clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%);
  }
  .shp i.pentagon {
    border-radius: 0;
    clip-path: polygon(50% 0, 100% 38%, 82% 100%, 18% 100%, 0 38%);
  }
  .shp i.octagon {
    border-radius: 0;
    clip-path: polygon(30% 0, 70% 0, 100% 30%, 100% 70%, 70% 100%, 30% 100%, 0 70%, 0 30%);
  }
  .shp i.gear {
    box-shadow: 0 0 0 2px var(--bg-2), 0 0 0 3px currentColor;
    transform: scale(0.8);
  }
  input[type='range'] {
    accent-color: #ffc44d;
  }
  .flags {
    display: flex;
    gap: 14px;
    font-size: 12.5px;
    color: var(--ink-2);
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
    background: rgba(52, 14, 14, 0.5);
  }
  .ic {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    background: #1b1d25;
    border: 0;
    display: grid;
    place-items: center;
    flex: none;
    color: var(--ink-3);
    cursor: pointer;
  }
  .grow {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 3px;
  }
  .grow b {
    font-size: 13px;
  }
  .grow small {
    color: var(--ink-4);
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .num {
    width: 70px;
    text-align: right;
  }
  .input.sm {
    height: 28px;
    font-size: 12px;
  }
  .x {
    border: 0;
    background: none;
    color: var(--ink-4);
    cursor: pointer;
    padding: 4px;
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
  .deps {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip.badc {
    color: #ff9b9b;
  }
  .lnk {
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
    padding: 0 2px;
  }
  .pad {
    padding: 10px 16px;
  }
  .foot {
    display: flex;
    gap: 8px;
    padding: 12px 16px;
  }
</style>
