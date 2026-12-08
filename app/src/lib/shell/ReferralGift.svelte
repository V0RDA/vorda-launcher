<script lang="ts">
  // «Подарок» в верхней панели (07.12, владелец: «человек на него кликает, там есть реферальная ссылка, стать
  // контент-мейкером»). Две вкладки:
  //  • Друзья — условия как на сайте (08.12, прежние): другу +29 сразу, тебе 10 % с его пополнений, 3 друга — плащ,
  //    10 — VORDA+; своя ссылка (копировать, QR), кто пришёл и засчитан; промокод или код друга.
  //  • Контент-мейкер — заявка с каналами, ролики, просмотры, баланс и заявка на выплату (деньгами или вордами).
  // Правила, проверки и деньги — на сайте (site/lib/referrals.mjs, site/lib/creators.mjs). Реквизиты для выплат
  // здесь не спрашиваем и не храним: как перевести деньги, команда обсуждает с автором лично.
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import VordMark from '../components/VordMark.svelte';
  import QrCode from '../auth/QrCode.svelte';
  import { call } from '../bridge';
  import type { Creator, CreatorResult, Referrals } from '../bridge';
  import { ui } from '../state/ui.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { sfx } from '../sound/audio';
  import { PLATFORM_NAME, descriptionText, earnFor, friendState, friendsWord, hm, rubles, videoState, vordsFor } from '../logic/referral';

  const RULES_URL = 'https://playvorda.ru/creators';

  let ref = $state<Referrals | null | undefined>(undefined);
  let creator = $state<Creator | null | undefined>(undefined);
  let code = $state('');
  let busy = $state(false);
  let qr = $state(false);

  const capeTier = $derived(ref?.tiers.find((t) => t.kind === 'workshop_item') ?? null);
  const plusTier = $derived(ref?.tiers.find((t) => t.kind === 'vorda_plus_days') ?? null);
  const monthsWord = (n: number) => (n % 10 === 1 && n % 100 !== 11 ? 'месяц' : [2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100) ? 'месяца' : 'месяцев');
  const loadRef = () => call('referrals_get').then((r) => (ref = r)).catch(() => (ref = null));
  const loadCreator = () => call('creators_get').then((c) => (creator = c)).catch(() => (creator = null));
  void loadRef();
  $effect(() => {
    if (ui.giftTab === 'creators' && creator === undefined) void loadCreator();
  });

  async function copy(text: string, what: string) {
    try {
      await navigator.clipboard.writeText(text);
      sfx('copy');
      toasts.ok(`${what} скопирован${what.endsWith('а') ? 'а' : ''}`);
    } catch {
      toasts.error('Не скопировалось', text);
    }
  }
  const open = (url: string) => void call('open_url', { url }).catch(() => {});
  const date = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' }) : '');

  async function applyCode() {
    if (!code.trim() || busy) return;
    busy = true;
    const r = await call('referral_apply', { code }).catch((e) => ({ ok: false as const, message: String(e) }));
    busy = false;
    if (r.ok) {
      toasts.ok('Код принят', r.message);
      code = '';
      void loadRef();
      void wallet.refresh();
    } else toasts.error('Код не подошёл', r.message);
  }

  // ---------- Контент-мейкер ----------
  let channels = $state<string[]>(['']);
  let about = $state('');
  let videoUrl = $state('');
  let amount = $state<number | null>(null);
  let method = $state<'money' | 'vords'>('money');

  async function act(p: Promise<CreatorResult>, ok?: string) {
    busy = true;
    const r = await p.catch((e) => ({ ok: false as const, message: String(e) }));
    busy = false;
    if (!r.ok) return toasts.error('Не получилось', r.message), false;
    creator = r.creator;
    if (ok) toasts.ok(ok);
    return true;
  }
  const sendApplication = () => act(call('creator_apply', { channels: channels.map((c) => c.trim()).filter(Boolean), about }), 'Заявка отправлена');
  async function addVideo() {
    if (!videoUrl.trim()) return;
    if (await act(call('creator_video_add', { url: videoUrl }), 'Ролик добавлен — команда проверит его')) videoUrl = '';
  }
  const payable = $derived(creator?.balance.available ?? 0);
  const payAmount = $derived(amount ?? payable);
  const openPayout = $derived(creator?.payouts.find((p) => p.status === 'requested') ?? null);
  const canPay = $derived(!!creator && !openPayout && payAmount >= 1 && payAmount <= payable && (method === 'vords' || payAmount >= creator.terms.minPayout));
  async function requestPayout() {
    if (!canPay) return;
    if (await act(call('creator_payout', { amount: Math.floor(payAmount), method }), method === 'vords' ? 'Заявка отправлена — ворды придут после проверки' : 'Заявка отправлена — команда VORDA свяжется с тобой')) amount = null;
  }
  const PAYOUT_STATUS: Record<string, string> = { requested: 'Ждёт', paid: 'Выплачено', rejected: 'Отклонено', canceled: 'Отменено' };
  const reapplyLater = $derived(!!creator?.canReapplyAt && Date.parse(creator.canReapplyAt) > Date.now());
