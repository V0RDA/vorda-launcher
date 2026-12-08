<!-- Свойства выбранного квеста: тексты, форма, задачи, награды, связи. Правит квест на месте (bind:quest).
     Мобы, достижения, биомы, постройки, измерения и статистика — выбором из справочника сборки, по-русски, id серым. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import type { IconName } from '$lib/icons/icons';
  import EntryPicker from './EntryPicker.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import ItemPicker from './ItemPicker.svelte';
  import RichText from './RichText.svelte';
  import { isTemp, ns, plain, prettyId, questName, tempId } from './logic';
  import { nameIn, questIcon, rewardTypeName, statUnit, taskTypeName, type Reg } from './registry';
  import { REWARD_NAMES, SHAPE_NAMES, SHAPES, TASK_KINDS, type Book, type ItemRef, type ModInfo, type Quest, type RegEntry, type RegKind, type Reward, type Task } from './types';

  let {
    slug,
    quest = $bindable(),
    book,
    chapterTitle,
    names,
    mods,
    namespaces,
    reg = null,
    canPicture = false,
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
    reg?: Reg | null;
    /** можно ли класть свою картинку (FTB Quests до 1.20.4) */
    canPicture?: boolean;
    readOnly?: boolean;
    onfocus: (id: string) => void;
    onclone: () => void;
    onremove: () => void;
  } = $props();

  let picker = $state<{ title: string; initial: ItemRef | null; withCount: boolean; tags: boolean; picture: string | null; done: (it: ItemRef) => void } | null>(null);
  let entry = $state<{ kind: RegKind; title: string; initial: string; done: (e: RegEntry) => void } | null>(null);
  let adding = $state(false);

  const all = $derived(new Map(book.chapters.flatMap((c) => c.quests.map((q) => [q.id, [c, q]] as const))));
  const itemName = (id: string) => reg?.itemNames.get(id) ?? names[id] ?? prettyId(id);
  const missing = (id: string) => !!namespaces && !namespaces.has(ns(id));

  function pick(title: string, initial: ItemRef | null, done: (it: ItemRef) => void, withCount = true, tags = false, picture: string | null = null) {
    picker = { title, initial, withCount, tags, picture, done };
  }
  function choose(kind: RegKind, title: string, initial: string, done: (e: RegEntry) => void) {
    entry = { kind, title, initial, done };
  }

  /** Что выбирать для вида задачи */
  const KIND_OF: Record<string, { kind: RegKind; title: string; icon: IconName }> = {
    kill: { kind: 'entities', title: 'Кого убить', icon: 'skull' },
    advancement: { kind: 'advancements', title: 'Какое достижение', icon: 'trophy' },
    structure: { kind: 'structures', title: 'Какую постройку найти', icon: 'map' },
    biome: { kind: 'biomes', title: 'В каком биоме побывать', icon: 'globe' },
    dimension: { kind: 'dimensions', title: 'В какое измерение', icon: 'globe' },
    location: { kind: 'dimensions', title: 'Измерение места', icon: 'globe' },
    stat: { kind: 'stats', title: 'Какой счётчик', icon: 'gauge' },
  };
  const GLYPH: Record<string, IconName> = { checkmark: 'check', xp: 'sparkles', observation: 'cube', location: 'map' };

  function retarget(t: Task) {
    const k = KIND_OF[t.type];
    if (k) choose(k.kind, k.title, t.target, (e) => ((t.target = e.id), t.type === 'advancement' && (t.criterion = '')));
    else if (t.type === 'observation') pick('Какой блок поставить', t.item, (it) => (t.target = it.id), false, false);
  }

  function addTask(type: string) {
    adding = false;
    const t: Task = { id: tempId('t'), type, known: true, item: null, count: 1, target: '', title: '' };
    const push = () => quest.tasks.push(t);
    if (type === 'item') {
      pick('Предмет для задачи', null, (it) => ((t.item = { id: it.id, count: 1 }), (t.count = it.count), push()), true, true);
    } else if (type === 'observation') {
      t.observe = 0;
      t.timer = 0;
      pick('Какой блок или механизм поставить', null, (it) => ((t.target = it.id), push()), false, false);
    } else if (type === 'location') {
      t.target = 'minecraft:overworld';
      t.pos = [0, 64, 0];
      t.size = [16, 8, 16];
      push();
    } else if (type === 'stat') {
      choose('stats', 'Какой счётчик', '', (e) => {
        t.target = e.id;
        t.count = e.unit ? statUnit(e.unit).factor * (e.unit === 'cm' ? 1000 : 60) : 10;
        push();
      });
    } else if (KIND_OF[type]) {
      const k = KIND_OF[type];
      choose(k.kind, k.title, '', (e) => ((t.target = e.id), type === 'kill' && (t.count = 10), push()));
    } else push();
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

  const kindName = (t: Task) => TASK_KINDS.find((k) => k.type === t.type)?.name ?? taskTypeName(t.type, reg);
  const entryOf = (t: Task) => (KIND_OF[t.type] ? reg?.get(KIND_OF[t.type].kind, t.target) : undefined);
  const statOf = (t: Task) => statUnit(reg?.get('stats', t.target)?.unit);
  const setStat = (t: Task, v: number) => (t.count = Math.max(1, Math.round(v * statOf(t).factor)));
  const coord = (t: Task, k: 'pos' | 'size', i: number, v: number) => {
    const a = [...(t[k] ?? (k === 'pos' ? [0, 64, 0] : [1, 1, 1]))];
    a[i] = Math.round(v) || (k === 'size' ? 1 : 0);
    t[k] = a;
  };
  const criteriaOf = (t: Task) => reg?.get('advancements', t.target)?.criteria ?? [];
</script>

<div class="ins">
  <div class="hd">
    <button class="big fx" disabled={readOnly} title="Иконка квеста (без неё — предмет первой задачи)" onclick={() => pick('Иконка квеста', quest.icon, (it) => (quest.icon = it.texture ? it : { id: it.id, count: 1 }), false, false, canPicture ? questName(quest, names) : null)}>
      <ItemIcon {slug} id={questIcon(quest, reg)} size={30} fallback="quest" />
    </button>
    <div class="who">
      <h4 class="disp">{questName(quest, names)}</h4>
      <div class="sub">Глава «{chapterTitle}» · {isTemp(quest.id) ? 'новый' : `id ${quest.id}`}</div>
    </div>
  </div>

  <section>
    <div class="row"><span class="lbl">Название</span><span class="lbl hintc" title="Выдели слово — появится панель: цвет, жирный, шрифт, готовые стили">выдели — оформи</span></div>
    <RichText label="Название" disabled={readOnly} value={[quest.title]} onchange={(v) => (quest.title = v[0])} placeholder={questName({ ...quest, title: '', shown: null }, names)} />
    <RichText label="Подзаголовок" disabled={readOnly} value={[quest.subtitle]} onchange={(v) => (quest.subtitle = v[0])} placeholder="Подзаголовок" />
    <RichText label="Описание" multiline links disabled={readOnly} value={quest.description} onchange={(v) => (quest.description = v)} placeholder="Описание (каждая строка — абзац)" />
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
      {@const k = KIND_OF[t.type]}
      {@const e = entryOf(t)}
      <div class="it" class:bad={(!!t.item && missing(t.item.id)) || (t.type === 'observation' && !!t.target && missing(t.target))}>
        {#if t.type === 'item' && t.item}
          <button class="ic fx" disabled={readOnly} title="Сменить предмет" onclick={() => pick('Предмет для задачи', { id: t.item!.id, count: t.count }, (it) => ((t.item = { id: it.id, count: 1 }), (t.count = it.count)), true, true)}><ItemIcon {slug} id={t.item.id} size={22} missing={missing(t.item.id)} /></button>
          <div class="grow">
            <b>{itemName(t.item.id)}</b>
            <small class="mono">{t.item.id}{missing(t.item.id) ? ` · мода «${ns(t.item.id)}» нет` : ''}{t.item.nbt ? ' · с NBT' : ''}{t.more ? ` · и ещё ${t.more} (их Студия не меняет)` : ''}</small>
            <label class="chk"><input type="checkbox" disabled={readOnly} checked={!!t.consume} onchange={(e) => (t.consume = e.currentTarget.checked)} /> забрать предметы у игрока</label>
          </div>
          <input class="input num mono" type="number" min="1" disabled={readOnly} bind:value={t.count} title="Сколько" />
        {:else if t.known === false}
          <span class="ic"><Icon name="puzzle" size={16} /></span>
          <div class="grow"><b>{taskTypeName(t.type, reg)}</b><small>задача мода — сохранится как есть · <span class="mono">{t.type}</span></small></div>
        {:else}
          <button class="ic fx" disabled={readOnly || !(k || t.type === 'observation')} title="Сменить" onclick={() => retarget(t)}>
            {#if t.type === 'observation' && t.target}<ItemIcon {slug} id={t.target} size={22} missing={missing(t.target)} />
            {:else if e?.icon}<ItemIcon {slug} id={e.icon} size={22} />
            {:else}<Icon name={k?.icon ?? GLYPH[t.type] ?? 'flag'} size={16} />{/if}
          </button>
          <div class="grow">
            <b>{kindName(t)}</b>
            {#if k}
              <button class="pickb fx" disabled={readOnly} onclick={() => retarget(t)}>{t.target ? nameIn(reg, k.kind, t.target) : 'выбрать…'}</button>
              {#if e?.desc}<small>{e.desc}</small>{/if}
              {#if t.target}<small class="mono">{t.target}</small>{/if}
            {:else if t.type === 'observation'}
              <button class="pickb fx" disabled={readOnly} onclick={() => retarget(t)}>{t.target ? itemName(t.target) : 'выбрать блок…'}</button>
              {#if t.target}<small class="mono">{t.target}{t.observe ? ` · вид ${t.observe}` : ''}</small>{/if}
              <label class="chk">смотреть <input class="input xs mono" type="number" min="0" max="3600" disabled={readOnly} value={(t.timer ?? 0) / 20} oninput={(ev) => (t.timer = Math.max(0, Math.round(+ev.currentTarget.value * 20)))} /> сек</label>
            {:else if t.type === 'checkmark'}
              <small>игрок сам ставит галочку</small>
            {/if}
            {#if t.type === 'advancement' && criteriaOf(t).length > 1}
              <select class="input sm" disabled={readOnly} bind:value={t.criterion}>
                <option value="">достижение целиком</option>
                {#each criteriaOf(t) as c (c)}<option value={c}>только условие «{prettyId(c)}»</option>{/each}
              </select>
            {/if}
            {#if t.type === 'location'}
              <div class="xyz"><span class="small muted">угол</span>{#each [0, 1, 2] as n (n)}<input class="input xs mono" type="number" disabled={readOnly} value={t.pos?.[n] ?? 0} oninput={(ev) => coord(t, 'pos', n, +ev.currentTarget.value)} title={'XYZ'[n]} />{/each}</div>
              <div class="xyz"><span class="small muted">размер</span>{#each [0, 1, 2] as n (n)}<input class="input xs mono" type="number" min="1" disabled={readOnly} value={t.size?.[n] ?? 1} oninput={(ev) => coord(t, 'size', n, +ev.currentTarget.value)} title={['ширина', 'высота', 'глубина'][n]} />{/each}</div>
              <label class="chk"><input type="checkbox" disabled={readOnly} checked={!!t.ignoreDim} onchange={(e) => (t.ignoreDim = e.currentTarget.checked)} /> в любом измерении</label>
            {/if}
          </div>
          {#if t.type === 'kill' || t.type === 'xp'}
            <input class="input num mono" type="number" min="1" disabled={readOnly} bind:value={t.count} title={t.type === 'kill' ? 'Сколько' : 'Очков опыта'} />
          {:else if t.type === 'stat'}
            <label class="unit"><input class="input num mono" type="number" min="0" disabled={readOnly} value={+(t.count / statOf(t).factor).toFixed(2)} oninput={(ev) => setStat(t, +ev.currentTarget.value)} /><span class="small muted">{statOf(t).label}</span></label>
          {/if}
        {/if}
        {#if !readOnly}<button class="x fx" aria-label="Убрать задачу" onclick={() => quest.tasks.splice(i, 1)}><Icon name="x" size={14} /></button>{/if}
      </div>
    {/each}
    {#if !readOnly}
      {#if adding}
        <div class="kinds">
          {#each TASK_KINDS as kd (kd.type)}
            <button class="kind fx" onclick={() => addTask(kd.type)}>
              <Icon name={KIND_OF[kd.type]?.icon ?? GLYPH[kd.type] ?? (kd.type === 'item' ? 'chest' : kd.type === 'kill' ? 'sword' : 'flag')} size={16} />
              <span><b>{kd.name}</b><small>{kd.hint}</small><small class="ex">Например: {kd.example}</small></span>
            </button>
          {/each}
          <button class="btn sm ghost fx" onclick={() => (adding = false)}>Отмена</button>
        </div>
      {:else}
        <div class="add"><button class="fx" onclick={() => (adding = true)}>+ Задача</button></div>
      {/if}
    {/if}
  </section>

  <section>
    <div class="row"><span class="lbl">Награды</span></div>
    {#each quest.rewards as r, i (r.id)}
      <div class="it" class:bad={!!r.item && missing(r.item.id)}>
        {#if r.type === 'item' && r.item}
          <button class="ic fx" disabled={readOnly} onclick={() => pick('Предмет в награду', { id: r.item!.id, count: r.count }, (it) => ((r.item = { id: it.id, count: 1 }), (r.count = it.count)))}><ItemIcon {slug} id={r.item.id} size={22} missing={missing(r.item.id)} /></button>
          <div class="grow"><b>{itemName(r.item.id)}</b><small class="mono">{r.item.id}</small></div>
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
          <div class="grow"><b>{rewardTypeName(r.type, reg)}</b><small>{r.note}</small></div>
        {:else}
          <span class="ic"><Icon name="puzzle" size={16} /></span>
          <div class="grow"><b>{rewardTypeName(r.type, reg)}</b><small>награда мода — сохранится как есть · <span class="mono">{r.type}</span></small></div>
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


{#if picker}
  {@const p = picker}
  <ItemPicker {slug} {mods} {reg} title={p.title} initial={p.initial} withCount={p.withCount} allowTags={p.tags} picture={p.picture} onclose={() => (picker = null)} onpick={(it) => {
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
  .chk {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .pickb {
    justify-self: start;
    max-width: 100%;
    border: 0;
    padding: 3px 9px;
    border-radius: 8px;
    background: #1b1d25;
    box-shadow: inset 0 0 0 1px var(--line-2);
    color: var(--ink);
    font: inherit;
    font-size: 12.5px;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .input.xs {
    width: 64px;
    height: 26px;
    font-size: 12px;
    padding: 0 6px;
  }
  .xyz {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .xyz span {
    width: 52px;
  }
  .unit {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .kinds {
    display: grid;
    gap: 4px;
  }
  .kind {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 8px 10px;
    border: 0;
    border-radius: 10px;
    background: var(--fill-2);
    color: var(--ink-3);
    text-align: left;
    cursor: pointer;
  }
  .kind:hover {
    box-shadow: inset 0 0 0 1px #ffc44d;
  }
  .kind span {
    display: grid;
    gap: 2px;
  }
  .kind b {
    color: var(--ink);
    font-size: 13px;
  }
  .kind small {
    font-size: 11.5px;
    color: var(--ink-2);
  }
  .kind .ex {
    color: var(--ink-4);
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
