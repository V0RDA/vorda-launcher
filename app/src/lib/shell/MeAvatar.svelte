<script lang="ts">
  // Аватар в шапке: тот же, что в «Профиле» (state/me — свой загруженный или встроенный), на скруглённой плашке
  // с обводкой статуса (в сети / в игре / не беспокоить / нет сети). Меняется сразу после смены в профиле.
  import { app } from '../state/app.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { me } from '../state/me.svelte';

  let online = $state(typeof navigator === 'undefined' ? true : navigator.onLine);
  $effect(() => {
    const up = () => (online = navigator.onLine);
    addEventListener('online', up);
    addEventListener('offline', up);
    return () => {
      removeEventListener('online', up);
      removeEventListener('offline', up);
    };
  });
  const status = $derived<'play' | 'dnd' | 'off' | 'on'>(app.game.state === 'running' || app.game.state === 'preparing' ? 'play' : prefs.v.dnd ? 'dnd' : online ? 'on' : 'off');
  const STATUS = { on: 'В сети', play: 'В игре', dnd: 'Не беспокоить', off: 'Нет сети' } as const;
  let broken = $state(false);
  $effect(() => {
    void me.avatarUrl;
    broken = false;
  });
  const own = $derived(!!me.avatarUrl && !broken);
</script>

<span class="me-av s-{status}" title={STATUS[status]}>
  <span class="plate">
    <img class="flat" class:own src={own ? me.avatarUrl : `/avatars/${me.avatar}.svg`} alt="" width="32" height="32" decoding="async" onerror={() => (broken = true)} />
  </span>
  <span class="dot" aria-hidden="true"></span>
  <span class="sr">{STATUS[status]}</span>
</span>

<style>
  .me-av {
    --st: var(--ok);
    position: relative;
    display: inline-grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    /* обводка статуса — кольцо с зазором */
    box-shadow:
      0 0 0 2px var(--st),
      inset 0 0 0 2px #0b0c10;
    background: #0b0c10;
    transition: box-shadow var(--t-el) var(--ease);
  }
  .s-play {
    --st: var(--ac);
  }
  .s-dnd {
    --st: var(--bad);
  }
  .s-off {
    --st: var(--ink-4);
  }
  .plate {
    position: relative;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    overflow: hidden;
    background: linear-gradient(160deg, #2a3140, #151a22);
  }
  .flat {
    display: block;
    width: 100%;
    height: 100%;
    image-rendering: pixelated;
  }
  .flat.own {
    object-fit: cover;
    image-rendering: auto;
  }
  /* точка статуса: в игре — мягко дышит */
  .dot {
    position: absolute;
    right: -3px;
    bottom: -3px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--st);
    box-shadow: 0 0 0 2px #0b0c10;
  }
  .s-play .dot {
    animation: breathe 2.4s ease-in-out infinite;
  }
  .s-on .dot,
  .s-off .dot {
    display: none;
  }
  @keyframes breathe {
    50% {
      transform: scale(0.7);
      opacity: 0.6;
    }
  }
  :global(:root[data-gfx='low']) .s-play .dot {
    animation: none;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
