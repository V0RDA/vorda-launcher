<script lang="ts">
  // «Вдвоём» (концепт launcher-v2.html, «Задания → Вдвоём»): без связки — выбор напарника на неделю из друзей;
  // со связкой — пять контрактов, которые нельзя сделать одному, одна полоска на двоих, вклад каждого, статус напарника
  // и общая награда. Засчитывает только сайт (site/lib/duo.mjs) по проверяемым данным: присутствие и вход по VORDA Link,
  // подарки, парные сигналы мода от ОБОИХ. Лаунчер только показывает и нажимает кнопки.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import Avatar from '../components/Avatar.svelte';
  import { call, type AvatarId, type DuoCandidate, type DuoPerson, type DuoView } from '../bridge';
  import { go } from '../state/router.svelte';
  import { app } from '../state/app.svelte';
  import { ui } from '../state/ui.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { plural } from '../logic/text';
  import { contractNote, contractShare, countdown, duoPct } from './logic';

  let { duo, reload }: { duo: DuoView; reload: () => Promise<void> } = $props();

  let busy = $state<string | null>(null);
  let q = $state('');
  let filter = $state<'looking' | 'past' | 'all'>('all');
  let pickedId = $state<string | null>(null);

  const ICON: Record<string, IconName> = { home: 'home', swords: 'sword', clock: 'clock', gift: 'gift', music: 'dance' };
  const av = (p: DuoPerson) => (p.avatar ?? 'traveler') as AvatarId;
  const dayRange = $derived.by(() => {
    const s = new Date(duo.week + 'T00:00:00Z'), e = new Date(Date.parse(duo.week + 'T00:00:00Z') + 6 * 864e5);
    const f = (d: Date, m: boolean) => d.toLocaleDateString('ru-RU', { day: 'numeric', ...(m ? { month: 'long' } : {}), timeZone: 'UTC' });
    return s.getUTCMonth() === e.getUTCMonth() ? `${f(s, false)}–${f(e, true)}` : `${f(s, true)} – ${f(e, true)}`;
  });
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(t);
  });
  const left = $derived(countdown(duo.weekEnd, now));

  const cands = $derived.by(() => {
    const s = q.trim().toLowerCase();
    return duo.candidates.filter((c) => (!s || c.nickname.toLowerCase().includes(s)) && (filter === 'all' || (filter === 'looking' ? c.looking : c.pastWeeks > 0)));
  });
  const picked = $derived<DuoCandidate | null>(duo.candidates.find((c) => c.id === pickedId) ?? duo.candidates.find((c) => c.looking && !c.busy) ?? null);
  const statusOf = (p: DuoPerson) => (p.hosting ? 'в игре · открыт мир' : p.playing ? 'в игре' : 'не в игре');

  async function act(key: string, run: () => Promise<{ ok: true } | { ok: false; code: string; message: string }>, ok?: [string, string?]) {
    busy = key;
    const r = await run().catch(() => ({ ok: false as const, code: 'error', message: 'Нет связи с сайтом. Попробуй ещё раз.' }));
    busy = null;
    if (r.ok) {
      if (ok) (sfx('ready'), toasts.ok(ok[0], ok[1]));
    } else toasts.error('Не получилось', r.message);
    await reload();
  }
  const invite = (c: DuoCandidate) => act('invite', () => call('duo_invite', { friendId: c.id }), [`Предложение отправлено: ${c.nickname}`, 'Друг ответит в течение суток.']);
  const answer = (id: string, accept: boolean, name: string) => act('answer', () => call('duo_answer', { id, accept }), accept ? [`Связка недели: ты + ${name}`, 'Пять контрактов ждут вас обоих.'] : undefined);
  const claim = () => act('claim', () => call('duo_claim'), [duo.final.title, 'Награда в «Моих вещах», опыт — на Тропе сезона.']);

  const pct = $derived(duo.pair ? duoPct(duo.contracts) : 0);
  const FEED: Record<string, (v: number, who: string) => string> = {
    blocks: (v, w) => `${w} поставил(а) ${v} ${plural(v, ['блок', 'блока', 'блоков'])} в общем мире`,
    boss: (_, w) => `${w}: победа над боссом`,
    dance: (_, w) => `${w} танцует рядом`,
  };
  const ago = (iso: string) => {
    const m = Math.max(0, Math.round((now - Date.parse(iso)) / 60000));
    return m < 60 ? `${m} мин назад` : m < 1440 ? `${Math.round(m / 60)} ч назад` : new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
  };
