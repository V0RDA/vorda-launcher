<script lang="ts">
  // «Играть с друзьями через VORDA Link?» — один раз, перед первым запуском сборки (30.11, владелец: «при первом
  // открытии спрашивало, нужен ли VORDA Link, для чего он, и что включить можно в любой момент»). Ответ — настройка
  // сборки `link` (on/off); переключатель «VORDA Link» стоит рядом с кнопкой «Играть» (LinkSwitch.svelte).
  import Icon from '../icons/Icon.svelte';
  import { app } from '../state/app.svelte';
  import { layer } from '../actions/layer';

  const o = $derived(app.linkAsk!);
  let busy = $state(false);
  async function answer(on: boolean | null) {
    busy = true;
    await app.linkAnswer(on);
    busy = false;
  }
</script>

<div class="scrim" aria-hidden="true"></div>
<div class="la" role="dialog" aria-modal="true" aria-labelledby="la-t" use:layer={{ close: () => void answer(null), modal: true }}>
  <div class="head">
    <span class="ic"><Icon name="friends" size={26} /></span>
    <div>
      <span class="kick">VORDA Link</span>
      <h2 id="la-t" class="disp">Играть в «{o.name}» с друзьями?</h2>
    </div>
  </div>
  <ul class="why">
    <li><span class="dot"><Icon name="globe" size={15} /></span><span><b>Мир открывается сам</b> — как только ты зайдёшь в него, друзья смогут присоединиться.</span></li>
    <li><span class="dot"><Icon name="check" size={15} /></span><span><b>Без портов, Radmin и e4mc</b> — VORDA соединит вас сама, даже без лицензии Minecraft.</span></li>
    <li><span class="dot"><Icon name="userPlus" size={15} /></span><span><b>Заходят только приглашённые</b> — в игре нажми <span class="kbd">Alt V</span> → «Позвать друзей».</span></li>
  </ul>
  <div class="acts">
    <button class="btn primary big fx" disabled={busy} onclick={() => answer(true)} data-autofocus><Icon name="friends" size={18} />Включить VORDA Link</button>
    <button class="btn glass big fx" disabled={busy} onclick={() => answer(false)}>Играть одному</button>
  </div>
  <p class="muted small">Включить или выключить можно в любой момент — переключатель «VORDA Link» рядом с кнопкой «Играть».</p>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 80;
    background: rgba(5, 6, 9, 0.6);
    animation: fade 180ms var(--ease) both;
  }
  .la {
    position: fixed;
    z-index: 81;
    left: 50%;
    top: 50%;
    width: min(520px, calc(100vw - 32px));
    transform: translate(-50%, -50%);
    display: grid;
    gap: 14px;
    padding: 24px;
    border-radius: 22px;
    background: rgba(16, 17, 23, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.09);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    animation: la-in 220ms var(--ease) both;
  }
  @keyframes la-in {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 6px));
    }
  }
  .head {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .ic {
    display: grid;
    flex: none;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 16px;
    background: var(--ac-soft);
    color: var(--ac);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ac) 35%, transparent);
  }
  .kick {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--ac);
  }
  h2 {
    font-size: 20px;
    line-height: 1.2;
  }
  .why {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .why li {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 14px;
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
  }
  .why b {
    color: var(--ink);
  }
  .dot {
    display: grid;
    flex: none;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 9px;
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 14%, transparent);
  }
  .acts {
    display: flex;
    gap: 8px;
  }
  .acts .primary {
    flex: 1;
  }
  .small {
    font-size: 12px;
    line-height: 1.45;
  }
</style>
