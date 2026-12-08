<script lang="ts">
  // Студия: recipes — «Рецепты и баланс» (концепт docs/concepts-07-12/studio-recipes.html: вкладки и конструктор из A,
  // постоянная корзина изменений из B, таблицы с «было → стало» из C). Ядро — src-tauri/src/studio_recipes.rs.
  import { onDestroy, onMount } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import type { StudioPanelProps } from '../modules';
  import { onDuoChanged } from '$lib/studio/duo/hook';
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
  import StatsTab from './StatsTab.svelte';
  import './ui.css';

  let { slug, pack }: StudioPanelProps = $props();

  // svelte-ignore state_referenced_locally
  const c = provide(new RecipesCtx(slug));
  type Tab = 'recipes' | 'conflicts' | 'materials' | 'loot' | 'ores' | 'spawns' | 'trades' | 'stats';
  let tab = $state<Tab>('recipes');
  let loadError = $state('');
  let busy = $state<'' | 'apply' | 'undo'>('');
  // ширина самой панели, а не окна: у Студии своя боковая колонка, и при 1366 px вкладкам остаётся ~1000
  let width = $state(0);

  async function load() {
    try {
      const waited = await c.load();
      loadError = '';
      // сразу открыть конфликты — только если автор не успел начать смотреть рецепты, пока читалась сборка
      if (!waited && (c.o?.conflicts.length ?? 0) > 0 && !c.spec.removed.length && !c.spec.recipes.length) tab = 'conflicts';
    } catch (e) {
      loadError = (e as Error).message;
    }
  }
  onMount(() => void load());
  // «Студия вдвоём»: друг поменял черновик — перечитать (своя неотправленная правка сольётся с его)
  // svelte-ignore state_referenced_locally
  const offDuo = onDuoChanged(slug, 'recipes', () => void c.duoReload().catch(() => {}));
  onDestroy(() => {
    offDuo();
    c.stop();
  });

  const prog = $derived(c.progress);
  const pct = $derived(prog && prog.total ? Math.round((prog.done / prog.total) * 100) : 0);
  const sec = (ms: number) => (ms / 1000).toLocaleString('ru-RU', { maximumFractionDigits: 1 });

  const o = $derived(c.o);
  const openConflicts = $derived([...(c.report?.conflicts ?? []), ...(o?.conflicts ?? [])].filter((x) => !keptOf(c.spec, x)).length);
  const tabs = $derived<{ id: Tab; title: string; icon: 'pickaxe' | 'alert' | 'layers' | 'chest' | 'cube' | 'skull' | 'coin' | 'sword'; badge?: string; warn?: boolean; off?: boolean }[]>([
    { id: 'recipes', title: 'Рецепты', icon: 'pickaxe', badge: num(o?.counts.recipes) },
    { id: 'conflicts', title: 'Конфликты', icon: 'alert', badge: c.analyzing ? '…' : openConflicts ? String(openConflicts) : '', warn: openConflicts > 0 },
    { id: 'materials', title: 'Одинаковые материалы', icon: 'layers', badge: c.analyzing ? '…' : o?.materials.length ? String(o.materials.length) : '' },
    { id: 'stats', title: 'Характеристики', icon: 'sword' },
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
    if (c.guest) return;
    busy = 'apply';
    // правки характеристик (новые или убранные) проверяем повторным снимком: игра должна прочитать новые числа
    const stats = (c.spec.stats?.length ?? 0) > 0 || (c.o?.applied?.stats?.length ?? 0) > 0;
    try {
      const r = await api.apply(slug, $state.snapshot(c.spec));
      const n = r.written.length + r.removed.length;
      toasts.ok('Изменения записаны', `${n} ${plural(n, 'файл', 'файла', 'файлов')}. Зайди в мир (или /reload), чтобы проверить. Откатить можно здесь же.`);
      for (const w of r.warnings) toasts.error('Обрати внимание', w);
      await c.load();
      if (stats) {
        toasts.ok('Проверяю в игре', 'Снимаю числа заново (≈15 с): итог — во вкладке «Характеристики».');
        void c.snapStatus(true);
      }
    } catch (e) {
      toasts.error('Не записалось', (e as Error).message);
    } finally {
      busy = '';
    }
  }

  async function undo() {
    if (c.guest) return;
    busy = 'undo';
    const stats = (c.o?.applied?.stats?.length ?? 0) > 0;
    try {
      const files = await api.undo(slug);
      toasts.ok('Откатил', `Вернул как было: ${files.length} ${plural(files.length, 'файл', 'файла', 'файлов')}.`);
      await c.load();
      if (stats) void c.snapStatus(true);
    } catch (e) {
      toasts.error('Откатить не вышло', (e as Error).message);
    } finally {
      busy = '';
    }
  }

  const loaderName = (l: string) => ({ forge: 'Forge', neoforge: 'NeoForge', fabric: 'Fabric', quilt: 'Quilt', vanilla: 'Без модов' })[l.split('-')[0]] ?? l;
</script>

<div class="rcp" bind:clientWidth={width}>
  {#if loadError}
    <div class="card fail"><p>{loadError}</p><button class="btn sm" onclick={load}>Повторить</button></div>
  {:else if !o}
    <div class="loading">
      <Icon name="loader" size={18} />
      <span>Открываю {pack.name}…</span>
    </div>
  {:else}
    {#if prog}
      <div class="reading" role="status" aria-live="polite">
        <ol class="stages" aria-label="Этапы чтения">
          <li class:now={prog.stage === 'list'} class:done={prog.stage !== 'list' && prog.total > 0}>Список модов</li>
          <li class:now={prog.stage === 'mods'} class:done={prog.stage === 'build'}>Моды {prog.stage === 'list' ? '' : `${prog.done} из ${prog.total || '…'}`}</li>
          <li class:now={prog.stage === 'build'}>Рецепты, добыча, генерация мира</li>
          <li>Конфликты</li>
        </ol>
        <div class="line">
          {#if prog.stage === 'list'}
            <b>Составляю список модов{prog.total ? `: ${prog.total} файлов` : ''}</b>
            <span class="muted">первое открытие сборки — названия и версии из каждого JAR, дальше мгновенно</span>
          {:else if prog.stage === 'build'}
            <b>Собираю рецепты, теги, добычу и генерацию мира</b>
          {:else if prog.total}
            <b>Читаю моды: {prog.done} из {prog.total}</b>
            {#if prog.current}<span class="cur">{prog.current}</span>{/if}
          {:else}
            <b>Готовлю список модов…</b>
          {/if}
          {#if prog.stage !== 'list'}<span class="muted">{prog.partial ? 'список и поиск — по уже прочитанным' : prog.cached ? `из кэша ${prog.cached}` : 'первое открытие — дальше быстрее'}</span>{/if}
        </div>
        <div class="bar" class:busy={prog.stage === 'build' || prog.stage === 'list'} aria-hidden="true"><i style:width="{prog.stage === 'build' || prog.stage === 'list' ? 100 : pct}%"></i></div>
      </div>
    {/if}
    <div class="sum">
      <span><b>{loaderName(o.loader)} {o.minecraft}</b></span>
      <span>{num(o.counts.mods)} модов</span>
      <span>{num(o.counts.recipes)} рецептов</span>
      <span>{num(o.counts.items)} предметов</span>
      <span>{num(o.counts.tags)} тегов</span>
      {#if c.analyzing}<span class="muted"><Icon name="loader" size={12} /> ищу конфликты и одинаковые материалы…</span>{/if}
      {#if !prog}<span class="muted">прочитано за {sec(o.readMs)} с{o.read?.cached ? ` · из кэша ${o.read.cached} из ${o.read.roots}` : ''}{o.skipped ? ` · ${o.skipped} файлов не прочитались` : ''}</span>{/if}
      {#if !o.fmt.datapacks}<span class="old">{o.minecraft}: датапаков нет — только посмотреть</span>{/if}
    </div>

    <nav class="tabs">
        {#each tabs as t (t.id)}
          <button class:on={tab === t.id} class:off={t.off} onclick={() => (tab = t.id)}>
            <Icon name={t.icon} size={16} />
            <span>{t.title}</span>
            {#if t.badge}<em class:warn={t.warn}>{t.badge}</em>{/if}
          </button>
        {/each}
    </nav>

    <div class="grid" class:narrow={width > 0 && width < 960}>
      <main>
        {#if tab === 'recipes'}<RecipesTab />
        {:else if tab === 'conflicts'}<ConflictsTab />
        {:else if tab === 'materials'}<MaterialsTab />
        {:else if tab === 'stats'}<StatsTab />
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
  .reading {
    display: grid;
    gap: 7px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--fill);
    font-size: 13px;
  }
  .reading .line {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    align-items: baseline;
    min-width: 0;
  }
  .reading .cur {
    min-width: 0;
    max-width: 40ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink-2);
  }
  .reading .muted {
    color: var(--ink-3);
  }
  .bar {
    height: 4px;
    border-radius: 99px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--ac);
    transition: width 0.3s ease;
  }
  .bar.busy i {
    opacity: 0.55;
    animation: busy 1.2s ease-in-out infinite alternate;
  }
  @keyframes busy {
    to {
      opacity: 1;
    }
  }
  .stages {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 12px;
    color: var(--ink-3);
  }
  .stages li::before {
    content: '○ ';
  }
  .stages li.now {
    color: var(--ink);
    font-weight: 600;
  }
  .stages li.now::before {
    content: '● ';
    color: var(--ac);
  }
  .stages li.done {
    color: var(--ink-2);
  }
  .stages li.done::before {
    content: '✓ ';
    color: var(--ok, var(--ac));
  }
  @media (prefers-reduced-motion: reduce) {
    .bar i {
      transition: none;
    }
    .bar.busy i {
      animation: none;
    }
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
    grid-template-columns: minmax(0, 1fr) 310px;
    gap: 12px;
    align-items: start;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    padding-bottom: 2px;
    border-bottom: 1px solid var(--line);
  }
  .tabs button {
    flex: none;
    display: flex;
    gap: 7px;
    align-items: center;
    padding: 8px 11px;
    white-space: nowrap;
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
  .grid.narrow {
    grid-template-columns: 1fr;
  }
  .grid.narrow > :global(.cart) {
    position: static;
    max-height: none;
  }
  @media (max-width: 1180px) {
    .grid {
      grid-template-columns: 1fr;
    }
    .grid > :global(.cart) {
      position: static;
      max-height: none;
    }
  }
</style>
