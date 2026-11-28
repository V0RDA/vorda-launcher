<script lang="ts">
  // Табличка для слабого ПК (решение владельца 27.11): одна, в углу, не мешает. «Выключить» — без анимаций и
  // графика «Для слабых ПК» (без размытия стекла, частиц и живой сцены); вернуть — Настройки → Интерфейс.
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import { prefs } from '../state/prefs.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { WEAK_PC_KEY } from '../logic/weakPc';

  let { onclose }: { onclose: () => void } = $props();

  function light() {
    prefs.set('motion', 'reduced');
    prefs.set('gfx', 'low');
    sfx('select');
    toasts.show({ title: 'Анимации выключены', text: 'Лаунчер стал легче. Вернуть — Настройки → Интерфейс.', icon: 'check' });
    onclose();
  }
  function later() {
    try {
      localStorage.setItem(WEAK_PC_KEY, String(Date.now()));
    } catch {
      /* нет хранилища — спросим в следующий раз */
    }
    sfx('close');
    onclose();
  }
</script>

<div class="weak glass" role="dialog" aria-labelledby="weak-t" aria-describedby="weak-d" use:layer={{ close: later, modal: false }}>
  <span class="ic"><Icon name="gauge" size={20} /></span>
  <div class="tx">
    <b id="weak-t" class="disp">У тебя слабый компьютер</b>
    <p id="weak-d">Советуем выключить анимации — лаунчер станет легче и не будет отнимать силы у игры.</p>
    <div class="acts">
      <button class="btn primary fx" onclick={light}>Выключить</button>
      <button class="btn ghost fx" onclick={later}>Не сейчас</button>
    </div>
  </div>
</div>

<style>
  .weak {
    position: fixed;
    z-index: calc(var(--z-modal) + 2);
    right: 24px;
    bottom: 24px;
    display: flex;
    gap: 14px;
    width: min(380px, calc(100vw - 48px));
    padding: 16px 18px;
    border-radius: 16px;
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.55);
    animation: fadeIn 0.3s both;
  }
  .ic {
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    color: var(--ac);
    background: rgba(255, 255, 255, 0.06);
  }
  .tx {
    display: grid;
    gap: 8px;
  }
  b {
    font-size: 16px;
  }
  p {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.45;
    color: var(--ink-2);
  }
  .acts {
    display: flex;
    gap: 8px;
  }
</style>
