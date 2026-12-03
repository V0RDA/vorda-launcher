<script lang="ts">
  // «Смотреть друга»: окно просмотра (поверх раздела, сворачивается в угол), плашка «Тебя смотрят: N» у стримера,
  // запросы «X хочет посмотреть — разрешить?» и «Выбери окно игры». Монтируется один раз в App.svelte.
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import { app } from '../state/app.svelte';
  import { watch } from './watch.svelte';
  import { REACTIONS } from './proto';

  onMount(() => {
    void watch.init();
    // кто из друзей сейчас разрешает смотреть — раз в 20 с (и сразу при входе)
    const tick = () => app.account && !document.hidden && void watch.refreshAccess();
    tick();
    const t = setInterval(tick, 20_000);
    return () => clearInterval(t);
  });

  const v = $derived(watch.view);
  const live = $derived(watch.viewers.filter((x) => x.phase === 'connected'));
  const waiting = $derived(watch.viewers.filter((x) => x.phase === 'connecting'));
  let barOpen = $state(false);

  // видео: srcObject нельзя задать атрибутом
  function media(el: HTMLVideoElement, stream: MediaStream | null) {
    const set = (s: MediaStream | null) => {
      if (el.srcObject !== s) el.srcObject = s;
      if (s) void el.play().catch(() => undefined);
    };
    set(stream);
    return { update: set, destroy: () => (el.srcObject = null) };
  }

  // свёрнутое окно можно перетащить; позиция — от правого нижнего угла
  let pos = $state({ r: 20, b: 20 });
  let drag: { x: number; y: number; r: number; b: number; moved: boolean } | null = null;
  function down(e: PointerEvent) {
    if ((e.target as HTMLElement).closest('button')) return;
    drag = { x: e.clientX, y: e.clientY, r: pos.r, b: pos.b, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x,
      dy = e.clientY - drag.y;
    if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true;
    pos = { r: Math.max(8, Math.min(window.innerWidth - 330, drag.r - dx)), b: Math.max(8, Math.min(window.innerHeight - 200, drag.b - dy)) };
  }
  function up() {
    const moved = drag?.moved;
    drag = null;
    if (!moved) watch.toggleMini();
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && v && !v.mini) {
      e.stopPropagation();
      watch.toggleMini();
    }
  }
  const STATUS = { asking: 'Ждём, когда друг разрешит…', connecting: 'Соединяемся напрямую…', live: '', ended: '' };
</script>

<svelte:window onkeydown={onKey} />

