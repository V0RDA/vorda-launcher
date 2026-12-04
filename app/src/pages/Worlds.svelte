<script lang="ts">
  // Миры (ТЗ §4.4): «Серверы VORDA» (свои серверы, ServersVorda.svelte) и свой мир для друзей через VORDA Link.
  // Решение владельца 27.11 (docs/РЕШЕНИЯ-27-11.md): здесь только миры и серверы VORDA. Личные «Серверы 24/7» —
  // во вкладке «Сервер 24/7», сюда не дублируются.
  import Icon from '$lib/icons/Icon.svelte';
  import { ui } from '$lib/state/ui.svelte';
  import CompanyWorlds from '$lib/components/CompanyWorlds.svelte';
</script>

<div class="wp scroll">
  <header>
    <h1 class="disp">Миры</h1>
  </header>

  <!-- «Серверы VORDA» (26.11): свои серверы за прокси VORDA — анархия и модовые «Скоро» (pages/ServersVorda.svelte). -->
  {#await import('./ServersVorda.svelte') then m}
    <m.default />
  {/await}

  <!-- «Мир компании» (04.12): общий мир друзей без постоянного хоста (link/world, CompanyWorlds.svelte). -->
  <CompanyWorlds />

  <h2 class="lbl">Свой мир для друзей</h2>
  <div class="oc panel">
    <span class="ic"><Icon name="monitor" size={22} /></span>
    <div class="ot">
      <b>Открыть свой мир друзьям</b>
      <span>Бесплатно через VORDA Link: «Открыть друзьям» (<span class="kbd">Shift Tab</span> в игре). Без VORDA+ — ты и 2 друга, с VORDA+ — ты и 6.</span>
    </div>
    <button class="btn fx" onclick={() => ui.ai('Как открыть мир друзьям через VORDA Link?')}><Icon name="ai" size={16} />Как это работает</button>
  </div>
</div>

<style>
  .wp {
    height: 100%;
    padding: 8px 32px 48px 48px;
    display: grid;
    align-content: start;
    gap: 16px;
  }
  header {
    display: grid;
    gap: 6px;
  }
  h1 {
    font-size: 26px;
    font-weight: 700;
  }
  .oc {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r1);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .ot {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .ot span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
</style>
