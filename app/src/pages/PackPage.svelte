<script lang="ts">
  // Страница сборки из каталога (ТЗ §4.2): галерея, что делать, состав, совместимость с ПК,
  // «Установить» с прогрессом, «Спросить VORDA AI», «Позвать друга». Не модалка.
  import { onDestroy } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import Avatar from '$lib/components/Avatar.svelte';
  import Empty from '$lib/components/Empty.svelte';
  import Sheet from '$lib/components/Sheet.svelte';
  import Ribbon from '$lib/components/Ribbon.svelte';
  import Cover from '$lib/components/Cover.svelte';
  import Switch from '$lib/components/Switch.svelte';
  import { emptyFilters } from '$lib/logic/filters';
  import type { PackSummary } from '$lib/bridge';
  import { router, go } from '$lib/state/router.svelte';
  import { app } from '$lib/state/app.svelte';
  import { ui } from '$lib/state/ui.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { call, type Friend, type MemPlan, type PackDetail } from '$lib/bridge';
  import { fitFor, FIT_LABEL, neededRamMb } from '$lib/logic/filters';
  import { memAdvice } from '$lib/logic/memory';
  import { gameGpuView } from '$lib/logic/gpu';
  import { prefs } from '$lib/state/prefs.svelte';
  import { catalog } from '$lib/state/catalog.svelte';
  import { compact, gb, plural } from '$lib/logic/text';
  import { GENRES } from '$lib/logic/filters';
  import { COVER_OVERRIDES } from '$lib/logic/cover-overrides';
  import { sfx } from '$lib/sound/audio';
  import InviteLinkSheet from '$lib/invite/InviteLinkSheet.svelte';

  const id = $derived(router.route.name === 'pack' ? router.route.id : '');
  let p = $state<PackDetail | null | undefined>(undefined);
  let shot = $state(0);
  $effect(() => {
    const cur = id;
    p = undefined;
    void call('catalog_pack', { id: cur }).then((r) => {
      if (cur !== id) return;
      p = r;
      if (r) ui.scene = { id: r.id, cover: r.gallery[0] ?? r.cover, effect: r.effect };
    });
  });
  onDestroy(() => (ui.scene = null));

  const mine = $derived(app.library.find((i) => i.packId === id) ?? null);
  const inst = $derived(app.installs[id]);
  const fit = $derived(p ? fitFor(p, app.system) : 'unknown');
  const need = $derived(p ? neededRamMb(p) : 0);
  // Память — от ядра (memory_preview): рекомендуемая, минимальная из карточки и сколько можно дать игре
  let preview = $state<MemPlan | null>(null);
  $effect(() => {
    const cur = p;
    preview = null;
    if (cur) void call('memory_preview', { modCount: cur.modCount ?? 0, catalogId: cur.id }).then((r) => (preview = r)).catch(() => {});
  });
  const adv = $derived(memAdvice(need, app.system?.ramMb ?? null, preview));
  // L12: какая видеокарта пойдёт в игру (на ноутбуке — мощная, лаунчер сам попросит Windows) и переключатель
  const gpu = $derived(gameGpuView(app.system, prefs.v.discreteGpu !== false));
  const heavy = $derived(adv.heavy || fit === 'bad');
  // Проверка памяти до установки, а не после краша
  let warnOpen = $state(false);
  function lighter() {
    catalog.filters.fitsMyPc = true;
    void catalog.reload();
    go({ name: 'packs' });
  }

  function install() {
    if (!p) return;
    sfx('select');
    void app.install(p.id, p.name);
  }

  // Похожие сборки — по первому жанру, без этой же
  let similar = $state.raw<PackSummary[]>([]);
  $effect(() => {
    const cur = p;
    similar = [];
    if (!cur) return;
    const filters = { ...emptyFilters(), genres: cur.genres.slice(0, 1) };
    void call('catalog_query', { query: { text: '', filters, sort: 'popular', offset: 0, limit: 14 } })
      .then((r) => (similar = r.items.filter((x) => x.id !== cur.id).slice(0, 12)))
      .catch(() => {});
  });

  let inviteOpen = $state(false);
  let linkOpen = $state(false);
  let friends = $state<Friend[]>([]);
  async function openInvite() {
    inviteOpen = true;
    sfx('open');
    friends = await call('friends_list');
  }
  async function invite(f: Friend) {
    await call('friend_invite', { friendId: f.id, slug: id });
    toasts.ok(`Позвали ${f.nick}`, 'Приглашение висит у друга 30 секунд. Если сборки нет — лаунчер предложит её поставить.');
  }
