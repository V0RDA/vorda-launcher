<script lang="ts">
  // Студия: recipes — «Рецепты и баланс» (концепт docs/concepts-07-12/studio-recipes.html: вкладки и конструктор из A,
  // постоянная корзина изменений из B, таблицы с «было → стало» из C). Ядро — src-tauri/src/studio_recipes.rs.
  import { onMount } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import type { StudioPanelProps } from '../modules';
  import { api } from './api';
  import { RecipesCtx, provide } from './ctx.svelte';
  import { keptOf, plural } from './logic';
  import Cart from './Cart.svelte';
  import RecipesTab from './RecipesTab.svelte';
  import ConflictsTab from './ConflictsTab.svelte';
  import MaterialsTab from './MaterialsTab.svelte';
  import LootTab from './LootTab.svelte';
  import OresTab from './OresTab.svelte';
  import SpawnsTab from './SpawnsTab.svelte';
  import TradesTab from './TradesTab.svelte';
  import './ui.css';

  let { slug, pack }: StudioPanelProps = $props();

  // svelte-ignore state_referenced_locally
  const c = provide(new RecipesCtx(slug));
  type Tab = 'recipes' | 'conflicts' | 'materials' | 'loot' | 'ores' | 'spawns' | 'trades';
  let tab = $state<Tab>('recipes');
  let loadError = $state('');
  let busy = $state<'' | 'apply' | 'undo'>('');

  async function load() {
    try {
      await c.load();
      loadError = '';
      if ((c.o?.conflicts.length ?? 0) > 0 && !c.spec.removed.length && !c.spec.recipes.length) tab = 'conflicts';
    } catch (e) {
      loadError = (e as Error).message;
    }
  }
  onMount(() => void load());

  const o = $derived(c.o);
  const openConflicts = $derived([...(c.report?.conflicts ?? []), ...(o?.conflicts ?? [])].filter((x) => !keptOf(c.spec, x)).length);
  const tabs = $derived<{ id: Tab; title: string; icon: 'pickaxe' | 'alert' | 'layers' | 'chest' | 'cube' | 'skull' | 'coin'; badge?: string; warn?: boolean; off?: boolean }[]>([
    { id: 'recipes', title: 'Рецепты', icon: 'pickaxe', badge: num(o?.counts.recipes) },
    { id: 'conflicts', title: 'Конфликты', icon: 'alert', badge: openConflicts ? String(openConflicts) : '', warn: openConflicts > 0 },
    { id: 'materials', title: 'Одинаковые материалы', icon: 'layers', badge: o?.materials.length ? String(o.materials.length) : '' },
    { id: 'loot', title: 'Добыча', icon: 'chest', badge: num(o?.counts.loot) },
    { id: 'ores', title: 'Руды', icon: 'cube', badge: num(o?.counts.ores), off: !o?.fmt.ores },
    { id: 'spawns', title: 'Мобы', icon: 'skull', badge: num(o?.counts.spawns), off: !o?.fmt.spawns },
    { id: 'trades', title: 'Торговля', icon: 'coin', badge: o?.fmt.trades ? num(o?.counts.trades) : 'с 26.1', off: !o?.fmt.trades },
  ]);

  function num(n: number | undefined) {
    if (!n) return '';
    return n >= 10000 ? `${Math.round(n / 1000)} тыс.` : n.toLocaleString('ru-RU');
  }

  async function apply() {
    busy = 'apply';
    try {
      const r = await api.apply(slug, $state.snapshot(c.spec));
      const n = r.written.length + r.removed.length;
      toasts.ok('Изменения записаны', `${n} ${plural(n, 'файл', 'файла', 'файлов')}. Зайди в мир (или /reload), чтобы проверить. Откатить можно здесь же.`);
      for (const w of r.warnings) toasts.error('Обрати внимание', w);
      await c.load();
    } catch (e) {
      toasts.error('Не записалось', (e as Error).message);
    } finally {
      busy = '';
    }
  }

  async function undo() {
    busy = 'undo';
    try {
      const files = await api.undo(slug);
      toasts.ok('Откатил', `Вернул как было: ${files.length} ${plural(files.length, 'файл', 'файла', 'файлов')}.`);
      await c.load();
    } catch (e) {
      toasts.error('Откатить не вышло', (e as Error).message);
    } finally {
      busy = '';
    }
  }

  const loaderName = (l: string) => ({ forge: 'Forge', neoforge: 'NeoForge', fabric: 'Fabric', quilt: 'Quilt', vanilla: 'Без модов' })[l.split('-')[0]] ?? l;
