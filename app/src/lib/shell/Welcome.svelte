<script lang="ts">
  // Приветствие при открытии (волна 3): коротко и ненавязчиво — плашка под шапкой, сама уходит через 3,5 с,
  // наведение задерживает, клик закрывает. Первый вход аккаунта — другое приветствие.
  import { onMount } from 'svelte';
  import Avatar from '../components/Avatar.svelte';
  // тот же аватар, что в шапке и профиле (state/me)
  import { me } from '../state/me.svelte';
  import { app } from '../state/app.svelte';
  import { perf } from '../state/perf.svelte';
  import { greeting } from '../logic/welcome';

  let { first, onclose }: { first: boolean; onclose: () => void } = $props();

  const g = $derived(greeting({ nick: app.account?.nick ?? '', first, hour: new Date().getHours(), last: app.sortedLibrary[0] ?? null }));
  let hold = $state(false);
  let leaving = $state(false);

  function leave() {
    if (leaving) return;
    leaving = true;
    setTimeout(onclose, perf.motion ? 380 : 0);
  }
  onMount(() => {
    let left = first ? 5200 : 3500;
    // наведение задерживает, но не навсегда: не дольше 12 с
    let cap = 12000;
    const t = setInterval(() => {
      if (!hold) left -= 100;
      cap -= 100;
      if (left <= 0 || cap <= 0) {
        clearInterval(t);
        leave();
      }
    }, 100);
    return () => clearInterval(t);
  });
</script>

<button class="wel glass" class:leaving class:still={!perf.motion} onclick={leave} onpointerenter={() => (hold = true)} onpointerleave={() => (hold = false)} aria-live="polite" aria-label="{g.title}. {g.text}. Закрыть">
  <span class="av"><Avatar id={me.avatar} src={me.avatarUrl} size={40} /></span>
  <span class="tx">
    <b class="disp">{g.title}</b>
    <span>{g.text}</span>
  </span>
  <span class="shine" aria-hidden="true"></span>
</button>

<style>
  .wel {
    position: fixed;
    z-index: calc(var(--z-page) + 2);
    top: calc(var(--top-h) + 14px);
    left: 50%;
    display: flex;
    align-items: center;
    gap: 14px;
    max-width: min(560px, calc(100vw - 32px));
    padding: 10px 22px 10px 10px;
    border-radius: 999px;
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
    overflow: hidden;
    text-align: left;
    transform: translateX(-50%);
    animation: welIn 0.6s var(--ease-in) both;
  }
  .wel.leaving {
    animation: welOut 0.38s var(--ease) both;
  }
  .wel.still,
  .wel.still.leaving {
    animation-name: fadeIn;
  }
  .wel.still.leaving {
    opacity: 0;
  }
  .av {
    border-radius: 50%;
    box-shadow: 0 0 0 2px var(--ac);
  }
  .tx {
    display: grid;
    gap: 1px;
    min-width: 0;
  }
  .tx b {
    font-size: 17px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .tx span {
    font-size: 13px;
    color: var(--ink-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .shine {
    position: absolute;
    inset: 0;
    background: linear-gradient(100deg, transparent 30%, rgba(255, 255, 255, 0.12) 50%, transparent 70%);
    transform: translateX(-100%);
    animation: shine 1.4s 0.5s var(--ease) both;
    pointer-events: none;
  }
  .still .shine {
    display: none;
  }
  @keyframes welIn {
    from {
      opacity: 0;
      transform: translate(-50%, -24px) scale(0.96);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0);
    }
  }
  @keyframes welOut {
    to {
      opacity: 0;
      transform: translate(-50%, -16px) scale(0.98);
    }
  }
  @keyframes shine {
    to {
      transform: translateX(100%);
    }
  }
</style>