<!-- ============ окно просмотра (зритель) ============ -->
{#if v}
  {#if v.mini}
    <div
      class="mini glass"
      style:right="{pos.r}px"
      style:bottom="{pos.b}px"
      role="button"
      tabindex="0"
      aria-label="Развернуть показ {v.friend.nick}"
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onkeydown={(e) => e.key === 'Enter' && watch.toggleMini()}
    >
      {#if v.stream}<video use:media={v.stream} muted playsinline></video>{:else}<div class="ph"><Icon name="eye" size={22} /><span>{v.phase === 'ended' ? 'Показ закончился' : STATUS[v.phase]}</span></div>{/if}
      <span class="mtag"><i class:on={v.phase === 'live'}></i>{v.friend.nick}</span>
      <button class="ibtn mx" onclick={() => watch.closeView()} aria-label="Закрыть показ"><Icon name="x" size={14} /></button>
    </div>
  {:else}
    <div class="scrim" role="presentation" onclick={() => watch.toggleMini()}></div>
    <div class="win glass" role="dialog" aria-modal="false" aria-label="Игра {v.friend.nick}">
      <header>
        <Avatar id={v.friend.avatar} user={v.friend.id} size={34} ring={v.phase === 'live' ? 'ok' : null} />
        <div class="who">
          <b>{v.friend.nick}</b>
          <span>
            {#if v.phase === 'live'}<span class="dot ok"></span>В эфире{#if v.quality} · {v.quality}{/if}{#if v.stats?.fps} · {Math.round(v.stats.fps)} к/с{/if}{:else if v.phase === 'ended'}Показ закончился{:else}{STATUS[v.phase]}{/if}
          </span>
        </div>
        <button class="ibtn fx tight" onclick={() => watch.toggleMini()} aria-label="Свернуть в угол" title="Свернуть в угол (Esc)"><Icon name="minus" size={18} /></button>
        <button class="ibtn fx tight" onclick={() => watch.closeView()} aria-label="Закрыть показ" title="Закрыть"><Icon name="x" size={18} /></button>
      </header>

      <div class="stage">
        {#if v.stream && v.phase !== 'ended'}
          <video use:media={v.stream} muted playsinline></video>
          {#if v.paused}<div class="over"><Icon name="pause" size={28} /><span>{v.pausedWhy ?? 'Показ на паузе'}</span></div>{/if}
        {:else}
          <div class="over">
            {#if v.phase === 'ended'}
              <Icon name="eye" size={30} /><span>{v.text}</span>
            {:else}
              <span class="spin"><Icon name="loader" size={28} /></span><span>{STATUS[v.phase]}</span>
              {#if v.phase === 'asking'}<small>{v.friend.nick} увидит запрос в лаунчере</small>{/if}
            {/if}
          </div>
        {/if}
        {#each watch.flying as f (f.id)}<span class="fly" style:left="{f.x}%">{f.emoji}</span>{/each}
      </div>

      <footer>
        <button class="btn primary fx" onclick={() => watch.join()} disabled={app.game.state === 'running' || app.game.state === 'preparing'}><Icon name="arrow" size={18} />Присоединиться</button>
        {#if v.phase === 'live'}
          <button class="btn glass fx" class:on={v.voice === 'on'} onclick={() => watch.askVoice()} disabled={v.voice === 'asked'}>
            <Icon name="phone" size={17} />{v.voice === 'on' ? 'Выйти из голосового' : v.voice === 'asked' ? 'Зовём…' : v.voice === 'declined' ? 'Позвать ещё раз' : 'Позвать в голосовой'}
          </button>
          {#if v.voice === 'on'}<button class="ibtn fx tight" onclick={() => watch.toggleMic()} aria-label={v.micOn ? 'Выключить микрофон' : 'Включить микрофон'} title={v.micDenied ? 'Микрофон недоступен — ты только слушаешь' : ''}><Icon name={v.micOn && !v.micDenied ? 'volume' : 'mute'} size={17} /></button>{/if}
          <span class="reacts" role="group" aria-label="Реакции">
            {#each REACTIONS as r (r.code)}<button class="rx fx tight" onclick={() => watch.react(r.code)} aria-label={r.label} title={r.label}>{r.emoji}</button>{/each}
          </span>
        {/if}
      </footer>
    </div>
  {/if}
{/if}

<!-- ============ стример: запросы, выбор окна, «Тебя смотрят» ============ -->
{#each watch.requests.slice(0, 2) as r (r.sessionId)}
  <div class="ask glass" role="alertdialog" aria-label="Запрос на просмотр">
    <Avatar id={r.avatar} size={40} />
    <div class="at">
      <b>{r.nick} хочет посмотреть твою игру</b>
      <span>Увидит только окно игры{watch.local.hideChat ? ', без чата' : ''}. Остановить можно в любой момент.</span>
    </div>
    <div class="aa">
      <button class="btn sm primary fx" onclick={() => watch.answer(r, true)}>Разрешить</button>
      <button class="btn sm glass fx" onclick={() => watch.answer(r, true, true)}>Всегда разрешать</button>
      <button class="btn sm ghost fx" onclick={() => watch.answer(r, false)}>Не сейчас</button>
    </div>
  </div>
{/each}
{#if watch.needSource}
  <div class="ask glass" role="alertdialog" aria-label="Выбор окна игры">
    <span class="eye"><Icon name="monitor" size={20} /></span>
    <div class="at">
      <b>{waiting.map((x) => x.nick).join(', ') || 'Друг'} ждёт показа</b>
      <span>Выбери окно Minecraft — один раз за игру. Лаунчер и другие окна не покажутся.</span>
    </div>
    <div class="aa">
      <button class="btn sm primary fx" onclick={() => watch.pickSource()}>Показать окно игры</button>
      <button class="btn sm ghost fx" onclick={() => watch.stopAll()}>Отмена</button>
    </div>
  </div>
{/if}
{#if watch.viewers.length}
  <div class="onair" class:open={barOpen}>
    <button class="chip fx tight" onclick={() => (barOpen = !barOpen)} aria-expanded={barOpen}>
      <i class="rec"></i>{live.length ? `Тебя смотрят: ${live.length}` : 'Подключаются…'}{#if watch.paused}<span class="pz">пауза</span>{/if}
    </button>
    <button class="btn sm danger fx tight" onclick={() => watch.stopAll()}><Icon name="stop" size={14} />Остановить</button>
    {#if barOpen}
      <div class="list glass">
        <p class="muted small">{watch.sourceKind === 'test' ? 'Тестовая картинка' : 'Окно игры'} · {watch.quality}{watch.local.hideChat ? ' · чат скрыт' : ''}{watch.paused ? ` · ${watch.paused}` : ''}</p>
        {#each watch.viewers as x (x.sessionId)}
          <div class="vr">
            <Avatar id={x.avatar} size={28} ring={x.phase === 'connected' ? 'ok' : null} />
            <b>{x.nick}</b>
            <span class="muted small">{x.phase === 'connected' ? (x.voice === 'on' ? 'в голосовом' : 'смотрит') : 'подключается'}</span>
            <button class="ibtn fx tight" onclick={() => watch.kick(x.sessionId)} aria-label="Отключить {x.nick}" title="Отключить"><Icon name="x" size={14} /></button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: var(--top-h) 0 0 0;
    background: rgba(4, 5, 8, 0.55);
    z-index: var(--z-sheet);
  }
  .win {
    position: fixed;
    left: 50%;
    top: calc(var(--top-h) + 24px);
    transform: translateX(-50%);
    width: min(1000px, calc(100vw - 48px));
    z-index: var(--z-sheet);
    border: 1px solid var(--line);
    border-radius: 18px;
    overflow: hidden;
    display: grid;
    background: var(--glass-solid);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5);
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px 12px 16px;
  }
  .who {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .who b {
    font-size: 16px;
  }
  .who span {
    color: var(--ink-2, rgba(244, 242, 238, 0.7));
    font-size: 13px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 10px var(--ok);
  }
  .stage {
    position: relative;
    aspect-ratio: 16 / 9;
    max-height: calc(100vh - var(--top-h) - 190px);
    background: #000;
    overflow: hidden;
  }
  video {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    background: #000;
  }
  .over {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
    text-align: center;
    padding: 24px;
    color: rgba(255, 255, 255, 0.85);
    background: rgba(0, 0, 0, 0.45);
    font-size: 15px;
    max-width: 100%;
  }
  .over span {
    max-width: 520px;
  }
  .over small {
    color: rgba(255, 255, 255, 0.55);
  }
  .spin {
    display: inline-flex;
    animation: spin 1.1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .fly {
    position: absolute;
    bottom: 12px;
    font-size: 34px;
    pointer-events: none;
    animation: fly 2.2s var(--ease) forwards;
  }
  @keyframes fly {
    from {
      transform: translateY(0) scale(0.6);
      opacity: 0;
    }
    15% {
      opacity: 1;
      transform: translateY(-20px) scale(1.1);
    }
    to {
      transform: translateY(-260px) scale(1);
      opacity: 0;
    }
  }
  footer {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    padding: 12px 14px;
  }
  .btn.on {
    border-color: var(--ok);
    color: var(--ok);
  }
  .reacts {
    margin-left: auto;
    display: flex;
    gap: 4px;
  }
  .rx {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--fill);
    font-size: 19px;
    cursor: pointer;
  }
  .rx:hover {
    transform: translateY(-2px);
    background: rgba(255, 255, 255, 0.1);
  }
  .mini {
    position: fixed;
    width: 320px;
    height: 180px;
    z-index: var(--z-toast);
    border-radius: 14px;
    overflow: hidden;
    border: 1px solid var(--line);
    background: #000;
    cursor: grab;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
    touch-action: none;
  }
  .mini video {
    pointer-events: none;
  }
  .ph {
    height: 100%;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 8px;
    color: rgba(255, 255, 255, 0.7);
    font-size: 13px;
    padding: 0 16px;
    text-align: center;
  }
  .mtag {
    position: absolute;
    left: 8px;
    bottom: 8px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.6);
    font-size: 12px;
  }
  .mtag i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.4);
  }
  .mtag i.on {
    background: var(--bad);
  }
  .mx {
    position: absolute;
    top: 6px;
    right: 6px;
    background: rgba(0, 0, 0, 0.55);
  }
  .ask {
    position: fixed;
    left: 50%;
    transform: translateX(-50%);
    top: calc(var(--top-h) + 14px);
    z-index: var(--z-modal);
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    width: min(640px, calc(100vw - 32px));
    padding: 14px 16px;
    border-radius: 16px;
    border: 1px solid var(--ac-line);
    background: var(--glass-solid);
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
  }
  .ask + .ask {
    top: calc(var(--top-h) + 110px);
  }
  .eye {
    width: 40px;
    height: 40px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .at {
    flex: 1;
    min-width: 220px;
    display: grid;
    gap: 3px;
  }
  .at span {
    font-size: 13px;
    color: rgba(244, 242, 238, 0.7);
  }
  .aa {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .onair {
    position: fixed;
    right: 20px;
    bottom: 20px;
    z-index: var(--z-toast);
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 14px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--glass-solid);
    color: var(--ink);
    font: 600 14px var(--f-text);
    cursor: pointer;
  }
  .rec {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--bad);
    box-shadow: 0 0 10px var(--bad);
    animation: rec 1.6s ease-in-out infinite;
  }
  @keyframes rec {
    50% {
      opacity: 0.35;
    }
  }
  .pz {
    font-size: 12px;
    color: var(--warn);
  }
  .list {
    position: absolute;
    right: 0;
    bottom: 44px;
    width: 300px;
    padding: 12px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: var(--glass-solid);
    display: grid;
    gap: 8px;
  }
  .vr {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .vr b {
    flex: 1;
    font-size: 14px;
  }
  @media (prefers-reduced-motion: reduce) {
    .fly,
    .rec,
    .spin {
      animation: none;
    }
  }
</style>