</script>

<Sheet title="Подарок" width={500} onclose={() => ui.close()}>
  {#snippet head()}
    <div class="hd">
      <h2 class="disp">Подарок</h2>
      <div class="tabs" role="tablist">
        <button role="tab" class="tb fx tight" class:on={ui.giftTab === 'friends'} aria-selected={ui.giftTab === 'friends'} onclick={() => (ui.giftTab = 'friends')}><Icon name="friends" size={15} />Друзья</button>
        <button role="tab" class="tb fx tight" class:on={ui.giftTab === 'creators'} aria-selected={ui.giftTab === 'creators'} onclick={() => (ui.giftTab = 'creators')}><Icon name="camera" size={15} />Контент-мейкер</button>
      </div>
    </div>
  {/snippet}

  <div class="g">
    {#if ui.giftTab === 'friends'}
      {#if ref === undefined}
        <span class="muted">Загружаем…</span>
      {:else if ref === null}
        <span class="muted">Не загрузилось — проверь интернет и открой ещё раз.</span>
      {:else}
        <section class="hero">
          <span class="gift"><Icon name="gift" size={26} tone="mono" /></span>
          <div>
            {#if ref.share}
              <b class="disp big">Другу +{ref.share.start}&nbsp;вордов сразу · тебе {ref.share.percent}&nbsp;% с его пополнений {ref.share.months}&nbsp;{monthsWord(ref.share.months)}</b>
              <p class="muted">До {ref.share.cap} вордов с одного друга. Ворды бонусные: ими можно оплатить часть покупки в Мастерской.</p>
            {:else}
              <b class="disp big">Позови друга в VORDA</b>
            {/if}
          </div>
        </section>

        <section class="box">
          <span class="lbl">Твоя ссылка</span>
          <div class="link">
            <code class="mono grow" title={ref.link}>{ref.link.replace(/^https:\/\//, '')}</code>
            <button class="btn primary fx" onclick={() => copy(ref!.link, 'Ссылка')}><Icon name="copy" size={16} />Копировать</button>
            <button class="ibtn fx tight" class:on={qr} onclick={() => (qr = !qr)} title="QR-код ссылки" aria-label="QR-код ссылки" aria-pressed={qr}><Icon name="grid" size={18} /></button>
          </div>
          {#if qr}
            <div class="qr">
              <QrCode text={ref.link} size={132} label="QR-код ссылки {ref.link}" />
              <small class="muted">Сфотографируй и перешли другу. Ссылка запомнит, что его позвал ты, — даже если он сначала скачает VORDA, а войдёт потом.</small>
            </div>
          {/if}
          <small class="muted">Или код <button class="codechip mono fx tight" onclick={() => copy(ref!.code, 'Код')}>{ref.code}</button> — друг введёт его в «Подарке» в первые 14 дней.</small>
        </section>

        {#if capeTier || plusTier}
          <section class="tiers">
            {#if capeTier}
              {@const got = Math.min(capeTier.friends, ref.counted)}
              <div class="tier">
                <!-- Превью плаща «Знамя у костра» (из прежней вкладки «Промокод» окна вордов, docs/handoff/referral-cape.svelte.txt) -->
                <div class="cape" class:won={capeTier.reached} aria-hidden="true">
                  <svg viewBox="0 0 40 56" width="58" height="81">
                    <rect x="3" y="2" width="34" height="3" rx="1.5" fill="#8a5a36" />
                    <path d="M6 5h28v40l-14 9-14-9z" fill="#7a1f24" />
                    <path d="M6 5h28v40l-14 9-14-9z" fill="none" stroke="#ffcf5a" stroke-width="1.6" />
                    <path d="M9 8h22v35l-11 7-11-7z" fill="#5e161b" />
                    <path d="M14 36h12M15 38.5l10-3M15 35.5l10 3" stroke="#c98a4b" stroke-width="2" stroke-linecap="round" />
                    <path class="fl" d="M20 16c3 4 6 7 6 11a6 6 0 0 1-12 0c0-3 2-5 3-7 0 2 1 3 2 3 0-3 0-5 1-7z" fill="#ff7a2e" />
                    <path class="fl" d="M20 23c2 2 3 4 3 6a3 3 0 0 1-6 0c0-2 1-3 3-6z" fill="#ffd36b" />
                  </svg>
                </div>
                <div class="tt">
                  <b>Плащ «Знамя у костра»</b>
                  <small class="muted">{capeTier.reached ? 'Твой — уже в Мастерской' : `За ${friendsWord(capeTier.friends)}, которых засчитали`}</small>
                  <span class="bar"><i style:width="{(got / capeTier.friends) * 100}%"></i></span>
                  <small class="mono cnt">{got}/{capeTier.friends}</small>
                </div>
              </div>
            {/if}
            {#if plusTier}
              <div class="plus" class:won={plusTier.reached}>
                <Icon name="crown" size={18} />
                <span class="grow">{friendsWord(plusTier.friends)} — месяц VORDA+</span>
                <small class="mono">{plusTier.reached ? 'получено' : `${Math.min(plusTier.friends, ref.counted)}/${plusTier.friends}`}</small>
              </div>
            {/if}
          </section>
        {/if}

        <div class="stats">
          <div><b class="mono">{ref.friends.length}</b><small>пришли</small></div>
          <div><b class="mono">{ref.counted}</b><small>засчитаны</small></div>
          {#if ref.share}<div><b class="mono vv"><VordMark size={16} />{ref.share.earned}</b><small>с пополнений</small></div>{/if}
        </div>

        {#if ref.qualifyMinutes}
          <small class="muted fine">Друг засчитывается, когда наиграет {hm(ref.qualifyMinutes)} и пополнит ворды или пройдёт испытание на сервере VORDA. Если вы играете с одного компьютера или из одной сети, команда посмотрит вручную.</small>
        {/if}

        {#if ref.friends.length}
          <section class="list">
            {#each ref.friends as f, i (f.nick + i)}
              {@const s = friendState(f, ref.qualifyMinutes)}
              <div class="fr {s.tone}">
                <span class="ava">{f.nick.slice(0, 1).toUpperCase()}</span>
                <div class="ft">
                  <span class="fn"><b>{f.nick}</b><span class="st">{s.label}</span></span>
                  {#if s.pct !== null}<span class="bar"><i style:width="{s.pct}%"></i></span>{/if}
                  {#if s.detail}<small class="muted">{s.detail}</small>{/if}
                </div>
              </div>
            {/each}
          </section>
        {:else}
          <p class="muted small">Пока никто не пришёл. Скинь ссылку другу, с которым хочешь играть, — VORDA сама поставит вам одну сборку.</p>
        {/if}

        {#if ref.canApply}
          <!-- 08.12: промокод переехал сюда из окна вордов — один и тот же referral_apply (код друга или автора) -->
          <section class="box">
            <span class="lbl"><Icon name="ticket" size={14} />Промокод или код друга</span>
            <div class="link">
              <input class="input mono grow" placeholder="КОД" aria-label="Промокод или код друга" bind:value={code} maxlength="32" onkeydown={(e) => e.key === 'Enter' && applyCode()} />
              <button class="btn fx" disabled={!code.trim() || busy} onclick={applyCode}>Применить</button>
            </div>
            {#if ref.applyUntil}<small class="muted">Можно до {date(ref.applyUntil)}.</small>{/if}
          </section>
        {:else if ref.applied}
          <section class="box">
            <span class="lbl"><Icon name="ticket" size={14} />{ref.applied.kind === 'blogger' ? 'Промокод автора' : 'Код друга'}</span>
            <small class="muted">Применён: <b class="mono">{ref.applied.code}</b>{ref.applied.label ? ` — ${ref.applied.label}` : ''}</small>
          </section>
        {/if}

        <button class="cr fx" onclick={() => (ui.giftTab = 'creators')}>
          <Icon name="camera" size={22} />
          <span><b>Снимаешь видео?</b><small>Стать контент-мейкером — деньги за просмотры роликов про VORDA</small></span>
          <Icon name="next" size={16} />
        </button>
      {/if}
    {:else if creator === undefined}
      <span class="muted">Загружаем…</span>
    {:else if creator === null}
      <span class="muted">Не загрузилось — проверь интернет и открой ещё раз.</span>
    {:else}
      {@const t = creator.terms}
      {#if creator.status !== 'approved'}
        <section class="hero">
          <span class="gift"><Icon name="camera" size={26} tone="mono" /></span>
          <div>
            <b class="disp big">{t.rate} ₽ за 1000 просмотров</b>
            <p class="muted">Снимай про VORDA на YouTube, TikTok, VK Видео или Twitch — и получай за просмотры.</p>
          </div>
        </section>
        <ul class="terms">
          <li>Ролик учитывается от {t.minViews.toLocaleString('ru-RU')} просмотров; в описании — твоя ссылка или код.</li>
          <li>Просмотры фиксируем через {t.holdDays} дней — купленные просмотры не окупаются.</li>
          <li>До {rubles(t.capVideo)} за ролик и {rubles(t.capMonth)} в месяц.</li>
          <li>Выплата деньгами от {rubles(t.minPayout)} или вордами — на {t.vordsBonus} % больше.</li>
        </ul>
        <button class="btn ghost sm fx rules" onclick={() => open(RULES_URL)}><Icon name="external" size={14} />Правила программы</button>
      {/if}

      {#if creator.status === 'pending'}
        <section class="box state">
          <span class="lbl"><Icon name="clock" size={14} />Заявка на рассмотрении</span>
          {#each creator.channels as c (c.url)}<small class="mono ch">{PLATFORM_NAME[c.platform] ?? c.platform} · {c.url.replace(/^https:\/\/(www\.)?/, '')}</small>{/each}
          <small class="muted">Команда VORDA посмотрит каналы и ответит здесь же. Обычно — за пару дней.</small>
        </section>
      {:else if creator.status === 'banned'}
        <section class="box state warn">
          <span class="lbl">Участие закрыто</span>
          <small class="muted">{creator.note ?? 'Нарушены правила программы.'}</small>
        </section>
      {:else if creator.status === 'approved'}
        {@const b = creator.balance}
        <section class="bal">
          <div class="bm">
            <span class="lbl">Можно вывести</span>
            <b class="disp mono sum">{rubles(b.available)}</b>
            {#if b.pending > 0}<small class="muted">ещё ≈ {rubles(b.pending)} считаем по удержанию</small>{/if}
          </div>
          <div class="bs">
            <small>В этом месяце <b class="mono">{rubles(b.month)}</b> из {rubles(t.capMonth)}</small>
            <small>Выплачено <b class="mono">{rubles(b.paid)}</b></small>
          </div>
        </section>

        {#if openPayout}
          <section class="box state">
            <span class="lbl"><Icon name="clock" size={14} />Заявка на выплату</span>
            <small>{rubles(openPayout.amount)}{#if openPayout.method === 'vords'} → <b class="mono">{openPayout.vords}</b> вордов{:else} деньгами{/if} · с {date(openPayout.requestedAt)}</small>
            <small class="muted">{openPayout.method === 'vords' ? 'Ворды придут на баланс после проверки.' : 'Команда VORDA напишет тебе, как удобно получить деньги.'}</small>
            <button class="btn ghost sm fx" disabled={busy} onclick={() => act(call('creator_payout_cancel', { id: openPayout!.id }), 'Заявка отменена')}>Отменить заявку</button>
          </section>
        {:else if b.available > 0}
          <section class="box">
            <span class="lbl">Вывести</span>
            <div class="seg" role="radiogroup">
              <button role="radio" aria-checked={method === 'money'} class:on={method === 'money'} class="fx tight" onclick={() => (method = 'money')}><Icon name="coin" size={15} />Деньгами</button>
              <button role="radio" aria-checked={method === 'vords'} class:on={method === 'vords'} class="fx tight" onclick={() => (method = 'vords')}><VordMark size={16} />Вордами +{t.vordsBonus} %</button>
            </div>
            <div class="link">
              <input class="input mono amt" type="number" min="1" max={b.available} value={payAmount} oninput={(e) => (amount = Number((e.currentTarget as HTMLInputElement).value) || 0)} aria-label="Сколько рублей вывести" />
              <span class="muted grow">₽{#if method === 'vords'} → <b class="mono">{vordsFor(payAmount, t.vordsBonus)}</b> вордов{/if}</span>
              <button class="btn primary fx" disabled={!canPay || busy} onclick={requestPayout}>Запросить</button>
            </div>
            <small class="muted">
              {#if method === 'money'}Деньгами — от {rubles(t.minPayout)}. Как перевести, команда VORDA договорится с тобой лично — номера карт в лаунчере не спрашиваем.{:else}Настоящие ворды, без ограничений бонусных.{/if}
            </small>
          </section>
        {/if}

        {#if creator.code && creator.link}
          <section class="box">
            <span class="lbl">Для описания ролика</span>
            <div class="link">
              <code class="mono grow">{creator.link.replace(/^https:\/\//, '')}</code>
              <button class="btn fx" onclick={() => copy(descriptionText(creator!.link!, creator!.code!), 'Текст')}><Icon name="copy" size={16} />Текст для описания</button>
            </div>
            <small class="muted">Промокод <b class="mono">{creator.code}</b>. Зрители по нему получают подарок, а мы видим, что ролик твой.</small>
          </section>
        {/if}

        <section class="box">
          <span class="lbl">Добавить ролик</span>
          <div class="link">
            <input class="input grow" placeholder="Ссылка на ролик: YouTube, TikTok, VK Видео, Twitch" bind:value={videoUrl} onkeydown={(e) => e.key === 'Enter' && addVideo()} />
            <button class="btn primary fx" disabled={!videoUrl.trim() || busy} onclick={addVideo}><Icon name="plus" size={16} />Добавить</button>
          </div>
          <small class="muted">До {t.videosPerDay} роликов в сутки. Чужие ролики и накрутка — блокировка и отмена начислений.</small>
        </section>

        <section class="list">
          {#each creator.videos as v (v.id)}
            {@const s = videoState(v)}
            <div class="vr {s.tone}">
              <div class="ft">
                <span class="fn">
                  {#if v.url}<button class="vt fx tight" onclick={() => open(v.url)} title={v.url}>{v.title ?? v.url.replace(/^https:\/\/(www\.)?/, '')}</button>{:else}<b>{v.title ?? 'Ролик'}</b>{/if}
                  <span class="st">{s.label}</span>
                </span>
                <small class="muted">{PLATFORM_NAME[v.platform] ?? v.platform} · <span class="mono">{v.views.toLocaleString('ru-RU')}</span> просм. · {s.detail}</small>
              </div>
              <b class="mono earn">{rubles(v.status === 'approved' ? (v.settled ? v.earned : earnFor(v.views, t)) : 0)}</b>
              {#if v.status === 'pending' || v.status === 'rejected'}
                <button class="ibtn fx tight" title="Убрать ролик" aria-label="Убрать ролик" disabled={busy} onclick={() => act(call('creator_video_remove', { id: v.id }))}><Icon name="trash" size={16} /></button>
              {/if}
            </div>
          {:else}
            <p class="muted small">Роликов пока нет. Сними про VORDA, поставь в описание ссылку и добавь сюда.</p>
          {/each}
        </section>

        {#if creator.payouts.some((p) => p.status !== 'requested')}
          <h4>Выплаты</h4>
          {#each creator.payouts.filter((p) => p.status !== 'requested') as p (p.id)}
            <div class="row"><Icon name={p.method === 'vords' ? 'vord' : 'coin'} size={16} /><span class="grow">{rubles(p.amount)}{#if p.method === 'vords'} → {p.vords} вордов{/if}{#if p.note}<small class="muted"> · {p.note}</small>{/if}</span><span class="muted">{PAYOUT_STATUS[p.status]} · {date(p.doneAt ?? p.requestedAt)}</span></div>
          {/each}
        {/if}
      {/if}

      {#if creator.status === null || (creator.status === 'rejected' && !reapplyLater)}
        <section class="box">
          {#if creator.status === 'rejected'}<small class="muted">Прошлая заявка отклонена{#if creator.note}: {creator.note}{/if}. Можно подать новую.</small>{/if}
          <span class="lbl">Твои каналы</span>
          {#each channels as _, i (i)}
            <div class="link">
              <input class="input grow" placeholder="https://www.youtube.com/@канал" bind:value={channels[i]} aria-label="Ссылка на канал {i + 1}" />
              {#if channels.length > 1}<button class="ibtn fx tight" aria-label="Убрать канал" onclick={() => (channels = channels.filter((__, j) => j !== i))}><Icon name="x" size={16} /></button>{/if}
            </div>
          {/each}
          {#if channels.length < 6}<button class="btn ghost sm fx" onclick={() => (channels = [...channels, ''])}><Icon name="plus" size={14} />Ещё канал</button>{/if}
          <textarea class="input" rows="2" maxlength="500" placeholder="Пара слов о себе: о чём канал, сколько обычно смотрят — по желанию" bind:value={about}></textarea>
          <button class="btn primary big fx" disabled={busy || !channels.some((c) => c.trim())} onclick={sendApplication}><Icon name="send" size={16} />Стать контент-мейкером</button>
          <small class="muted">Отправляя заявку, ты соглашаешься с правилами программы. Реквизиты для выплат здесь не нужны.</small>
        </section>
      {:else if creator.status === 'rejected'}
        <section class="box state warn">
          <span class="lbl">Заявка отклонена</span>
          {#if creator.note}<small>{creator.note}</small>{/if}
          <small class="muted">Новую можно подать с {date(creator.canReapplyAt)}.</small>
        </section>
      {/if}
    {/if}
  </div>
</Sheet>

<style>
  .hd {
    display: grid;
    gap: 10px;
    flex: 1;
  }
  .hd h2 {
    margin: 0;
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .tb {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 14px;
    border-radius: 99px;
    color: var(--ink-2);
    background: var(--fill);
  }
  .tb.on {
    color: var(--ink);
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .g {
    display: grid;
    gap: 14px;
  }
  .hero {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 14px;
    align-items: center;
  }
  .hero p {
    margin: 4px 0 0;
    font-size: 13px;
    line-height: 1.45;
  }
  .big {
    font-size: 18px;
  }
  .gift {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 14px;
    color: #1a1305;
    background: linear-gradient(135deg, #fff0b3, #ffd66b 45%, #f2a93b);
    box-shadow: 0 6px 22px rgba(242, 169, 59, 0.3);
  }
  .box {
    display: grid;
    gap: 8px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .box > * {
    min-width: 0;
  }
  .box.warn {
    border-color: color-mix(in srgb, #ff9b4a 45%, var(--line));
  }
  .lbl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
    text-transform: none;
  }
  .link {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .link code {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 9px 12px;
    border-radius: var(--r2);
    background: rgba(0, 0, 0, 0.28);
    border: 1px dashed var(--line);
    font-size: 13px;
  }
  .ibtn.on {
    background: var(--ac-soft);
    color: var(--ink);
  }
  .qr {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 12px;
    align-items: center;
  }
  .codechip {
    padding: 1px 8px;
    border-radius: 6px;
    background: var(--fill-2);
    color: var(--ink);
    font-weight: 700;
    letter-spacing: 0.06em;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(90px, 1fr));
    gap: 8px;
  }
  .stats div {
    display: grid;
    gap: 2px;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .stats b {
    font-size: 20px;
  }
  .stats small {
    color: var(--ink-3);
  }
  .vv {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .list {
    display: grid;
    gap: 6px;
  }
  .fr,
  .vr {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 10px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .ava {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 9px;
    font-weight: 800;
    background: var(--fill-2);
    color: var(--ink-2);
  }
  .ft {
    display: grid;
    gap: 4px;
    flex: 1;
    min-width: 0;
  }
  .fn {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .st {
    flex: none;
    font-size: 11px;
    font-weight: 700;
    padding: 1px 8px;
    border-radius: 99px;
    background: var(--fill-2);
    color: var(--ink-2);
  }
  .ok .st {
    background: color-mix(in srgb, #2ed3a7 22%, transparent);
    color: #8ff5d4;
  }
  .ok .ava {
    background: color-mix(in srgb, #2ed3a7 22%, transparent);
    color: #8ff5d4;
  }
  .wait .st {
    background: var(--ac-soft);
    color: var(--ink);
  }
  .warn .st {
    background: color-mix(in srgb, #ff9b4a 22%, transparent);
    color: #ffc796;
  }
  .off {
    opacity: 0.6;
  }
  .bar {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--ac);
    transition: width var(--t-el);
  }
  .tiers { display: grid; gap: 8px; }
  .tier { display: flex; align-items: center; gap: 14px; padding: 10px 12px; border-radius: var(--r2); background: var(--fill); border: 1px solid var(--line); }
  .tt { display: grid; gap: 4px; flex: 1; min-width: 0; }
  .cnt { color: var(--ink-2); }
  .cape { display: grid; place-items: center; flex: none; padding: 4px 6px; border-radius: 14px; background: rgba(0, 0, 0, 0.25); filter: saturate(0.55) brightness(0.85); }
  .cape.won { filter: drop-shadow(0 0 12px rgba(255, 150, 60, 0.45)); }
  .cape svg { animation: sway 4s ease-in-out infinite; transform-origin: 50% 3%; }
  .cape .fl { transform-box: fill-box; transform-origin: 50% 100%; animation: lick 1.2s ease-in-out infinite; }
  @keyframes sway { 0%, 100% { transform: rotate(-2deg); } 50% { transform: rotate(2deg); } }
  @keyframes lick { 50% { transform: scale(0.92, 1.08); } }
  @media (prefers-reduced-motion: reduce) { .cape svg { animation-duration: 8s; } .cape .fl { animation-duration: 2.4s; } }
  .plus { display: flex; align-items: center; gap: 10px; padding: 9px 12px; border-radius: var(--r2); background: var(--fill); font-size: 13px; color: var(--ink-2); }
  .plus.won { color: #ffe39a; }
  .fine {
    font-size: 12px;
    line-height: 1.45;
  }
  .cr {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r2);
    text-align: left;
    color: var(--ink);
    background: linear-gradient(135deg, color-mix(in srgb, var(--ac) 16%, transparent), transparent 70%), var(--fill);
    border: 1px solid var(--ac-line);
  }
  .cr span {
    display: grid;
    flex: 1;
    gap: 2px;
  }
  .cr small {
    color: var(--ink-2);
  }
  .terms {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 6px;
    font-size: 13px;
    color: var(--ink-2);
    line-height: 1.4;
  }
  .rules {
    justify-self: start;
  }
  .state small {
    line-height: 1.45;
  }
  .ch {
    color: var(--ink-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bal {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px;
    padding: 14px;
    border-radius: var(--r2);
    background: linear-gradient(160deg, color-mix(in srgb, #2ed3a7 14%, transparent), transparent 70%), var(--fill);
    border: 1px solid var(--line);
  }
  .bm {
    display: grid;
    gap: 2px;
  }
  .sum {
    font-size: 28px;
    line-height: 1.1;
  }
  .bs {
    display: grid;
    gap: 4px;
    text-align: right;
    color: var(--ink-2);
  }
  .seg {
    display: flex;
    gap: 6px;
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink);
  }
  .seg .on {
    border-color: var(--ac);
    box-shadow: 0 0 0 1px var(--ac);
    background: var(--ac-soft);
  }
  .amt {
    width: 110px;
  }
  .vt {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
    font-weight: 700;
    color: var(--ink);
    text-align: left;
    text-decoration: underline;
    text-decoration-color: var(--line);
    text-underline-offset: 3px;
  }
  .vt:hover {
    text-decoration-color: currentColor;
  }
  .earn {
    flex: none;
    font-size: 14px;
  }
  .vr.off .earn {
    color: var(--ink-3);
  }
  h4 {
    margin: 4px 0 0;
    font-size: 13px;
    color: var(--ink-3);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--r2);
    background: var(--fill);
    font-size: 13px;
  }
  textarea.input {
    width: 100%;
    box-sizing: border-box;
    resize: vertical;
    font: inherit;
  }
  .small {
    font-size: 13px;
  }
</style>
