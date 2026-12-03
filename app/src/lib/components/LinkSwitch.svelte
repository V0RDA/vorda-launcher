<script lang="ts">
  // Переключатель «VORDA Link» рядом с «Играть» (30.11, владелец: «галочка возле кнопки играть — включить VORDA Link
  // при заходе в мир»). Включён — мир сборки сам открывается друзьям, как только игрок в него зайдёт; звать — в окне VORDA
  // (Alt+V → «Позвать друзей»). Значение — настройка сборки `link` (on/off); не выбран — спросит LinkAsk при первом запуске.
  import Icon from '../icons/Icon.svelte';
  import { call } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { app } from '../state/app.svelte';

  let { slug, compact = false }: { slug: string; compact?: boolean } = $props();
  let on = $state<boolean | null>(null);
  let busy = $state(false);
  let shownFor = '';
  /** Счётчик своих запросов: ответ на старое чтение не перетирает свежий клик */
  let seq = 0;

  // 30.11 (видео владельца: «само по себе включается и выключается»): раньше при каждом перечитывании значение
  // сбрасывалось в «неизвестно» (рисуется как «выключено»), а после клика ждало ответа ядра — переключатель мигал
  // вкл → выкл → вкл. Теперь «неизвестно» — только при смене сборки, клик меняет вид сразу (откат — только при ошибке).
  $effect(() => {
    const s = slug;
    void app.linkRev; // ответ в окне «Играть с друзьями?» или переключатель на другом экране — перечитать
    if (s !== shownFor) {
      shownFor = s;
      on = null;
    }
    const mine = ++seq;
    void call('link_pack_get', { slug: s }).then((v) => {
      if (mine === seq && s === slug && !busy) on = v === 'on';
    }).catch(() => {});
  });

  async function toggle() {
    if (busy || on === null) return;
    const before = on;
    const next = !on;
    on = next;
    busy = true;
    seq++;
    try {
      await call('link_pack_set', { slug, on: next });
      sfx(next ? 'ready' : 'close');
      toasts.ok(next ? 'VORDA Link включён' : 'VORDA Link выключен', next ? 'Мир откроется друзьям сам, как только ты в него зайдёшь. Звать — Alt+V → «Позвать друзей».' : 'Мир останется только твоим. Включить снова — этим же переключателем.');
    } catch (e) {
      on = before;
      toasts.error('Не получилось переключить VORDA Link', (e as Error).message);
    } finally {
      busy = false;
    }
  }
</script>

<button
  class="ls fx"
  class:on
  class:compact
  role="switch"
  aria-checked={!!on}
  disabled={on === null}
  aria-busy={busy}
  onclick={toggle}
  title={on ? 'VORDA Link включён: мир откроется друзьям сам, как только ты в него зайдёшь' : 'Включи, чтобы друзья могли зайти в твой мир — без портов и Radmin'}
>
  <span class="ic"><Icon name="friends" size={compact ? 15 : 17} /></span>
  <span class="tx">
    <b>VORDA Link</b>
    {#if !compact}<small>{on ? 'Друзья смогут зайти' : 'Только для тебя'}</small>{/if}
  </span>
  <span class="sw" aria-hidden="true"><i></i></span>
</button>

<style>
  .ls {
    display: inline-flex;
    gap: 10px;
    align-items: center;
    height: 52px;
    padding: 0 12px 0 8px;
    border-radius: 16px;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    transition:
      background 160ms var(--ease),
      border-color 160ms var(--ease),
      color 160ms var(--ease);
  }
  .ls.compact {
    height: 40px;
    border-radius: 12px;
  }
  .ls:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.07);
  }
  .ls.on {
    color: var(--ink);
    background: color-mix(in srgb, var(--ok) 10%, transparent);
    border-color: color-mix(in srgb, var(--ok) 40%, transparent);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 11px;
    background: rgba(255, 255, 255, 0.06);
  }
  .compact .ic {
    width: 28px;
    height: 28px;
    border-radius: 9px;
  }
  .on .ic {
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 16%, transparent);
  }
  .tx {
    display: grid;
    text-align: left;
    line-height: 1.15;
  }
  .tx b {
    font-size: 13px;
  }
  .tx small {
    font-size: 11.5px;
    color: var(--ink-3, var(--ink-2));
  }
  .sw {
    position: relative;
    width: 34px;
    height: 20px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.14);
    transition: background 160ms var(--ease);
  }
  .sw i {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    transition: transform 160ms var(--ease);
  }
  .on .sw {
    background: var(--ok);
  }
  .on .sw i {
    transform: translateX(14px);
  }
</style>
