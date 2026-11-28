<script lang="ts">
  // Библиотека (ТЗ §4.3): установленные и сохранённые сборки, «Добавить», перетаскивание .mrpack/.zip.
  import Icon from '$lib/icons/Icon.svelte';
  import PackCard from '$lib/components/PackCard.svelte';
  import Empty from '$lib/components/Empty.svelte';
  import { app } from '$lib/state/app.svelte';
  import { ui } from '$lib/state/ui.svelte';
  import { builder } from '$lib/builder/builderState.svelte';
  import { go } from '$lib/state/router.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { call, type Instance } from '$lib/bridge';
  import { playTime, relTime } from '$lib/logic/text';
  import { sfx } from '$lib/sound/audio';
  import { onFileDrop, baseName } from '$lib/shell/fileDrop';

  type F = 'all' | 'fav' | 'update' | 'problems';
  let filter = $state<F>('all');
  let q = $state('');
  let drag = $state(false);
  // Вердикты всех сборок: карточка честно говорит «Готова / Может не запуститься / Не запустится»
  $effect(() => {
    // Сводка проверки уже лежит в Instance.verify (ядро 1.3) — полную проверку зовём, только если её нет
    for (const i of app.library) if (i.state !== 'installing' && !app.verdicts[i.slug] && !i.verify) void app.verify(i.slug);
  });

  const list = $derived(
    app.sortedLibrary.filter((i) => {
      if (filter === 'fav' && !i.favorite) return false;
      if (filter === 'update' && i.state !== 'update') return false;
      if (filter === 'problems' && i.state !== 'error') return false;
      return !q || i.name.toLowerCase().includes(q.toLowerCase());
    }),
  );
  const counts = $derived({
    all: app.library.length,
    fav: app.library.filter((i) => i.favorite).length,
    update: app.library.filter((i) => i.state === 'update').length,
    problems: app.library.filter((i) => i.state === 'error').length,
  });
  const tabs: { id: F; label: string }[] = [
    { id: 'all', label: 'Все' },
    { id: 'fav', label: 'Избранные' },
    { id: 'update', label: 'Есть обновление' },
    { id: 'problems', label: 'Проблемы' },
  ];

  async function repair(i: Instance) {
    // Закрытые автором моды «Починить» не скачает — ведём к списку файлов на странице сборки (аудит 26.11)
    if (i.blocked?.some((b) => b.folder === 'mods')) return go({ name: 'instance', slug: i.slug });
    toasts.show({ title: `Чиним «${i.name}»`, text: 'Проверяем файлы и докачиваем битые.', icon: 'wrench' });
    await call('instance_repair', { slug: i.slug });
    await app.refreshLibrary();
    toasts.ok(`«${i.name}» в порядке`, 'Можно играть.');
  }

  // Перетаскивание .mrpack / .zip. Сверка с 1.x (29.11): раньше брали File.path — его нет в WebView2, и ядро
  // отклоняло имя без пути, сборка не добавлялась. Теперь пути — из события окна Tauri (shell/fileDrop.ts).
  $effect(() =>
    onFileDrop({
      hover: (on) => (drag = on),
      drop: (paths) => void dropPack(paths[0]),
    }),
  );
  async function dropPack(path: string) {
    if (!/\.(mrpack|zip)$/i.test(path)) return toasts.error('Это не сборка', 'Подойдёт файл .mrpack (Modrinth) или .zip (CurseForge). Моды (.jar) перетаскивай на страницу сборки.');
    try {
      const inst = await call('instance_import', { path });
      await app.refreshLibrary();
      sfx('ready');
      toasts.ok(`«${inst.name}» добавлена`, 'Ставим моды — прогресс на карточке.', { label: 'Открыть', run: () => go({ name: 'instance', slug: inst.slug }) });
    } catch (e) {
      toasts.error(`Не получилось добавить ${baseName(path)}`, String(e));
    }
  }
</script>

