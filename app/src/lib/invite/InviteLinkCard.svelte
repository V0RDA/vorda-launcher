<script lang="ts">
  // «Играть со мной» у приглашённого (docs/handoff/play-link.md): «Петя зовёт в мир «Остров» · сборка X · N МБ» →
  // «Установить и зайти» — сборка, OptiFine и шейдеры друга, вход в мир. Мир закрыт или друг не в игре — почему и
  // «Напомнить, когда откроет». Видна поверх любого экрана, даже входа и регистрации: приглашение не теряется.
  // Одна медная кнопка на шаг, вторая — стеклянная. Свернуть — в полоску сверху.
  import Icon from '../icons/Icon.svelte';
  import { app } from '../state/app.svelte';
  import { sfx } from '../sound/audio';
  import { hostText, inviteLine, leftText } from '../bridge';
  import { inviteLink } from './invite.svelte';

  const ph = $derived(inviteLink.phase);
  const v = $derived('v' in ph ? ph.v : undefined);
  const r = $derived('r' in ph ? ph.r : undefined);
  const nick = $derived(r?.inviter.nickname ?? v?.from.nickname ?? (ph.s === 'error' ? ph.nick : 'Друг'));
  const has = $derived(r ? inviteLink.has(r) : null);
  const signedIn = $derived(!!app.account);
  // после «Принять» — то, что поставится на самом деле: название и обложка из каталога (аудит R2-4)
  const cat = $derived(inviteLink.cat);
  const shownName = $derived(cat?.name ?? v?.pack.name ?? '');
  const shownCover = $derived(cat ? cat.cover : (v?.pack.cover ?? null));
  const worldName = $derived(r?.worldName ?? v?.worldName ?? null);
  // «Петя зовёт в мир «Остров»» / «Петя зовёт в свой мир» / «Петя зовёт тебя в Celestia»
  const title = $derived(v?.world ? `${nick} зовёт в ${worldName ? `мир «${worldName}»` : 'свой мир'}` : `${nick} зовёт тебя в ${shownName}`);
  const line = $derived(v ? inviteLine(shownName, v.pack) : '');
  const mainLabel = $derived(has ? (v?.world ? 'Зайти' : 'Играть') : v?.world ? 'Установить и зайти' : 'Установить');

  let first = $state<HTMLButtonElement>();
  $effect(() => {
    void ph.s;
    if (!inviteLink.folded) queueMicrotask(() => first?.focus({ preventScroll: true }));
  });

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      inviteLink.folded = true;
      sfx('back');
    }
  }
</script>