</script>

<div class="pp scroll">
  {#if p === undefined}
    <div class="sk"></div>
  {:else if p === null}
    <Empty icon="search" title="Сборка не найдена" text="Возможно, её убрали из каталога." action={{ label: 'В каталог', run: () => go({ name: 'packs' }) }} />
  {:else}
    <button class="back fx tight" onclick={() => router.back()}><Icon name="back" size={16} />Каталог <span class="kbd">Esc</span></button>

    <div class="grid">
      <div class="col">
        <header>
          <div class="lbl">{p.genres.map((g) => GENRES.find((x) => x.id === g)?.label ?? g).join(' · ')}</div>
          <h1 class="disp">{p.name}</h1>
          <p class="phrase">{p.phrase}</p>
          <div class="stats">
            <div class="sx"><Icon name="cube" size={18} /><span><b>{p.version}</b><small>{p.loader}</small></span></div>
            {#if p.modCount}<div class="sx"><Icon name="puzzle" size={18} /><span><b class="mono">{p.modCount}</b><small>{plural(p.modCount, ['мод', 'мода', 'модов'])}</small></span></div>{/if}
            {#if p.downloads}<div class="sx"><Icon name="download" size={18} /><span><b class="mono">{compact(p.downloads)}</b><small>загрузок</small></span></div>{/if}
            {#if p.sizeMb}<div class="sx"><Icon name="hdd" size={18} /><span><b class="mono">{gb(p.sizeMb)}</b><small>на диске</small></span></div>{/if}
            <div class="sx fit-{fit}"><Icon name="cpu" size={18} /><span><b>{FIT_LABEL[fit]}</b><small>твой ПК</small></span></div>
          </div>
          <div class="chips">
            {#if p.ru}<span class="tag">Русский язык</span>{/if}
            {#if p.author}<span class="tag">Автор: {p.author}</span>{/if}
            {#if COVER_OVERRIDES[p.id]?.page}<button class="tag lnk fx tight" onclick={() => call('open_url', { url: COVER_OVERRIDES[p!.id].page! })}>Страница сборки на {COVER_OVERRIDES[p.id].source}</button>{/if}
          </div>
        </header>

        <div class="acts">
          {#if mine && mine.state !== 'installing'}
            <button class="btn big primary fx" onclick={() => go({ name: 'instance', slug: mine.slug })}><Icon name="play" />Открыть в библиотеке</button>
          {:else if inst || mine?.state === 'installing'}
            {@const pr = inst?.progress ?? mine?.progress ?? 0}
            <div class="progress" role="progressbar" aria-valuenow={Math.round(pr * 100)} aria-valuemin={0} aria-valuemax={100} aria-label="Установка">
              <div class="pt"><b>{inst?.stage ?? 'Ставим'}</b><span class="mono">{Math.round(pr * 100)}%{inst?.speedKbs ? ` · ${(inst.speedKbs / 1024).toFixed(1).replace('.', ',')} МБ/с` : ''}</span></div>
              <span class="bar"><i style:transform="scaleX({pr})"></i></span>
              {#if inst?.note}<span class="quiet" role="status">{inst.note}</span>{/if}
              <div class="pa">
                <button class="btn sm fx" onclick={() => call('install_pause', { id, paused: !inst?.paused })}>{inst?.paused ? 'Продолжить' : 'Пауза'}</button>
                <button class="btn sm ghost fx" onclick={() => call('install_cancel', { id })}>Отменить</button>
              </div>
            </div>
          {:else if p.installable}
            <button class="btn big primary fx" onclick={() => (heavy && !warnOpen ? ((warnOpen = true), sfx('error')) : install())}><Icon name="download" />Установить{#if p.sizeMb}{' · ' + gb(p.sizeMb)}{/if}</button>
          {:else}
            <button class="btn big fx" disabled title="Сборка на проверке"><Icon name="download" />Скоро в один клик</button>
          {/if}
          <button class="btn big glass fx" onclick={() => ui.ai(`Расскажи про сборку «${p!.name}»: пойдёт ли на моём ПК?`)}><Icon name="ai" />Спросить VORDA AI</button>
          <button class="btn big glass fx" onclick={openInvite}><Icon name="userPlus" />Позвать друга</button>
        </div>
        {#if warnOpen && heavy && !inst && !mine}
          <div class="heavywarn" role="alert">
            <Icon name="alert" />
            <div>
              <b>Сборка тяжёлая для твоего ПК</b>
              {#if adv.heavy}
                <span>Рекомендуем {gb(adv.recommended)} памяти для игры, минимум {gb(adv.minimum)}. Твой ПК может отдать игре {gb(adv.canGive ?? 0)} — остальное нужно системе. Скорее всего будут вылеты при загрузке мира.</span>
              {:else}
                <span>Памяти хватит впритык (рекомендуем {gb(adv.recommended)}, минимум {gb(adv.minimum)}), а процессору с {app.system?.cpuThreads} потоками будет тяжело — 200+ модов любят от 6. Запустится, но FPS будет низким: включи «Для слабых ПК» в настройках сборки.</span>
              {/if}
              <div class="hw">
                <button class="btn sm fx tight" onclick={lighter}>Показать сборки полегче</button>
                <button class="btn sm ghost fx tight" onclick={install}>Всё равно установить</button>
              </div>
            </div>
          </div>
        {/if}
        {#if !p.installable && !mine}
          <p class="note"><Icon name="info" size={16} />Не проверена VORDA — ставится только вручную: «Добавить» → «Перетащить .mrpack».</p>
        {/if}

        <section class="block">
          <h2 class="lbl">Что делаешь в сборке</h2>
          {#if p.doList.length}
            <ol class="do">{#each p.doList as d, k (d)}<li><span class="dn mono">{k + 1}</span>{d}</li>{/each}</ol>
          {:else}
            <p class="desc">{p.description}</p>
          {/if}
        </section>

        <section class="block">
          <h2 class="lbl">Состав {#if p.modCount}<span class="muted">· {p.modCount} {plural(p.modCount, ['мод', 'мода', 'модов'])}</span>{/if}</h2>
          {#if p.mods.length}
            <div class="mods">{#each p.mods as m (m)}<span class="md"><Icon name="puzzle" size={14} />{m}</span>{/each}{#if p.modCount && p.modCount > p.mods.length}<span class="md more">и ещё {p.modCount - p.mods.length}</span>{/if}</div>
            {#if !p.modsVerified}<p class="muted small">Список собран по описанию автора и может быть неполным.</p>{/if}
          {:else}
            <p class="muted">Точный список модов появится после проверки сборки.</p>
          {/if}
        </section>

        {#if p.friendsPlaying.length}
          <section class="block">
            <h2 class="lbl">Друзья в этой сборке</h2>
            <div class="fr">{#each p.friendsPlaying as f (f.id)}<span class="fi"><Avatar id={f.avatar} size={28} ring="ok" />{f.nick}</span>{/each}</div>
          </section>
        {/if}
      </div>

      <aside class="side">
        <div class="gallery">
          {#if p.gallery.length}
            <img class="main" class:vt={shot === 0} src={p.gallery[shot]} alt="Скриншот сборки {p.name}" width="1200" height="675" decoding="async" />
            {#if p.gallery.length > 1}
              <div class="thumbs">{#each p.gallery as g, i (g)}<button class="fx tight" class:on={i === shot} onclick={() => (shot = i)} aria-label="Скриншот {i + 1}"><img src={g} alt="" width="120" height="68" loading="lazy" /></button>{/each}</div>
            {/if}
          {:else}
            <div class="noimg muted">Скриншотов пока нет</div>
          {/if}
        </div>

        <div class="compat panel">
          <div class="ch">
            <h2 class="lbl">Совместимость с твоим ПК</h2>
            <span class="tag {fit === 'good' ? 'ok' : fit === 'maybe' ? 'warn' : fit === 'bad' ? 'bad' : ''}">{FIT_LABEL[fit]}</span>
          </div>
          {#if app.system}
            <div class="cr"><Icon name="memory" size={18} /><span>Память для игры</span><b class="mono">рекомендуем {gb(adv.recommended)} · минимум {gb(adv.minimum)}</b></div>
            <div class="cr"><Icon name="cpu" size={18} /><span>Твой ПК может отдать</span><b class="mono" class:bad={adv.heavy}>{gb(adv.canGive ?? 0)} из {gb(app.system.ramMb)}</b></div>
            <div class="cr"><Icon name="cpu" size={18} /><span>Процессор</span><b class="mono">{app.system.cpuThreads} потоков{app.system.cpuThreads < 6 ? ' — маловато' : ''}</b></div>
            {#if gpu}
              <div class="cr"><Icon name="monitor" size={18} /><span>Видеокарта для игры</span><b>{gpu.name}</b></div>
              {#if gpu.hybrid}
                <div class="gpu"><Switch checked={prefs.v.discreteGpu !== false} label="Запускать на мощной видеокарте" hint={gpu.hint} onchange={(x) => prefs.set('discreteGpu', x)} /></div>
              {/if}
            {/if}
            <p class="muted small">
              {#if fit === 'good'}Игре хватит памяти, и системе останется запас.
              {:else if fit === 'maybe'}Пойдёт, но закрой браузер перед игрой. В настройках сборки включи «Для слабых ПК».
              {:else}Скорее всего будет тормозить или вылетать. Посмотри сборки с фильтром «Потянет мой ПК».{/if}
            </p>
          {:else}
            <p class="muted">Не удалось узнать характеристики ПК.</p>
          {/if}
        </div>
      </aside>
    </div>

    {#if similar.length}
      <section class="sim">
        <h2 class="lbl">Похожие сборки</h2>
        <Ribbon label="Похожие сборки">
          {#snippet children(track)}
            <div class="simrow" use:track>
              {#each similar as x (x.id)}
                <button class="st fx" onclick={() => go({ name: 'pack', id: x.id })}>
                  <span class="sc"><Cover src={x.cover} id={x.id} name={x.name} loader={x.loader} width={240} height={135} /></span>
                  <b>{x.name}</b>
                  <span class="muted">{x.loader} {x.version}{x.modCount ? ` · ${x.modCount} ${plural(x.modCount, ['мод', 'мода', 'модов'])}` : ''}</span>
                </button>
              {/each}
            </div>
          {/snippet}
        </Ribbon>
      </section>
    {/if}
  {/if}
</div>

{#if linkOpen}<InviteLinkSheet slug={mine?.slug ?? id} onclose={() => ((linkOpen = false), sfx('close'))} />{/if}

{#if inviteOpen}
  <Sheet title="Позвать друга" onclose={() => ((inviteOpen = false), sfx('close'))} width={420}>
    <!-- для тех, кого нет в друзьях: ссылка в Telegram или VK (docs/features/invite-link.md) -->
    <button class="btn glass fx linkb" onclick={() => ((inviteOpen = false), (linkOpen = true))}><Icon name="link" size={16} />Позвать по ссылке</button>
    <div class="fl">
      {#each friends as f (f.id)}
        <div class="frow">
          <Avatar id={f.avatar} size={32} ring={f.presence === 'online' || f.presence === 'playing' ? 'ok' : null} />
          <span class="fn"><b>{f.nick}</b><span>{f.activity ?? (f.presence === 'offline' ? 'Не в сети' : 'В сети')}</span></span>
          <button class="btn sm fx tight" disabled={f.presence === 'offline'} onclick={() => invite(f)}>Позвать</button>
        </div>
      {:else}
        <Empty icon="friends" title="Пока нет друзей" action={{ label: 'К друзьям', run: () => go({ name: 'friends' }) }} />
      {/each}
    </div>
  </Sheet>
{/if}

<style>
  .linkb {
    width: 100%;
    justify-content: center;
    margin-bottom: 12px;
  }
  /* общий элемент с карточкой каталога: обложка перетекает сюда (router.svelte.ts) */
  .main.vt {
    view-transition-name: pack-hero;
  }
  .pp {
    height: 100%;
    padding: 8px 32px 48px 48px;
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    margin-left: -8px;
    border-radius: var(--r1);
    color: var(--ink-2);
    font-weight: 700;
  }
  .back:hover {
    color: #fff;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(340px, 44%);
    gap: 40px;
    margin-top: 10px;
  }
  .col {
    display: grid;
    gap: 30px;
    align-content: start;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  header {
    display: grid;
    gap: 10px;
  }
  h1 {
    font-size: 52px;
    font-weight: 700;
    line-height: 1.05;
    letter-spacing: -0.03em;
  }
  .phrase {
    font-size: 19px;
    line-height: 1.4;
    color: var(--ink-2);
  }
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 14px 0 10px;
  }
  .sx {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-radius: 14px;
    background: rgba(10, 12, 18, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: var(--ac);
  }
  .sx span {
    display: grid;
    line-height: 1.1;
  }
  .sx b {
    font-size: 16px;
    font-weight: 800;
    color: #fff;
  }
  .sx small {
    font-size: 11px;
    color: var(--ink-3);
  }
  .sx.fit-good {
    color: var(--ok);
  }
  .sx.fit-maybe {
    color: var(--warn);
  }
  .sx.fit-bad {
    color: var(--bad);
  }
  .mods {
    display: grid !important;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 6px !important;
  }
  .md {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-radius: 10px;
    background: rgba(10, 12, 18, 0.65);
    border: 1px solid rgba(255, 255, 255, 0.06);
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .md :global(svg) {
    color: var(--ac);
    flex: none;
  }
  .md.more {
    color: var(--ink-3);
    justify-content: center;
  }
  .dn {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 8px;
    background: var(--ac-soft);
    color: var(--ac);
    font-size: 12px;
    font-weight: 800;
    flex: none;
  }
  .sim {
    display: grid;
    gap: 10px;
    margin-top: 28px;
  }
  .simrow {
    display: flex;
    gap: 12px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 4px 24px 8px 2px;
  }
  .st {
    flex: none;
    width: 220px;
    display: grid;
    gap: 4px;
    padding: 8px 8px 10px;
    border-radius: 16px;
    background: rgba(10, 12, 18, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.07);
    text-align: left;
    transition:
      transform var(--t-micro) var(--ease),
      border-color var(--t-el);
  }
  .st:hover {
    transform: translateY(-3px);
    border-color: var(--ac-line);
  }
  .st b {
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .st .muted {
    font-size: 12px;
  }
  .sc {
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: 10px;
    overflow: hidden;
    margin-bottom: 4px;
  }
  .sc > :global(*) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .chips,
  .mods {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips .tag {
    background: rgba(255, 255, 255, 0.07);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .progress {
    display: grid;
    gap: 8px;
    min-width: 340px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--ac-soft);
  }
  .pt {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
  }
  .pa {
    display: flex;
    gap: 6px;
  }
  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-size: 13px;
    color: var(--ink-3);
    max-width: 640px;
  }
  .block {
    display: grid;
    gap: 10px;
  }
  .desc {
    color: var(--ink-2);
    max-width: 640px;
  }
  .do {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 8px;
    color: var(--ink-2);
  }
  .do li {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 12px;
    border-radius: 12px;
    background: rgba(10, 12, 18, 0.65);
    border: 1px solid rgba(255, 255, 255, 0.06);
    font-size: 13px;
  }
  .small {
    font-size: 12px;
  }
  .fr {
    display: flex;
    gap: 14px;
    flex-wrap: wrap;
  }
  .fi {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 700;
  }
  .side {
    display: grid;
    gap: 16px;
    align-content: start;
    animation: up var(--t-panel) 0.08s var(--ease-in) both;
  }
  .gallery .main {
    width: 100%;
    height: auto;
    aspect-ratio: 16/9;
    object-fit: cover;
    border-radius: var(--r2);
    box-shadow: 0 30px 70px rgba(0, 0, 0, 0.5);
  }
  .thumbs {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
  .thumbs button {
    border-radius: var(--r1);
    opacity: 0.6;
  }
  .thumbs button.on {
    opacity: 1;
  }
  .thumbs img {
    width: 96px;
    border-radius: var(--r1);
  }
  .noimg {
    aspect-ratio: 16/9;
    display: grid;
    place-items: center;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .heavywarn {
    display: flex;
    gap: 12px;
    max-width: 640px;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--bad-soft);
    border: 1px solid rgba(255, 107, 107, 0.35);
    color: #ff9b9b;
    animation: pop var(--t-el) both;
  }
  .heavywarn > div {
    display: grid;
    gap: 6px;
  }
  .heavywarn b {
    color: #fff;
  }
  .heavywarn span {
    font-size: 13px;
    color: var(--ink-2);
  }
  .hw {
    display: flex;
    gap: 8px;
  }
  .quiet {
    font-size: 12px;
    color: var(--ink-3);
  }
  .cr b.bad {
    color: #ff9b9b;
  }
  .compat {
    display: grid;
    gap: 10px;
    padding: 16px;
  }
  .ch {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .cr {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--ink-3);
  }
  .cr span {
    flex: 1;
  }
  .cr b {
    color: #fff;
    font-size: 13px;
  }
  .gpu {
    padding-left: 28px;
  }
  .sk {
    height: 60%;
    margin-top: 40px;
    border-radius: var(--r3);
    background: var(--fill);
    animation: pulse 1.4s infinite;
  }
  .fl {
    display: grid;
    gap: 6px;
    margin-top: 14px;
  }
  .frow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.035);
  }
  .fn {
    flex: 1;
    display: grid;
  }
  .fn span {
    font-size: 12px;
    color: var(--ink-3);
  }
</style>