<div class="lib" role="region" aria-label="Библиотека">
  <div class="toolbar">
    <h1 class="disp">Библиотека</h1>
    <div class="seg" role="tablist" aria-label="Показать">
      {#each tabs as t (t.id)}
        {#if t.id === 'all' || counts[t.id]}
          <button class="chip fx tight" role="tab" aria-selected={filter === t.id} class:on={filter === t.id} onclick={() => ((filter = t.id), sfx('select'))}>{t.label}<span class="mono n">{counts[t.id]}</span></button>
        {/if}
      {/each}
    </div>
    <div class="grow"></div>
    <label class="search"><Icon name="search" size={17} /><input type="search" placeholder="Найти в библиотеке" bind:value={q} aria-label="Найти в библиотеке" /></label>
    <button class="btn glass fx build" onclick={() => builder.openStudio()} aria-label="Собрать свою" title="Собрать свою"><Icon name="pickaxe" size={18} /><span class="bt">Собрать свою</span></button>
    <button class="btn primary fx add" onclick={() => ui.open('add')} aria-label="Добавить" title="Добавить"><Icon name="plus" size={18} /><span class="bt">Добавить</span></button>
  </div>

  <div class="scroll body">
    {#if app.library.length === 0}
      <Empty icon="library" title="Здесь будут твои сборки" text="Или перетащи сюда .mrpack / .zip" action={{ label: 'Открыть каталог', icon: 'packs', run: () => go({ name: 'packs' }) }} second={{ label: 'Собрать свою', run: () => builder.openStudio() }} />
    {:else if list.length === 0}
      <Empty icon="search" title="Ничего не нашлось" action={{ label: 'Показать все', run: () => ((filter = 'all'), (q = '')) }} />
    {:else}
      <div class="grid">
        {#each list as i (i.slug)}
          <PackCard
            name={i.name}
            phrase={i.phrase}
            cover={i.cover}
            effect={i.effect}
            loader={i.loader}
            version={i.version}
            modCount={i.modCount}
            status={i.state}
            progress={i.progress ?? app.installs[i.slug]?.progress ?? null}
            error={i.error}
            meta={i.lastPlayed ? `${playTime(i.playMinutes)} · ${relTime(i.lastPlayed)}` : 'Ещё не запускалась'}
            onopen={() => go({ name: 'instance', slug: i.slug })}
            onplay={() => app.launch(i.slug)}
            onrepair={() => repair(i)}
            verdict={app.verdicts[i.slug]?.level ?? i.verify?.level ?? null}
            verdictText={app.verdicts[i.slug]?.issues[0]?.title ?? (i.verify?.fatal ? `проблем: ${i.verify.fatal}` : null)}
            crashed={!!app.crashed[i.slug]}
            onfixit={() => (ui.fix = { slug: i.slug })}
          />
        {/each}
      </div>
    {/if}
  </div>

  {#if drag}
    <div class="drop" aria-hidden="true"><Icon name="upload" size={40} /><b>Отпусти, чтобы добавить сборку</b><span>.mrpack или .zip</span></div>
  {/if}
</div>

<style>
  .lib {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 8px 0 0 48px;
  }
  /* аудит 26.11: при 1280 px и всех фильтрах «Добавить» уезжала за край — теперь сжимается поиск */
  .toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-right: 32px;
  }
  .toolbar > :global(.btn),
  .toolbar h1 {
    flex-shrink: 0;
  }
  h1 {
    font-size: 26px;
    font-weight: 700;
    margin-right: 4px;
  }
  .seg {
    display: flex;
    gap: 6px;
    /* фильтров много, окно узкое — фильтры прокручиваются, а не выталкивают кнопки за край */
    flex: 0 0.02 auto;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .seg > :global(*) {
    flex-shrink: 0;
  }
  /* узкое окно (от 1100 px): «Собрать свою» — одной иконкой, место — фильтрам */
  @media (max-width: 1260px) {
    .build .bt {
      display: none;
    }
  }
  @media (max-width: 1160px) {
    .add .bt {
      display: none;
    }
  }
  .n {
    font-size: 11px;
    opacity: 0.7;
  }
  .grow {
    flex: 1;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 12px;
    width: 240px;
    flex: 0 8 240px;
    min-width: 130px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--ink-3);
  }
  .search input {
    flex: 1;
    border: 0;
    background: none;
    min-width: 0;
    height: 100%;
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: 20px 32px 48px 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 18px;
  }
  .drop {
    position: absolute;
    inset: 12px 24px 24px 36px;
    display: grid;
    place-items: center;
    align-content: center;
    gap: 8px;
    border-radius: var(--r3);
    border: 2px dashed var(--ac);
    background: rgba(6, 7, 10, 0.86);
    color: var(--ac);
    animation: fadeIn var(--t-el) both;
    pointer-events: none;
  }
  .drop span {
    color: var(--ink-3);
  }
</style>
