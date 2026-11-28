<script lang="ts">
  // Battle Pass «Зима» (владелец 27.11). Всё считает сайт (site/lib/battle-pass.mjs): опыт — из сданных заданий,
  // дней игры и окошек адвента; награды выдаёт сервер один раз. Здесь: уровень и полоска опыта, откуда берётся опыт,
  // дорожка из 30 уровней в две ветки (бесплатная сверху, VORDA+ снизу), «Забрать» у карточки и «Забрать всё».
  // Вещи рисует каталог Мастерской (ItemThumb), ворды — значок V. Анимации — только transform/opacity.
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import VordMark from '../components/VordMark.svelte';
  import ItemThumb from '../workshop/ItemThumb.svelte';
  import { RARITY, type WItem } from '../workshop/catalog';
  import { itemIndex } from '../workshop/itemIndex';
  import { call } from '../bridge';
  import type { PassReward, PassTier, PassTrack, PassView } from '../bridge';
  import { ui } from '../state/ui.svelte';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { sfx } from '../sound/audio';
  import { plural } from '../logic/text';

  let pass = $state<PassView | null>(null);
  let failed = $state(false);
  let busy = $state<string | null>(null);
  let flash = $state<Set<string>>(new Set());
  let showPlus = $state(false);
  let items = $state<Map<string, WItem>>(new Map());

  async function load() {
    pass = await call('pass_get').catch(() => null);
    failed = !pass;
  }
  void load();
  void itemIndex().then((m) => (items = m));

  const have = $derived(new Set(pass?.claimed ?? []));
  const open = $derived(pass?.state === 'live' || pass?.state === 'claim');
  const inLevel = $derived(pass ? (pass.level >= pass.levels ? pass.xpPerLevel : pass.xp % pass.xpPerLevel) : 0);
  const pct = $derived(pass ? Math.min(100, Math.round((inLevel / pass.xpPerLevel) * 100)) : 0);
  const dayMs = 864e5;
  const daysLeft = $derived(pass ? Math.max(0, Math.ceil((Date.parse(pass.state === 'claim' ? pass.season.claimUntil : pass.season.end) - Date.now()) / dayMs)) : 0);
  const startDate = $derived(pass ? new Date(pass.season.start).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', timeZone: 'Europe/Moscow' }) : '');
  const endDate = $derived(pass ? new Date(Date.parse(pass.season.end) - 1).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', timeZone: 'Europe/Moscow' }) : '');
  const paidSum = $derived(pass ? pass.tiers.reduce((s, t) => s + (t.plus.kind === 'vordy_paid' ? t.plus.amount : 0), 0) : 0);

  type CardState = 'claimed' | 'ready' | 'locked' | 'needplus';
  function stateOf(t: PassTier, track: PassTrack): CardState {
    if (!pass) return 'locked';
    if (have.has(`${track}:${t.level}`)) return 'claimed';
    if (t.level > pass.level || !open) return 'locked';
    if (track === 'plus' && !pass.plusPaid) return 'needplus';
    return 'ready';
  }

  async function claim(t: PassTier, track: PassTrack) {
    const k = `${track}:${t.level}`;
    busy = k;
    const r = await call('pass_claim', { level: t.level, track }).catch(() => ({ ok: false as const, code: 'error' as const, message: 'Нет связи с сайтом. Попробуй ещё раз.' }));
    busy = null;
    if (r.ok) {
      sfx('ready');
      flash = new Set([k]);
      toasts.ok(`Уровень ${t.level}: ${r.data.reward.title}`, r.data.reward.kind === 'workshop_item' ? 'Вещь уже в «Моих вещах» Мастерской.' : 'Ворды уже на балансе.');
      void wallet.refresh();
    } else if (r.code === 'plus') showPlus = true;
    else toasts.error('Не получилось', r.message);
    await load();
  }
  async function claimAll() {
    busy = 'all';
    const r = await call('pass_claim_all').catch(() => ({ ok: false as const, code: 'error' as const, message: 'Нет связи с сайтом. Попробуй ещё раз.' }));
    busy = null;
    if (r.ok) {
      const got = r.data.claimed;
      if (got.length) {
        sfx('ready');
        flash = new Set(got.map((g) => `${g.track}:${g.level}`));
        const things = got.filter((g) => g.reward.kind === 'workshop_item').length;
        const bonus = got.reduce((s, g) => s + (g.reward.kind === 'vordy' ? g.reward.amount : 0), 0);
        const real = got.reduce((s, g) => s + (g.reward.kind === 'vordy_paid' ? g.reward.amount : 0), 0);
        const parts = [real ? `${real} ${plural(real, ['ворд', 'ворда', 'вордов'])}` : '', bonus ? `${bonus} бонусных` : '', things ? `${things} ${plural(things, ['вещь', 'вещи', 'вещей'])}` : ''].filter(Boolean);
        toasts.ok(`Забрано ${got.length} ${plural(got.length, ['награда', 'награды', 'наград'])}`, parts.join(' · '));
        void wallet.refresh();
      } else toasts.ok('Всё уже забрано', 'Новые награды появятся с новым уровнем.');
    } else toasts.error('Не получилось', r.message);
    await load();
  }

  function itemOf(r: PassReward): WItem | null {
    return r.item ? (items.get(r.item) ?? null) : null;
  }
  const rarityColor = (r: PassReward) => (r.rarity && r.rarity in RARITY ? RARITY[r.rarity as keyof typeof RARITY].color : 'var(--ink-3)');

  // дорожка: при открытии — к текущему уровню
  let lane = $state<HTMLElement | null>(null);
  $effect(() => {
    if (!lane || !pass) return;
    const col = lane.querySelector<HTMLElement>(`[data-level="${Math.max(1, pass.level)}"]`);
    if (col) lane.scrollLeft = Math.max(0, col.offsetLeft - lane.clientWidth / 2 + col.clientWidth / 2);
  });
  // колесо мыши крутит дорожку вбок
  function wheel(e: WheelEvent) {
    if (!lane || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    lane.scrollLeft += e.deltaY;
    e.preventDefault();
  }
  const PlusSheet = () => import('./PlusSheet.svelte');
</script>

{#if showPlus}
  {#await PlusSheet() then M}
    <M.default
      onclose={() => ((showPlus = false), void load())}
      ontopup={(months: number, rub: number) => ((showPlus = false), ui.close(), void wallet.topup(rub, { plusMonths: months }))}
      onshort={(n: number) => (toasts.error('Не хватает вордов', `Пополни баланс на ${n} — и оформи VORDA+.`), (showPlus = false))}
    />
  {/await}
{:else}
  <Sheet title="Battle Pass «Зима»" width={780} onclose={() => ui.close()}>
    {#if !pass}
      <div class="empty">
        {#if failed}
          <Icon name="cloud" size={28} /><b>Battle Pass не загрузился</b><span class="muted">Проверь интернет и вход в аккаунт VORDA.</span>
          <button class="btn glass fx" onclick={load}><Icon name="refresh" size={15} />Ещё раз</button>
        {:else}
          <Icon name="loader" size={24} /><span class="muted">Загружаем сезон…</span>
        {/if}
      </div>
    {:else}
      <div class="bp">
        <header class="hero">
          <span class="flakes" aria-hidden="true">{#each [8, 22, 41, 57, 70, 86, 93] as x, i (i)}<i style:--x="{x}%" style:--i={i}></i>{/each}</span>
          <div class="lvl" aria-label="Уровень {pass.level} из {pass.levels}">
            <small>уровень</small>
            <b class="disp">{pass.level}</b>
            <small class="mono">из {pass.levels}</small>
          </div>
          <div class="hm">
            {#if pass.state === 'soon'}
              <b class="ht">Сезон начнётся {startDate}</b>
              <span class="muted">Опыт пойдёт с первого дня зимы: задания недели, игра и окошки адвента.</span>
            {:else}
              <b class="ht">{pass.state === 'live' ? `Сезон до ${endDate}` : pass.state === 'claim' ? 'Сезон завершён — забери награды' : 'Сезон завершён'}</b>
              {#if pass.state !== 'over'}<span class="muted">{pass.state === 'claim' ? 'Забрать можно ещё' : 'Осталось'} {daysLeft} {plural(daysLeft, ['день', 'дня', 'дней'])}</span>{/if}
            {/if}
            <div class="bar" role="progressbar" aria-valuemin={0} aria-valuemax={pass.xpPerLevel} aria-valuenow={inLevel} aria-label="Опыт до следующего уровня">
              <span style:transform="scaleX({pct / 100})"></span>
            </div>
            <span class="xp mono">
              {#if pass.level >= pass.levels}Все {pass.levels} уровней пройдены{:else}{inLevel} / {pass.xpPerLevel} опыта до {pass.level + 1}-го уровня{/if}
              {#if pass.xpBoost}<em>+{pass.xpBoost}% с VORDA+</em>{/if}
            </span>
          </div>
          {#if open}
            <button class="btn gold fx take" disabled={!pass.ready || busy !== null} onclick={claimAll}>
              <Icon name="gift" size={17} tone="mono" />{busy === 'all' ? 'Забираем…' : pass.ready ? `Забрать всё · ${pass.ready}` : 'Всё забрано'}
            </button>
          {/if}
        </header>

        <section class="src" aria-label="Откуда опыт">
          <span class="lbl"><Icon name="sparkles" size={13} />Опыт засчитывает сервер — сам, за то, что ты уже сделал</span>
          <div class="chips">
            <button class="chip fx tight" onclick={() => ui.open('quests')}><Icon name="quest" size={15} /><span><b>Задания недели</b><small>+{pass.sources.quest.common}…{pass.sources.quest.mythic} за задание</small></span></button>
            <button class="chip fx tight" onclick={() => (ui.close(), go({ name: 'library' }))}><Icon name="play" size={15} /><span><b>30 минут игры</b><small>+{pass.sources.playDay} за день</small></span></button>
            <span class="chip"><Icon name="snow" size={15} /><span><b>Адвент-календарь</b><small>+{pass.sources.adventDay} за окошко</small></span></span>
          </div>
        </section>

        <div class="tracks">
          <div class="names" aria-hidden="true">
            <span class="nm free"><Icon name="gift" size={14} />Бесплатно</span>
            <span class="nm plus"><Icon name="crown" size={14} />VORDA+</span>
          </div>
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div class="lane" bind:this={lane} onwheel={wheel} tabindex="0" role="list" aria-label="Уровни Battle Pass">
            {#each pass.tiers as t (t.level)}
              <div class="col" class:reached={t.level <= pass.level} data-level={t.level} role="listitem">
                <span class="num mono" class:now={t.level === pass.level}>{t.level}</span>
                {#each ['free', 'plus'] as const as track (track)}
                  {@const r = t[track]}
                  {@const st = stateOf(t, track)}
                  {@const it = itemOf(r)}
                  <div class="card {track} {st}" class:flash={flash.has(`${track}:${t.level}`)} style:--rc={rarityColor(r)} title={r.title}>
                    <span class="art">
                      {#if it}
                        <ItemThumb item={it} size={58} />
                      {:else if r.kind === 'workshop_item'}
                        <Icon name={(r.slot as 'cape') ?? 'gift'} size={28} />
                      {:else}
                        <VordMark size={30} /><b class="mono amt">{r.amount}</b>
                      {/if}
                    </span>
                    <span class="cap">{r.kind === 'workshop_item' ? (r.name ?? r.title) : r.kind === 'vordy_paid' ? 'настоящие' : 'бонусные'}</span>
                    {#if st === 'claimed'}
                      <span class="tag ok"><Icon name="check" size={13} />Получено</span>
                    {:else if st === 'ready'}
                      <button class="tag go fx tight" disabled={busy !== null} onclick={() => claim(t, track)}>{busy === `${track}:${t.level}` ? '…' : 'Забрать'}</button>
                    {:else if st === 'needplus'}
                      <button class="tag pl fx tight" onclick={() => (showPlus = true)}><Icon name="crown" size={12} />VORDA+</button>
                    {:else}
                      <span class="tag lk"><Icon name="lock" size={12} />{t.level} ур.</span>
                    {/if}
                  </div>
                {/each}
              </div>
            {/each}
          </div>
        </div>

        {#if !pass.plusPaid}
          <button class="plusline fx" onclick={() => (showPlus = true)}>
            <span class="pc"><Icon name="crown" size={20} tone="mono" /></span>
            <span class="pt">
              <b>Ветка VORDA+: {paidSum} настоящих вордов и вещи только для неё</b>
              <small>{pass.plus ? 'Ветку открывает оплаченная подписка — VORDA+ из подарков и наград её не открывает.' : 'Крылья полярной ночи, плащи «Звёздная вьюга» и «Созвездие Нексуса». Оформишь в любой момент сезона — заберёшь всё за пройденные уровни.'}</small>
            </span>
            <Icon name="next" size={16} />
          </button>
        {/if}
        <p class="muted small">Бонусными вордами платят до половины покупки, настоящими — без ограничений. Награды выдаёт сервер один раз: повторный клик ничего не добавит. Забрать награды можно неделю после конца сезона.</p>
      </div>
    {/if}
  </Sheet>
{/if}

<style>
  .btn.gold {
    color: #1a1305;
    background: linear-gradient(135deg, #fff0b3, #ffd66b 45%, #f2a93b);
    box-shadow: 0 6px 22px rgba(242, 169, 59, 0.35);
  }
  .btn.gold:disabled {
    filter: grayscale(0.6);
    box-shadow: none;
  }
  .bp {
    display: grid;
    gap: 14px;
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 48px 16px;
    text-align: center;
  }
  /* ---- шапка ---- */
  .hero {
    position: relative;
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 18px 20px;
    border-radius: var(--r3);
    overflow: hidden;
    isolation: isolate;
    background:
      radial-gradient(110% 140% at 0% 0%, rgba(120, 210, 255, 0.3), transparent 55%),
      radial-gradient(90% 120% at 100% 100%, rgba(182, 133, 255, 0.26), transparent 60%),
      linear-gradient(135deg, #0b1a2b, #120f22);
    border: 1px solid rgba(150, 220, 255, 0.32);
  }
  .flakes i {
    position: absolute;
    top: -10px;
    left: var(--x);
    z-index: -1;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: #fff;
    opacity: 0.7;
    animation: fall 7s linear infinite;
    animation-delay: calc(var(--i) * -1.1s);
  }
  @keyframes fall {
    to {
      transform: translate3d(-18px, 140px, 0);
      opacity: 0;
    }
  }
  .lvl {
    display: grid;
    justify-items: center;
    flex: none;
    width: 84px;
    padding: 8px 0;
    border-radius: 18px;
    color: #06202e;
    background: linear-gradient(150deg, #e9fbff, #8fdcff 50%, #6aa8ff);
    box-shadow: 0 10px 28px rgba(106, 168, 255, 0.4), inset 0 -3px 0 rgba(0, 0, 0, 0.16);
  }
  .lvl b {
    font-size: 38px;
    line-height: 1;
  }
  .lvl small {
    font-size: 11px;
    opacity: 0.75;
  }
  .hm {
    display: grid;
    gap: 6px;
    flex: 1;
    min-width: 0;
  }
  .ht {
    font-size: 18px;
    color: #eef9ff;
  }
  .bar {
    height: 10px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.1);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    transform-origin: left;
    border-radius: inherit;
    background: linear-gradient(90deg, #8fdcff, #b685ff);
    transition: transform 0.6s var(--ease);
  }
  .xp {
    font-size: 12px;
    color: var(--ink-2);
  }
  .xp em {
    margin-left: 8px;
    font-style: normal;
    color: #ffd66b;
  }
  .take {
    flex: none;
  }
  /* ---- откуда опыт ---- */
  .src {
    display: grid;
    gap: 8px;
  }
  .lbl {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .chips {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink);
    text-align: left;
  }
  .chip span {
    display: grid;
    min-width: 0;
  }
  .chip small {
    color: var(--ink-3);
    font-size: 12px;
  }
  /* ---- дорожка ---- */
  .tracks {
    display: grid;
    grid-template-columns: 92px minmax(0, 1fr);
    gap: 8px;
  }
  .names {
    display: grid;
    grid-template-rows: 24px 1fr 1fr;
    gap: 8px;
  }
  .nm {
    grid-row: 2;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-2);
  }
  .nm.plus {
    grid-row: 3;
    color: #ffd66b;
  }
  .lane {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding-bottom: 8px;
    scroll-behavior: smooth;
    scrollbar-width: thin;
  }
  .col {
    display: grid;
    grid-template-rows: 24px auto auto;
    gap: 8px;
    flex: none;
    width: 108px;
  }
  .num {
    display: grid;
    place-items: center;
    font-size: 12px;
    color: var(--ink-3);
    border-bottom: 2px solid var(--line);
  }
  .col.reached .num {
    color: #8fdcff;
    border-color: #8fdcff;
  }
  .num.now {
    color: #06202e !important;
    background: #8fdcff;
    border-radius: 6px 6px 0 0;
    font-weight: 700;
  }
  .card {
    position: relative;
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 8px 6px;
    min-height: 132px;
    border-radius: 14px;
    background: var(--fill);
    border: 1px solid var(--line);
    transition: transform var(--t-fast) var(--ease), opacity var(--t-fast);
  }
  .card::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px var(--rc);
    opacity: 0.35;
    pointer-events: none;
  }
  .card.plus {
    background: linear-gradient(180deg, rgba(255, 214, 107, 0.09), rgba(255, 214, 107, 0.02));
    border-color: rgba(255, 214, 107, 0.28);
  }
  .card.locked .art,
  .card.needplus .art {
    opacity: 0.55;
  }
  .card.claimed .art {
    opacity: 0.45;
  }
  .card.ready {
    border-color: #8fdcff;
    box-shadow: 0 0 0 1px rgba(143, 220, 255, 0.4), 0 8px 22px rgba(80, 170, 255, 0.22);
    animation: bob 2.6s ease-in-out infinite;
  }
  .card.plus.ready {
    border-color: #ffd66b;
    box-shadow: 0 0 0 1px rgba(255, 214, 107, 0.45), 0 8px 22px rgba(242, 169, 59, 0.25);
  }
  @keyframes bob {
    50% {
      transform: translateY(-3px);
    }
  }
  .card.flash {
    animation: pop 0.6s var(--ease);
  }
  @keyframes pop {
    0% {
      transform: scale(0.9);
      opacity: 0.4;
    }
    60% {
      transform: scale(1.06);
      opacity: 1;
    }
  }
  .art {
    position: relative;
    display: grid;
    place-items: center;
    width: 60px;
    height: 60px;
  }
  .amt {
    position: absolute;
    right: -6px;
    bottom: -2px;
    padding: 0 5px;
    border-radius: 7px;
    font-size: 13px;
    background: #0e131b;
    color: #fff;
  }
  .cap {
    font-size: 11px;
    line-height: 1.2;
    color: var(--ink-2);
    text-align: center;
    min-height: 26px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 9px;
    border-radius: 99px;
    font-size: 11px;
    font-weight: 600;
  }
  .tag.ok {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .tag.go {
    color: #06202e;
    background: #8fdcff;
  }
  .card.plus .tag.go {
    background: #ffd66b;
    color: #2a1c02;
  }
  .tag.pl {
    color: #ffd66b;
    background: rgba(255, 214, 107, 0.12);
  }
  .tag.lk {
    color: var(--ink-3);
    background: rgba(255, 255, 255, 0.05);
  }
  /* ---- VORDA+ ---- */
  .plusline {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 14px;
    border-radius: var(--r2);
    text-align: left;
    color: var(--ink);
    background: linear-gradient(120deg, rgba(255, 214, 107, 0.14), rgba(167, 139, 255, 0.1));
    border: 1px solid rgba(255, 214, 107, 0.35);
  }
  .pc {
    display: grid;
    place-items: center;
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    color: #2a1c02;
    background: linear-gradient(140deg, #fff0b3, #ffd66b 45%, #f2a93b);
  }
  .pt {
    display: grid;
    gap: 2px;
    flex: 1;
  }
  .pt small {
    color: var(--ink-3);
  }
  .small {
    font-size: 12px;
  }
  @media (max-width: 640px) {
    .hero {
      flex-wrap: wrap;
    }
    .chips {
      grid-template-columns: 1fr;
    }
  }
</style>
