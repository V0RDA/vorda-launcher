<script lang="ts">
  // «Создать» — VORDA Genesis (docs/genesis/SPEC.md, решение владельца 27.11: «интерфейс особенно важен»).
  // Идея словами → 1–3 вопроса карточками → «Вот что будет создано» (иконки, модели существ, диалоги NPC,
  // катсцены, звуки — всё рисуется и синтезируется кодом, тем же, что в моде) → создание → «Играть / Пригласить /
  // Опубликовать». Вкладки: «Мои проекты», «Сделано игроками» (каталог с модерацией). Хоррор перекрашивает раздел.
  import { onMount, untrack } from 'svelte';
  import { plural } from '$lib/logic/text';
  import Icon from '$lib/icons/Icon.svelte';
  import Tabs from '$lib/components/Tabs.svelte';
  import Logo from '$lib/components/Logo.svelte';
  import Forge from '$lib/genesis/Forge.svelte';
  import Item3D from '$lib/genesis/Item3D.svelte';
  import Pixel from '$lib/genesis/Pixel.svelte';
  import Creature3D from '$lib/genesis/Creature3D.svelte';
  import ObjCard from '$lib/genesis/ObjCard.svelte';
  import Dialog from '$lib/genesis/Dialog.svelte';
  import Cutscene from '$lib/genesis/Cutscene.svelte';
  import SoundChip from '$lib/genesis/SoundChip.svelte';
  import Publish from '$lib/genesis/Publish.svelte';
  import { flow, GEN_STEPS } from '$lib/genesis/flow.svelte';
  import { objects, heroOf, summary, GROUP_RU, GENRE_RU, type Group, type Obj } from '$lib/genesis/describe';
  import { buildCreature } from '$lib/genesis/model.mjs';
  import { ambient, playSound, stopSounds } from '$lib/genesis/sfx';
  import { call, isTauri } from '$lib/bridge';
  import { app } from '$lib/state/app.svelte';
  import { router } from '$lib/state/router.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { perf } from '$lib/state/perf.svelte';
  import { sfx } from '$lib/sound/audio';
  import type { CreateTab } from '$lib/logic/routes';
  import type { CatalogCard, Genre, ProjectCard, Tex, CreatureModel } from '$lib/genesis/types';
  import { GENESIS_OFFLINE } from '$lib/genesis/types';
  import PayConfirm from '$lib/pay/PayConfirm.svelte';

  let tab = $state<CreateTab>(router.route.name === 'create' ? (router.route.tab ?? 'make') : 'make');
  let text = $state('');
  let other = $state('');
  let editText = $state('');
  let anim = $state('idle');
  let openObj = $state<Obj | null>(null);
  let sceneIdx = $state(0);
  let publishOpen = $state(false);
  let mine = $state<ProjectCard[] | null>(null);
  let catalog = $state<CatalogCard[] | null>(null);
  let catSort = $state<'top' | 'new'>('top');
  let catGenre = $state<Genre | null>(null);
  let catQ = $state('');
  let busy = $state<string | null>(null);
  let input: HTMLTextAreaElement | undefined = $state();

  onMount(() => {
    void flow.loadQuota();
    return () => stopSounds();
  });

  const GENRES: { id: Genre; label: string; icon: Tex; seed: string }[] = [
    { id: 'adventure', label: 'Приключение', icon: { shape: 'sword', color: '#c47843' }, seed: 'Новый металл с рудой, инструментами и бронёй' },
    { id: 'horror', label: 'Хоррор', icon: { shape: 'eye', color: '#e8e2d8' }, seed: 'Хоррор: в пещерах кто-то ходит за мной и шепчет' },
    { id: 'magic', label: 'Магия', icon: { shape: 'potion', color: '#c8d8e8', liquid: '#6be0c4' }, seed: 'Деревня алхимиков с NPC, диалогами и зельями' },
    { id: 'fantasy', label: 'Боссы', icon: { shape: 'skull', color: '#d0603a' }, seed: 'Босс-дракон на вершине горы с тремя фазами' },
    { id: 'survival', label: 'Питомцы', icon: { shape: 'egg', color: '#f2703c' }, seed: 'Ручной лис-компаньон, который светится в темноте' },
  ];
  const EXAMPLES: { text: string; tex: Tex; kind: string; tier: number; tag: string }[] = [
    { text: 'Меч, который бьёт молнией', tex: { shape: 'sword', color: '#5a6aa0', glow: true }, kind: 'sword', tier: 5, tag: 'Оружие' },
    { text: 'Хоррор: в пещерах кто-то ходит за мной и шепчет', tex: { shape: 'eye', color: '#e8e2d8', glow: true }, kind: 'eye', tier: 4, tag: 'Хоррор' },
    { text: 'Босс-дракон на вершине горы с тремя фазами', tex: { shape: 'egg', color: '#d0603a' }, kind: 'egg', tier: 5, tag: 'Босс' },
    { text: 'Новый ледяной металл: руда, инструменты и броня', tex: { shape: 'ingot', color: '#7fc8e8' }, kind: 'ingot', tier: 3, tag: 'Снаряжение' },
    { text: 'Деревня алхимиков с NPC, диалогами и зельями', tex: { shape: 'potion', color: '#c8d8e8', liquid: '#6be0c4', glow: true }, kind: 'potion', tier: 3, tag: 'NPC и зелья' },
    { text: 'Ручной лис-компаньон, который светится в темноте', tex: { shape: 'meat', color: '#c87850' }, kind: 'food', tier: 2, tag: 'Питомец' },
  ];

  const horror = $derived(tab === 'make' && (flow.horror || (flow.stage === 'idea' && flow.genre === 'horror')));
  const p = $derived(flow.project);
  const objs = $derived(p ? objects(p) : []);
  const groups = $derived.by(() => {
    const m = new Map<Group, Obj[]>();
    for (const o of objs) if (o.group !== 'npcs') m.set(o.group, [...(m.get(o.group) ?? []), o]);
    return [...m.entries()];
  });
  const hero = $derived(p ? heroOf(p) : null);
  // Правка проекта (diff.ts): подсветить изменённые карточки и сразу показать изменённого персонажа в 3D.
  const changedKeys = $derived(new Set(flow.changes.filter((c) => c.kind !== 'removed').map((c) => c.key)));
  function focusChange(key: string) {
    const o = objs.find((x) => x.key === key);
    if (!o) return;
    openObj = o;
    if (o.creature) anim = 'spawn';
    queueMicrotask(() => document.querySelector('.oc.active')?.scrollIntoView({ behavior: 'smooth', block: 'center' }));
  }
  let lastChanges: unknown = null;
  $effect(() => {
    const list = flow.changes;
    if (list === lastChanges || !list.length) return;
    lastChanges = list;
    const living = list.find((c) => c.kind !== 'removed' && (c.key.startsWith('c:') || c.key.startsWith('n:')));
    if (living) { const o = objs.find((x) => x.key === living.key); if (o) { openObj = o; if (o.creature) anim = 'spawn'; } }
  });
  const heroAnims = $derived(hero?.creature?.animations ? Object.keys(hero.creature.animations).filter((a) => a !== 'death' || true) : []);
  const cast = $derived(p ? [...(p.creatures ?? []), ...(p.npcs ?? [])] : []);
  const ANIM_RU: Record<string, string> = { idle: 'Стоит', walk: 'Идёт', attack: 'Атака', hurt: 'Урон', death: 'Смерть', spawn: 'Появление', roar: 'Рёв', slam: 'Удар', talk: 'Говорит', cast: 'Колдует' };

  // Хоррор: тихий гул глубины, пока открыт проект-хоррор (звуки интерфейса выключены — молчит)
  $effect(() => {
    const on = horror && (flow.stage === 'preview' || flow.stage === 'done') && !!p?.sounds?.some((s) => s.preset === 'drone');
    untrack(() => ambient(on ? 'drone' : null, 0.1));
  });
  $effect(() => {
    void p;
    untrack(() => {
      anim = 'idle';
      openObj = null;
      sceneIdx = 0;
    });
  });

  function setTab(t: CreateTab) {
    tab = t;
    router.replace({ name: 'create', tab: t });
    if (t === 'mine') void loadMine();
    if (t === 'catalog') void loadCatalog();
  }
  async function loadMine() {
    try { mine = await call('genesis_projects'); } catch (e) { mine = []; if (e instanceof Error && e.message === GENESIS_OFFLINE) flow.offline = true; else toasts.error('Проекты не загрузились', String(e instanceof Error ? e.message : e)); }
  }
  async function loadCatalog() {
    try { catalog = await call('genesis_catalog', { sort: catSort, genre: catGenre, q: catQ.trim() || undefined }); } catch (e) { catalog = []; if (e instanceof Error && e.message === GENESIS_OFFLINE) flow.offline = true; else toasts.error('Каталог не загрузился', String(e instanceof Error ? e.message : e)); }
  }
  $effect(() => { if (tab === 'mine' && mine === null) untrack(() => void loadMine()); });
  $effect(() => { if (tab === 'catalog' && catalog === null) untrack(() => void loadCatalog()); });

  function submit(e?: Event) {
    e?.preventDefault();
    if (!text.trim()) { input?.focus(); return; }
    sfx('select');
    void flow.start(text);
  }
  function pickGenre(g: (typeof GENRES)[number]) {
    flow.genre = flow.genre === g.id ? null : g.id;
    if (!text.trim() || GENRES.some((x) => x.seed === text)) text = flow.genre ? g.seed : '';
    if (g.id === 'horror' && flow.genre === 'horror') playSound('heartbeat', undefined, { volume: 0.7 });
    else sfx('move');
  }
  function example(x: (typeof EXAMPLES)[number]) {
    text = x.text;
    sfx('select');
    void flow.start(x.text);
  }
  function choose(id: string, label: string) {
    playSound('ui_pop', undefined, { volume: 0.6 });
    void flow.answer(id, label);
  }
  function sendOther(e: Event) {
    e.preventDefault();
    if (!other.trim() || !flow.question) return;
    void flow.answer('other', other.trim(), other.trim());
    other = '';
  }
  function sendEdit(e: Event) {
    e.preventDefault();
    const t = editText;
    editText = '';
    void flow.edit(t);
  }
  function again() {
    flow.reset();
    text = '';
    stopSounds();
  }
  async function play() {
    if (!flow.savedId) return;
    busy = 'play';
    try {
      const r = await call('genesis_install', { id: flow.savedId });
      if (isTauri) {
        toasts.ok('Сборка готова', `«${r.name}» — запускаю игру.`);
        await app.launch(r.instance);
      } else toasts.ok('Сборка готова', `«${r.name}» в Библиотеке. В браузерном превью игра не запускается.`);
    } catch (e) {
      toasts.error('Не запустилось', e instanceof Error ? e.message : String(e));
    } finally {
      busy = null;
    }
  }
  async function invite() {
    if (!flow.savedId) return;
    busy = 'invite';
    try {
      const r = await call('genesis_invite', { id: flow.savedId });
      await navigator.clipboard?.writeText(r.url).catch(() => {});
      toasts.ok('Ссылка скопирована', `Друг откроет ${r.url} — лаунчер сам поставит проект и позовёт в мир.`);
    } catch (e) {
      toasts.error('Не получилось', e instanceof Error ? e.message : String(e));
    } finally {
      busy = null;
    }
  }
  async function install(c: CatalogCard) {
    busy = 'i:' + c.id;
    try {
      const r = await call('genesis_install', { id: c.id });
      toasts.ok('Установлено', `«${r.name}» в Библиотеке. Можно играть.`);
    } catch (e) {
      toasts.error('Не установилось', e instanceof Error ? e.message : String(e));
    } finally {
      busy = null;
    }
  }
  async function like(c: CatalogCard) {
    const on = !c.liked;
    c.liked = on;
    c.likes += on ? 1 : -1;
    catalog = [...(catalog ?? [])];
    try { await call('genesis_like', { id: c.id, on }); } catch { /* вернём при следующей загрузке */ }
  }
  async function report(c: CatalogCard) {
    try {
      await call('genesis_report', { id: c.id, reason: 'other' });
      toasts.ok('Жалоба отправлена', 'Команда VORDA проверит проект.');
    } catch (e) {
      toasts.error('Не отправилось', e instanceof Error ? e.message : String(e));
    }
  }
  async function openCard(c: ProjectCard) {
    setTab('make');
    await flow.open(c.id);
  }
  const heroModel = (m: CreatureModel) => buildCreature({ template: m.template, colors: m.colors, features: m.features });
  const STATUS_RU: Record<ProjectCard['status'], string> = { draft: 'Черновик', private: 'Только у тебя', review: 'На проверке', published: 'В каталоге', rejected: 'Отклонён', removed: 'Снят' };
  const quotaText = $derived(
    flow.quota
      ? flow.quota.left > 0
        ? `${flow.quota.left} из ${flow.quota.free} бесплатн${flow.quota.free === 1 ? 'ого' : 'ых'} на неделе`
        : `Дальше — ${flow.quota.price} ${plural(flow.quota.price, ['ворд', 'ворда', 'вордов'])} за проект`
      : '',
  );
  const buildItems = $derived(objs.filter((o) => o.tex && !o.creature).slice(0, 8).map((o) => ({ tex: o.tex ?? {}, kind: o.kind ?? 'orb', tier: o.tier ?? 3 })));
  const genIndex = $derived.by(() => {
    const st = flow.job?.stage === 'gear' || flow.job?.stage === 'life' ? 'build' : flow.job?.stage === 'repair' ? 'check' : flow.job?.stage;
    return GEN_STEPS.findIndex((x) => x.id === st);
  });
  // Платный проект — через общее окно подтверждения (lib/pay): цена и сколько бонусных вордов списать
  let payAsk = $state(false);
  const buildPct = $derived(flow.build.length ? Math.round((flow.build.reduce((n, s) => n + s.done / s.total, 0) / flow.build.length) * 100) : 0);