</script>

<div class="rcp">
  {#if loadError}
    <div class="card fail"><p>{loadError}</p><button class="btn sm" onclick={load}>Повторить</button></div>
  {:else if !o}
    <div class="loading">
      <Icon name="loader" size={18} />
      <span>Читаю рецепты, добычу и генерацию мира из модов {pack.name}…</span>
    </div>
  {:else}
    <div class="sum">
      <span><b>{loaderName(o.loader)} {o.minecraft}</b></span>
      <span>{num(o.counts.mods)} модов</span>
      <span>{num(o.counts.recipes)} рецептов</span>
      <span>{num(o.counts.items)} предметов</span>
      <span>{num(o.counts.tags)} тегов</span>
      <span class="muted">прочитано за {(o.readMs / 1000).toLocaleString('ru-RU', { maximumFractionDigits: 1 })} с{o.skipped ? ` · ${o.skipped} файлов не прочитались` : ''}</span>
      {#if !o.fmt.datapacks}<span class="old">{o.minecraft}: датапаков нет — только посмотреть</span>{/if}
    </div>

    <div class="grid">
      <nav class="tabs">
        {#each tabs as t (t.id)}
          <button class:on={tab === t.id} class:off={t.off} onclick={() => (tab = t.id)}>
            <Icon name={t.icon} size={16} />
            <span>{t.title}</span>
            {#if t.badge}<em class:warn={t.warn}>{t.badge}</em>{/if}
          </button>
        {/each}
      </nav>

      <main>
        {#if tab === 'recipes'}<RecipesTab />
        {:else if tab === 'conflicts'}<ConflictsTab />
        {:else if tab === 'materials'}<MaterialsTab />
        {:else if tab === 'loot'}<LootTab />
        {:else if tab === 'ores'}<OresTab />
        {:else if tab === 'spawns'}<SpawnsTab />
        {:else}<TradesTab />{/if}
      </main>

      <Cart {busy} onapply={apply} onundo={undo} />
    </div>
  {/if}
</div>

<style>
  .rcp {
    display: grid;
    gap: 12px;
  }
  .loading {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 24px;
    color: var(--ink-3);
  }
  .fail {
    padding: 16px;
    display: grid;
    gap: 10px;
    justify-items: start;
    color: var(--bad);
  }
  .sum {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .sum .old {
    color: var(--warn);
    font-weight: 700;
  }
  .grid {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr) 320px;
    gap: 12px;
    align-items: start;
  }
  .tabs {
    display: grid;
    gap: 2px;
    position: sticky;
    top: 0;
  }
  .tabs button {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) auto;
    gap: 9px;
    align-items: center;
    padding: 9px 10px;
    border-radius: 10px;
    background: none;
    border: 0;
    color: var(--ink-2);
    text-align: left;
    font-size: 13.5px;
    cursor: pointer;
  }
  .tabs button:hover {
    background: var(--fill);
  }
  .tabs button.on {
    background: var(--ac-soft);
    color: var(--ink);
    font-weight: 700;
  }
  .tabs button.off {
    color: var(--ink-3);
  }
  .tabs em {
    font-style: normal;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .tabs em.warn {
    min-width: 20px;
    padding: 1px 6px;
    border-radius: 99px;
    background: var(--warn);
    color: #1b1406;
    text-align: center;
  }
  main {
    min-width: 0;
  }
  @media (max-width: 1280px) {
    .grid {
      grid-template-columns: 180px minmax(0, 1fr);
    }
    .grid > :global(.cart) {
      grid-column: 1 / -1;
      position: static;
      max-height: none;
    }
  }
  @media (max-width: 860px) {
    .grid {
      grid-template-columns: 1fr;
    }
    .tabs {
      position: static;
      grid-auto-flow: column;
      overflow-x: auto;
    }
  }
</style>
