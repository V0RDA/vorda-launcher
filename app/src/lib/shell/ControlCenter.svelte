<script lang="ts">
  // Центр управления (ТЗ §4.9, Tab, лист снизу): музыка, звуки, «Не беспокоить», «Для слабых ПК»,
  // режим сна, загрузки с прогрессом и паузой, громкость звуков и музыки.
  import Sheet from '../components/Sheet.svelte';
  import Slider from '../components/Slider.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { ui } from '../state/ui.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { perf } from '../state/perf.svelte';
  import { app } from '../state/app.svelte';
  import { sleep } from '../state/sleep.svelte';
  import { go } from '../state/router.svelte';
  import { call } from '../bridge';
  import { sfx } from '../sound/audio';

  let sfxVol = $state(prefs.v.sfxVolume);
  let musVol = $state(prefs.v.musicVolume);
  $effect(() => {
    sfxVol = prefs.v.sfxVolume;
    musVol = prefs.v.musicVolume;
  });
  let lastGfx = prefs.v.gfx === 'low' ? 'auto' : prefs.v.gfx;

  const tiles = $derived<{ id: string; icon: IconName; label: string; on: boolean; sub: string; run: () => void }[]>([
    { id: 'music', icon: 'music', label: 'Музыка', on: prefs.v.music, sub: prefs.v.music ? 'Эмбиент' : 'Выкл.', run: () => prefs.set('music', !prefs.v.music) },
    { id: 'sfx', icon: prefs.v.sfx ? 'volume' : 'mute', label: 'Звуки', on: prefs.v.sfx, sub: prefs.v.sfx ? `${prefs.v.sfxVolume} %` : 'Выкл.', run: () => prefs.set('sfx', !prefs.v.sfx) },
    { id: 'dnd', icon: 'bellOff', label: 'Не беспокоить', on: prefs.v.dnd, sub: prefs.v.dnd ? 'Тихо' : 'Выкл.', run: () => prefs.set('dnd', !prefs.v.dnd) },
    {
      id: 'low',
      icon: 'bolt',
      label: 'Для слабых ПК',
      on: perf.level === 'low',
      sub: perf.level === 'low' ? 'Без частиц' : 'Выкл.',
      run: () => {
        if (prefs.v.gfx === 'low') prefs.set('gfx', lastGfx);
        else {
          lastGfx = prefs.v.gfx;
          prefs.set('gfx', 'low');
        }
      },
    },
    { id: 'sleep', icon: 'moon', label: 'Режим сна', on: prefs.v.sleepEnabled, sub: prefs.v.sleepEnabled ? 'Через 1 мин' : 'Выкл.', run: () => prefs.set('sleepEnabled', !prefs.v.sleepEnabled) },
  ]);

  function tile(t: (typeof tiles)[number]) {
    t.run();
    sfx(t.on ? 'off' : 'on');
  }
</script>

<Sheet side="bottom" title="Центр управления" onclose={() => ui.close()}>
  {#snippet head()}
    <h2 class="disp ttl">Центр управления</h2>
    <span class="muted hint"><span class="kbd">Tab</span> или <span class="kbd">Esc</span> — закрыть</span>
  {/snippet}
  <div class="cc">
    <div class="tiles">
      {#each tiles as t (t.id)}
        <button class="tile fx" class:on={t.on} role="switch" aria-checked={t.on} onclick={() => tile(t)}>
          <Icon name={t.icon} size={22} />
          <b>{t.label}</b>
          <span>{t.sub}</span>
        </button>
      {/each}
      <button class="tile fx" onclick={() => (ui.close(), sleep.now())}>
        <Icon name="sleep" size={22} /><b>Уснуть сейчас</b><span>Проснётся от мыши</span>
      </button>
    </div>

    <div class="cols">
      <div class="vol panel">
        <Slider label="Звуки" bind:value={sfxVol} min={0} max={100} step={1} disabled={!prefs.v.sfx} format={(x) => `${x} %`} oninput={(x) => prefs.set('sfxVolume', x)} />
        <Slider label="Музыка" bind:value={musVol} min={0} max={100} step={1} disabled={!prefs.v.music} format={(x) => `${x} %`} oninput={(x) => prefs.set('musicVolume', x)} />
      </div>

      <div class="dl panel">
        <div class="dh"><span class="lbl">Загрузки</span>{#if app.activeInstalls.length}<span class="mono muted">{app.activeInstalls.length}</span>{/if}</div>
        {#each app.activeInstalls as d (d.id)}
          <div class="di">
            <div class="dt">
              <b>{d.name}</b>
              <span class="mono">{Math.round(d.progress * 100)}%{d.paused ? ' · пауза' : d.speedKbs ? ` · ${(d.speedKbs / 1024).toFixed(1).replace('.', ',')} МБ/с` : ''}</span>
            </div>
            <span class="muted st">{d.note ?? d.stage}</span>
            <div class="dr">
              <span class="bar"><i style:transform="scaleX({d.progress})"></i></span>
              <button class="ibtn fx tight" onclick={() => call('install_pause', { id: d.id, paused: !d.paused })} aria-label={d.paused ? 'Продолжить загрузку' : 'Пауза'}><Icon name={d.paused ? 'play' : 'pause'} size={16} /></button>
              <button class="ibtn fx tight" onclick={() => call('install_cancel', { id: d.id })} aria-label="Отменить загрузку"><Icon name="x" size={16} /></button>
            </div>
          </div>
        {:else}
          <p class="muted empty">Сейчас ничего не качается. <button class="lnk" onclick={() => (ui.close(), go({ name: 'packs' }))}>Найти сборку</button></p>
        {/each}
      </div>
    </div>
  </div>
</Sheet>

<style>
  .ttl {
    font-size: 18px;
    font-weight: 700;
  }
  .hint {
    margin-left: auto;
    font-size: 12px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .cc {
    display: grid;
    gap: 14px;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 10px;
  }
  .tile {
    display: grid;
    gap: 4px;
    justify-items: start;
    padding: 14px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    text-align: left;
    color: var(--ink-2);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .tile b {
    color: #fff;
    margin-top: 6px;
  }
  .tile span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .tile.on {
    background: var(--ac);
    color: var(--ac-ink);
    border-color: transparent;
  }
  .tile.on b,
  .tile.on span {
    color: var(--ac-ink);
  }
  .cols {
    display: grid;
    grid-template-columns: 1fr 1.3fr;
    gap: 14px;
  }
  .vol,
  .dl {
    display: grid;
    gap: 14px;
    padding: 16px;
    align-content: start;
  }
  .dh {
    display: flex;
    justify-content: space-between;
  }
  .di {
    display: grid;
    gap: 4px;
  }
  .dt {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    font-size: 13px;
  }
  .st {
    font-size: 12px;
  }
  .dr {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .dr .bar {
    flex: 1;
  }
  .dr .ibtn {
    width: 32px;
    height: 32px;
  }
  .empty {
    font-size: 13px;
  }
  .lnk {
    color: var(--ac);
    font-weight: 700;
  }
</style>
