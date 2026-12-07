<script lang="ts">
  // «Студия» — вкладка карточки сборки (владелец 07.12): слева модули, справа панель выбранного.
  // Панели модулей — lib/studio/<id>/Panel.svelte, грузятся лениво (modules.ts). Чего ещё нет — «в работе».
  import Icon from '$lib/icons/Icon.svelte';
  import { STUDIO_MODULES, panelOf, type StudioModuleId, type StudioPanelProps } from './modules';
  import DuoBar from './duo/DuoBar.svelte';

  let { slug, pack }: StudioPanelProps = $props();
  let current = $state<StudioModuleId>('translate');
  const mod = $derived(STUDIO_MODULES.find((m) => m.id === current) ?? STUDIO_MODULES[0]);
  const load = $derived(panelOf(current));
</script>

<div class="studio">
  <nav class="side" aria-label="Модули Студии">
    {#each STUDIO_MODULES as m (m.id)}
      <button class="item" class:on={m.id === current} aria-current={m.id === current ? 'page' : undefined} onclick={() => (current = m.id)}>
        <span class="ic"><Icon name={m.icon} size={18} /></span>
        <span class="tx">
          <b>{m.title}</b>
          <small>{m.hint}</small>
        </span>
        {#if !panelOf(m.id)}<span class="soon">скоро</span>{/if}
      </button>
    {/each}
  </nav>

  <section class="main">
    <!-- Студия вдвоём: кто здесь, «Позвать в Студию», журнал, конфликты (lib/studio/duo, docs/handoff/studio-duo.md) -->
    <DuoBar {slug} {pack} />
    {#if load}
      {#key current}
        {#await load()}
          <p class="muted">Загружаю…</p>
        {:then M}
          <M.default {slug} {pack} />
        {:catch}
          <p class="muted">Не удалось открыть «{mod.title}». Перезапусти лаунчер.</p>
        {/await}
      {/key}
    {:else}
      <div class="wip">
        <span class="ic big"><Icon name={mod.icon} size={28} /></span>
        <h3>{mod.title}</h3>
        <p>{mod.hint}. Раздел в работе — появится в одном из следующих обновлений.</p>
      </div>
    {/if}
  </section>
</div>

<style>
  .studio {
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 16px;
    min-height: 420px;
  }
  .side {
    display: grid;
    gap: 6px;
    align-content: start;
  }
  .item {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 12px;
    text-align: left;
    color: var(--ink);
    background: transparent;
    border: 1px solid transparent;
    transition: background 0.15s, border-color 0.15s;
  }
  .item:hover {
    background: rgba(255, 255, 255, 0.04);
  }
  .item.on {
    background: rgba(255, 196, 77, 0.08);
    border-color: rgba(255, 196, 77, 0.28);
  }
  .ic {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.05);
  }
  .ic.big {
    width: 56px;
    height: 56px;
    border-radius: 16px;
  }
  .tx {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .tx b {
    font-size: 14px;
  }
  .tx small {
    font-size: 12px;
    color: var(--ink-2);
    line-height: 1.35;
  }
  .soon {
    margin-left: auto;
    flex: none;
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 999px;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.06);
  }
  .main {
    min-width: 0;
  }
  .wip {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 56px 24px;
    text-align: center;
    color: var(--ink-2);
  }
  .wip h3 {
    color: var(--ink);
    font-size: 18px;
  }
  .wip p {
    max-width: 420px;
    line-height: 1.5;
  }
  .muted {
    color: var(--ink-2);
    padding: 24px;
  }
  @media (max-width: 900px) {
    .studio {
      grid-template-columns: 1fr;
    }
  }
</style>
