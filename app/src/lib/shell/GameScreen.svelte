<script lang="ts">
  // Запуск и игра.
  // L13 — экран запуска: обложка сборки, общий процент, шаги, что сейчас качается, скорость и «сколько ещё», подсказки по сборке.
  // L14 — «Лаунчер спит»: пока Minecraft открыт, сцена выгружена, анимации и таймеры стоят. Кнопка «Вернуться в лаунчер»
  //       будит лаунчер, не закрывая игру; назад к этому экрану — чип «В игре» в шапке (TopBar).
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import GenCover from '../components/GenCover.svelte';
  import InviteWorld from './InviteWorld.svelte';
  import LinkSwitch from '../components/LinkSwitch.svelte';
  import LinkPath from '../components/LinkPath.svelte';
  import { app } from '../state/app.svelte';
  import { sleep } from '../state/sleep.svelte';
  import { perf } from '../state/perf.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { call } from '../bridge';
  import { presence } from '../state/presence.svelte';
  import { sfx } from '../sound/audio';
  import { clock, plural } from '../logic/text';
  import { LAUNCH_STEPS, countText, etaText, launchTips, overall, rate, speedText, stepIndex } from '../logic/launch';

  const g = $derived(app.game);
  const slug = $derived('slug' in g ? g.slug : '');
  const inst = $derived(app.library.find((i) => i.slug === slug) ?? null);
  // служебная сборка испытаний скрыта из Библиотеки (bridge/tauri.ts) — без этого на экране было бы «vorda-challenges»
  const name = $derived(inst?.name ?? (slug === 'vorda-challenges' ? 'Испытания VORDA' : slug));
  let coverBroken = $state(false);
  const cover = $derived(inst?.cover && !coverBroken ? inst.cover : null);
  const meta = $derived(inst ? [inst.loader === 'Vanilla' ? `Minecraft ${inst.version}` : `${inst.loader} ${inst.version}`, inst.modCount ? `${inst.modCount} ${plural(inst.modCount, ['мод', 'мода', 'модов'])}` : null].filter(Boolean).join(' · ') : '');
  let stopping = $state(false);

  /* ---------- L13: прогресс запуска ---------- */
  const prep = $derived(g.state === 'preparing' ? g : null);
  const step = $derived(stepIndex(prep?.phase));
  // общий процент не откатывается назад (этап «Проверяем» после «Скачиваем» не должен ронять полоску)
  let pct = $state(0);
  let pctFor = '';
  $effect(() => {
    if (!prep) return;
    const v = overall(prep.phase, prep.done, prep.total, prep.progress);
    const key = prep.launchId ?? prep.slug;
    pct = key === pctFor ? Math.max(untrack(() => pct), v) : v;
    pctFor = key;
  });
  // скорость: по байтам, если ядро их присылает, иначе по файлам; точки сбрасываются на смене этапа
  let samples: { t: number; v: number }[] = [];
  let sampleKey = '';
  let perSec = $state<number | null>(null);
  $effect(() => {
    if (!prep) return;
    const byBytes = !!prep.bytesTotal;
    const key = `${prep.launchId}:${prep.phase}:${byBytes}`;
    if (key !== sampleKey) {
      sampleKey = key;
      samples = [];
    }
    const v = byBytes ? (prep.bytes ?? 0) : (prep.done ?? 0);
    samples.push({ t: performance.now(), v });
    if (samples.length > 40) samples.shift();
    perSec = rate(samples);
  });
  const byBytes = $derived(!!prep?.bytesTotal);
  const counts = $derived(prep && prep.total ? (byBytes ? countText(prep.bytes ?? 0, prep.bytesTotal ?? 0, true) : countText(prep.done ?? 0, prep.total, false)) : null);
  const speed = $derived(perSec && byBytes ? speedText(perSec) : perSec && prep?.total ? `${Math.round(perSec)} ${plural(Math.round(perSec), ['файл', 'файла', 'файлов'])}/с` : null);
  const eta = $derived(prep && perSec ? etaText(byBytes ? (prep.bytesTotal ?? 0) - (prep.bytes ?? 0) : (prep.total ?? 0) - (prep.done ?? 0), perSec) : null);

  // подсказки по сборке — по кругу раз в 7 с, только пока идёт запуск
  const tips = $derived(inst ? launchTips({ name: inst.name, loader: inst.loader, version: inst.version, modCount: inst.modCount, memoryMb: inst.memoryMb, playMinutes: inst.playMinutes, phrase: inst.phrase }) : []);
  let tip = $state(0);
  $effect(() => {
    if (g.state !== 'preparing' || tips.length < 2) return;
    const t = setInterval(() => (tip = (tip + 1) % tips.length), 7000);
    return () => clearInterval(t);
  });

  /* ---------- L14: игра идёт ---------- */
  const since = $derived(g.state === 'running' ? clock(new Date(g.startedAt), prefs.v.clock24) : '');
  function wake() {
    sleep.wakeFromGame();
    sfx('wake');
  }

  // «Открыть мир друзьям»: только по нажатию; запасной путь — открыть мир для сети в самой игре
  let open = $state<{ s: 'idle' | 'busy' | 'open' | 'retry' | 'error'; text?: string; address?: string }>({ s: 'idle' });
  // Кто зайдёт в твой мир: друзья без лицензии — когда в сборке мод VORDA Link (с 30.11 — во всех сборках, где он есть)
  let guests = $state.raw<import('../bridge').LinkGuests | null>(null);
  let nexus = $state<{ s: 'idle' | 'busy' | 'done' | 'error'; text?: string }>({ s: 'idle' });
  $effect(() => {
    if (g.state === 'running') void call('link_guests').then((x) => (guests = x)).catch(() => {});
  });
  // Кроссплей: адрес для Bedrock ядро узнаёт, когда ретранслятор открыл мир, — спрашиваем ещё пару раз после открытия
  $effect(() => {
    if (open.s !== 'open' || guests?.bedrock) return;
    let n = 0;
    const t = setInterval(() => {
      if (++n > 5) return clearInterval(t);
      void call('link_guests').then((x) => (guests = x)).catch(() => {});
    }, 2000);
    return () => clearInterval(t);
  });
  // Друзьям — кого пускает твой мир, пока он открыт (гость узнает отказ заранее)
  $effect(() => {
    presence.linkGuests = open.s === 'open' && guests ? (nexus.s === 'done' ? 'any' : guests.guests) : null;
  });
  async function addNexus() {
    if (!guests?.slug) return;
    nexus = { s: 'busy' };
    try {
      const r = await call('nexus_enable', { slug: guests.slug });
      if (!r.ok) nexus = { s: 'error', text: r.message };
      else {
        nexus = { s: 'done', text: r.restart ? 'Готово. Перезапусти игру — и друзья без лицензии смогут зайти.' : 'Готово — теперь друзья без лицензии тоже смогут зайти.' };
        sfx('ready');
      }
    } catch (e) {
      nexus = { s: 'error', text: (e as Error).message };
    }
  }
  async function openWorld() {
    open = { s: 'busy' };
    try {
      const r = await call('world_open_friends');
      if (r.ok) {
        open = { s: 'open', address: r.address };
        // сайт отдаст друзьям адрес мира — у них заработает «Присоединиться»
        if ('slug' in g) presence.world = { server: r.address, slug: g.slug };
        sfx('ready');
      } else open = { s: r.retry ? 'retry' : 'error', text: r.askLink ? 'VORDA Link выключен для этой сборки — включи его в настройках сборки.' : r.error };
    } catch (e) {
      open = { s: 'error', text: (e as Error).message };
    }
  }
  async function stop() {
    stopping = true;
    await call('game_stop');
    sfx('back');
    stopping = false;
  }
