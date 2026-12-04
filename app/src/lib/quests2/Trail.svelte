<script lang="ts">
  // «Тропа сезона» (концепт launcher-v2.html, «Задания → Тропа»): ветка VORDA+ сверху, бесплатная снизу, посередине
  // уровни, ты и друзья. Награда: можно забрать / забрано / ещё не дошёл / ждёт VORDA+ (у бесплатного — копится, после
  // оформления забирается сразу). Всё выдаёт сайт (site/lib/battle-pass.mjs): ветка VORDA+ — только с оплаченной подпиской.
  import Icon from '../icons/Icon.svelte';
  import VordMark from '../components/VordMark.svelte';
  import ItemThumb from '../workshop/ItemThumb.svelte';
  import SkinHead from '../auth/SkinHead.svelte';
  import { RARITY, type WItem } from '../workshop/catalog';
  import { itemIndex } from '../workshop/itemIndex';
  import { call, type PassReward, type PassTier, type PassTrack, type PassView } from '../bridge';
  import { ui } from '../state/ui.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { sfx } from '../sound/audio';
  import { plural } from '../logic/text';
  import { cardState, countdown, forecast, levelProgress, skinOf, type CardState } from './logic';

  let { pass, reload, myName = null }: { pass: PassView; reload: () => Promise<void>; myName?: string | null } = $props();

  let busy = $state<string | null>(null);
  let flash = $state<Set<string>>(new Set());
  let showPlus = $state(false);
  let items = $state<Map<string, WItem>>(new Map());
  let picked = $state<{ level: number; track: PassTrack } | null>(null);
  void itemIndex().then((m) => (items = m));

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  const lp = $derived(levelProgress(pass));
  const fc = $derived(forecast(pass, now));
  const cd = $derived(countdown(pass.state === 'claim' ? pass.season.claimUntil : pass.season.end, now));
  const weekNo = $derived(Math.min(7, Math.max(1, Math.floor((now - Date.parse(pass.season.start)) / (7 * 864e5)) + 1)));
  const weeks = $derived(Math.ceil((Date.parse(pass.season.end) - Date.parse(pass.season.start)) / (7 * 864e5)));
  const plusGot = $derived(pass.claimed.filter((k) => k.startsWith('plus:')).length);
  const freeGot = $derived(pass.claimed.filter((k) => k.startsWith('free:')).length);
  const waiting = $derived(pass.waiting ?? 0);
  const dateOf = (ms: number) => new Date(ms).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', timeZone: 'Europe/Moscow' });
  const pad = (n: number) => String(n).padStart(2, '0');
  /** Друзья на тропе: по уровню, рядом с ячейкой уровня (до трёх голов на уровень). */
  const friendsAt = $derived.by(() => {
    const m = new Map<number, { nickname: string; mcName: string | null }[]>();
    for (const f of pass.friends ?? []) m.set(f.level, [...(m.get(f.level) ?? []), f]);
    return m;
  });
  const pickedTier = $derived(picked ? (pass.tiers[picked.level - 1] ?? null) : (pass.tiers[Math.min(pass.levels, pass.level + 1) - 1] ?? null));
  const pickedTrack = $derived<PassTrack>(picked?.track ?? (pass.tiers[pass.level]?.plus.kind === 'workshop_item' ? 'plus' : 'free'));
  const last = $derived(pass.tiers[pass.levels - 1]);

  const SOURCES = $derived([
    { icon: 'flag' as const, t: 'Задания недели', d: `обычное ${pass.sources.quest.common ?? 0} … мифическое ${pass.sources.quest.mythic ?? 0}`, v: pass.breakdown?.quests ?? 0, act: () => ui.open('quests') },
    { icon: 'clock' as const, t: 'Время в игре', d: `30 минут в день — ${pass.sources.playDay} опыта`, v: pass.breakdown?.play ?? 0 },
    { icon: 'snow' as const, t: 'Адвент-календарь', d: `окошко — ${pass.sources.adventDay} опыта`, v: pass.breakdown?.advent ?? 0 },
    { icon: 'friends' as const, t: 'Вдвоём с другом', d: `контракты недели — до ${pass.sources.duo ?? 1230}`, v: pass.breakdown?.duo ?? 0 },
    { icon: 'trophy' as const, t: 'Испытания', d: `финиш +${pass.sources.trialFinish ?? 300} · топ-10 % +${pass.sources.trialTop ?? 700}`, v: pass.breakdown?.trials ?? 0 },
  ]);
  const totalBase = $derived(SOURCES.reduce((s, x) => s + x.v, 0));

  function itemOf(r: PassReward): WItem | null {
    return r.item ? (items.get(r.item) ?? null) : null;
  }
  const rarityColor = (r: PassReward) => (r.rarity && r.rarity in RARITY ? RARITY[r.rarity as keyof typeof RARITY].color : 'var(--ink-3)');
  const capOf = (r: PassReward) => (r.kind === 'workshop_item' ? (r.name ?? r.title) : r.kind === 'vordy_paid' ? 'Ворды' : 'Бонусные ворды');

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
    await reload();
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
        toasts.ok(`Забрано ${got.length} ${plural(got.length, ['награда', 'награды', 'наград'])}`, pass.plusPaid ? 'Обе ветки — бесплатная и VORDA+.' : 'Вещи — в «Моих вещах», ворды — на балансе.');
        void wallet.refresh();
      } else toasts.ok('Всё уже забрано', 'Новые награды появятся с новым уровнем.');
    } else toasts.error('Не получилось', r.message);
    await reload();
  }

  // дорожка: при открытии — к текущему уровню; колесо мыши крутит вбок
  let lane = $state<HTMLElement | null>(null);
  function toMine(smooth = true) {
    const col = lane?.querySelector<HTMLElement>(`[data-level="${Math.max(1, pass.level)}"]`);
    if (lane && col) lane.scrollTo({ left: Math.max(0, col.offsetLeft - lane.clientWidth / 2 + col.clientWidth / 2), behavior: smooth ? 'smooth' : 'auto' });
  }
  $effect(() => {
    if (lane) toMine(false);
  });
  function wheel(e: WheelEvent) {
    if (!lane || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    lane.scrollLeft += e.deltaY;
    e.preventDefault();
  }
  const PlusSheet = () => import('../shell/PlusSheet.svelte');
  const label: Record<CardState, string> = { claimed: 'забрано', ready: 'можно забрать', waiting: 'ждёт VORDA+', locked: 'ещё не дошёл' };
</script>

{#if showPlus}
  {#await PlusSheet() then M}
    <M.default
      onclose={() => ((showPlus = false), void reload())}
      ontopup={(months: number, rub: number) => ((showPlus = false), void wallet.topup(rub, { plusMonths: months }))}
      onshort={(n: number) => (toasts.error('Не хватает вордов', `Пополни баланс на ${n} — и оформи VORDA+.`), (showPlus = false))}
    />
  {/await}
{/if}

{#snippet card(t: PassTier, track: PassTrack)}
  {@const r = t[track]}
  {@const st = cardState(pass, t, track)}
  {@const it = itemOf(r)}
  {@const k = `${track}:${t.level}`}
  <div class="card {track} {st}" class:flash={flash.has(k)} class:pick={picked?.level === t.level && picked?.track === track} style:--rc={rarityColor(r)}>
    <button class="art fx tight" onclick={() => (picked = { level: t.level, track })} title="{r.title} — {label[st]}" aria-label="Уровень {t.level}, {r.title}: {label[st]}">
      {#if it}
        <ItemThumb item={it} size={54} />
      {:else if r.kind === 'workshop_item'}
        <Icon name={(r.slot as 'cape') ?? 'gift'} size={26} />
      {:else}
        <VordMark size={26} /><b class="mono amt">{r.amount}</b>
      {/if}
    </button>
    <span class="cap">{capOf(r)}</span>
    {#if st === 'claimed'}
      <span class="st ok"><Icon name="check" size={12} />забрано</span>
    {:else if st === 'ready'}
      <button class="st go fx tight" disabled={busy !== null} onclick={() => claim(t, track)}>{busy === k ? '…' : 'Забрать'}</button>
    {:else if st === 'waiting'}
      <button class="st wait fx tight" onclick={() => (showPlus = true)} title="Оформи VORDA+ — и заберёшь"><Icon name="lock" size={11} />ждёт</button>
    {:else}
      <span class="st lk"><Icon name="lock" size={11} /></span>
    {/if}
  </div>
{/snippet}

<div class="trail">
  <div class="main">
    <section class="top in" style:--i={0}>
      <div class="lvl">
        <span class="sq disp" aria-label="Уровень {pass.level}">{pass.level}</span>
        <div class="xp">
          <div class="r"><span>Уровень <b>{pass.level}</b> из {pass.levels}</span><span class="mono"><b>{lp.inLevel}</b> / {pass.xpPerLevel}</span></div>
          <div class="bar"><i style:--p="{lp.pct}%"></i></div>
          <div class="r sm">
            {#if pass.level >= pass.levels}<span>Тропа пройдена</span>{:else}<span>до {pass.level + 1} уровня — <b>{lp.toNext}</b> опыта</span>{/if}
            {#if pass.xpBoost}<span class="plusc">+{pass.xpBoost}% с VORDA+</span>{/if}
          </div>
        </div>
      </div>
      <div class="season">
        <span class="lbl">Сезон «{pass.season.title}» · неделя {weekNo} из {weeks}</span>
        <span class="cd mono"><b>{cd.d}</b><small>дн</small> {pad(cd.h)}:{pad(cd.m)}:{pad(cd.s)}</span>
        <span class="sub">{pass.state === 'claim' ? 'осталось забрать награды' : pass.state === 'soon' ? 'до начала сезона' : 'до конца сезона'}</span>
      </div>
      {#if pass.plusPaid}
        <span class="both"><Icon name="crown" size={14} />VORDA+ · обе ветки</span>
      {:else if waiting}
        <button class="both wait fx" onclick={() => (showPlus = true)}><Icon name="crown" size={14} />Ждут {waiting} {plural(waiting, ['награда', 'награды', 'наград'])} VORDA+</button>
      {/if}
      <button class="all fx" disabled={!pass.ready || busy !== null} onclick={claimAll}>
        <Icon name="gift" size={17} />{busy === 'all' ? 'Забираю…' : 'Забрать всё'}{#if pass.ready}<span class="n mono">{pass.ready}</span>{/if}
      </button>
    </section>

    <section class="road in" style:--i={1} aria-label="Тропа — {pass.levels} уровней">
      <header>
        <b>Тропа · {pass.levels} уровней</b>
        <span class="leg"><i class="dot go"></i>можно забрать</span>
        <span class="leg"><Icon name="check" size={12} />забрано</span>
        <span class="leg"><Icon name="lock" size={11} />ещё не дошёл</span>
        {#if !pass.plusPaid}<span class="leg wait"><i class="dot wt"></i>ждёт VORDA+</span>{/if}
        <span class="grow"></span>
        <span class="hint">тяни мышью или колесом</span>
        <button class="btn sm glass fx" onclick={() => toMine()}><Icon name="user" size={14} />К моему уровню</button>
      </header>
      <div class="rows">
        <div class="side">
          <div class="sd plus"><span class="tt"><Icon name="crown" size={15} />VORDA+</span><span>забрано {plusGot} из {pass.levels}</span><span class="m">{pass.plusPaid ? `твоя ветка до ${dateOf(Date.parse(pass.season.end) - 1)}` : 'видна целиком, копится'}</span></div>
          <div class="sd mid"></div>
          <div class="sd"><span class="tt">Бесплатно</span><span>забрано {freeGot} из {pass.levels}</span><span class="m">доступна всем</span></div>
        </div>
        <div class="lane" bind:this={lane} onwheel={wheel} role="list" aria-label="Уровни тропы">
          <div class="path" style:--done="{(Math.min(pass.level, pass.levels) / pass.levels) * 100}%"></div>
          {#each pass.tiers as t (t.level)}
            {@const fr = friendsAt.get(t.level) ?? []}
            <div class="col" class:reached={t.level <= pass.level} data-level={t.level} role="listitem">
              {@render card(t, 'plus')}
              <div class="node" class:now={t.level === pass.level}>
                <span class="num mono">{t.level}</span>
                {#if t.level === pass.level}
                  <span class="me" title="Ты здесь"><SkinHead name={myName ?? 'Ты'} url={skinOf(myName)} size={20} /><span class="mono">Ты · {lp.inLevel}/{pass.xpPerLevel}</span></span>
                {/if}
                {#if fr.length}
                  <span class="fr" title={fr.map((f) => `${f.nickname} — ${t.level} уровень`).join('\n')}>{#each fr.slice(0, 3) as f (f.nickname)}<SkinHead name={f.nickname} url={skinOf(f.mcName)} size={16} />{/each}</span>
                {/if}
              </div>
              {@render card(t, 'free')}
            </div>
          {/each}
        </div>
      </div>
    </section>

    <section class="below in" style:--i={2}>
      {#if pickedTier}
        {@const r = pickedTier[pickedTrack]}
        {@const it = itemOf(r)}
        {@const st = cardState(pass, pickedTier, pickedTrack)}
        <div class="pickd" style:--rc={rarityColor(r)}>
          <span class="big">{#if it}<ItemThumb item={it} size={96} live />{:else if r.kind === 'workshop_item'}<Icon name={(r.slot as 'cape') ?? 'gift'} size={40} />{:else}<VordMark size={44} shine />{/if}</span>
          <div class="pt">
            <span class="lbl">Уровень {pickedTier.level} · {pickedTrack === 'plus' ? 'ветка VORDA+' : 'бесплатная ветка'}</span>
            <b class="disp">{r.title}</b>
            {#if r.rarity && r.rarity in RARITY}<span class="rar">{RARITY[r.rarity as keyof typeof RARITY].name}</span>{/if}
            <span class="stt {st}">{label[st]}</span>
            {#if st === 'locked' && pickedTier.level > pass.level}
              {@const need = pickedTier.level * pass.xpPerLevel - pass.xp}
              <span class="m">Ещё {need} опыта{fc.perDay > 0 ? ` — примерно ${Math.max(1, Math.ceil(need / fc.perDay))} ${plural(Math.max(1, Math.ceil(need / fc.perDay)), ['день', 'дня', 'дней'])} в твоём темпе` : ''}.</span>
            {:else if st === 'waiting'}
              <span class="m">Уровень пройден — награда ждёт. Оформишь VORDA+ — заберёшь её и все остальные «ждёт» сразу.</span>
            {/if}
          </div>
        </div>
      {/if}
      <div class="final">
        <span class="lbl">Финал сезона · {pass.levels} уровень</span>
        <div class="fins">
          {#each ['free', 'plus'] as const as tr (tr)}
            {@const r = last[tr]}
            {@const it = itemOf(r)}
            <span class="fin" style:--rc={rarityColor(r)}>{#if it}<ItemThumb item={it} size={40} />{:else}<Icon name="gift" size={22} />{/if}<span><b>{r.name ?? r.title}</b><small>{tr === 'plus' ? 'VORDA+' : 'бесплатно'}</small></span></span>
          {/each}
        </div>
        <p class="fc">
          {#if pass.level >= pass.levels}
            <Icon name="check" size={14} /><b>Тропа пройдена.</b> Забери финальные награды до {dateOf(Date.parse(pass.season.claimUntil) - 1)}.
          {:else if fc.perDay <= 0}
            <Icon name="info" size={14} />Опыт этой недели ещё не набран — начни с заданий недели или контракта «Вдвоём».
          {:else if fc.onTrack && fc.reach}
            <Icon name="bolt" size={14} /><b>Успеваешь.</b> Твой темп — {(fc.perDay * 7 / pass.xpPerLevel).toFixed(1).replace('.', ',')} уровня в неделю: {pass.levels}-й будет около {dateOf(fc.reach)}, за {Math.round(fc.spare)} {plural(Math.round(fc.spare), ['день', 'дня', 'дней'])} до конца сезона.
          {:else}
            <Icon name="alert" size={14} /><b>В этом темпе — {fc.levelAtEnd} уровень к концу сезона.</b> Чтобы дойти до {pass.levels}-го, нужно ~{Math.ceil((pass.levels * pass.xpPerLevel - pass.xp) / Math.max(1, fc.daysToEnd))} опыта в день.
          {/if}
        </p>
      </div>
    </section>
  </div>

  <aside class="aside in" style:--i={1}>
    <div class="ah"><b>Откуда опыт</b><span class="lbl">уровень = {pass.xpPerLevel}</span></div>
    <ul class="src">
      {#each SOURCES as s (s.t)}
        <li>
          <button class="srow fx" disabled={!s.act} onclick={() => s.act?.()}>
            <span class="si"><Icon name={s.icon} size={16} /></span>
            <span class="st2"><b>{s.t}</b><small>{s.d}</small></span>
            <span class="sv mono">{s.v.toLocaleString('ru-RU')}</span>
          </button>
          <span class="sb"><i style:--p="{totalBase ? (s.v / totalBase) * 100 : 0}%"></i></span>
        </li>
      {/each}
      <li class="boost">
        <span class="si"><Icon name="crown" size={16} /></span>
        <span class="st2"><b>VORDA+</b><small>+20 % ко всему опыту сезона</small></span>
        <span class="sv mono">{pass.xpBoost ? '×1,2' : '—'}</span>
      </li>
    </ul>
    <div class="week"><span class="lbl">За 7 дней</span><b class="mono">+{(pass.weekXp ?? 0).toLocaleString('ru-RU')}</b><span>опыта · {(fc.perDay).toFixed(0)} в день</span></div>
    <button class="btn glass fx wq" onclick={() => ui.open('quests')}><Icon name="quest" size={15} />Задания недели</button>
    {#if !pass.plusPaid}
      <div class="promo">
        <b><Icon name="crown" size={15} />VORDA+ до {dateOf(Date.parse(pass.season.end) - 1)}</b>
        <span>Обе ветки и +20 % опыта.{waiting ? ` ${waiting} ${plural(waiting, ['награда', 'награды', 'наград'])} заберёшь сразу.` : ''} Вещи остаются навсегда, даже если не продлишь.</span>
        <button class="btn sm primary fx" onclick={() => (showPlus = true)}>Оформить VORDA+</button>
      </div>
    {/if}
  </aside>
</div>

<style>
  .trail {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: var(--s4);
    min-height: 0;
    height: 100%;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
    min-width: 0;
    min-height: 0;
    overflow: auto;
    padding-bottom: var(--s4);
  }
  .main > :global(*) {
    flex-shrink: 0;
  }
  .in {
    animation: rise 0.42s var(--ease) both;
    animation-delay: calc(var(--i) * 60ms);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translate3d(0, 8px, 0);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .in {
      animation-duration: 0.2s;
    }
    @keyframes rise {
      from {
        opacity: 0;
      }
    }
  }
  section,
  .aside {
    background: var(--bg-2);
    border-radius: var(--r3);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--s5);
    padding: var(--s4);
  }
  .lvl {
    display: flex;
    gap: var(--s3);
    align-items: center;
    min-width: 280px;
  }
  .sq {
    width: 58px;
    height: 58px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    font-size: 24px;
    color: var(--ac-ink);
    background: linear-gradient(160deg, #ffbd8a, var(--ac));
    box-shadow: 0 6px 18px -6px color-mix(in srgb, var(--ac) 70%, transparent);
    flex: none;
  }
  .xp {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .r {
    display: flex;
    justify-content: space-between;
    gap: var(--s2);
  }
  .r b {
    color: var(--ink);
  }
  .r.sm {
    font-size: 11.5px;
  }
  .plusc {
    color: var(--warn);
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    width: var(--p);
    border-radius: inherit;
    background: linear-gradient(90deg, #ffbd8a, var(--ac));
    transition: width 0.6s var(--ease);
  }
  .season {
    margin-right: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cd {
    font-size: 22px;
    font-weight: 700;
    letter-spacing: 0.02em;
  }
  .cd small {
    font-size: 12px;
    color: var(--ink-4);
    margin: 0 4px 0 2px;
  }
  .sub {
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .both {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 12px;
    border-radius: 999px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--warn);
    background: var(--warn-soft);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--warn) 30%, transparent);
  }
  button.both:hover {
    background: color-mix(in srgb, var(--warn) 22%, transparent);
  }
  .all {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 13px 20px;
    border-radius: 14px;
    font-weight: 700;
    font-size: 14.5px;
    color: var(--ac-ink);
    background: var(--ac);
    box-shadow: 0 8px 22px -10px var(--ac);
    transition: transform var(--t-micro) var(--ease), filter var(--t-micro);
  }
  .all:hover:not(:disabled) {
    filter: brightness(1.06);
  }
  .all:active:not(:disabled) {
    transform: scale(0.98);
  }
  .all:disabled {
    opacity: 0.5;
  }
  .all .n {
    min-width: 22px;
    padding: 1px 6px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.16);
    font-size: 12px;
  }
  .road {
    padding: var(--s3) var(--s4) var(--s4);
  }
  .road header {
    display: flex;
    align-items: center;
    gap: var(--s4);
    font-size: 12px;
    color: var(--ink-3);
    margin-bottom: var(--s3);
  }
  .road header b {
    color: var(--ink);
    font-size: 14px;
  }
  .leg {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .dot {
    width: 9px;
    height: 9px;
    border-radius: 3px;
  }
  .dot.go {
    background: var(--ok);
  }
  .dot.wt {
    background: var(--warn);
  }
  .grow {
    flex: 1;
  }
  .hint {
    color: var(--ink-4);
  }
  .rows {
    display: flex;
    gap: var(--s2);
  }
  .side {
    display: grid;
    grid-template-rows: 1fr 66px 1fr;
    width: 118px;
    flex: none;
  }
  .sd {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
    font-size: 11px;
    color: var(--ink-4);
  }
  .sd .tt {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 14px;
    font-weight: 700;
    color: var(--ink);
  }
  .sd.plus .tt {
    color: var(--warn);
  }
  .sd .m {
    line-height: 1.3;
  }
  .lane {
    position: relative;
    display: flex;
    gap: 10px;
    overflow-x: auto;
    overflow-y: hidden;
    padding: 4px 4px 10px;
    scrollbar-width: thin;
    border-radius: var(--r2);
    background:
      radial-gradient(60% 40% at 20% 0%, rgba(107, 224, 196, 0.1), transparent 70%),
      radial-gradient(50% 35% at 75% 0%, rgba(143, 108, 250, 0.1), transparent 70%),
      radial-gradient(120% 70% at 50% 50%, rgba(91, 198, 250, 0.07), transparent 70%),
      linear-gradient(180deg, rgba(242, 163, 108, 0.04), transparent 40%, rgba(107, 224, 196, 0.04));
  }
  .path {
    position: absolute;
    left: 0;
    top: calc(50% - 9px);
    height: 4px;
    width: calc(30 * 106px);
    background: linear-gradient(90deg, var(--ac) var(--done), var(--fill-2) var(--done));
    border-radius: 2px;
    opacity: 0.55;
    pointer-events: none;
  }
  .col {
    position: relative;
    display: grid;
    grid-template-rows: 1fr 66px 1fr;
    gap: 0;
    width: 96px;
    flex: none;
  }
  .node {
    position: relative;
    display: grid;
    place-items: center;
  }
  .num {
    width: 34px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 700;
    background: var(--bg-3);
    box-shadow: inset 0 0 0 1px var(--line-2);
    color: var(--ink-3);
  }
  .reached .num {
    color: var(--ink);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .node.now .num {
    background: var(--ac);
    color: var(--ac-ink);
    box-shadow: 0 0 0 4px var(--ac-soft);
  }
  .me {
    position: absolute;
    top: 44px;
    left: 50%;
    transform: translateX(-50%);
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 6px 2px 2px;
    border-radius: 999px;
    font-size: 10px;
    white-space: nowrap;
    background: var(--glass-solid);
    box-shadow: inset 0 0 0 1px var(--ac-line);
    z-index: 2;
  }
  .fr {
    position: absolute;
    top: 2px;
    right: 2px;
    display: inline-flex;
  }
  .fr :global(.head + .head) {
    margin-left: -5px;
  }
  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 8px 6px;
    margin: 4px 0;
    border-radius: var(--r2);
    background: var(--bg-3);
    box-shadow: inset 0 0 0 1px var(--line);
    transition: transform var(--t-el) var(--ease), box-shadow var(--t-el);
  }
  .card.plus {
    background: linear-gradient(180deg, color-mix(in srgb, var(--warn) 7%, var(--bg-3)), var(--bg-3));
  }
  .card.ready {
    box-shadow: inset 0 0 0 1.5px var(--ok), 0 6px 18px -10px var(--ok);
  }
  .card.waiting {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--warn) 45%, transparent);
  }
  .card.locked .art,
  .card.locked .cap {
    opacity: 0.45;
  }
  .card.claimed .art {
    opacity: 0.6;
  }
  .card.pick {
    box-shadow: inset 0 0 0 2px var(--rc), 0 0 0 3px color-mix(in srgb, var(--rc) 20%, transparent);
  }
  .card.flash {
    animation: pop 0.6s var(--ease);
  }
  @keyframes pop {
    40% {
      transform: scale(1.06);
    }
  }
  .art {
    position: relative;
    display: grid;
    place-items: center;
    width: 64px;
    height: 58px;
    border-radius: 10px;
    background: radial-gradient(70% 70% at 50% 40%, color-mix(in srgb, var(--rc) 22%, transparent), transparent);
    color: var(--rc);
  }
  .art .amt {
    position: absolute;
    bottom: 2px;
    right: 6px;
    font-size: 13px;
    color: var(--ink);
  }
  .cap {
    font-size: 10.5px;
    color: var(--ink-3);
    text-align: center;
    line-height: 1.2;
    max-width: 86px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .st {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-width: 70px;
    height: 24px;
    padding: 0 8px;
    border-radius: 8px;
    font-size: 11px;
    font-weight: 600;
  }
  .st.ok {
    color: var(--ok);
  }
  .st.go {
    background: var(--ok);
    color: #062019;
  }
  .st.go:hover:not(:disabled) {
    filter: brightness(1.08);
  }
  .st.wait {
    color: var(--warn);
    background: var(--warn-soft);
  }
  .st.lk {
    color: var(--ink-4);
  }
  .below {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
    gap: var(--s4);
    padding: var(--s4);
  }
  .pickd {
    display: flex;
    gap: var(--s4);
    align-items: center;
  }
  .big {
    width: 120px;
    height: 120px;
    display: grid;
    place-items: center;
    border-radius: var(--r3);
    background: radial-gradient(70% 70% at 50% 40%, color-mix(in srgb, var(--rc) 26%, transparent), var(--bg-3));
    color: var(--rc);
    flex: none;
  }
  .pt {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .pt .disp {
    font-size: 19px;
    line-height: 1.2;
  }
  .rar {
    font-size: 12px;
    color: var(--rc);
  }
  .stt {
    align-self: flex-start;
    font-size: 11.5px;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--fill);
    color: var(--ink-3);
  }
  .stt.ready {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .stt.waiting {
    color: var(--warn);
    background: var(--warn-soft);
  }
  .m {
    font-size: 12px;
    color: var(--ink-3);
    line-height: 1.4;
  }
  .final {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
  .fins {
    display: flex;
    gap: var(--s2);
  }
  .fin {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px;
    border-radius: var(--r2);
    background: var(--bg-3);
    color: var(--rc);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .fin span {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .fin b {
    font-size: 12px;
    color: var(--ink);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fin small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .fc {
    margin: 0;
    font-size: 12.5px;
    color: var(--ink-3);
    line-height: 1.45;
  }
  .fc :global(svg) {
    vertical-align: -2px;
    margin-right: 4px;
    color: var(--ok);
  }
  .fc b {
    color: var(--ink);
  }
  .aside {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
    padding: var(--s4);
    overflow: auto;
    min-height: 0;
  }
  .ah {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .src {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .src li {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .srow,
  .boost {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px 4px;
    border-radius: 10px;
    text-align: left;
  }
  .srow:not(:disabled):hover {
    background: var(--fill);
  }
  .si {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: var(--fill);
    color: var(--ink-2);
    flex: none;
  }
  .st2 {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .st2 b {
    font-size: 13px;
  }
  .st2 small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .sv {
    font-size: 13px;
    font-weight: 700;
    color: var(--ac);
  }
  .sb {
    height: 3px;
    margin-left: 44px;
    border-radius: 2px;
    background: var(--fill);
    overflow: hidden;
  }
  .sb i {
    display: block;
    height: 100%;
    width: var(--p);
    background: var(--ac-line);
  }
  .src li.boost {
    flex-direction: row;
  }
  .boost .si {
    color: var(--warn);
  }
  .week {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--bg-3);
    font-size: 12px;
    color: var(--ink-3);
  }
  .week b {
    font-size: 16px;
    color: var(--ok);
  }
  .wq {
    justify-content: center;
  }
  .promo {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    border-radius: var(--r2);
    font-size: 12px;
    color: var(--ink-3);
    line-height: 1.4;
    background: linear-gradient(160deg, color-mix(in srgb, var(--warn) 12%, var(--bg-3)), var(--bg-3));
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--warn) 28%, transparent);
  }
  .promo b {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--warn);
    font-size: 13px;
  }
  .promo .btn {
    align-self: flex-start;
  }
</style>