{#if inviteLink.folded}
  <button class="pill fx" onclick={() => ((inviteLink.folded = false), sfx('open'))} aria-label="Открыть приглашение">
    <Icon name="userPlus" size={16} />
    <span>{v ? title : `${nick} зовёт тебя играть`}</span>
    <span class="go">{signedIn ? 'Открыть' : 'Войди — и продолжим'}</span>
  </button>
{:else}
  <div class="card panel" role="dialog" aria-labelledby="il-t" aria-describedby="il-d" tabindex="-1" onkeydown={key}>
    <button class="x ibtn fx" onclick={() => ((inviteLink.folded = true), sfx('back'))} aria-label="Свернуть приглашение" title="Свернуть — приглашение останется сверху"><Icon name="down" size={16} /></button>
    {#if ph.s === 'loading'}
      <div class="row" aria-busy="true">
        <span class="cover sk"></span>
        <div class="t"><b id="il-t">Открываем приглашение…</b><span id="il-d" class="sk-l"></span></div>
      </div>
    {:else if ph.s === 'error'}
      <div class="row">
        <span class="cover dead" aria-hidden="true"><Icon name="link" size={28} /></span>
        <div class="t">
          <b id="il-t">{ph.text}</b>
          <span id="il-d">{ph.action === 'ask' ? `${nick} пришлёт новую — это пара секунд.` : ph.action === 'retry' ? 'Приглашение никуда не делось — повтори чуть позже.' : 'Зато в каталоге сотни сборок, которые ставятся в пару кликов.'}</span>
        </div>
      </div>
      <div class="acts">
        {#if ph.action === 'ask'}
          <button bind:this={first} class="btn primary fx" onclick={() => inviteLink.askFriend()}><Icon name="message" size={16} />Попросить новую ссылку</button>
        {:else if ph.action === 'retry'}
          <button bind:this={first} class="btn primary fx" onclick={() => inviteLink.load()}><Icon name="refresh" size={16} />Повторить</button>
        {:else}
          <button bind:this={first} class="btn primary fx" onclick={() => inviteLink.toCatalog()}><Icon name="packs" size={16} />В каталог</button>
        {/if}
        <button class="btn glass fx" onclick={() => inviteLink.close()}>Закрыть</button>
      </div>
    {:else if v}
      <div class="row">
        <span class="cover" style:background-image={shownCover ? `url(${shownCover})` : undefined} aria-hidden="true">{#if !shownCover}<Icon name="cube" size={28} />{/if}</span>
        <div class="t">
          <b id="il-t">{title}</b>
          <span id="il-d">{line}</span>
          <span class="tech">Minecraft {v.pack.minecraft} · {v.pack.loader}{ph.s === 'view' ? ` · ссылка ${leftText(v.expiresAt)}` : ''}</span>
        </div>
      </div>

      {#if ph.s === 'view' || ph.s === 'redeeming'}
        {#if !signedIn}<p class="hint">Войди или зарегистрируйся — дальше всё само: приглашение подождёт здесь.</p>{/if}
        <!-- аудит R2-10: до «Принять» сказать, что это дружба -->
        <p class="hint friend"><Icon name="friends" size={14} />«{mainLabel}» — это ещё и дружба с {nick}: он увидит, во что ты играешь, и сможет звать тебя в мир.</p>
        <div class="acts">
          {#if signedIn}
            <button bind:this={first} class="btn primary fx" disabled={ph.s === 'redeeming'} onclick={() => (inviteLink.go(), sfx('select'))}><Icon name={ph.s === 'redeeming' ? 'loader' : has ? 'play' : 'download'} size={16} />{ph.s === 'redeeming' ? 'Принимаем…' : mainLabel}</button>
          {:else}
            <button bind:this={first} class="btn primary fx" onclick={() => (inviteLink.go(), sfx('select'))}><Icon name="user" size={16} />Войти и продолжить</button>
          {/if}
          <button class="btn glass fx" onclick={() => ((inviteLink.folded = true), sfx('back'))}>Позже</button>
        </div>
      {:else if ph.s === 'installing'}
        {@const pr = ph.progress}
        <ol class="steps" aria-label="Что делаем">
          <li class:on={ph.step === 'pack'} class:ok={ph.step !== 'pack'}>Сборка</li>
          <li class:on={ph.step === 'extras'} class:ok={ph.step === 'join'}>Как у {nick}</li>
          {#if r?.world}<li class:on={ph.step === 'join'}>Мир</li>{/if}
        </ol>
        <div class="prog" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pr === null ? undefined : Math.round(pr * 100)} aria-label={ph.detail}>
          <div class="pt"><b>{ph.detail}</b>{#if pr !== null}<span class="mono">{Math.round(pr * 100)}%</span>{/if}</div>
          <span class="bar" class:indet={pr === null}><span style:transform={pr === null ? undefined : `scaleX(${pr})`}></span></span>
        </div>
        <p class="hint">{r?.world ? `Дальше сразу зайдём в мир ${nick}. Можно свернуть — всё продолжится само.` : 'После установки можно играть.'}</p>
      {:else if ph.s === 'waiting'}
        {@const h = hostText(ph.host, nick)}
        <div class="wait">
          <span class="dot" class:off={ph.host === 'offline'} aria-hidden="true"></span>
          <div><b>{h.title}</b><span>{h.text}</span><span class="tech">Сборка готова{ph.checks > 1 ? ` · проверили ${ph.checks} раз` : ''}</span></div>
        </div>
        <div class="acts">
          <button bind:this={first} class="btn primary fx" onclick={() => (inviteLink.remind(), sfx('select'))}><Icon name="bell" size={16} />Напомнить, когда откроет</button>
          <button class="btn glass fx" onclick={() => (inviteLink.solo(), sfx('select'))}><Icon name="play" size={16} />Играть пока одному</button>
          <button class="ibtn fx" onclick={() => inviteLink.recheck()} aria-label="Проверить сейчас" title="Проверить сейчас"><Icon name="refresh" size={16} /></button>
        </div>
      {:else if ph.s === 'open'}
        <p class="hint">{r?.world ? `Мир ${nick} открыт — заходи, он уже ждёт.` : 'Сборка готова — всё как у друга.'}</p>
        <div class="acts">
          <button bind:this={first} class="btn primary fx" onclick={() => (inviteLink.join(), sfx('launch'))}><Icon name="play" size={16} />{r?.world ? `Войти в мир ${nick}` : 'Играть'}</button>
          <button class="btn glass fx" onclick={() => inviteLink.close()}>Позже</button>
        </div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .card,
  .pill {
    position: fixed;
    z-index: var(--z-toast);
    left: 50%;
    top: 64px;
    transform: translateX(-50%);
  }
  .card {
    width: min(540px, calc(100vw - 32px));
    padding: 18px;
    display: grid;
    gap: 14px;
    border-color: var(--ac-line);
    box-shadow:
      0 30px 80px rgba(0, 0, 0, 0.6),
      0 0 0 1px var(--ac-line);
    animation: il var(--t-panel) var(--ease-in) both;
  }
  @keyframes il {
    from {
      opacity: 0;
      transform: translate(-50%, -12px);
    }
  }
  .x {
    position: absolute;
    right: 10px;
    top: 10px;
  }
  .row {
    display: flex;
    gap: 14px;
    align-items: center;
    padding-right: 36px;
  }
  .cover {
    flex: none;
    width: 128px;
    height: 72px;
    border-radius: 8px;
    background: var(--bg-3) center / cover no-repeat;
    display: grid;
    place-items: center;
    color: var(--ink-3);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .cover.dead {
    color: var(--ink-4);
  }
  .t {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .t b {
    font-size: 17px;
    line-height: 1.25;
  }
  .t span,
  .hint,
  .wait span {
    color: var(--ink-3);
    font-size: 14px;
  }
  .hint {
    margin: 0;
  }
  .tech {
    font-size: 12px !important;
    color: var(--ink-4) !important;
  }
  .steps {
    display: flex;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 12px;
    color: var(--ink-4);
  }
  .steps li {
    padding: 3px 10px;
    border-radius: 99px;
    border: 1px solid var(--line);
  }
  .steps li.on {
    color: var(--ink);
    border-color: var(--ac-line);
  }
  .steps li.ok {
    color: var(--ink-3);
  }
  .steps li.ok::before {
    content: '✓ ';
    color: var(--ac);
  }
  .bar.indet > span {
    width: 35%;
    animation: indet 1.2s var(--ease) infinite;
  }
  @keyframes indet {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(300%);
    }
  }
  .dot.off {
    background: var(--ink-4);
    animation: none;
  }
  .hint.friend {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-size: 13px;
  }
  .acts {
    display: flex;
    gap: 10px;
    align-items: center;
    flex-wrap: wrap;
  }
  .prog {
    display: grid;
    gap: 8px;
  }
  .pt {
    display: flex;
    justify-content: space-between;
    font-size: 14px;
  }
  .bar {
    height: 6px;
    border-radius: 99px;
    background: var(--line);
    overflow: hidden;
  }
  .bar > span {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
    transition: transform 0.3s var(--ease);
  }
  .wait {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }
  .wait div {
    display: grid;
    gap: 4px;
  }
  .dot {
    flex: none;
    width: 10px;
    height: 10px;
    margin-top: 6px;
    border-radius: 50%;
    background: var(--ac);
    animation: blink 1.6s ease-in-out infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0.25;
    }
  }
  .sk,
  .sk-l {
    background: var(--line);
    animation: blink 1.4s ease-in-out infinite;
  }
  .sk-l {
    display: block;
    height: 12px;
    width: 60%;
    border-radius: 6px;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    max-width: calc(100vw - 32px);
    padding: 8px 8px 8px 14px;
    border-radius: 99px;
    border: 1px solid var(--ac-line);
    background: var(--glass-solid);
    backdrop-filter: blur(14px);
    color: var(--ink);
    font: inherit;
    font-size: 14px;
    cursor: pointer;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45);
  }
  .pill > span:first-of-type {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .go {
    flex: none;
    padding: 4px 12px;
    border-radius: 99px;
    background: var(--ac);
    color: var(--ac-ink);
    font-weight: 600;
  }
  @media (prefers-reduced-motion: reduce) {
    .card,
    .dot,
    .sk,
    .sk-l,
    .bar.indet > span {
      animation: none;
    }
  }
</style>
