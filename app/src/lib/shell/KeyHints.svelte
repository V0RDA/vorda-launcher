<script lang="ts">
  // Подсказки клавиш в правом нижнем углу (ТЗ §4). Отключаются крестиком или в настройках.
  import Icon from '../icons/Icon.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { router } from '../state/router.svelte';
  import { ui } from '../state/ui.svelte';
  import { toasts } from '../state/toasts.svelte';

  const base = $derived<[string, string, () => void][]>([
    ...(router.canBack ? [['Esc', 'Назад', () => router.back()] as [string, string, () => void]] : []),
    ['Tab', 'Центр управления', () => ui.open('control')],
    ['← ↑ → ↓', 'Выбор', () => {}],
  ]);

  function hide() {
    prefs.set('keyHints', false);
    toasts.show({ title: 'Подсказки скрыты', text: 'Вернуть: Настройки → Интерфейс.', icon: 'keyboard', action: { label: 'Вернуть', run: () => prefs.set('keyHints', true) } });
  }
</script>

<aside class="hints" aria-label="Подсказки клавиш">
  {#each ui.hints as [k, label] (k)}
    <span class="h"><span class="kbd">{k}</span>{label}</span>
  {/each}
  {#each base as [k, label, run] (k)}
    <button class="h" onclick={run} tabindex="-1"><span class="kbd">{k}</span>{label}</button>
  {/each}
  <button class="x" onclick={hide} aria-label="Скрыть подсказки клавиш" title="Скрыть подсказки"><Icon name="x" size={12} /></button>
</aside>

<style>
  .hints {
    position: fixed;
    right: 16px;
    bottom: 12px;
    z-index: calc(var(--z-page) + 1);
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 8px 6px 12px;
    border-radius: var(--r1);
    background: rgba(6, 7, 10, 0.72);
    border: 1px solid var(--line);
    font-size: 12px;
    color: var(--ink-3);
    animation: fadeIn 0.6s 0.4s both;
  }
  .h {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  button.h:hover {
    color: #fff;
  }
  .x {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 4px;
    color: var(--ink-4);
  }
  .x:hover {
    color: #fff;
    background: var(--fill);
  }
</style>
