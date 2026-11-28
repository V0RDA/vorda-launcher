<script lang="ts" module>
  import type { CatalogKind } from '../bridge/content';
  import type { IconName } from '../icons/icons';
  // 'build' — конструктор своей сборки: не вкладка, а отдельная кнопка справа (OWNER-22-11, L22)
  export type CatalogTab = 'vorda' | 'build' | CatalogKind;
  // «Все сборки» убраны (23.11): каталог VORDA — это те же ~5000 сборок Modrinth и CurseForge, только с фильтрами,
  // оценкой «потянет ли ПК» и описаниями. Две вкладки с одними и теми же сборками путали.
  export const CATALOG_TABS: { id: CatalogTab; label: string; icon: IconName }[] = [
    { id: 'vorda', label: 'Сборки', icon: 'chest' },
    { id: 'mod', label: 'Моды', icon: 'puzzle' },
    { id: 'resourcepack', label: 'Ресурспаки', icon: 'texture' },
    { id: 'shader', label: 'Шейдеры', icon: 'shader' },
    { id: 'world', label: 'Карты', icon: 'worlds' },
    { id: 'datapack', label: 'Дополнения к миру', icon: 'map' },
    { id: 'plugin', label: 'Сервер и друзья', icon: 'plug' },
  ];
</script>

<script lang="ts">
  // Вкладки раздела «Сборки» по типам контента — общий Tabs в ленте Ribbon (на узком окне листаются в одну строку).
  // Справа — заметная кнопка «Собрать свою сборку»: открывает конструктор (Studio) вместо выдачи.
  // В конструкторе вкладок нет (23.11): люди кликали по ним посреди шагов и теряли сборку — остаётся «К каталогу».
  import Tabs from '../components/Tabs.svelte';
  import Ribbon from '../components/Ribbon.svelte';
  import Icon from '../icons/Icon.svelte';
  import { sfx } from '../sound/audio';

  let { tab = $bindable('vorda') }: { tab?: CatalogTab } = $props();
  const building = $derived(tab === 'build');
</script>

<div class="kt" class:solo={building}>
  {#if !building}
    <div class="rib">
      <Ribbon label="Тип контента">
        {#snippet children(track)}
          <div class="trk" use:track>
            <Tabs tabs={CATALOG_TABS} bind:value={tab} label="Тип контента" />
          </div>
        {/snippet}
      </Ribbon>
    </div>
  {/if}
  <button class="make fx" class:on={building} aria-pressed={building} title={building ? "Вернуться к каталогу" : "Собрать свою сборку: версия, загрузчик, моды"} onclick={() => ((tab = building ? 'vorda' : 'build'), sfx(building ? 'back' : 'open'))}>
    <span class="mi"><Icon name={building ? 'back' : 'wand'} size={18} tone="mono" /></span>
    <span>{building ? 'К каталогу' : 'Собрать свою сборку'}</span>
  </button>
</div>

<style>
  .kt {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    padding-right: 24px;
  }
  .rib {
    flex: 1;
    min-width: 0;
  }
  .trk {
    overflow-x: auto;
    scrollbar-width: none;
  }
  .trk::-webkit-scrollbar {
    display: none;
  }
  .trk :global(.tab) {
    white-space: nowrap;
    flex: none;
  }
  /* В конструкторе — только кнопка «К каталогу», прижатая вправо */
  .kt.solo {
    justify-content: flex-end;
  }
  .make {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    padding: 0 18px 0 6px;
    border-radius: 14px;
    font-weight: 800;
    font-size: 14px;
    white-space: nowrap;
    color: var(--ink);
    background: linear-gradient(var(--glass-solid), var(--glass-solid)) padding-box, linear-gradient(120deg, var(--ac), var(--brand)) border-box;
    border: 1.5px solid transparent;
    box-shadow: 0 8px 24px -12px var(--ac);
    transition:
      transform 180ms var(--ease),
      box-shadow var(--t-el);
  }
  .make:hover {
    transform: translateY(-2px);
    box-shadow: 0 12px 30px -10px var(--ac);
  }
  .make:active {
    transform: translateY(0) scale(0.98);
  }
  .mi {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    background: var(--ac);
    color: var(--ac-ink);
  }
  .make:not(.on):hover .mi {
    animation: wiggle 0.6s var(--ease);
  }
  @keyframes wiggle {
    30% {
      transform: rotate(-14deg) scale(1.08);
    }
    60% {
      transform: rotate(8deg);
    }
  }
  .make.on {
    background: var(--fill-2);
    border-color: var(--line-2);
    box-shadow: none;
  }
  .make.on .mi {
    background: var(--fill-3);
    color: var(--ink);
  }
  :global(:root[data-gfx='low']) .make {
    box-shadow: none;
  }
  :global(:root[data-gfx='low']) .make:hover {
    transform: none;
  }
  @media (max-width: 1100px) {
    .make {
      padding-right: 10px;
    }
    .make span:last-child {
      display: none;
    }
  }
</style>