</script>

<div class="cp scroll" class:horror class:calm={!perf.motion}>
  {#if horror}<div class="vignette" aria-hidden="true"></div>{/if}

  <header class="hd">
    <h1 class="disp ttl" data-text="Создать">Создать</h1>
    <Tabs label="Разделы Genesis" bind:value={tab} onchange={setTab} tabs={[{ id: 'make', label: 'Новый проект', icon: 'wand' }, { id: 'mine', label: 'Мои проекты', icon: 'folder' }, { id: 'catalog', label: 'Сделано игроками', icon: 'globe' }]} />
    <div class="grow"></div>
    {#if quotaText}
      <span class="quota" title="Бесплатно: {flow.quota?.base ?? 7} {plural(flow.quota?.base ?? 7, ['проект', 'проекта', 'проектов'])} в неделю, с VORDA+ — {flow.quota?.plusFree ?? 14}. Правки, игра и установка чужих проектов — бесплатно."><Icon name="sparkles" size={14} />{quotaText}{#if flow.quota && !flow.quota.plus}<em>VORDA+ — {flow.quota.plusFree ?? 14}</em>{/if}</span>
    {/if}
  </header>

  {#if tab === 'make'}
    {#if flow.stage === 'idea'}
      <section class="hero">
        <Forge {horror} height={380} />
        <div class="ask">
          <h2 class="disp">Что хочешь создать?</h2>
          <p class="lead">Опиши словами — VORDA AI соберёт мод из проверенных деталей: оружие и броню, руды и зелья, существ и боссов, жителей с диалогами, катсцены и звуки.</p>
          <form class="field" onsubmit={submit}>
            <textarea bind:this={input} bind:value={text} rows="2" maxlength="600" placeholder={horror ? 'Что будет преследовать игрока в темноте?' : 'Например: дракон-босс, который охраняет руду в облаках…'} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey) submit(e); }}></textarea>
            <button class="go" type="submit" disabled={!text.trim() || flow.thinking}><Icon name="wand" size={18} /><span>Создать</span></button>
          </form>
          <div class="genres" role="group" aria-label="Жанр">
            {#each GENRES as g (g.id)}
              <button class="gchip" class:on={flow.genre === g.id} class:h={g.id === 'horror'} onclick={() => pickGenre(g)}><Pixel tex={g.icon} size={22} glow={false} />{g.label}</button>
            {/each}
          </div>
        </div>
      </section>
      <h3 class="lbl sec">Идеи для старта</h3>
      <div class="examples">
        {#each EXAMPLES as x, i (x.text)}
          <button class="ex" style:--d="{i * 60}ms" onclick={() => example(x)}>
            <span class="exa"><Item3D tex={x.tex} kind={x.kind} tier={x.tier} size={84} speed={0.5} /></span>
            <span class="ext"><em>{x.tag}</em><b>{x.text}</b></span>
            <Icon name="next" size={16} />
          </button>
        {/each}
      </div>
      {#if flow.offline}<p class="soonnote"><Icon name="clock" size={14} />{GENESIS_OFFLINE}</p>{/if}
      <p class="safe"><Icon name="shield" size={14} />Проект — это данные, а не код: в игре его собирает подписанный VORDA Genesis Runtime. Безопасно для тебя, друзей и серверов.</p>

    {:else if flow.stage === 'ask'}
      <section class="talk">
        <div class="lines">
          {#each flow.lines as l, i (i)}
            <div class="line {l.who}" style:--d="{Math.min(i, 3) * 60}ms">
              {#if l.who === 'ai'}<span class="av"><Logo size={20} /></span>{/if}
              <p>{l.text}</p>
            </div>
          {/each}
        </div>
        {#if flow.thinking && flow.job && flow.job.stage !== 'think'}
          <!-- фоновая работа архитектора на сайте: этап и процент — честные, из задачи -->
          <div class="genp" role="status" aria-live="polite">
            <div class="genring" style:--p={flow.job.progress}><b class="mono">{flow.job.progress}%</b></div>
            <div class="gent">
              <b>{flow.job.text}</b>
              <span class="genbar"><i style:width="{flow.job.progress}%"></i></span>
              <span class="gensteps">{#each GEN_STEPS as s, k (s.id)}<em class:done={genIndex > k} class:cur={genIndex === k}>{s.label}</em>{/each}</span>
              <span class="genhint">Большой проект собирается около минуты. Работа идёт на сайте и не потеряется.</span>
            </div>
          </div>
        {:else if flow.thinking}
          <div class="think" role="status"><span class="spark"></span><span class="spark"></span><span class="spark"></span>{flow.job?.text ?? (flow.answers.length ? 'VORDA AI собирает…' : 'VORDA AI думает…')}</div>
        {:else if flow.question}
          {#key flow.question.id}
            <div class="q">
              <div class="qh"><span class="mono">Вопрос {flow.step} из {flow.steps}</span><span class="dots">{#each Array(flow.steps) as _, k (k)}<i class:on={k < flow.step}></i>{/each}</span></div>
              <h3 class="disp">{flow.question.text}</h3>
              <div class="choices">
                {#each flow.question.choices as c, i (c.id)}
                  <button class="choice" style:--d="{i * 80}ms" style:--c={c.color ?? 'var(--ac)'} onclick={() => choose(c.id, c.label)}>
                    <span class="cic"><Pixel tex={{ shape: c.icon ?? 'orb', color: c.color ?? '#f2a36c', liquid: c.color }} size={48} /></span>
                    <b>{c.label}</b>
                    {#if c.hint}<span>{c.hint}</span>{/if}
                  </button>
                {/each}
              </div>
              {#if flow.question.other !== false}
                <form class="other" onsubmit={sendOther}><input class="input" bind:value={other} maxlength="200" placeholder="Своё — напиши словами" /><button class="btn" disabled={!other.trim()}>Ответить</button></form>
              {/if}
            </div>
          {/key}
        {:else if flow.refused}
          <div class="refuse" class:soon={flow.refused.reason === 'offline'}>
            <Icon name={flow.refused.reason === 'limit' || flow.refused.reason === 'offline' ? 'clock' : 'info'} size={22} />
            <p>{flow.refused.text}</p>
            {#if flow.refused.reason === 'offline'}<span class="hint">Идею можно придумать уже сейчас — она дождётся обновления.</span>{:else}
            <div class="row">
              {#if ['ai_slow', 'ai_down', 'ai_form', 'net', 'pending'].includes(flow.refused.reason ?? '')}<button class="btn ac" onclick={() => flow.retry()}><Icon name="refresh" size={16} />Попробовать снова</button>{/if}
              <button class="btn" onclick={again}><Icon name="back" size={16} />Другая идея</button>
              {#if flow.refused.reason === 'limit' && flow.quota}<button class="btn ac" onclick={() => (payAsk = true)}><Icon name="vord" size={16} />Создать за {flow.quota.price} {plural(flow.quota.price, ['ворд', 'ворда', 'вордов'])}</button>{/if}
            </div>{/if}
          </div>
        {/if}
        <button class="ghost back" onclick={again}><Icon name="back" size={14} />Начать заново</button>
      </section>

    {:else if (flow.stage === 'preview' || flow.stage === 'done') && p}
      <section class="pv">
        <div class="pvh" class:done={flow.stage === 'done'}>
          <div class="show">
            <div class="halo"></div>
            {#if hero?.creature?.geometry && hero.creature.animations}
              <Creature3D geometry={hero.creature.geometry} animations={hero.creature.animations} {anim} size={340} onend={() => (anim = 'idle')} />
              <div class="anims">
                {#each heroAnims as a (a)}<button class="ach" class:on={anim === a} onclick={() => { anim = a; if (a === 'roar') playSound(hero?.creature && 'sounds' in hero.creature ? hero.creature.sounds?.death ?? 'roar' : 'roar'); }}>{ANIM_RU[a] ?? a}</button>{/each}
              </div>
            {:else if hero}
              <Item3D tex={hero.tex} kind={hero.kind} tier={hero.tier ?? 3} size={300} spin />
            {/if}
          </div>
          <div class="meta">
            {#if flow.stage === 'done'}
              <span class="okc"><Icon name="check" size={14} />Создано · ревизия {p.revision}</span>
            {:else}
              <span class="kick">Вот что будет создано</span>
            {/if}
            <h2 class="disp pname" data-text={p.name}>{p.name}</h2>
            <div class="tags">
              {#if p.genre}<span class="tag g">{GENRE_RU[p.genre]}</span>{/if}
              {#each summary(p) as s (s)}<span class="tag">{s}</span>{/each}
            </div>
            {#if p.description}<p class="desc">{p.description}</p>{/if}
            {#if flow.changes.length}
              <div class="chgs" aria-live="polite">
                <b class="chgsH"><Icon name="sparkles" size={14} />Что поменялось · ревизия {p.revision}</b>
                {#each flow.changes.slice(0, 6) as c (c.key)}
                  <button type="button" class="chg {c.kind}" onclick={() => focusChange(c.key)}>
                    <span class="chgN">{c.kind === 'added' ? '+' : c.kind === 'removed' ? '−' : '✎'} {c.name}<em>{c.section}</em></span>
                    <span class="chgL">{c.lines.join(' · ')}</span>
                  </button>
                {/each}
                {#if flow.changes.length > 6}<span class="chgMore">и ещё {flow.changes.length - 6}</span>{/if}
              </div>
            {/if}
            {#if flow.warnings.length}
              <div class="warns">{#each flow.warnings as w (w.code + w.text)}<span class="warn" class:info={w.level === 'info'}><Icon name={w.level === 'info' ? 'info' : 'alert'} size={13} />{w.text}{#if w.fix}<button onclick={() => flow.edit(w.fix ?? '')}>Исправить</button>{/if}</span>{/each}</div>
            {/if}
            {#if flow.stage === 'done'}
              <div class="acts">
                <button class="act play" onclick={play} disabled={busy === 'play'}><Icon name="play" size={22} /><span><b>Играть</b><em>Сборка Genesis, мир «Мастерская»</em></span></button>
                <button class="act" onclick={invite} disabled={busy === 'invite'}><Icon name="friends" size={20} /><span><b>Пригласить друга</b><em>Через VORDA Link — проект поставится сам</em></span></button>
                <button class="act" onclick={() => (publishOpen = true)}><Icon name="globe" size={20} /><span><b>Опубликовать</b><em>В «Сделано игроками» после проверки</em></span></button>
              </div>
            {:else}
              <div class="cta">
                <button class="go big" onclick={() => flow.create()} disabled={flow.thinking}><Icon name="wand" size={20} /><span>{flow.savedId ? 'Сохранить и играть' : 'Создать'}</span></button>
                <button class="btn" onclick={again}><Icon name="back" size={16} />Другая идея</button>
              </div>
            {/if}
          </div>
        </div>

        {#if p.cutscenes?.length}
          <h3 class="lbl sec">Катсцены</h3>
          {#if p.cutscenes.length > 1}<div class="pills">{#each p.cutscenes as c, k (c.id)}<button class="ach" class:on={sceneIdx === k} onclick={() => (sceneIdx = k)}>{c.name.ru}</button>{/each}</div>{/if}
          {#key sceneIdx}<Cutscene scene={p.cutscenes[sceneIdx]} {cast} {horror} />{/key}
        {/if}

        {#if p.npcs?.length}
          <h3 class="lbl sec">Разговор</h3>
          {#each p.npcs as n (n.id)}<Dialog npc={n} />{/each}
        {/if}

        {#each groups as [g, list] (g)}
          <h3 class="lbl sec">{GROUP_RU[g]} <em>{list.length}</em></h3>
          <div class="grid" class:wide={g === 'creatures'}>
            {#each list as o, i (o.key)}
              <ObjCard {o} {i} changed={changedKeys.has(o.key)} active={openObj?.key === o.key} onopen={(x) => { openObj = openObj?.key === x.key ? null : x; if (x.creature?.sounds?.ambient) playSound(x.creature.sounds.ambient, undefined, { volume: 0.6 }); }} />
            {/each}
          </div>
          {#if openObj && openObj.group === g && openObj.creature?.geometry && openObj.creature.animations}
            <div class="inspect">
              <Creature3D geometry={openObj.creature.geometry} animations={openObj.creature.animations} {anim} size={260} />
              <div>
                <b class="disp">{openObj.name}</b>
                <p>{openObj.creature.lore ?? ''}</p>
                {#if openObj.creature.boss}
                  <div class="phases">{#each openObj.creature.boss.phases as ph, k (k)}<div class="ph"><span class="mono">{Math.round(ph.at * 100)} %</span><b>{ph.name}</b><em>{ph.attacks.join(' · ')}</em></div>{/each}</div>
                {/if}
                {#if openObj.creature.spawn}<p class="muted">Появляется: {openObj.creature.spawn.time === 'night' ? 'ночью' : 'всегда'}{openObj.creature.spawn.light !== undefined ? `, свет ≤ ${openObj.creature.spawn.light}` : ''} · {openObj.creature.spawn.biomes.join(', ').replace(/minecraft:|#/g, '')}</p>{/if}
              </div>
            </div>
          {/if}
        {/each}

        {#if p.sounds?.length}
          <h3 class="lbl sec">Звуки <em>синтез, без чужих файлов</em></h3>
          <div class="sounds">{#each p.sounds as s (s.id)}<SoundChip {s} />{/each}</div>
        {/if}

        {#if p.atmosphere}
          <h3 class="lbl sec">Атмосфера</h3>
          <div class="atmo panel">
            <span class="fogsw" style:background={p.atmosphere.fog?.color ?? '#000'}></span>
            <div>
              <b>{horror ? 'Темно, тихо и страшно' : 'Атмосфера мира'}</b>
              <p>Туман {Math.round((p.atmosphere.fog?.density ?? 0) * 100)} % · темнота {Math.round((p.atmosphere.darkness ?? 0) * 100)} %{p.atmosphere.heartbeat ? ' · сердце стучит, когда враг рядом' : ''}</p>
              {#if p.atmosphere.scares?.length}<div class="tags">{#each p.atmosphere.scares as s (s.type)}<span class="tag">{({ whisper: 'шёпот', footsteps: 'шаги за спиной', shadow: 'тень на краю зрения', flicker: 'мигает свет', jumpscare: 'скример' })[s.type]} · {(s.chance * 100).toFixed(1).replace('.', ',')} %</span>{/each}</div>{/if}
            </div>
          </div>
        {/if}

        {#if flow.history.length}
          <h3 class="lbl sec">История правок</h3>
          <div class="hist">{#each flow.history as h (h.rev)}<span><em class="mono">r{h.rev}</em>{h.text}</span>{/each}</div>
        {/if}

        <form class="editbar" onsubmit={sendEdit}>
          <Icon name="ai" size={18} />
          <input class="input" bind:value={editText} maxlength="300" placeholder={horror ? 'Например: сделай страшнее, глаза красные, пусть шепчет чаще' : 'Поправь словами: сильнее, другой цвет, добавь босса…'} disabled={flow.thinking} />
          <button class="btn ac" disabled={!editText.trim() || flow.thinking}>{flow.thinking ? (flow.job ? flow.job.text.replace(/…$/, '') + ' · ' + flow.job.progress + '%' : 'Правлю…') : 'Изменить'}</button>
          {#if flow.stage === 'done'}<button class="btn" type="button" onclick={again}><Icon name="plus" size={16} />Новый проект</button>{/if}
        </form>
      </section>

    {:else if flow.stage === 'build' && p}
      <section class="build">
        <div class="bforge"><Forge {horror} height={420} items={buildItems.length >= 3 ? buildItems : undefined} /></div>
        <div class="ring" style:--p={buildPct}>
          <div class="rin"><b class="disp mono">{buildPct}%</b><span>{p.name}</span></div>
        </div>
        <div class="steps">
          {#each flow.build as s (s.id)}
            <div class="bs" class:ok={s.done >= s.total} class:cur={s.done > 0 && s.done < s.total}>
              <span class="bi">{#if s.done >= s.total}<Icon name="check" size={14} />{:else}<span class="spin"></span>{/if}</span>
              <span>{s.label}</span>
              <em class="mono">{s.done}/{s.total}</em>
            </div>
          {/each}
        </div>
        <div class="flying">
          {#each objs.filter((o) => !o.creature && !o.npc).slice(0, Math.round((buildPct / 100) * objs.length)) as o, i (o.key)}
            <span class="fl" style:--d="{(i % 6) * 40}ms">{#if o.block}<Pixel block={o.block} size={36} />{:else}<Pixel tex={o.tex} kind={o.kind} tier={o.tier ?? 2} size={36} />{/if}</span>
          {/each}
        </div>
      </section>
    {/if}

  {:else if tab === 'mine'}
    <section class="list">
      {#if mine === null}
        <div class="think"><span class="spark"></span><span class="spark"></span><span class="spark"></span>Загружаю проекты…</div>
      {:else if !mine.length}
        <div class="empty">
          <Item3D tex={{ shape: 'staff', color: '#7a5bd0', glow: true }} kind="staff" tier={5} size={140} />
          <b class="disp">{flow.offline ? 'Скоро здесь будут твои моды' : 'Проектов пока нет'}</b>
          <p>Опиши идею — первый проект появится здесь, с историей правок.</p>
          <button class="go" onclick={() => setTab('make')}><Icon name="wand" size={18} /><span>Создать первый</span></button>
        </div>
      {:else}
        <div class="cards">
          {#each mine as c, i (c.id)}
            <button class="pc" style:--d="{i * 50}ms" onclick={() => openCard(c)}>
              <span class="pca">
                {#if c.hero?.kind === 'creature' && c.hero.model}{@const b = heroModel(c.hero.model)}<Creature3D geometry={b.geometry} animations={b.animations} size={150} spin={false} shadow={false} yaw={-30} />
                {:else}<Item3D tex={c.hero?.tex ?? { shape: 'orb' }} kind="orb" tier={3} size={120} still />{/if}
              </span>
              <span class="pct"><b>{c.name}</b><em class="st {c.status}">{STATUS_RU[c.status]}</em><span class="cnt">r{c.revision} · {Object.entries(c.counts).filter(([, v]) => v).map(([k, v]) => `${v} ${({ items: 'предм.', blocks: 'блок.', potions: 'зелий', creatures: 'сущ.', bosses: 'босс', npcs: 'NPC', cutscenes: 'сцен', sounds: 'зв.' } as Record<string, string>)[k]}`).join(' · ')}</span></span>
            </button>
          {/each}
        </div>
      {/if}
    </section>

  {:else}
    <section class="list">
      <div class="cathead">
        <form class="catq" onsubmit={(e) => { e.preventDefault(); void loadCatalog(); }}><Icon name="search" size={16} /><input class="input" bind:value={catQ} placeholder="Поиск: хоррор, дракон, зелья…" /></form>
        <div class="pills">
          {#each [{ id: null, label: 'Все' }, ...GENRES.map((g) => ({ id: g.id, label: g.label }))] as g (g.id ?? 'all')}
            <button class="ach" class:on={catGenre === g.id} onclick={() => { catGenre = g.id as Genre | null; void loadCatalog(); }}>{g.label}</button>
          {/each}
        </div>
        <div class="grow"></div>
        <div class="pills"><button class="ach" class:on={catSort === 'top'} onclick={() => { catSort = 'top'; void loadCatalog(); }}>Лучшее</button><button class="ach" class:on={catSort === 'new'} onclick={() => { catSort = 'new'; void loadCatalog(); }}>Новое</button></div>
      </div>
      {#if catalog === null}
        <div class="think"><span class="spark"></span><span class="spark"></span><span class="spark"></span>Загружаю каталог…</div>
      {:else if !catalog.length}
        <div class="empty">{#if flow.offline}<b class="disp">Каталог откроется скоро</b><p>{GENESIS_OFFLINE}</p>{:else}<b class="disp">Ничего не нашлось</b><p>Попробуй другое слово или жанр.</p>{/if}</div>
      {:else}
        <div class="cards cat">
          {#each catalog as c, i (c.id)}
            <article class="cc" class:hz={c.genre === 'horror'} style:--d="{i * 50}ms">
              <button class="cca" onclick={() => openCard(c)} aria-label="Открыть «{c.name}»">
                {#if c.hero?.kind === 'creature' && c.hero.model}{@const b = heroModel(c.hero.model)}<Creature3D geometry={b.geometry} animations={b.animations} size={190} spin={false} shadow={false} yaw={-28} />
                {:else}<Item3D tex={c.hero?.tex ?? { shape: 'orb' }} kind="orb" tier={4} size={150} still />{/if}
              </button>
              <div class="cct">
                <b>{c.name}</b>
                <span class="by">{c.author} · {c.installs.toLocaleString('ru-RU')} установок</span>
                <p>{c.description}</p>
                <div class="tags">{#each c.tags as t (t)}<span class="tag">{t}</span>{/each}</div>
                <div class="ccb">
                  <button class="btn ac" onclick={() => install(c)} disabled={busy === 'i:' + c.id}><Icon name="download" size={15} />{busy === 'i:' + c.id ? 'Ставлю…' : 'Установить'}</button>
                  <button class="ibtn lk" class:on={c.liked} onclick={() => like(c)} aria-label="Нравится"><Icon name="heart" size={16} /><span class="mono">{c.likes}</span></button>
                  <button class="ibtn" onclick={() => report(c)} aria-label="Пожаловаться" title="Пожаловаться"><Icon name="flag" size={15} /></button>
                </div>
              </div>
            </article>
          {/each}
        </div>
      {/if}
    </section>
  {/if}
</div>

{#if publishOpen && p && flow.savedId}
  <Publish project={p} id={flow.savedId} onclose={() => (publishOpen = false)} />
{/if}

{#if payAsk && flow.quota}
  <PayConfirm
    title="Новый проект Genesis"
    name="Мод по твоей идее"
    sub="Бесплатные проекты недели закончились · счёт обновится в понедельник"
    icon="vord"
    cost={flow.quota.price}
    payLabel="Создать за"
    onpay={(bonus) => ((payAsk = false), flow.pay(bonus))}
    onclose={() => (payAsk = false)}
  />
{/if}

<style>
  .cp {
    position: relative;
    height: 100%;
    padding: 8px 32px 64px 48px;
    display: grid;
    align-content: start;
    gap: 18px;
    --gen-a: #f2a36c;
    --gen-b: #6be0c4;
  }
  .cp.horror {
    --ac: #ff3b4a;
    --ac-soft: rgba(255, 59, 74, 0.14);
    --ac-line: rgba(255, 59, 74, 0.45);
    --gen-a: #ff3b4a;
    --gen-b: #8a1a2a;
  }
  .vignette {
    position: fixed;
    inset: 0;
    z-index: 0;
    pointer-events: none;
    background: radial-gradient(ellipse 75% 70% at 50% 45%, transparent 40%, rgba(40, 0, 6, 0.55) 80%, rgba(0, 0, 0, 0.85));
    animation: beat 1.1s ease-in-out infinite;
  }
  .horror:not(.calm) > :not(.vignette) {
    animation: flicker 9s steps(1) infinite;
  }
  .hd {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 18px;
    flex-wrap: wrap;
  }
  h1 {
    font-size: 26px;
    font-weight: 700;
  }
  .horror .ttl,
  .horror .pname {
    position: relative;
    color: #ffe6e6;
    text-shadow: 0 0 24px rgba(255, 30, 50, 0.55);
  }
  .horror:not(.calm) .ttl::after,
  .horror:not(.calm) .pname::after {
    content: attr(data-text);
    position: absolute;
    inset: 0;
    color: rgba(255, 0, 40, 0.7);
    clip-path: inset(40% 0 45% 0);
    animation: glitch 3.3s steps(1) infinite;
  }
  .grow { flex: 1; }
  .quota {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 12px;
    border-radius: 999px;
    font-size: 12.5px;
    color: var(--ink-2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .quota em {
    font-style: normal;
    padding-left: 8px;
    margin-left: 2px;
    border-left: 1px solid var(--line-2);
    color: #ffcf5a;
  }
  .sec {
    position: relative;
    z-index: 1;
    margin-top: 6px;
  }
  .sec em {
    font-style: normal;
    color: var(--ink-4);
    margin-left: 6px;
    text-transform: none;
    letter-spacing: 0;
  }

  /* ---------- идея ---------- */
  .hero {
    position: relative;
    z-index: 1;
    margin-top: -6px;
  }
  .ask {
    position: relative;
    margin: -132px auto 0;
    max-width: 760px;
    display: grid;
    gap: 12px;
    justify-items: center;
    text-align: center;
  }
  .ask h2 {
    font-size: clamp(26px, 3.2vw, 38px);
    font-weight: 800;
    letter-spacing: -0.01em;
    background: linear-gradient(100deg, #fff 20%, #ffd2ad 45%, var(--gen-b) 70%, #fff 90%);
    background-size: 200% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    animation: shine 8s linear infinite;
    filter: drop-shadow(0 4px 24px rgba(0, 0, 0, 0.6));
  }
  .horror .ask h2 {
    background-image: linear-gradient(100deg, #fff 20%, #ffb0b0 45%, #ff3b4a 70%, #fff 90%);
  }
  .lead {
    margin: 0;
    max-width: 620px;
    color: var(--ink-3);
    font-size: 14px;
    line-height: 1.5;
  }
  .field {
    position: relative;
    width: 100%;
    display: flex;
    align-items: stretch;
    gap: 8px;
    padding: 8px;
    border-radius: 18px;
    background: rgba(10, 11, 16, 0.72);
    border: 1px solid var(--line-2);
    box-shadow: 0 30px 80px -30px rgba(0, 0, 0, 0.9), inset 0 1px 0 rgba(255, 255, 255, 0.07);
    backdrop-filter: blur(14px);
    transition: border-color var(--t-el), box-shadow var(--t-el);
  }
  .field::before {
    content: '';
    position: absolute;
    inset: -1px;
    border-radius: 19px;
    padding: 1px;
    background: linear-gradient(100deg, var(--gen-a), transparent 30%, transparent 70%, var(--gen-b));
    -webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    -webkit-mask-composite: xor;
    mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    mask-composite: exclude;
    opacity: 0.6;
    pointer-events: none;
  }
  .field:focus-within {
    box-shadow: 0 30px 80px -30px rgba(0, 0, 0, 0.9), 0 0 0 4px var(--ac-soft);
  }
  textarea {
    flex: 1;
    resize: none;
    padding: 10px 12px;
    font: 500 16px/1.45 var(--f-text);
    color: var(--ink);
    background: transparent;
    border: 0;
    outline: 0;
    text-align: left;
  }
  textarea::placeholder { color: var(--ink-4); }
  .go {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    padding: 0 22px;
    border-radius: 12px;
    font: 700 15px var(--f-disp);
    color: #120b06;
    background: linear-gradient(135deg, #ffd2ad, var(--gen-a) 45%, #c47843);
    box-shadow: 0 10px 30px -10px color-mix(in srgb, var(--gen-a) 80%, transparent), inset 0 1px 0 rgba(255, 255, 255, 0.5);
    transition: transform var(--t-micro) var(--ease), filter var(--t-el), box-shadow var(--t-el);
    position: relative;
    overflow: hidden;
  }
  .horror .go { color: #fff; background: linear-gradient(135deg, #ff6a74, #c0202e 50%, #5a0a12); }
  .go::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(110deg, transparent 30%, rgba(255, 255, 255, 0.55) 50%, transparent 70%);
    transform: translateX(-120%);
    animation: sweep 3.6s ease-in-out infinite;
  }
  .go:hover:not(:disabled) { transform: translateY(-1px) scale(1.02); filter: brightness(1.08); }
  .go:disabled { filter: grayscale(0.7) brightness(0.7); }
  .go:disabled::after { display: none; }
  .go.big { padding: 14px 28px; font-size: 17px; border-radius: 14px; }
  .genres {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }
  .gchip {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px 6px 8px;
    border-radius: 999px;
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    transition: all var(--t-el) var(--ease);
  }
  .gchip:hover { color: #fff; transform: translateY(-2px); border-color: var(--line-2); }
  .gchip.on { color: #fff; background: var(--ac-soft); border-color: var(--ac-line); box-shadow: 0 0 20px -6px var(--ac); }
  .gchip.h.on { background: rgba(255, 30, 50, 0.18); border-color: rgba(255, 59, 74, 0.6); }
  .examples {
    position: relative;
    z-index: 1;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 10px;
  }
  .ex {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 14px 8px 8px;
    text-align: left;
    border-radius: var(--r3);
    background: linear-gradient(180deg, rgba(255, 255, 255, 0.055), rgba(255, 255, 255, 0.02));
    border: 1px solid var(--line);
    color: var(--ink-3);
    animation: up 0.6s var(--d) var(--ease-in) both;
    transition: transform var(--t-el) var(--ease), border-color var(--t-el), background var(--t-el);
  }
  .ex:hover { transform: translateY(-3px); border-color: var(--ac-line); background: linear-gradient(180deg, rgba(255, 255, 255, 0.08), rgba(255, 255, 255, 0.03)); color: var(--ink); }
  .exa { display: grid; place-items: center; width: 84px; height: 84px; flex: none; border-radius: var(--r2); background: radial-gradient(closest-side, rgba(255, 255, 255, 0.06), transparent); }
  .ext { flex: 1; display: grid; gap: 3px; }
  .ext em { font-style: normal; font-size: 11px; text-transform: uppercase; letter-spacing: 0.1em; color: var(--ac); }
  .ext b { font-size: 14px; color: var(--ink); line-height: 1.3; }
  .safe {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 4px 0 0;
    font-size: 12.5px;
    color: var(--ink-4);
  }

  /* ---------- вопросы ---------- */
  .talk {
    position: relative;
    z-index: 1;
    max-width: 920px;
    width: 100%;
    margin: 0 auto;
    display: grid;
    gap: 16px;
  }
  .lines { display: grid; gap: 10px; }
  .line {
    display: flex;
    gap: 10px;
    align-items: flex-end;
    animation: up 0.45s var(--d) var(--ease-in) both;
  }
  .line p {
    margin: 0;
    max-width: 640px;
    padding: 11px 15px;
    border-radius: 16px;
    font-size: 14.5px;
    line-height: 1.45;
  }
  .line.me { justify-content: flex-end; }
  .line.me p { background: var(--ac-soft); border: 1px solid var(--ac-line); border-bottom-right-radius: 4px; color: var(--ink); }
  .line.ai p { background: rgba(255, 255, 255, 0.06); border: 1px solid var(--line); border-bottom-left-radius: 4px; color: var(--ink-2); }
  .av { display: grid; place-items: center; width: 32px; height: 32px; border-radius: 10px; background: rgba(255, 255, 255, 0.06); flex: none; }
  .think {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 10px 16px;
    border-radius: 999px;
    font-size: 13px;
    color: var(--ink-3);
    background: rgba(255, 255, 255, 0.04);
    justify-self: start;
  }
  .spark { width: 7px; height: 7px; border-radius: 2px; background: var(--ac); animation: hop 0.9s ease-in-out infinite; }
  .spark:nth-child(2) { animation-delay: 0.15s; background: var(--gen-b); }
  .spark:nth-child(3) { animation-delay: 0.3s; background: #b79cff; margin-right: 6px; }
  .q {
    display: grid;
    gap: 14px;
    padding: 20px;
    border-radius: 20px;
    background: linear-gradient(180deg, rgba(14, 15, 21, 0.78), rgba(10, 11, 16, 0.6));
    border: 1px solid var(--line);
    backdrop-filter: blur(10px);
    animation: up 0.5s var(--ease-in) both;
  }
  .qh { display: flex; align-items: center; justify-content: space-between; font-size: 12px; color: var(--ink-4); }
  .dots { display: flex; gap: 5px; }
  .dots i { width: 22px; height: 4px; border-radius: 2px; background: var(--fill-2); transition: background var(--t-el); }
  .dots i.on { background: var(--ac); box-shadow: 0 0 10px var(--ac); }
  .q h3 { font-size: 21px; font-weight: 700; }
  .choices { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 10px; perspective: 900px; }
  .choice {
    display: grid;
    justify-items: start;
    gap: 6px;
    padding: 16px;
    text-align: left;
    border-radius: 16px;
    background: radial-gradient(120% 100% at 0% 0%, color-mix(in srgb, var(--c) 16%, transparent), transparent 60%), rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    animation: flipIn 0.6s var(--d) var(--ease-in) both;
    transition: transform var(--t-el) var(--ease), border-color var(--t-el), box-shadow var(--t-el);
  }
  .choice:hover {
    transform: translateY(-4px) rotateX(4deg);
    border-color: color-mix(in srgb, var(--c) 60%, transparent);
    box-shadow: 0 18px 40px -20px color-mix(in srgb, var(--c) 80%, transparent);
  }
  .choice:hover .cic { transform: scale(1.12) rotate(-6deg); }
  .cic { transition: transform var(--t-el) var(--ease); }
  .choice b { font-size: 15px; }
  .choice span { font-size: 12.5px; color: var(--ink-3); }
  .other { display: flex; gap: 8px; }
  .other .input { flex: 1; }
  .refuse {
    display: grid;
    justify-items: start;
    gap: 10px;
    padding: 18px;
    border-radius: 16px;
    background: var(--warn-soft);
    border: 1px solid rgba(255, 211, 107, 0.3);
    color: var(--warn);
  }
  .refuse p { margin: 0; color: var(--ink); }
  .genp { display: flex; gap: 18px; align-items: center; padding: 18px 20px; border-radius: 20px; background: linear-gradient(180deg, rgba(14, 15, 21, 0.8), rgba(10, 11, 16, 0.6)); border: 1px solid var(--line); animation: up 0.4s var(--ease-in) both; }
  .genring { --p: 0; flex: none; display: grid; place-items: center; width: 88px; height: 88px; border-radius: 50%; background: conic-gradient(var(--gen-a) calc(var(--p) * 1%), rgba(255, 255, 255, 0.07) 0); box-shadow: 0 0 40px -12px var(--gen-a); }
  .genring b { display: grid; place-items: center; width: 72px; height: 72px; border-radius: 50%; background: #0b0c11; font-size: 18px; }
  .gent { display: grid; gap: 8px; flex: 1; min-width: 0; }
  .gent > b { font-size: 16px; }
  .genbar { position: relative; height: 6px; border-radius: 3px; background: rgba(255, 255, 255, 0.07); overflow: hidden; }
  .genbar i { position: absolute; inset: 0 auto 0 0; border-radius: 3px; background: linear-gradient(90deg, var(--gen-a), var(--gen-b)); transition: width 0.8s var(--ease); }
  .genbar i::after { content: ''; position: absolute; inset: 0; background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.45), transparent); animation: sweep 1.8s linear infinite; }
  .gensteps { display: flex; flex-wrap: wrap; gap: 6px; }
  .gensteps em { font-style: normal; font-size: 11.5px; padding: 3px 9px; border-radius: 999px; color: var(--ink-4); background: rgba(255, 255, 255, 0.04); }
  .gensteps em.done { color: var(--ok); background: var(--ok-soft); }
  .gensteps em.cur { color: #fff; background: var(--ac-soft); box-shadow: inset 0 0 0 1px var(--ac-line); }
  .genhint { font-size: 12px; color: var(--ink-4); }
  .refuse.soon { background: rgba(156, 211, 255, 0.08); border-color: rgba(156, 211, 255, 0.28); color: #9cd3ff; }
  .refuse .hint { font-size: 12.5px; color: var(--ink-3); }
  .soonnote { position: relative; z-index: 1; display: flex; align-items: center; gap: 8px; justify-self: center; margin: 0; padding: 8px 14px; border-radius: 999px; font-size: 13px; color: #9cd3ff; background: rgba(156, 211, 255, 0.08); border: 1px solid rgba(156, 211, 255, 0.24); }
  .row { display: flex; gap: 8px; }
  .ghost { justify-self: start; display: inline-flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--ink-4); }
  .ghost:hover { color: var(--ink-2); }

  /* ---------- превью ---------- */
  .pv { position: relative; z-index: 1; display: grid; gap: 14px; }
  .pvh {
    display: grid;
    grid-template-columns: minmax(300px, 380px) 1fr;
    gap: 24px;
    align-items: center;
    padding: 18px;
    border-radius: 24px;
    background: radial-gradient(90% 120% at 0% 50%, color-mix(in srgb, var(--gen-a) 12%, transparent), transparent 55%), linear-gradient(180deg, rgba(14, 15, 21, 0.75), rgba(10, 11, 16, 0.55));
    border: 1px solid var(--line);
    animation: up 0.6s var(--ease-in) both;
  }
  .show { position: relative; display: grid; justify-items: center; gap: 8px; }
  .halo {
    position: absolute;
    left: 50%;
    top: 46%;
    width: 300px;
    height: 300px;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: radial-gradient(closest-side, color-mix(in srgb, var(--gen-a) 28%, transparent), transparent);
    filter: blur(10px);
    animation: pulse 4s ease-in-out infinite;
  }
  .anims, .pills { display: flex; flex-wrap: wrap; gap: 5px; justify-content: center; position: relative; }
  .ach {
    padding: 5px 11px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-3);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid transparent;
    transition: all var(--t-micro);
  }
  .ach:hover { color: #fff; }
  .ach.on { color: #fff; background: var(--ac-soft); border-color: var(--ac-line); }
  .meta { display: grid; gap: 10px; align-content: center; }
  .kick { font-size: 12px; text-transform: uppercase; letter-spacing: 0.16em; color: var(--ac); }
  .okc { display: inline-flex; align-items: center; gap: 6px; justify-self: start; padding: 5px 11px; border-radius: 999px; font-size: 12.5px; color: var(--ok); background: var(--ok-soft); animation: pop 0.6s var(--ease-in) both; }
  .pname { font-size: clamp(28px, 3.4vw, 42px); font-weight: 800; line-height: 1.05; }
  .tags { display: flex; flex-wrap: wrap; gap: 6px; }
  .tag { padding: 4px 10px; border-radius: 999px; font-size: 12px; color: var(--ink-2); background: rgba(255, 255, 255, 0.06); }
  .tag.g { color: var(--ac); background: var(--ac-soft); }
  .desc { margin: 0; max-width: 640px; font-size: 14.5px; line-height: 1.5; color: var(--ink-2); }
  .chgs { display: grid; gap: 6px; max-width: 680px; padding: 12px; border-radius: 14px; background: color-mix(in srgb, #ffc27a 7%, transparent); border: 1px solid color-mix(in srgb, #ffc27a 30%, transparent); animation: chgIn .5s ease both; }
  .chgsH { display: flex; align-items: center; gap: 6px; font-size: 12.5px; color: #ffc27a; letter-spacing: .02em; }
  .chg { display: grid; gap: 2px; text-align: left; padding: 8px 10px; border-radius: 10px; border: 1px solid transparent; background: rgba(255, 255, 255, .03); color: var(--ink); cursor: pointer; transition: background .2s, border-color .2s; }
  .chg:hover { background: rgba(255, 255, 255, .07); border-color: rgba(255, 255, 255, .12); }
  .chgN { display: flex; align-items: baseline; gap: 8px; font-weight: 700; font-size: 13.5px; }
  .chgN em { font-style: normal; font-weight: 500; font-size: 11.5px; color: var(--ink-3, #8691a7); }
  .chg.added .chgN { color: #7be08a; } .chg.removed .chgN { color: #ff9b9b; }
  .chgL { font-size: 12.5px; line-height: 1.45; color: var(--ink-2); }
  .chgMore { font-size: 12px; color: var(--ink-3, #8691a7); }
  @keyframes chgIn { from { opacity: 0; transform: translateY(6px); } }
  .warns { display: grid; gap: 6px; }
  .warn { display: inline-flex; align-items: center; gap: 8px; justify-self: start; padding: 6px 8px 6px 11px; border-radius: 10px; font-size: 12.5px; color: var(--warn); background: var(--warn-soft); }
  .warn.info { color: var(--ink-3); background: rgba(255, 255, 255, 0.05); }
  .warn button { padding: 3px 9px; border-radius: 7px; font-size: 12px; font-weight: 700; color: #120b06; background: var(--warn); }
  .cta { display: flex; gap: 10px; align-items: center; margin-top: 6px; }
  .acts { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 10px; margin-top: 6px; }
  .act {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px;
    text-align: left;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    animation: up 0.5s var(--ease-in) both;
    transition: transform var(--t-el) var(--ease), border-color var(--t-el), background var(--t-el);
  }
  .act:hover { transform: translateY(-3px); border-color: var(--ac-line); background: var(--ac-soft); }
  .act b { display: block; font-size: 15px; }
  .act em { font-style: normal; font-size: 12px; color: var(--ink-3); }
  .act.play { color: #120b06; background: linear-gradient(135deg, #ffd2ad, var(--gen-a) 50%, #c47843); border: 0; box-shadow: 0 16px 40px -16px var(--gen-a); }
  .act.play em { color: rgba(18, 11, 6, 0.7); }
  .horror .act.play { color: #fff; background: linear-gradient(135deg, #ff6a74, #c0202e 50%, #5a0a12); }
  .horror .act.play em { color: rgba(255, 255, 255, 0.75); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(270px, 1fr)); gap: 10px; }
  .grid.wide { grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); }
  .inspect {
    display: flex;
    gap: 20px;
    align-items: center;
    padding: 16px;
    border-radius: 18px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
    animation: up 0.4s var(--ease-in) both;
  }
  .inspect b { font-size: 20px; }
  .inspect p { color: var(--ink-3); font-size: 13.5px; }
  .phases { display: grid; gap: 6px; margin: 8px 0; }
  .ph { display: grid; grid-template-columns: 52px 140px 1fr; gap: 10px; align-items: center; padding: 8px 12px; border-radius: 10px; background: rgba(255, 255, 255, 0.04); }
  .ph span { color: var(--ac); }
  .ph em { font-style: normal; font-size: 12px; color: var(--ink-3); }
  .sounds { display: flex; flex-wrap: wrap; gap: 8px; }
  .atmo { display: flex; gap: 14px; align-items: center; padding: 14px; }
  .atmo p { margin: 4px 0 8px; font-size: 13px; color: var(--ink-3); }
  .fogsw { width: 56px; height: 56px; border-radius: 12px; flex: none; box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1), 0 0 30px rgba(255, 30, 50, 0.25); }
  .hist { display: grid; gap: 4px; }
  .hist span { font-size: 13px; color: var(--ink-3); }
  .hist em { font-style: normal; margin-right: 8px; color: var(--ac); }
  .editbar {
    position: sticky;
    bottom: 10px;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 16px;
    background: rgba(12, 13, 18, 0.92);
    border: 1px solid var(--line-2);
    box-shadow: 0 20px 50px -20px #000;
    backdrop-filter: blur(12px);
    color: var(--ac);
  }
  .editbar .input { flex: 1; }

  /* ---------- создание ---------- */
  .build { position: relative; z-index: 1; display: grid; justify-items: center; gap: 22px; padding: 20px 0; }
  .bforge { position: absolute; left: 0; right: 0; top: -60px; opacity: 0.85; }
  .ring, .steps, .flying { position: relative; z-index: 1; }
  .ring {
    --p: 0;
    width: 230px;
    height: 230px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: conic-gradient(var(--gen-a) calc(var(--p) * 1%), rgba(255, 255, 255, 0.06) 0);
    box-shadow: 0 0 80px -20px var(--gen-a);
    transition: background 0.3s;
    animation: pulse 2.4s ease-in-out infinite;
  }
  .rin { width: 200px; height: 200px; border-radius: 50%; display: grid; place-content: center; text-align: center; gap: 4px; background: radial-gradient(closest-side, #12131a, #08090d); }
  .rin b { font-size: 40px; }
  .rin span { font-size: 12.5px; color: var(--ink-3); max-width: 160px; }
  .steps { display: grid; gap: 6px; min-width: 360px; }
  .bs { display: grid; grid-template-columns: 22px 1fr auto; gap: 10px; align-items: center; padding: 9px 14px; border-radius: 12px; background: rgba(255, 255, 255, 0.035); color: var(--ink-4); transition: all var(--t-el); }
  .bs.cur { color: var(--ink); background: var(--ac-soft); }
  .bs.ok { color: var(--ink-2); }
  .bs.ok .bi { color: var(--ok); }
  .bs em { font-style: normal; font-size: 12px; }
  .spin { display: block; width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--line-2); border-top-color: var(--ac); animation: spin 0.8s linear infinite; }
  .flying { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; max-width: 640px; min-height: 52px; }
  .fl { display: grid; place-items: center; width: 52px; height: 52px; border-radius: 12px; background: rgba(255, 255, 255, 0.05); animation: flyIn 0.5s var(--d) var(--ease-in) both; }

  /* ---------- списки ---------- */
  .list { position: relative; z-index: 1; display: grid; gap: 14px; }
  .empty { display: grid; justify-items: center; gap: 8px; padding: 40px 0; text-align: center; }
  .empty b { font-size: 22px; }
  .empty p { margin: 0 0 8px; color: var(--ink-3); }
  .empty .go { padding: 12px 22px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 12px; }
  .pc { display: flex; align-items: center; gap: 10px; padding: 8px 14px 8px 8px; text-align: left; border-radius: 18px; background: rgba(255, 255, 255, 0.04); border: 1px solid var(--line); animation: up 0.5s var(--d) var(--ease-in) both; transition: transform var(--t-el) var(--ease), border-color var(--t-el); }
  .pc:hover { transform: translateY(-3px); border-color: var(--ac-line); }
  .pca { display: grid; place-items: center; width: 130px; height: 130px; flex: none; border-radius: 14px; background: radial-gradient(closest-side, rgba(255, 255, 255, 0.07), rgba(0, 0, 0, 0.25)); overflow: hidden; }
  .pct { display: grid; gap: 5px; }
  .pct b { font-size: 16px; }
  .st { justify-self: start; font-style: normal; font-size: 11.5px; padding: 2px 8px; border-radius: 999px; background: rgba(255, 255, 255, 0.07); color: var(--ink-3); }
  .st.published { color: var(--ok); background: var(--ok-soft); }
  .st.review { color: var(--warn); background: var(--warn-soft); }
  .st.rejected, .st.removed { color: var(--bad); background: var(--bad-soft); }
  .cnt { font-size: 12px; color: var(--ink-4); }
  .cathead { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .catq { display: flex; align-items: center; gap: 8px; color: var(--ink-4); }
  .catq .input { width: 280px; }
  .cards.cat { grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); }
  .cc { display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 20px; background: linear-gradient(180deg, rgba(255, 255, 255, 0.055), rgba(255, 255, 255, 0.02)); border: 1px solid var(--line); animation: up 0.5s var(--d) var(--ease-in) both; transition: transform var(--t-el) var(--ease), border-color var(--t-el); }
  .cc:hover { transform: translateY(-3px); border-color: var(--line-2); }
  .cc.hz { background: radial-gradient(100% 80% at 0% 0%, rgba(255, 30, 50, 0.1), transparent 60%), rgba(255, 255, 255, 0.03); }
  .cca { display: grid; place-items: center; width: 100%; height: 190px; flex: none; border-radius: 14px; background: radial-gradient(60% 70% at 50% 60%, rgba(255, 255, 255, 0.08), rgba(0, 0, 0, 0.35)); overflow: hidden; }
  .cc.hz .cca { background: radial-gradient(60% 70% at 50% 60%, rgba(255, 40, 60, 0.18), rgba(0, 0, 0, 0.5)); }
  .cct { display: grid; gap: 5px; align-content: start; padding: 4px 6px; min-width: 0; }
  .cct b { font-size: 16px; }
  .by { font-size: 12px; color: var(--ink-4); }
  .cct p { margin: 0; font-size: 13px; color: var(--ink-3); line-height: 1.4; }
  .ccb { display: flex; align-items: center; gap: 6px; margin-top: 6px; }
  .ccb .btn { flex: 1; justify-content: center; }
  .lk { display: inline-flex; align-items: center; width: auto; padding: 0 9px; gap: 5px; }
  .lk.on { color: #ff6b8a; }

  @keyframes up { from { opacity: 0; transform: translateY(14px); } }
  @keyframes pop { from { opacity: 0; transform: scale(0.8); } }
  @keyframes flipIn { from { opacity: 0; transform: rotateX(-50deg) translateY(16px); } }
  @keyframes flyIn { from { opacity: 0; transform: translateY(-30px) scale(0.4) rotate(-20deg); } }
  @keyframes hop { 50% { transform: translateY(-5px); } }
  @keyframes spin { to { transform: rotate(360deg); } }
  @keyframes pulse { 50% { transform: translate(-50%, -50%) scale(1.06); opacity: 0.8; } }
  .ring { animation-name: ringPulse; }
  @keyframes ringPulse { 50% { box-shadow: 0 0 110px -10px var(--gen-a); } }
  @keyframes shine { to { background-position: 200% 0; } }
  @keyframes sweep { 0%, 60% { transform: translateX(-120%); } 100% { transform: translateX(120%); } }
  @keyframes beat { 0%, 100% { opacity: 0.85; } 12% { opacity: 1; } 24% { opacity: 0.88; } 36% { opacity: 1; } }
  @keyframes flicker { 0%, 100% { opacity: 1; } 31% { opacity: 0.86; } 31.6% { opacity: 1; } 72% { opacity: 0.9; } 72.4% { opacity: 1; } }
  @keyframes glitch { 0%, 100% { transform: translate(0); opacity: 0; } 8% { transform: translate(-3px, 1px); opacity: 1; } 10% { transform: translate(2px, -1px); clip-path: inset(10% 0 70% 0); } 12% { opacity: 0; } 61% { opacity: 1; transform: translate(3px, 0); clip-path: inset(60% 0 20% 0); } 63% { opacity: 0; } }
</style>
