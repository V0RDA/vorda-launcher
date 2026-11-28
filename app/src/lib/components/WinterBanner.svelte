<script lang="ts">
  // Баннер «Зимний фестиваль VORDA» на главной (docs/ideas/winter-2026.md): день сезона, сколько осталось,
  // кнопка в зимнюю коллекцию Мастерской. Закрывается до конца сезона — тема при этом остаётся.
  import Icon from '$lib/icons/Icon.svelte';
  import { season } from '$lib/state/season.svelte';
  import { go } from '$lib/state/router.svelte';
  import { plural } from '$lib/logic/text';
  import { sfx } from '$lib/sound/audio';

  const info = $derived(season.info);
  const key = $derived('vorda.ui.winterBanner.' + (info?.newYear ?? 'preview'));
  let hidden = $state(false);
  $effect(() => {
    try {
      hidden = localStorage.getItem(key) === 'hidden';
    } catch {
      hidden = false;
    }
  });
  // до начала сезона (тема включена вручную) — сколько дней до 1 декабря
  const until = $derived.by(() => {
    if (info) return 0;
    const t = season.today;
    const y = t.getMonth() === 11 ? t.getFullYear() + 1 : t.getFullYear();
    return Math.ceil((new Date(y, 11, 1).getTime() - new Date(t.getFullYear(), t.getMonth(), t.getDate()).getTime()) / 86_400_000);
  });

  function close() {
    hidden = true;
    sfx('close');
    try {
      localStorage.setItem(key, 'hidden');
    } catch {
      /* без хранилища — скроется до перезапуска */
    }
  }
  function open() {
    season.wantWinterShelf = true;
    go({ name: 'workshop' });
  }
</script>

{#if !hidden}
  <aside class="wb" aria-label="Зимний фестиваль VORDA">
    <span class="ic" aria-hidden="true"><Icon name="snow" size={22} /></span>
    <div class="tx">
      <div class="lbl">
        Зимний фестиваль VORDA
        {#if info}<span class="dn mono">· день {info.day} из {info.total}</span>{/if}
      </div>
      <b>
        {#if info && info.left > 0}Ещё {info.left} {plural(info.left, ['день', 'дня', 'дней'])}
        {:else if info}Последний день зимнего фестиваля
        {:else}Начнётся через {until} {plural(until, ['день', 'дня', 'дней'])} — 1 декабря{/if}
      </b>
      {#if info}
        <span class="bar" aria-hidden="true"><i style:transform="scaleX({info.day / info.total})"></i></span>
      {/if}
    </div>
    <button class="btn sm fx go" onclick={open}><Icon name="shirt" size={15} />Зимняя коллекция</button>
    <button class="x fx tight" aria-label="Скрыть зимний баннер" title="Скрыть до конца сезона" onclick={close}><Icon name="x" size={14} /></button>
  </aside>
{/if}

<style>
  .wb {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    max-width: 600px;
    margin-top: 22px;
    padding: 12px 12px 12px 14px;
    border-radius: var(--r2);
    /* без backdrop-filter: под баннером идёт снег, размытие пересчитывалось бы каждый кадр */
    background: linear-gradient(120deg, rgba(22, 36, 58, 0.86), rgba(14, 18, 30, 0.82));
    border: 1px solid rgba(170, 215, 255, 0.22);
    box-shadow:
      inset 0 1px 0 rgba(255, 255, 255, 0.08),
      0 10px 30px rgba(0, 0, 0, 0.3);
    animation: up 0.5s var(--ease-in) both;
  }
  /* «иней» по верхней кромке */
  .wb::before {
    content: '';
    position: absolute;
    left: 10px;
    right: 10px;
    top: -1px;
    height: 2px;
    border-radius: 2px;
    background: linear-gradient(90deg, transparent, rgba(220, 240, 255, 0.85), transparent);
  }
  .ic {
    flex: none;
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 12px;
    color: #cfeaff;
    background: radial-gradient(circle at 35% 30%, rgba(140, 200, 255, 0.35), rgba(70, 120, 190, 0.18));
    border: 1px solid rgba(170, 215, 255, 0.3);
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 4px;
  }
  .lbl {
    color: #9fd0ff;
  }
  .dn {
    letter-spacing: 0.04em;
    color: var(--ink-3);
  }
  b {
    font-size: 14px;
    font-weight: 700;
    line-height: 1.25;
  }
  .bar {
    display: block;
    height: 3px;
    margin-top: 3px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    transform-origin: left;
    background: linear-gradient(90deg, #8fd0ff, #ffffff);
  }
  .go {
    flex: none;
    background: rgba(160, 210, 255, 0.16);
    border-color: rgba(170, 215, 255, 0.32);
    color: #e8f5ff;
  }
  .go:hover {
    background: rgba(160, 210, 255, 0.26);
  }
  .x {
    position: absolute;
    top: -9px;
    right: -9px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--glass-solid);
    border: 1px solid var(--line-2);
    color: var(--ink-3);
  }
  .x:hover {
    color: #fff;
  }
</style>