</script>

{#if !duo.pair}
  <div class="pick">
    <div class="pl in" style:--i={0}>
      <span class="lbl">Новая неделя · {dayRange}</span>
      <h2 class="disp">Выбери напарника на неделю</h2>
      <p class="lead">Пять общих контрактов, одна полоска на двоих и награда, которую получаете оба. Засчитывается только то, что вы делаете вместе.</p>
      <ol class="steps">
        <li class="on"><span>1</span>Выбираешь напарника</li>
        <li class:on={!!duo.outgoing}><span>2</span>Он соглашается</li>
        <li><span>3</span>Неделя контрактов</li>
      </ol>

      {#each duo.incoming as inv (inv.id)}
        <div class="incoming">
          <Avatar id={av(inv.from)} user={inv.from.id} size={36} />
          <span class="it"><b>{inv.from.nickname}</b> зовёт тебя в связку на неделю</span>
          <button class="btn sm primary fx" disabled={busy !== null} onclick={() => answer(inv.id, true, inv.from.nickname)}><Icon name="check" size={14} />Согласиться</button>
          <button class="btn sm glass fx" disabled={busy !== null} onclick={() => answer(inv.id, false, inv.from.nickname)}>Отказаться</button>
        </div>
      {/each}

      <div class="bar2">
        <label class="search"><Icon name="search" size={15} /><input placeholder="Ник друга" bind:value={q} /></label>
        <button class="chip fx" class:on={filter === 'looking'} onclick={() => (filter = filter === 'looking' ? 'all' : 'looking')}>Ищут напарника <b>{duo.candidates.filter((c) => c.looking).length}</b></button>
        <button class="chip fx" class:on={filter === 'past'} onclick={() => (filter = filter === 'past' ? 'all' : 'past')}>Были связкой <b>{duo.candidates.filter((c) => c.pastWeeks > 0).length}</b></button>
        <button class="chip fx" class:on={filter === 'all'} onclick={() => (filter = 'all')}>Все друзья <b>{duo.candidates.length}</b></button>
        <span class="grow"></span>
        <button class="chip fx" class:on={duo.looking} disabled={busy !== null} onclick={() => act('look', () => call('duo_looking', { on: !duo.looking }))}><Icon name={duo.looking ? 'check' : 'flag'} size={13} />Я ищу напарника</button>
      </div>

      {#if !duo.candidates.length}
        <div class="empty"><Icon name="friends" size={22} /><span>Напарник — это друг VORDA. Добавь друзей, и они появятся здесь.</span><button class="btn sm glass fx" onclick={() => go({ name: 'friends' })}>К друзьям</button></div>
      {:else}
        <div class="grid">
          {#each cands as c (c.id)}
            <button class="cc fx" class:sel={picked?.id === c.id} class:busy={c.busy} disabled={c.busy} onclick={() => (pickedId = c.id)}>
              <span class="ch">
                <Avatar id={av(c)} user={c.id} size={40} ring={c.playing ? 'ok' : null} />
                <span class="cn"><b>{c.nickname}</b><small>{statusOf(c)}</small></span>
                <span class="radio" aria-hidden="true">{#if picked?.id === c.id}<Icon name="check" size={13} />{/if}</span>
              </span>
              <span class="tags">
                {#if c.busy}<span class="tag warn">Уже в связке на эту неделю</span>{/if}
                {#if c.looking && !c.busy}<span class="tag ok">Ищет напарника</span>{/if}
                {#if c.pastWeeks}<span class="tag">Были связкой {c.pastWeeks} {plural(c.pastWeeks, ['неделю', 'недели', 'недель'])}</span>{/if}
              </span>
            </button>
          {/each}
        </div>
      {/if}

      <div class="why">
        <div><b><Icon name="link" size={14} />Только вместе</b><span>Контракт засчитывается, когда вы оба в одном мире VORDA — через VORDA Link или сервер.</span></div>
        <div><b><Icon name="gauge" size={14} />Одна полоска</b><span>Видно вклад каждого: кто уже сделал свою часть, а кого ждём.</span></div>
        <div><b><Icon name="gift" size={14} />Награда обоим</b><span>Парный танец и опыт Тропы — каждому, без деления.</span></div>
      </div>
    </div>

    <aside class="pr in" style:--i={1}>
      <div class="duo2">
        <span class="fig"><Avatar id={app.account?.avatar ?? 'traveler'} user={app.account?.id ?? null} size={64} /><small>Ты</small></span>
        <svg class="arc" viewBox="0 0 100 40" aria-hidden="true"><path d="M5 34 Q50 -6 95 34" /></svg>
        <span class="fig">{#if picked}<Avatar id={av(picked)} user={picked.id} size={64} /><small>{picked.nickname}</small>{:else}<span class="q">?</span><small>напарник</small>{/if}</span>
      </div>
      <span class="lbl">Связка на {dayRange}</span>
      <b class="disp pn">Ты + {picked?.nickname ?? '…'}</b>
      <div class="lh"><span class="lbl">Контракты недели</span><span class="lbl">одни на всех пар</span></div>
      <ul class="cl">
        {#each duo.contracts as c (c.id)}
          <li><span class="ci"><Icon name={ICON[c.icon] ?? 'flag'} size={14} /></span><span>{c.title}</span><small>+{c.xp} опыта</small></li>
        {/each}
      </ul>
      <div class="rw"><Icon name="dance" size={18} /><span><span class="lbl">Награда связки — обоим</span><b>{duo.final.title}</b><small>и +{duo.final.xp} опыта Тропы каждому за все пять</small></span></div>
      {#if duo.outgoing}
        <div class="sent"><Icon name="clock" size={15} /><span>Ждём ответа от <b>{duo.outgoing.to.nickname}</b> — до {new Date(duo.outgoing.expiresAt).toLocaleString('ru-RU', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</span>
          <button class="btn sm glass fx" disabled={busy !== null} onclick={() => act('cancel', () => call('duo_cancel', { id: duo.outgoing!.id }))}>Отменить</button></div>
      {:else}
        <button class="go fx" disabled={!picked || picked.busy || busy !== null} onclick={() => picked && invite(picked)}><Icon name="link" size={16} />{busy === 'invite' ? 'Отправляю…' : `Предложить связку${picked ? ' ' + picked.nickname : ''}`}</button>
      {/if}
      <span class="note">Ответ — в течение суток · сменить можно только со следующей недели</span>
    </aside>
  </div>
{:else}
  {@const p = duo.pair}
  <div class="week">
    <aside class="wl in" style:--i={0}>
      <div class="duo2 tall">
        <span class="fig"><Avatar id={app.account?.avatar ?? 'traveler'} user={app.account?.id ?? null} size={72} /><small>Ты</small></span>
        <svg class="arc" viewBox="0 0 100 40" aria-hidden="true"><path d="M5 34 Q50 -6 95 34" /></svg>
        <span class="fig"><Avatar id={av(p.partner)} user={p.partner.id} size={72} ring={p.partner.playing ? 'ok' : null} /><small class:live={p.partner.playing}>{p.partner.nickname}{p.partner.playing ? ' · в игре' : ''}</small></span>
      </div>
      <div class="mate" class:on={p.partner.playing}>
        <Avatar id={av(p.partner)} user={p.partner.id} size={34} />
        <span><b>{p.partner.nickname}</b><small>{p.together ? 'вы сейчас в одном мире' : statusOf(p.partner)}</small></span>
        {#if p.partner.hosting && !p.together}<button class="btn sm primary fx" onclick={() => go({ name: 'friends' })}><Icon name="play" size={13} />Зайти</button>{/if}
      </div>
      <div class="stats">
        <div><b class="mono">{Math.floor(p.minutes / 60)} ч {p.minutes % 60} мин</b><small>вместе на этой неделе</small></div>
        <div><b class="mono">{duo.history.filter((h) => h.partner.id === p.partner.id).length + 1}-я неделя</b><small>вы — связка</small></div>
      </div>
      <button class="btn glass fx" onclick={() => ui.open('gifts')}><Icon name="gift" size={15} />Подарить {p.partner.nickname}</button>
    </aside>

    <section class="wc in" style:--i={1}>
      <div class="wh">
        <span class="lbl">Связка недели · {dayRange}</span>
        <span class="left"><Icon name="clock" size={13} />до конца недели <b class="mono">{left.d} д {left.h} ч</b></span>
      </div>
      <h2 class="disp">Ты + {p.partner.nickname}</h2>
      <div class="total">
        <span class="lbl">Общая полоска</span>
        <span class="tp"><b class="disp">{pct}%</b><small>готово {duo.total?.done ?? 0} из {duo.total?.of ?? 5}</small></span>
        <span class="segs" aria-hidden="true">{#each duo.contracts as c (c.id)}<i class:done={c.done} style:--p="{contractShare(c) * 100}%"></i>{/each}</span>
        <span class="fin" class:ready={duo.reward?.ready}><Icon name="dance" size={18} /><span><small>За все 5 · обоим</small><b>{duo.final.title}</b><small>+{duo.final.xp} опыта Тропы</small></span></span>
      </div>
      {#if duo.reward?.ready}
        <button class="go fx" disabled={busy !== null} onclick={claim}><Icon name="gift" size={16} />Забрать награду связки</button>
      {:else if duo.reward?.claimed}
        <span class="claimed"><Icon name="check" size={14} />Награда связки забрана</span>
      {/if}
      <ul class="ct">
        {#each duo.contracts as c (c.id)}
          {@const note = contractNote(c, p.partner.nickname)}
          <li class:done={c.done}>
            <span class="cic">{#if c.done}<Icon name="check" size={18} />{:else}<Icon name={ICON[c.icon] ?? 'flag'} size={18} />{/if}</span>
            <div class="cb">
              <div class="cr"><b>{c.title}</b>{#if note}<span class="tag" class:ok={c.done}>{note}</span>{/if}</div>
              <p>{c.text}</p>
              {#if c.shared}
                <span class="two"><span class="sbar"><i style:--p="{Math.min(100, ((c.me ?? 0) / c.goal) * 100)}%"></i></span><small class="mono">{c.me ?? 0} / {c.goal} {c.unit}</small></span>
              {:else}
                <span class="two">
                  <span class="who">Ты <b class="mono">{c.me ?? 0}/{c.goal}</b></span><span class="sbar me"><i style:--p="{Math.min(100, ((c.me ?? 0) / c.goal) * 100)}%"></i></span>
                  <span class="who">{p.partner.nickname} <b class="mono">{c.partner ?? 0}/{c.goal}</b></span><span class="sbar"><i style:--p="{Math.min(100, ((c.partner ?? 0) / c.goal) * 100)}%"></i></span>
                </span>
              {/if}
            </div>
            <span class="xp mono">+{c.xp}<small>опыта</small></span>
          </li>
        {/each}
      </ul>
    </section>

    <aside class="wr in" style:--i={2}>
      <span class="lbl">Лента связки</span>
      {#if duo.feed?.length}
        <ul class="feed">
          {#each duo.feed as f, k (k)}
            <li><span class="fd" class:me={f.who === 'me'}></span><span>{(FEED[f.kind] ?? ((_, w) => w))(f.value, f.who === 'me' ? 'Ты' : p.partner.nickname)}<small>{ago(f.at)}</small></span></li>
          {/each}
        </ul>
      {:else}
        <p class="m">Пока пусто: зайдите в один мир — и события появятся здесь.</p>
      {/if}
      <div class="how">
        <b><Icon name="shield" size={14} />Как засчитывается</b>
        <span>Сайт сам видит, что вы в одном мире: ты вошёл к напарнику через VORDA Link (или он к тебе), и вы оба в игре. Минуты считает он же. Босса и танец мод VORDA Nexus отмечает у обоих — засчитывается, только если совпало. Подарок — через «Подарки».</span>
      </div>
      {#if duo.history.length}
        <span class="lbl">Прошлые связки</span>
        <ul class="hist">
          {#each duo.history as h (h.week)}
            <li><Avatar id={av(h.partner)} user={h.partner.id} size={24} /><span>{h.partner.nickname}</span><small class:ok={h.done === 5}>{h.done} из 5</small></li>
          {/each}
        </ul>
      {/if}
    </aside>
  </div>
{/if}

<style>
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
  }
  .pick {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: var(--s4);
    height: 100%;
    min-height: 0;
  }
  .pl,
  .wc {
    overflow: auto;
    min-height: 0;
    padding: var(--s2) var(--s2) var(--s4) 0;
  }
  h2 {
    margin: 4px 0 6px;
    font-size: 26px;
  }
  .lead {
    margin: 0 0 var(--s3);
    color: var(--ink-3);
    font-size: 13.5px;
    max-width: 640px;
  }
  .steps {
    display: flex;
    gap: var(--s4);
    list-style: none;
    padding: 0;
    margin: 0 0 var(--s4);
    font-size: 12.5px;
    color: var(--ink-4);
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .steps span {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--fill-2);
    font-size: 11px;
  }
  .steps .on {
    color: var(--ink);
  }
  .steps .on span {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .incoming {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    margin-bottom: var(--s3);
    border-radius: var(--r2);
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .incoming .it {
    flex: 1;
    font-size: 13px;
  }
  .bar2 {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    margin-bottom: var(--s3);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    height: 34px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ink-4);
    width: 220px;
  }
  .search input {
    flex: 1;
    background: none;
    border: 0;
    outline: 0;
    color: var(--ink);
    font: inherit;
    font-size: 13px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border-radius: 10px;
    font-size: 12.5px;
    color: var(--ink-2);
    background: var(--fill);
  }
  .chip b {
    color: var(--ink-4);
    font-weight: 600;
  }
  .chip.on {
    background: var(--ac-soft);
    color: var(--ac);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .grow {
    flex: 1;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 10px;
  }
  .cc {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: var(--r2);
    text-align: left;
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1px var(--line);
    transition: box-shadow var(--t-el), transform var(--t-micro) var(--ease);
  }
  .cc:hover:not(:disabled) {
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .cc.sel {
    box-shadow: inset 0 0 0 1.5px var(--ac), 0 8px 24px -14px var(--ac);
  }
  .cc.busy {
    opacity: 0.55;
  }
  .ch {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .cn {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .cn small,
  .mate small {
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .radio {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
  }
  .sel .radio {
    background: var(--ac);
    color: var(--ac-ink);
    box-shadow: none;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .tag {
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--fill);
    color: var(--ink-3);
  }
  .tag.ok {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .tag.warn {
    color: var(--warn);
    background: var(--warn-soft);
  }
  .empty {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 16px;
    border-radius: var(--r2);
    background: var(--bg-2);
    color: var(--ink-3);
    font-size: 13px;
  }
  .why {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
    margin-top: var(--s4);
  }
  .why div {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--bg-2);
    font-size: 12px;
    color: var(--ink-3);
  }
  .why b {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--ink);
    font-size: 13px;
  }
  .pr,
  .wl,
  .wr {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: var(--s4);
    border-radius: var(--r3);
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1px var(--line);
    overflow: auto;
    min-height: 0;
  }
  .duo2 {
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 4px;
    padding: 18px 0 8px;
    border-radius: var(--r2);
    background: radial-gradient(80% 90% at 50% 100%, rgba(242, 163, 108, 0.14), transparent 70%);
  }
  .duo2.tall {
    padding-top: 30px;
  }
  .fig {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }
  .fig small {
    font-size: 11.5px;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--glass-solid);
  }
  .fig small.live {
    color: var(--ok);
  }
  .q {
    width: 64px;
    height: 64px;
    border-radius: 25%;
    display: grid;
    place-items: center;
    font-size: 26px;
    color: var(--ink-4);
    box-shadow: inset 0 0 0 1.5px var(--line-2);
  }
  .arc {
    width: 70px;
    height: 30px;
    margin-bottom: 40px;
  }
  .arc path {
    fill: none;
    stroke: var(--ac);
    stroke-width: 2;
    stroke-dasharray: 4 5;
    opacity: 0.8;
  }
  .pn {
    font-size: 21px;
  }
  .lh {
    display: flex;
    justify-content: space-between;
    margin-top: 4px;
  }
  .cl {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .cl li {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
  }
  .cl li span:nth-child(2) {
    flex: 1;
  }
  .cl small {
    color: var(--ink-4);
    font-size: 11px;
  }
  .ci {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    background: var(--fill);
    color: var(--ink-2);
  }
  .rw,
  .fin {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: linear-gradient(150deg, rgba(167, 139, 250, 0.16), var(--bg-3));
    box-shadow: inset 0 0 0 1px rgba(167, 139, 250, 0.3);
    color: #c4b5fd;
  }
  .rw > span,
  .fin > span {
    display: flex;
    flex-direction: column;
    color: var(--ink);
  }
  .rw small,
  .fin small {
    font-size: 11px;
    color: var(--ink-3);
  }
  .go {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 13px 18px;
    border-radius: 14px;
    font-weight: 700;
    color: var(--ac-ink);
    background: var(--ac);
    box-shadow: 0 8px 22px -12px var(--ac);
  }
  .go:disabled {
    opacity: 0.45;
  }
  .go:hover:not(:disabled) {
    filter: brightness(1.06);
  }
  .note {
    font-size: 11px;
    color: var(--ink-4);
    text-align: center;
  }
  .sent {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--fill);
    font-size: 12.5px;
  }
  .sent span {
    flex: 1;
  }
  .week {
    display: grid;
    grid-template-columns: 250px minmax(0, 1fr) 290px;
    gap: var(--s4);
    height: 100%;
    min-height: 0;
  }
  .mate {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: var(--r2);
    background: var(--bg-3);
  }
  .mate.on {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ok) 40%, transparent);
  }
  .mate > span {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .stats {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .stats div {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px;
    border-radius: var(--r2);
    background: var(--bg-3);
  }
  .stats b {
    font-size: 14px;
  }
  .stats small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .wh {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .left {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-3);
    padding: 5px 10px;
    border-radius: 8px;
    background: var(--fill);
  }
  .total {
    display: grid;
    grid-template-columns: auto 1fr auto;
    grid-template-rows: auto auto;
    column-gap: var(--s4);
    align-items: center;
    padding: 14px 16px;
    margin-bottom: var(--s3);
    border-radius: var(--r3);
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .total .lbl {
    grid-column: 1;
  }
  .tp {
    grid-column: 1;
    display: flex;
    flex-direction: column;
  }
  .tp b {
    font-size: 30px;
  }
  .tp small {
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .segs {
    grid-column: 2;
    grid-row: 1 / 3;
    display: flex;
    gap: 6px;
  }
  .segs i {
    flex: 1;
    height: 10px;
    border-radius: 5px;
    background: linear-gradient(90deg, var(--ac) var(--p), var(--fill-2) var(--p));
  }
  .segs i.done {
    background: var(--ok);
  }
  .total .fin {
    grid-column: 3;
    grid-row: 1 / 3;
  }
  .fin.ready {
    box-shadow: inset 0 0 0 1.5px var(--ok);
  }
  .claimed {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--ok);
    font-size: 13px;
    margin-bottom: var(--s3);
  }
  .wc > .go {
    margin-bottom: var(--s3);
  }
  .ct {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .ct li {
    display: flex;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .ct li.done {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ok) 40%, transparent);
  }
  .cic {
    width: 38px;
    height: 38px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    background: var(--fill);
    color: var(--ink-2);
    flex: none;
  }
  .done .cic {
    background: var(--ok);
    color: #062019;
  }
  .cb {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .cr {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .cb p {
    margin: 0;
    font-size: 12px;
    color: var(--ink-3);
  }
  .two {
    display: grid;
    grid-template-columns: auto 1fr auto 1fr;
    align-items: center;
    gap: 6px 10px;
    margin-top: 4px;
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .two:has(> small) {
    grid-template-columns: 1fr auto;
  }
  .who b {
    color: var(--ink);
  }
  .sbar {
    height: 6px;
    border-radius: 3px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .sbar i {
    display: block;
    height: 100%;
    width: var(--p);
    background: var(--brand);
    border-radius: inherit;
    transition: width 0.6s var(--ease);
  }
  .sbar.me i {
    background: var(--ac);
  }
  .xp {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-weight: 700;
    color: var(--ac);
    font-size: 13px;
  }
  .xp small {
    font-size: 10.5px;
    color: var(--ink-4);
    font-weight: 400;
  }
  .feed,
  .hist {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .feed li {
    display: flex;
    gap: 8px;
    font-size: 12.5px;
  }
  .feed li > span:last-child {
    display: flex;
    flex-direction: column;
  }
  .feed small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .fd {
    width: 8px;
    height: 8px;
    margin-top: 5px;
    border-radius: 50%;
    background: var(--brand);
    flex: none;
  }
  .fd.me {
    background: var(--ac);
  }
  .how {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--bg-3);
    font-size: 12px;
    color: var(--ink-3);
    line-height: 1.45;
  }
  .how b {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--ok);
    font-size: 13px;
  }
  .hist li {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
  }
  .hist li span {
    flex: 1;
  }
  .hist small {
    color: var(--ink-4);
  }
  .hist small.ok {
    color: var(--ok);
  }
  .m {
    font-size: 12px;
    color: var(--ink-4);
    margin: 0;
  }
</style>
