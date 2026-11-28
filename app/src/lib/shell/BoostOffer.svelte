<script lang="ts">
  // Предложение FPS-бустера перед первым запуском тяжёлой сборки на слабом ПК: одна кнопка, без давления.
  // Ответ запоминается для сборки — больше не спросим; включить или выключить можно в настройках сборки.
  import Icon from '../icons/Icon.svelte';
  import { app } from '../state/app.svelte';
  import { layer } from '../actions/layer';

  const o = $derived(app.boostOffer!);
  let busy = $state(false);
  async function answer(on: boolean) {
    busy = true;
    await app.boostAnswer(on);
    busy = false;
  }
</script>

<div class="scrim" aria-hidden="true"></div>
<div class="bo" role="dialog" aria-modal="true" aria-labelledby="bo-t" use:layer={{ close: () => void answer(false), modal: true }}>
  <span class="ic"><Icon name="bolt" size={26} /></span>
  <h2 id="bo-t" class="disp">Включить FPS-бустер?</h2>
  <p>«{o.name}» — тяжёлая сборка для твоего ПК.</p>
  <ul>
    <li><Icon name="check" size={14} />Сама сборка не меняется</li>
    <li><Icon name="check" size={14} />Станет хуже или игра вылетит — выключим сами</li>
  </ul>
  <div class="acts">
    <button class="btn primary big fx" disabled={busy} onclick={() => answer(true)} data-autofocus><Icon name="bolt" size={18} />Включить и играть</button>
    <button class="btn ghost fx" disabled={busy} onclick={() => answer(false)}>Играть без него</button>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 80;
    background: rgba(5, 6, 9, 0.6);
    animation: fade 180ms var(--ease) both;
  }
  .bo {
    position: fixed;
    z-index: 81;
    left: 50%;
    top: 50%;
    width: min(460px, calc(100vw - 32px));
    transform: translate(-50%, -50%);
    display: grid;
    gap: 12px;
    padding: 24px;
    border-radius: 22px;
    background: rgba(16, 17, 23, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.09);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    animation: bo-in 220ms var(--ease) both;
  }
  @keyframes bo-in {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 6px));
    }
  }
  .ic {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 16px;
    background: rgba(255, 196, 77, 0.14);
    color: #ffc44d;
    box-shadow: inset 0 0 0 1px rgba(255, 196, 77, 0.3);
  }
  h2 {
    font-size: 20px;
  }
  p {
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--ink-2);
  }
  ul {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
    color: var(--ink-2);
  }
  li {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  li :global(svg) {
    color: var(--ok);
    flex: none;
  }
  .acts {
    display: flex;
    gap: 8px;
    margin-top: 6px;
  }
  .acts .primary {
    flex: 1;
  }
</style>