</script>

{#snippet backdrop()}
  <div class="bd" aria-hidden="true">
    {#if cover}<img src={cover} alt="" decoding="async" onerror={() => (coverBroken = true)} />{:else if inst}<GenCover name={inst.name} loader={inst.loader} version={inst.version} modCount={inst.modCount} compact />{/if}
  </div>
{/snippet}
{#snippet thumb()}
  <span class="thumb">
    {#if cover}<img src={cover} alt="" decoding="async" />{:else if inst}<GenCover name={inst.name} loader={inst.loader} version={inst.version} modCount={inst.modCount} compact />{:else}<Icon name="cube" size={32} />{/if}
  </span>
{/snippet}

{#if g.state === 'running' && sleep.gameAwake}
  <!-- L14: лаунчер разбужен, игра идёт — экрана нет; назад — чип «В игре» в шапке -->
{:else}
  <div class="gs" class:low={perf.level === 'low'} role="dialog" aria-modal="true" aria-label={g.state === 'running' ? 'Игра запущена' : 'Запуск игры'}>
    {@render backdrop()}
    {#if prep}
      <div class="launch">
        <header class="head">
          {@render thumb()}
          <div class="ht">
            <span class="lbl">Запускаем</span>
            <h1 class="disp">{name}</h1>
            {#if meta}<span class="meta">{meta}</span>{/if}
          </div>
        </header>

        <div class="now" aria-live="polite">
          <b class="pc mono">{Math.round(pct * 100)}<small>%</small></b>
          <div class="nt">
            <span class="stage">{prep.stage}</span>
            <span class="facts">
              {#if counts}<span>{counts}</span>{/if}
              {#if speed}<span><Icon name="download" size={13} />{speed}</span>{/if}
              {#if eta}<span><Icon name="clock" size={13} />{eta}</span>{/if}
              {#if !counts && !speed}<span class="muted">это займёт пару секунд</span>{/if}
            </span>
          </div>
        </div>

        <div class="track" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(pct * 100)} aria-label="Запуск">
          <i style:transform="scaleX({pct})"></i>
        </div>

        <ol class="steps" aria-label="Шаги запуска">
          {#each LAUNCH_STEPS as s, k (s.id)}
            <li class:done={k < step} class:cur={k === step}>
              <span>{s.label}</span>
            </li>
          {/each}
        </ol>

        {#if tips.length}
          <div class="tip">
            <span class="ti" aria-hidden="true"><Icon name="info" size={16} /></span>
            {#key tip}<p>{tips[tip % tips.length]}</p>{/key}
          </div>
        {/if}

        <button class="btn ghost fx cancel" onclick={stop}>Отменить запуск</button>
      </div>
    {:else if g.state === 'running'}
      <div class="sleepbox">
        <div class="zz" aria-hidden="true">
          <svg viewBox="0 0 48 48" width="44" height="44">
            <path class="moon" d="M30 8a16 16 0 1 0 10 28.5A14 14 0 0 1 30 8Z" />
            <path class="z z1" d="M33 12h6l-6 7h6" />
            <path class="z z2" d="M40 4h4l-4 5h4" />
          </svg>
        </div>
        <span class="lbl">Лаунчер спит · с {since}</span>
        <div class="card">
          {@render thumb()}
          <div class="ct">
            <span class="ingame"><i aria-hidden="true"></i>В игре</span>
            <h1 class="disp">{name}</h1>
            {#if meta}<span class="meta">{meta}</span>{/if}
          </div>
        </div>

        <div class="acts">
          <button class="btn primary big fx" onclick={wake}><Icon name="back" size={18} />Вернуться в лаунчер</button>
          <button class="btn ghost big fx danger-t" disabled={stopping} onclick={stop}><Icon name="stop" size={18} />{stopping ? 'Закрываем…' : 'Закрыть игру'}</button>
        </div>
        <p class="muted small">Minecraft продолжит работать.</p>

        <section class="ow" aria-live="polite">
          {#if slug && slug !== 'vorda-challenges'}
            <!-- 30.11: VORDA Link этой сборки — включил, и мир откроется друзьям сам при входе; дальше только «Позвать друзей» -->
            <div class="lrow"><InviteWorld {slug} opened={open.s === 'open'} onopen={async () => { await openWorld(); return open.s === 'open'; }} /><LinkSwitch {slug} compact /></div>
          {/if}
          <!-- 05.12: VORDA Link — напрямую или через сервер, и пинг (link/direct.rs) -->
          <LinkPath />
          {#if open.s === 'open'}
            <p class="ok"><Icon name="check" size={16} />Мир открыт друзьям</p>
            {#if guests?.bedrock}
              <p class="ok"><Icon name="friends" size={16} />Друзья с Bedrock (телефон, консоль, Windows) тоже могут зайти: пропуск на <b>playvorda.ru/bedrock</b>, сервер <b class="mono">{guests.bedrock}</b>.</p>
            {/if}
            <p class="muted small">Порт и адрес друзьям не нужны — VORDA Link соединяет вас сам. Вышел из мира — открой снова: мир не открывается сам.</p>
          {:else if open.s === 'retry'}
            <p class="warn"><Icon name="info" size={16} />Один клик сейчас не сработал. Открой мир в самой игре — лаунчер сам покажет его друзьям:</p>
            <ol class="howto">
              <li>В игре нажми <span class="kbd">Esc</span></li>
              <li>«Открыть для сети» → «Открыть мир». Поле «Порт» не трогай — через VORDA Link порт не нужен</li>
            </ol>
            <button class="btn fx" onclick={openWorld}><Icon name="refresh" size={16} />Повторить</button>
          {:else}
            {#if open.s === 'error'}<p class="bad"><Icon name="alert" size={16} />{open.text}</p>{/if}
            <button class="btn fx" disabled={open.s === 'busy'} onclick={openWorld}><Icon name="friends" size={16} />{open.s === 'busy' ? 'Открываем…' : 'Открыть мир друзьям'}</button>
            <p class="muted small">Сначала зайди в одиночный мир. Без VORDA+ — ты и 2 друга, с VORDA+ — ты и 6.</p>
          {/if}
          {#if guests?.guests === 'licensed'}
            {#if nexus.s === 'done'}
              <p class="ok"><Icon name="check" size={16} />{nexus.text}</p>
            {:else if guests.nexusOffer}
              <p class="warn"><Icon name="user" size={16} />Друзья без лицензии Minecraft не смогут зайти — в сборке нет мода VORDA Link.</p>
              {#if nexus.s === 'error'}<p class="bad"><Icon name="alert" size={16} />{nexus.text}</p>{/if}
              <button class="btn fx" disabled={nexus.s === 'busy'} onclick={addNexus}><Icon name="plus" size={16} />{nexus.s === 'busy' ? 'Добавляем…' : 'Добавить VORDA Nexus'}</button>
            {:else}
              <p class="muted small">Сюда заходят только друзья с лицензией Minecraft: для этой версии игры мода VORDA Link пока нет.</p>
            {/if}
          {:else if guests?.guests === 'any'}
            <p class="muted small">VORDA Link: друзья заходят и без лицензии, порты открывать не нужно — заходят только приглашённые.</p>
          {/if}
        </section>

        <p class="foot muted small">В игре <span class="kbd">Alt V</span> — VORDA поверх игры: друзья, «Позвать друзей», приглашения. Ещё раз <span class="kbd">Alt V</span> — назад в игру.</p>
      </div>
    {/if}
  </div>
{/if}

<style>
  .gs {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    display: grid;
    place-items: center;
    overflow: auto;
    padding: 32px 20px;
    background: var(--bg);
    animation: fadeIn 0.4s both;
  }
  /* фон — обложка сборки, размытая и притушенная; на «Для слабых ПК» — без размытия */
  .bd {
    position: fixed;
    inset: -40px;
    z-index: 0;
    opacity: 0.32;
    filter: blur(36px) saturate(1.2);
    pointer-events: none;
  }
  .bd img,
  .bd :global(.gc) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .gs::after {
    content: '';
    position: fixed;
    inset: 0;
    z-index: 0;
    pointer-events: none;
    background:
      radial-gradient(ellipse 70% 60% at 50% 45%, transparent 0%, rgba(6, 7, 10, 0.55) 60%, var(--bg) 100%),
      linear-gradient(180deg, rgba(6, 7, 10, 0.3), rgba(6, 7, 10, 0.75));
  }
  .gs.low .bd {
    filter: none;
    opacity: 0.12;
  }
  .launch,
  .sleepbox {
    position: relative;
    z-index: 1;
    display: grid;
    gap: 18px;
    width: min(680px, 100%);
  }
  .lbl {
    font-size: 12px;
    font-weight: 800;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--ink-3);
  }
  .meta {
    font-size: 13px;
    color: var(--ink-3);
  }
  .small {
    font-size: 12px;
  }
  .thumb {
    position: relative;
    flex: none;
    display: grid;
    place-items: center;
    width: 176px;
    aspect-ratio: 16 / 9;
    border-radius: 14px;
    overflow: hidden;
    background: var(--bg-3);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.1),
      0 18px 40px rgba(0, 0, 0, 0.5);
    color: var(--ink-3);
  }
  .thumb img,
  .thumb :global(.gc) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  /* ---------- L13: запуск ---------- */
  .head {
    display: flex;
    align-items: center;
    gap: 20px;
    animation: up 0.5s var(--ease) both;
  }
  .ht {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .ht h1 {
    font-size: 34px;
    font-weight: 800;
    line-height: 1.1;
    overflow-wrap: anywhere;
  }
  .now {
    display: flex;
    align-items: flex-end;
    gap: 16px;
    margin-top: 6px;
  }
  .pc {
    font-size: 64px;
    font-weight: 800;
    line-height: 0.9;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
    min-width: 2.4ch;
  }
  .pc small {
    font-size: 28px;
    color: var(--ink-3);
    margin-left: 2px;
  }
  .nt {
    display: grid;
    gap: 6px;
    padding-bottom: 4px;
    min-width: 0;
  }
  .stage {
    font-size: 17px;
    font-weight: 700;
    color: var(--ac);
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    font-size: 13px;
    color: var(--ink-2);
    font-variant-numeric: tabular-nums;
  }
  .facts span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .track {
    position: relative;
    height: 8px;
    border-radius: 99px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.07);
  }
  .track i {
    position: absolute;
    inset: 0;
    transform-origin: left;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--ac), color-mix(in srgb, var(--ac) 60%, #fff));
    transition: transform 0.35s var(--ease);
  }
  /* блик по полоске — только transform, на слабом ПК выключен */
  .track i::after {
    content: '';
    position: absolute;
    inset: 0;
    width: 40%;
    background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.35), transparent);
    animation: shine 1.8s linear infinite;
  }
  .gs.low .track i::after {
    display: none;
  }
  .steps {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .steps li {
    display: grid;
    justify-items: start;
    gap: 6px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-4);
    transition: color var(--t-el);
  }
  .steps li::before {
    content: '';
    width: 100%;
    height: 2px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.08);
    order: -1;
  }
  .steps li.done::before,
  .steps li.cur::before {
    background: var(--ac);
  }
  .steps li.done {
    color: var(--ink-3);
  }
  .steps li.cur {
    color: var(--ink);
  }
  .tip {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    min-height: 64px;
    padding: 14px 16px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
  }
  .ti {
    flex: none;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .tip p {
    margin: 0;
    padding-top: 5px;
    font-size: 14px;
    color: var(--ink-2);
    animation: tipIn 0.45s var(--ease) both;
  }
  .cancel {
    justify-self: center;
  }
  @keyframes tipIn {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  /* ---------- L14: лаунчер спит ---------- */
  .sleepbox {
    justify-items: center;
    text-align: center;
    width: min(560px, 100%);
    gap: 14px;
  }
  .zz {
    color: var(--ac);
  }
  .zz svg {
    display: block;
  }
  .moon {
    fill: color-mix(in srgb, var(--ac) 22%, transparent);
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .z {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .z2 {
    opacity: 0.6;
  }
  .card {
    display: flex;
    align-items: center;
    gap: 18px;
    width: 100%;
    padding: 14px;
    border-radius: 20px;
    background: rgba(16, 20, 27, 0.72);
    border: 1px solid var(--line);
    text-align: left;
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.45);
  }
  .card .thumb {
    width: 160px;
  }
  .ct {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .ct h1 {
    font-size: 26px;
    font-weight: 800;
    line-height: 1.15;
    overflow-wrap: anywhere;
  }
  .ingame {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    width: fit-content;
    padding: 3px 10px 3px 8px;
    border-radius: 99px;
    background: var(--ok-soft);
    color: var(--ok);
    font-size: 12px;
    font-weight: 800;
  }
  .ingame i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ok) 25%, transparent);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    margin-top: 4px;
  }
  .danger-t {
    color: var(--bad);
  }
  .ow {
    display: grid;
    gap: 8px;
    justify-items: center;
    width: 100%;
    padding: 14px 16px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
  }
  .ow p {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0;
    text-align: left;
    font-size: 13px;
  }
  .ow .ok {
    color: var(--ok);
  }
  .ow .warn {
    color: var(--warn);
  }
  .ow .bad {
    color: var(--bad);
  }
  .howto {
    display: grid;
    gap: 4px;
    margin: 0;
    padding-left: 20px;
    text-align: left;
    font-size: 13px;
    color: var(--ink-2);
  }
  .foot {
    max-width: 460px;
  }

  :global(:root[data-gfx='low']) .tip p,
  :global(:root[data-gfx='low']) .head {
    animation: none;
  }
  @media (max-width: 640px) {
    .head,
    .card {
      flex-direction: column;
      align-items: flex-start;
    }
    .steps {
      grid-template-columns: repeat(3, 1fr);
    }
  }
  .lrow {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: flex-start;
  }
</style>
