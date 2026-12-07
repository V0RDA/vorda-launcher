<script lang="ts">
  // Страница сборки в библиотеке (ТЗ §4.3): Обзор · Содержимое · Машина времени · Настройки сборки · Обслуживание.
  import { onDestroy } from 'svelte';
  import BoostCard from '$lib/components/BoostCard.svelte';
  import OptiFineCard from '$lib/components/OptiFineCard.svelte';
  import OptiFineStrip from '$lib/components/OptiFineStrip.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import Tabs from '$lib/components/Tabs.svelte';
  import Slider from '$lib/components/Slider.svelte';
  import Switch from '$lib/components/Switch.svelte';
  import Empty from '$lib/components/Empty.svelte';
  import EffectPicker from '$lib/components/EffectPicker.svelte';
  import VerdictPanel from '$lib/components/VerdictPanel.svelte';
  import AddModSheet from '$lib/components/AddModSheet.svelte';
  import { builder } from '$lib/builder/builderState.svelte';
  import LoaderVersionPicker from '$lib/components/LoaderVersionPicker.svelte';
  import GenCover from '$lib/components/GenCover.svelte';
  import { getLocalCover, setLocalCover } from '$lib/logic/localCovers';
  import { prefs } from '$lib/state/prefs.svelte';
  import { VERDICT_LABEL } from '$lib/logic/verdict';
  import { router, go } from '$lib/state/router.svelte';
  import { app } from '$lib/state/app.svelte';
  import { inFileManager, platformOf } from '$lib/logic/platform';
  import { ui } from '$lib/state/ui.svelte';
  import { labs, loadPulsePanel } from '$lib/state/labs.svelte';
  import { loadGuidePanel } from '$lib/guide/flag';
  import { toasts } from '$lib/state/toasts.svelte';
  import { call, type ContentItem, type ContentKind, type Folder, type InstanceSettings, type Loader, type MemPlan, type NexusChoice, type NexusMode, type Snapshot } from '$lib/bridge';
  import type { InstanceTab } from '$lib/logic/routes';
  import { gb, playTime, relTime } from '$lib/logic/text';
  import { toggleMessage } from '$lib/logic/content';
  import { memHint, memMax, memRedFrom, memZone, MEM_MIN, MEM_STEP } from '$lib/logic/memory';
  import { sfx } from '$lib/sound/audio';
  import { onFileDrop, baseName } from '$lib/shell/fileDrop';
  import LinkSwitch from '$lib/components/LinkSwitch.svelte';
  import { loadCloudStrip } from '$lib/cloud/flag';

  // Пока страница уходит (анимация смены раздела), маршрут уже другой — держим последнюю сборку, чтобы не мелькало «Сборки нет»
  let lastSlug = '';
  const slug = $derived(router.route.name === 'instance' ? (lastSlug = router.route.slug) : lastSlug);
  const i = $derived(app.library.find((x) => x.slug === slug) ?? null);
  let tab = $state<InstanceTab>(router.route.name === 'instance' ? (router.route.tab ?? 'overview') : 'overview');

  // Фон — сцена этой сборки, а не выбранной на главной
  $effect(() => {
    if (i) ui.scene = { id: i.packId ?? i.slug, cover: i.cover, effect: i.effect, calm: true };
  });
  onDestroy(() => (ui.scene = null));

  function setTab(t: InstanceTab) {
    router.replace({ name: 'instance', slug, tab: t });
  }

  /* ---------- Содержимое ---------- */
  let content = $state<ContentItem[] | null>(null);
  let kind = $state<ContentKind>('mod');
  let cq = $state('');
  let contentErr = $state<{ id: string; text: string } | null>(null);
  let contentRev = $state(0);
  $effect(() => {
    if (tab === 'content' && slug && content === null) void call('instance_content', { slug }).then((c) => (content = c));
  });
  // шейдеры есть, а Iris/Oculus нет — им нужен OptiFine (строка OptiFineStrip над списком)
  const ofNeeded = $derived(!!content && content.some((c) => c.kind === 'shader') && !content.some((c) => c.kind === 'mod' && c.enabled && /^(iris|oculus)$/i.test(c.modId ?? '')));
  const shownContent = $derived((content ?? []).filter((c) => c.kind === kind && (!cq || c.name.toLowerCase().includes(cq.toLowerCase()))));
  const kindCount = (k: ContentKind) => (content ?? []).filter((c) => c.kind === k).length;
  // Вердикт совместимости: проверяем при открытии и после любых правок содержимого
  const verdict = $derived(app.verdicts[slug]);
  $effect(() => {
    if (slug) void app.verify(slug);
  });
  const fatal = $derived(verdict?.level === 'fatal');
  let addOpen = $state(false);
  /** Лист «Обложка сборки» (своя картинка или готовый кадр; хранится у лаунчера) */
  let coverOpen = $state(false);
  async function setCover(c: string | null) {
    setLocalCover(i!.slug, c);
    await app.refreshLibrary();
  }
  // OptiFine включили в каталоге (OptiFineHit) — моды (его jar, выключенные конфликты) поменялись: перечитать
  $effect(() => {
    const on = (e: Event) => { if ((e as CustomEvent).detail === slug) void changed(); };
    addEventListener('vorda:optifine', on);
    return () => removeEventListener('vorda:optifine', on);
  });
  async function changed() {
    content = await call('instance_content', { slug });
    await app.verify(slug);
  }
  // Сверка с 1.x (29.11): перетащить моды на сборку (в 1.x — vorda-drop-files). .jar → моды; .zip → шейдеры или
  // ресурспаки — смотря какая вкладка «Содержимого» открыта (по умолчанию ресурспаки). Ядро само проверит загрузчик.
  $effect(() =>
    onFileDrop({
      hover: () => {},
      drop: (paths) => void dropFiles(paths),
    }),
  );
  async function dropFiles(paths: string[]) {
    if (!i) return;
    const jars = paths.filter((p) => /\.jar$/i.test(p));
    const zips = paths.filter((p) => /\.zip$/i.test(p));
    if (!jars.length && !zips.length) return toasts.error('Эти файлы не подходят', 'На сборку можно перетащить моды (.jar), шейдеры или ресурспаки (.zip).');
    const zipKind: ContentKind = tab === 'content' && kind === 'shader' ? 'shader' : 'resourcepack';
    for (const [k, list] of [['mod', jars], [zipKind, zips]] as [ContentKind, string[]][]) {
      if (!list.length) continue;
      const r = await call('instance_add_files', { slug, kind: k, paths: list });
      if (r.ok) toasts.ok(r.message, i.name);
      else toasts.error(`Не добавили: ${list.map(baseName).join(', ')}`, r.message);
    }
    await changed();
  }
  // Закрытые автором файлы (жалоба игрока, 22.11): что скачать, где, куда положить. Ядро убирает файл из списка, когда он на месте.
  const manualMods = $derived((i?.blocked ?? []).filter((b) => b.folder === 'mods').length);
  let manualCheck = $state(false);
  async function manualRecheck() {
    manualCheck = true;
    await app.refreshLibrary();
    manualCheck = false;
    if (!app.library.find((x) => x.slug === slug)?.blocked?.length) toasts.show({ title: 'Все файлы на месте', text: 'Можно играть.', icon: 'check' });
  }
  function forcePlay() {
    if (!i) return;
    toasts.show({ title: 'Запускаем без проверки модов', text: 'Если игра упадёт — разбор будет в карточке краша.', icon: 'alert' });
    void app.launch(i.slug, null, true);
  }

  async function toggle(c: ContentItem, on: boolean) {
    const r = await call('instance_toggle_content', { slug, id: c.id, on });
    if (r.ok) {
      content = (content ?? []).map((x) => (x.id === c.id ? { ...x, enabled: on } : x));
      contentErr = null;
      void app.verify(slug);
    } else {
      contentRev++; // пересоздать переключатель, чтобы он вернулся в прежнее положение
      contentErr = { id: c.id, text: toggleMessage(r) };
      sfx('error');
    }
  }
  // Сверка с 1.x (29.11): удалить мод из сборки — в 1.x было в «Моды», здесь можно было только выключить.
  // Файл удаляется насовсем, поэтому первое нажатие спрашивает «Удалить?», второе удаляет
  let sureRemove = $state<string | null>(null);
  async function removeContent(c: ContentItem) {
    if (sureRemove !== c.id) return void (sureRemove = c.id);
    sureRemove = null;
    try {
      await call('instance_remove_content', { slug, id: c.id });
      content = (content ?? []).filter((x) => x.id !== c.id);
      contentErr = null;
      toasts.ok(`${c.name} удалён`, c.file);
      void app.verify(slug);
    } catch (e) {
      contentErr = { id: c.id, text: String(e) };
      sfx('error');
    }
  }

  /* ---------- Машина времени ---------- */
  let snaps = $state<Snapshot[] | null>(null);
  let snapLabel = $state('');
  let snapBusy = $state(false);
  let confirmRestore = $state<string | null>(null);
  $effect(() => {
    if (tab === 'time' && slug && snaps === null) void call('instance_snapshots', { slug }).then((s) => (snaps = s));
  });
  async function snap() {
    snapBusy = true;
    const s = await call('instance_snapshot_create', { slug, label: snapLabel || 'Снимок вручную' });
    snaps = [s, ...(snaps ?? [])];
    snapLabel = '';
    snapBusy = false;
    toasts.ok('Снимок готов', `${s.label} · ${s.sizeMb} МБ`);
  }
  async function restore(s: Snapshot) {
    confirmRestore = null;
    toasts.show({ title: 'Восстанавливаем…', text: 'Перед этим сделаем страховочный снимок текущего состояния.', icon: 'history' });
    await call('instance_snapshot_restore', { slug, id: s.id });
    toasts.ok(`Вернули «${s.label}»`, new Date(s.createdAt).toLocaleString('ru-RU'));
  }
  const SNAP_KIND = { auto: 'Автоснимок', manual: 'Вручную', safe: 'Страховочный' };
  async function dropSnap(s: Snapshot) {
    try {
      await call('instance_snapshot_delete', { slug, id: s.id });
      snaps = (snaps ?? []).filter((x) => x.id !== s.id);
      toasts.ok('Снимок удалён', `${s.label} · освободилось ${s.sizeMb} МБ`);
    } catch (e) {
      toasts.error('Не получилось удалить снимок', String(e));
    }
  }

  /* ---------- Настройки сборки ---------- */
  let st = $state<InstanceSettings | null>(null);
  $effect(() => {
    if ((tab === 'settings' || tab === 'overview') && slug && st === null) void call('instance_settings', { slug }).then((s) => (st = s));
  });
  const ram = $derived(app.system?.ramMb ?? 8192);
  // План памяти — у ядра (memory_plan): ровно то, что уйдёт в -Xmx. Локальная таблица — пока ядро не ответило
  let plan = $state<MemPlan | null>(null);
  $effect(() => {
    if ((tab === 'settings' || tab === 'overview') && slug) void call('instance_memory_plan', { slug }).then((p) => (plan = p)).catch(() => {});
  });
  // Число «авто» — только из плана ядра (BRIDGE 1.4): своего правила у интерфейса нет
  const rec = $derived(plan ? Math.min(plan.needMb, plan.maxHeapMb) : null);
  let mem = $state(4096);
  $effect(() => {
    if (st) mem = st.memoryMb ?? rec ?? mem;
  });

  // Версия загрузчика: своя сборка — выбор из списка с проверкой; сборка из каталога — только чтение
  let lv = $state<string | null>(null);
  let lvBusy = $state(false);
  let lvFail = $state<{ message: string; detail: string | null } | null>(null);
  let lvKey = $state(0);
  // Сборка из каталога: сменить версию можно только после явного «отвязать от каталога» (BRIDGE 1.4 unlink)
  let unlinkAsk = $state(false);
  let unlinking = $state(false);
  async function setLoader(v: string) {
    if (!i || v === i.loaderVersion) return;
    lvBusy = true;
    lvFail = null;
    try {
      const r = await call('instance_set_loader', { slug, loaderVersion: v, unlink: unlinking || undefined });
      // Вердикт отклонённой версии — «что было бы», к сборке он не относится: её состояние проверяем заново
      if (r.ok && r.verdict) app.verdicts[slug] = r.verdict;
      else void app.verify(slug);
      if (r.ok) {
        sfx('ready');
        toasts.ok(r.message, r.verdict?.level === 'warning' ? r.verdict.issues[0]?.detail : 'Проверили моды — сборка запустится.');
        await app.refreshLibrary();
      } else {
        sfx('error');
        lvFail = { message: r.message, detail: r.verdict?.issues[0]?.detail ?? null };
        lv = i.loaderVersion;
        lvKey++;
      }
    } catch (e) {
      lvFail = { message: 'Не получилось сменить версию', detail: (e as Error).message };
      lv = i.loaderVersion;
      lvKey++;
    } finally {
      lvBusy = false;
    }
  }
  // VORDA Nexus для сборки (BRIDGE 1.14): спрашивать / ставить / не ставить
  let nexus = $state<NexusChoice | null>(null);
  $effect(() => {
    if (tab === 'settings' && slug) void call('nexus_choice', { slug }).then((n) => (nexus = n)).catch(() => {});
  });
  async function setNexus(mode: NexusMode) {
    try {
      nexus = await call('nexus_choice', { slug, mode });
      toasts.ok(mode === 'off' ? 'VORDA Nexus не будет ставиться' : mode === 'on' ? 'VORDA Nexus будет в сборке' : 'Спросим перед запуском', mode === 'off' ? 'Уберём его из сборки при следующем запуске. Друг без лицензии не сможет зайти в твой мир.' : 'Применится при следующем запуске.');
    } catch (e) {
      toasts.error('Не сохранилось', (e as Error).message);
    }
  }
  async function saveSettings(patch: Partial<InstanceSettings>) {
    // «Для слабых ПК» — это тоже автонастройка: включаем вместе, выключаем автонастройку — и слабый режим
    if (patch.lowPc) patch.autoTune = true;
    if (patch.autoTune === false) patch.lowPc = false;
    if (!st) return;
    st = { ...st, ...patch };
    st = await call('instance_settings_save', { slug, settings: $state.snapshot(st) as InstanceSettings });
    if ('memoryMb' in patch) plan = await call('instance_memory_plan', { slug }).catch(() => plan);
  }

  /* ---------- Обслуживание ---------- */
  let confirmDelete = $state(false);
  let busy = $state<string | null>(null);
  async function run(what: 'repair' | 'update' | 'copy') {
    busy = what;
    try {
      if (what === 'repair') {
        await call('instance_repair', { slug });
        toasts.ok('Сборка проверена', 'Битые файлы докачаны.');
      } else if (what === 'update') {
        await call('instance_update', { slug });
        toasts.show({ title: 'Обновляем', text: 'Перед обновлением сделан страховочный снимок.', icon: 'refresh' });
      } else {
        // Сверка с 1.x (29.11): «Русификация» здесь была всегда ошибкой (ядро не умеет переводить моды) — вместо неё
        // копия сборки, как «песочница» 1.x: пробуй моды в копии, оригинал не тронется
        const c = await call('instance_duplicate', { slug });
        toasts.ok('Копия готова', `«${c.name}» уже в библиотеке.`);
      }
      await app.refreshLibrary();
    } finally {
      busy = null;
    }
  }
  // «Поделиться»: общий лист shell/SharePack.svelte — ссылка playvorda.ru/p/<код> и «Отправить другу» в чат (29.11)
  const share = () => (ui.sharePack = slug);
  async function remove() {
    const name = i?.name;
    await call('instance_delete', { slug });
    await app.refreshLibrary();
    go({ name: 'library' });
    toasts.show({ title: `«${name}» удалена`, text: 'Снимки миров остались в папке backups.', icon: 'trash' });
  }
  const FOLDERS: { id: Folder; label: string }[] = [
    { id: 'root', label: 'Папка сборки' },
    { id: 'saves', label: 'Миры' },
    { id: 'mods', label: 'Моды' },
    { id: 'screenshots', label: 'Скриншоты' },
    { id: 'logs', label: 'Логи' },
    { id: 'config', label: 'Конфиги' },
  ];
</script>

{#if !i}
  <Empty icon="library" title="Сборки нет в библиотеке" text="Возможно, её удалили." action={{ label: 'В библиотеку', run: () => go({ name: 'library' }) }} />
{:else}
  <div class="ip">
    <div class="head">
      <button class="back fx tight" onclick={() => router.back()}><Icon name="back" size={16} />Назад <span class="kbd">Esc</span></button>
      <div class="hrow">
        <button class="hcb fx tight" onclick={() => ((coverOpen = true), sfx('open'))} aria-label="Сменить обложку сборки" title="Сменить обложку">
          {#if i.cover}<img class="hc" src={i.cover} alt="" width="160" height="90" />{:else}<span class="hc"><GenCover name={i.name} loader={i.loader} version={i.version} modCount={i.modCount} compact /></span>{/if}
          <span class="hcp"><Icon name="image" size={12} /></span>
        </button>
        <div class="ht">
          <h1 class="disp">{i.name}</h1>
          <p class="muted">{i.phrase || `${i.loader} ${i.version}`}</p>
        </div>
        <div class="ha">
          {#if i.state === 'error' && manualMods}
            <div class="blocked">
              <button class="btn big danger fx" onclick={() => call('instance_open_folder', { slug, folder: 'mods' })}><Icon name="folder" />Открыть папку mods</button>
              <button class="quiet fx tight" onclick={forcePlay}>Запустить всё равно</button>
            </div>
          {:else if i.state === 'error'}
            <button class="btn big danger fx" onclick={() => run('repair')} disabled={busy === 'repair'}><Icon name="wrench" />{busy === 'repair' ? 'Чиним…' : 'Починить'}</button>
          {:else if i.state === 'installing'}
            <button class="btn big fx" disabled>Ставим… {Math.round((i.progress ?? 0) * 100)}%</button>
          {:else if fatal}
            <!-- «Не запустится»: «Играть» заблокирована, ведём к причине; тихая ссылка — для тех, кто уверен -->
            <div class="blocked">
              <div class="brow">
                <button class="btn big primary fx" onclick={() => (ui.fix = { slug })}><Icon name="wand" />Исправить с VORDA AI</button>
                <button class="btn big danger fx" onclick={() => setTab('content')}><Icon name="alert" />{VERDICT_LABEL.fatal}</button>
              </div>
              <button class="quiet fx tight" onclick={forcePlay}>Запустить всё равно</button>
            </div>
          {:else}
            <button class="btn big primary fx" onclick={() => app.launch(i.slug)}><Icon name="play" />Играть</button>
            <LinkSwitch slug={i.slug} />
          {/if}
          {#if i.state !== 'installing'}
            <button class="btn big fx" onclick={() => (ui.optimize = slug)} title="Больше FPS и меньше памяти — с откатом одной кнопкой"><Icon name="gauge" />Оптимизировать</button>
            <!-- Студия: translate — «Перевести сборку» для игрока; сама решает, показываться ли (>5 % английского) -->
            {#await import('$lib/studio/translate/TranslateButton.svelte') then T}<T.default slug={i.slug} name={i.name} />{/await}
          {/if}
        </div>
      </div>
      {#if i.blocked?.length}
        <section class="manual" aria-labelledby="manual-t">
          <div class="mh">
            <Icon name="download" size={18} />
            <h2 id="manual-t">{manualMods ? 'Скачай вручную — без этого сборка не запустится' : 'Можно докачать вручную — играть это не мешает'}</h2>
          </div>
          <p class="muted small">Автор запретил скачивать эти файлы через сторонние лаунчеры, а на Modrinth их нет. Скачай каждый на сайте и положи в папку сборки{manualMods ? ' mods' : ''} — лаунчер заметит сам.</p>
          <ul>
            {#each i.blocked as b (b.folder + b.fileName)}
              <li>
                <span class="mn">{b.name}<span class="mono muted small">{b.folder}/{b.fileName}</span></span>
                {#if b.website}<button class="btn sm fx tight" onclick={() => b.website && call('open_url', { url: b.website })}><Icon name="external" size={14} />Страница файла</button>{/if}
              </li>
            {/each}
          </ul>
          <div class="ma">
            <button class="btn sm ghost fx" onclick={() => call('instance_open_folder', { slug, folder: manualMods ? 'mods' : 'root' })}><Icon name="folder" size={14} />Открыть папку</button>
            <button class="btn sm ghost fx" disabled={manualCheck} onclick={manualRecheck}><Icon name="refresh" size={14} />{manualCheck ? 'Проверяем…' : 'Я положил файлы'}</button>
          </div>
        </section>
      {/if}
      <Tabs
        label="Разделы сборки"
        bind:value={tab}
        onchange={setTab}
        tabs={[
          { id: 'overview', label: 'Обзор', icon: 'home' },
          { id: 'content', label: 'Содержимое', icon: 'layers' },
          { id: 'time', label: 'Машина времени', icon: 'history' },
          { id: 'settings', label: 'Настройки сборки', icon: 'sliders' },
          { id: 'service', label: 'Обслуживание', icon: 'wrench', badge: i.state === 'update' || i.state === 'error' ? 1 : 0 },
          // 07.12: Студия автора сборки — перевод, мир и спавн, квесты, рецепты, выпуск (lib/studio, docs/handoff/studio.md)
          { id: 'studio', label: 'Студия', icon: 'palette' },
          // Пульс — флаг сборки VITE_VORDA_PULSE и labs.json тестера; в публичной сборке вкладки и её кода нет
          ...(loadPulsePanel && labs.pulse ? [{ id: 'pulse' as const, label: 'Пульс', icon: 'gauge' as const }] : []),
          // Путеводитель — внутренний флаг сборки (VITE_VORDA_GUIDE), сюрприз к 01.12
          ...(loadGuidePanel ? [{ id: 'guide' as const, label: 'Путеводитель', icon: 'flag' as const }] : []),
        ]}
      />
    </div>

    <div class="body scroll">
      {#key tab}
        <div class="tp">
          {#if tab === 'overview'}
            <!-- нет закрытых модов — проверка совместимости их не видит и сказала бы «Готова к запуску» (аудит 26.11) -->
            {#if !manualMods}<VerdictPanel {slug} {verdict} compact onfixed={changed} />{/if}
            <div class="ov">
              <div class="stat panel"><span class="lbl">Время в игре</span><b class="mono">{playTime(i.playMinutes)}</b></div>
              <div class="stat panel"><span class="lbl">Последний запуск</span><b>{relTime(i.lastPlayed)}</b></div>
              <div class="stat panel"><span class="lbl">Память</span><b class="mono">{plan ? gb(plan.heapMb) : '…'}{plan?.mode === 'auto' ? ' · авто' : ''}</b></div>
              <div class="stat panel"><span class="lbl">Версия</span><b>{i.loader} {i.version}</b></div>
            </div>
            {#if i.state === 'update'}
              <div class="banner"><Icon name="refresh" /><span><b>Есть обновление сборки.</b> Перед обновлением лаунчер сделает снимок миров.</span><button class="btn sm primary fx" onclick={() => run('update')}>Обновить</button></div>
            {/if}
            <h2 class="lbl sec">Миры · {i.worlds.length}</h2>
            {#if i.worlds.length}
              <div class="worlds">
                {#each i.worlds as w (w.id)}
                  <div class="wr">
                    <Icon name="worlds" size={20} />
                    <span class="wn"><b>{w.name}</b><span>{w.mode} · {relTime(w.lastPlayed)}</span></span>
                    <button class="btn sm primary fx tight" onclick={() => app.launch(i.slug, w.id)}><Icon name="play" size={14} />Играть в этом мире</button>
                  </div>
                {/each}
              </div>
            {:else}
              <Empty icon="worlds" title="Миров пока нет" text="Игра откроется на экране «Одиночная игра» — там нажми «Создать мир»." action={{ label: 'Создать мир', icon: 'plus', run: () => app.launch(i.slug, null, false, true) }} />
            {/if}
            {#if loadCloudStrip && i.worlds.length}
              {#await loadCloudStrip() then M}<M.default slug={i.slug} worlds={i.worlds} packName={i.name} mc={i.version} />{/await}
            {/if}
          {:else if tab === 'content'}
            <div class="ctop">
              <div class="seg" role="tablist" aria-label="Тип содержимого">
                {#each [['mod', 'Моды'], ['shader', 'Шейдеры'], ['resourcepack', 'Пакеты ресурсов']] as [k, l] (k)}
                  <button class="chip fx tight" role="tab" aria-selected={kind === k} class:on={kind === k} onclick={() => ((kind = k as ContentKind), (contentErr = null))}>{l}<span class="mono n">{kindCount(k as ContentKind)}</span></button>
                {/each}
              </div>
              <label class="search"><Icon name="search" size={16} /><input type="search" placeholder="Найти" bind:value={cq} aria-label="Найти в содержимом" /></label>
              <button class="btn fx" onclick={() => call('instance_open_folder', { slug, folder: 'mods' })}><Icon name="folder" size={16} />Папка</button>
              <button class="btn fx" onclick={() => ((addOpen = true), sfx('open'))}><Icon name="plus" size={16} />Добавить мод</button>
              <button class="btn primary fx" onclick={() => builder.open({ mode: 'add', slug, name: i.name })}><Icon name="packs" size={16} />Из каталога</button>
            </div>
            {#if verdict?.level !== 'ok'}<VerdictPanel {slug} {verdict} onfixed={changed} />{/if}
            {#if kind !== 'resourcepack'}<OptiFineStrip {slug} needed={ofNeeded} tick={content?.length ?? 0} />{/if}
            {#if content === null}
              <p class="muted">Читаем папку сборки…</p>
            {:else if shownContent.length === 0}
              <Empty icon="puzzle" title={cq ? 'Ничего не нашлось' : 'Здесь пусто'} text={kind === 'shader' ? 'Шейдеры работают с Iris, Oculus или OptiFine. Перетащи .zip шейдера в папку shaderpacks.' : undefined} action={{ label: 'Открыть папку', run: () => call('instance_open_folder', { slug, folder: 'mods' }) }} />
            {:else}
              <div class="clist">
                {#each shownContent as c (c.id + ':' + contentRev)}
                  <div class="crow" class:off={!c.enabled}>
                    <div class="crm">
                      <Switch checked={c.enabled} label={c.name} hint={[c.file, c.requires.length ? `нужен: ${c.requires.join(', ')}` : ''].filter(Boolean).join(' · ')} onchange={(v) => toggle(c, v)} />
                      <button class="btn sm ghost fx tight" class:danger={sureRemove === c.id} onclick={() => removeContent(c)} onblur={() => sureRemove === c.id && (sureRemove = null)} aria-label="Удалить {c.name}" title="Удалить из сборки">{#if sureRemove === c.id}Удалить?{:else}<Icon name="trash" size={14} />{/if}</button>
                    </div>
                    {#if contentErr?.id === c.id}<p class="cerr" role="alert"><Icon name="alert" size={14} />{contentErr.text}</p>{/if}
                  </div>
                {/each}
              </div>
            {/if}
          {:else if tab === 'studio'}
            {#await import('$lib/studio/StudioPanel.svelte') then M}<M.default slug={i.slug} pack={{ name: i.name, minecraft: i.version, loader: i.loader }} />{/await}
          {:else if tab === 'guide' && loadGuidePanel}
            {#await loadGuidePanel() then M}<M.default slug={i.slug} pack={{ name: i.name, minecraft: i.version, loader: i.loader }} />{/await}
          {:else if tab === 'pulse' && loadPulsePanel && labs.pulse}
            {#await loadPulsePanel() then M}<M.default slug={i.slug} />{/await}
          {:else if tab === 'time'}
            <div class="snapnew panel">
              <Icon name="camera" />
              <input class="input" placeholder="Подпись снимка" bind:value={snapLabel} maxlength="60" />
              <button class="btn primary fx" disabled={snapBusy} onclick={snap}>{snapBusy ? 'Снимаем…' : 'Сделать снимок'}</button>
            </div>
            <p class="muted small">Автоснимков хранится 5, всего — до 20.</p>
            {#if snaps === null}
              <p class="muted">Загружаем снимки…</p>
            {:else if snaps.length === 0}
              <Empty icon="history" title="Снимков пока нет" />
            {:else}
              <div class="snaps">
                {#each snaps as s (s.id)}
                  <div class="snap">
                    <span class="dotk {s.kind}"></span>
                    <span class="sn"><b>{s.label}</b><span>{SNAP_KIND[s.kind]} · {relTime(s.createdAt)} · {s.sizeMb} МБ</span></span>
                    {#if confirmRestore === s.id}
                      <span class="conf">Текущие миры заменятся. Сначала сделаем страховочный снимок.</span>
                      <button class="btn sm primary fx tight" onclick={() => restore(s)}>Да, вернуть</button>
                      <button class="btn sm fx tight" onclick={() => (confirmRestore = null)}>Отмена</button>
                    {:else}
                      <button class="btn sm fx tight" onclick={() => (confirmRestore = s.id)}><Icon name="history" size={14} />Восстановить</button>
                      <!-- «Копия» из снимка была только тостом (копия не создавалась) — вместо неё удаление снимка (сверка с 1.x, 29.11) -->
                      <button class="btn sm ghost fx tight" onclick={() => dropSnap(s)}><Icon name="trash" size={14} />Удалить</button>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
          {:else if tab === 'settings'}
            {#if !st}
              <p class="muted">Загружаем настройки…</p>
            {:else}
              <div class="sets">
                {#if i.loader !== 'Vanilla'}
                  <section class="panel box">
                    <h2 class="lbl">Версия загрузчика</h2>
                    {#if i.packId && !unlinking}
                      <div class="ro"><b class="mono">{i.loader} {i.loaderVersion ?? '—'}</b><span>Версия из сборки автора: моды подобраны под неё.</span></div>
                      {#if unlinkAsk}
                        <div class="unlink" role="alert">
                          <b>Отвязать «{i.name}» от каталога?</b>
                          <span>Сборка станет твоей: обновления от автора больше не придут, «Обновить» в обслуживании пропадёт. Моды и миры останутся. Новую версию загрузчика лаунчер проверит — если сборка с ней не запустится, ничего не поменяется.</span>
                          <div class="row2"><button class="btn sm danger fx tight" onclick={() => ((unlinking = true), (unlinkAsk = false))}>Отвязать и выбрать версию</button><button class="btn sm fx tight" onclick={() => (unlinkAsk = false)}>Отмена</button></div>
                        </div>
                      {:else}
                        <button class="quiet fx tight" onclick={() => (unlinkAsk = true)}>Сменить версию — отвязать от каталога</button>
                      {/if}
                    {:else}
                      {#key lvKey}
                        <LoaderVersionPicker minecraft={i.version} loader={i.loader as Exclude<Loader, 'Vanilla'>} current={i.loaderVersion} bind:value={lv} disabled={lvBusy} onchange={setLoader} />
                        {#if unlinking}<p class="muted small">После смены версии сборка отвяжется от каталога.</p>{/if}
                      {/key}
                      {#if lvBusy}<p class="muted small">Меняем версию и проверяем моды…</p>{/if}
                      {#if lvFail}
                        <div class="lvfail" role="alert"><b>{lvFail.message}</b>{#if lvFail.detail}<span>{lvFail.detail}</span>{/if}</div>
                      {/if}
                    {/if}
                  </section>
                {/if}
                <BoostCard slug={i.slug} />
                <OptiFineCard slug={i.slug} />
                <section class="panel box">
                  <h2 class="lbl">Память для игры</h2>
                  <Switch checked={st.memoryMb === null} label="Подбирать автоматически" hint={!plan || rec === null ? 'Считаем, сколько памяти нужно сборке…' : plan.mode === 'auto' ? `Сколько нужно сборке, но не больше, чем можно дать игре: уйдёт ${gb(plan.heapMb)}` : `В авто было бы ${gb(rec)}`} onchange={(v) => saveSettings({ memoryMb: v ? null : mem })} />
                  <Slider
                    label="Выделить"
                    bind:value={mem}
                    min={MEM_MIN}
                    max={memMax(ram)}
                    step={MEM_STEP}
                    dangerFrom={memRedFrom(ram)}
                    disabled={st.memoryMb === null}
                    format={(v) => gb(v)}
                    marks={[4096, 6144, 8192, 12288, 16384].filter((m) => m <= memMax(ram)).map((m) => ({ value: m, label: `${m / 1024}` }))}
                    onchange={(v) => saveSettings({ memoryMb: v })}
                  />
                  {#if rec !== null}<p class="hint {memZone(mem, ram, rec)}">{memHint(mem, ram, rec)}</p>{/if}
                  {#if plan?.minMb}<p class="hint">Меньше {gb(plan.minMb)} ставить нельзя — так говорит автор сборки.</p>{/if}
                  {#if plan?.warning}<p class="hint tight">{plan.warning}</p>{/if}
                </section>
                <section class="panel box">
                  <h2 class="lbl">Игра</h2>
                  <Switch checked={st.autoTune} label="Автонастройка игры" hint="Графика под твой ПК" onchange={(v) => saveSettings({ autoTune: v })} />
                  <Switch checked={st.lowPc} label="Для слабых ПК" hint="Дальность 8 чанков, симуляция 6, без теней — больше FPS" onchange={(v) => saveSettings({ lowPc: v })} />
                  <Switch checked={st.link} label="VORDA Link" hint="Мир сам открывается друзьям, как только ты в него зайдёшь. Без VORDA+ — ты и 2 друга, с VORDA+ — ты и 6" onchange={(v) => (saveSettings({ link: v }), app.linkRev++)} />
                  <div class="gw">
                    <span class="gwt"><b>Окно игры</b><span>{st.fullscreen === 'default' ? `Как в общих настройках: ${prefs.v.gameFullscreen ? 'на весь экран' : `в окне ${prefs.v.gameWidth}×${prefs.v.gameHeight}`}` : st.fullscreen === 'on' ? 'Игра на весь экран' : 'Игра в окне — удобно переключаться'}</span></span>
                    <div class="seg" role="radiogroup" aria-label="Окно игры">
                      {#each [['default', 'Как везде'], ['on', 'Весь экран'], ['off', 'В окне']] as [k, l] (k)}
                        <button class="chip fx tight" role="radio" aria-checked={st.fullscreen === k} class:on={st.fullscreen === k} onclick={() => saveSettings({ fullscreen: k as InstanceSettings['fullscreen'] })}>{l}</button>
                      {/each}
                    </div>
                  </div>
                  {#if nexus?.fits}
                    <!-- VORDA Nexus для этой сборки (BRIDGE 1.14, 22.11): игрок сам решает, ставить ли мод -->
                    <div class="gw">
                      <span class="gwt"><b>VORDA Nexus</b><span>{nexus.mode === 'off' ? 'Не ставим. Друг без лицензии не сможет зайти в твой мир' : nexus.mode === 'on' ? 'Ставим: эмоции, вещи Мастерской, друзья без лицензии' : 'Спросим перед первым запуском'}</span></span>
                      <div class="seg" role="radiogroup" aria-label="VORDA Nexus в сборке">
                        {#each [['ask', 'Спрашивать'], ['on', 'Ставить'], ['off', 'Не ставить']] as [k, l] (k)}
                          <button class="chip fx tight" role="radio" aria-checked={nexus.mode === k} class:on={nexus.mode === k} onclick={() => setNexus(k as NexusMode)}>{l}</button>
                        {/each}
                      </div>
                    </div>
                  {/if}
                </section>
                <section class="panel box">
                  <h2 class="lbl">Java</h2>
                  <label class="fld"><span>Путь к Java</span><input class="input mono" placeholder="Автоматически (рекомендуется)" value={st.javaPath ?? ''} onchange={(e) => saveSettings({ javaPath: e.currentTarget.value || null })} /></label>
                  <label class="fld"><span>Параметры Java — для опытных</span><input class="input mono" placeholder="Необязательно" value={st.jvmArgs} onchange={(e) => saveSettings({ jvmArgs: e.currentTarget.value })} /></label>
                </section>
                <section class="panel box">
                  <h2 class="lbl">Эффект карточки</h2>
                  <EffectPicker value={st.effect} cover={i.cover} name={i.name} onchange={(e) => saveSettings({ effect: e })} />
                </section>
              </div>
            {/if}
          {:else}
            <div class="svc">
              {#each [{ id: 'repair', icon: 'wrench', t: 'Починить', d: 'Проверим все файлы сборки и докачаем повреждённые. Миры не трогаем.' }, { id: 'update', icon: 'refresh', t: 'Обновить', d: i.state === 'update' ? 'Есть новая версия. Перед обновлением — снимок.' : 'У тебя последняя версия.' }, { id: 'copy', icon: 'copy', t: 'Копия', d: 'Отдельная сборка с теми же модами и мирами — пробуй в ней, оригинал не тронется.' }] as a (a.id)}
                <div class="sv panel">
                  <span class="ic"><Icon name={a.icon as 'wrench'} /></span>
                  <span class="st"><b>{a.t}</b><span>{a.d}</span></span>
                  <button class="btn fx" disabled={busy !== null || (a.id === 'update' && i.state !== 'update')} onclick={() => run(a.id as 'repair')}>{busy === a.id ? 'Работаем…' : a.t}</button>
                </div>
              {/each}
              <div class="sv panel">
                <span class="ic"><Icon name="share" /></span>
                <span class="st"><b>Поделиться</b><span>Друг поставит ту же сборку.</span></span>
                <button class="btn fx" onclick={share}>Поделиться</button>
              </div>
              <div class="sv panel">
                <span class="ic"><Icon name="folder" /></span>
                <span class="st"><b>Открыть папку</b><span>Файлы сборки {inFileManager(platformOf(app.system))}.</span></span>
                <span class="folders">{#each FOLDERS as f (f.id)}<button class="chip fx tight" onclick={() => call('instance_open_folder', { slug, folder: f.id })}>{f.label}</button>{/each}</span>
              </div>
              <div class="sv panel danger">
                <span class="ic"><Icon name="trash" /></span>
                <span class="st"><b>Удалить сборку</b><span>Моды и настройки удалятся. Миры сохраним в снимок — вернуть можно 30 дней.</span></span>
                {#if confirmDelete}
                  <button class="btn danger fx" onclick={remove}>Да, удалить «{i.name}»</button>
                  <button class="btn fx" onclick={() => (confirmDelete = false)}>Отмена</button>
                {:else}
                  <button class="btn danger fx" onclick={() => (confirmDelete = true)}>Удалить</button>
                {/if}
              </div>
              <button class="ask fx" onclick={() => ui.ai(`Что-то не так со сборкой «${i.name}»`)}><Icon name="ai" size={18} />Спросить VORDA AI</button>
            </div>
          {/if}
        </div>
      {/key}
    </div>
  </div>
{/if}

{#if addOpen && i}
  <AddModSheet {slug} packName={i.name} loader="{i.loader} {i.version}" onclose={() => ((addOpen = false), sfx('close'))} onchanged={changed} />
{/if}

{#if coverOpen && i}
  {#await import('$lib/builder/CoverPicker.svelte') then M}
    <M.default value={getLocalCover(i.slug)} resetLabel="Вернуть как было" onpick={(c) => void setCover(c)} onclose={() => ((coverOpen = false), sfx('close'))} />
  {/await}
{/if}

<style>
  .ro {
    display: grid;
    gap: 4px;
  }
  .ro span,
  .small {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .unlink {
    display: grid;
    gap: 6px;
    padding: 12px;
    border-radius: var(--r1);
    background: var(--warn-soft);
    border: 1px solid rgba(255, 211, 107, 0.35);
  }
  .unlink span {
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .row2 {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .ro + .quiet {
    justify-self: start;
  }
  .lvfail {
    display: grid;
    gap: 4px;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--bad-soft);
    border: 1px solid rgba(255, 107, 107, 0.3);
  }
  .lvfail span {
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .blocked {
    display: grid;
    justify-items: end;
    gap: 4px;
  }
  .manual {
    display: grid;
    gap: 8px;
    max-width: 760px;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--bad-soft);
    border: 1px solid rgba(255, 107, 107, 0.3);
  }
  .manual .mh {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .manual h2 {
    margin: 0;
    font-size: 15px;
  }
  .manual p {
    margin: 0;
  }
  .manual ul {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .manual li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .manual .mn {
    display: grid;
    min-width: 0;
  }
  .manual .mn .mono {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .manual .ma {
    display: flex;
    gap: 8px;
  }
  .quiet {
    padding: 2px 6px;
    border-radius: 6px;
    font-size: 12px;
    color: var(--ink-3);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .quiet:hover {
    color: #fff;
  }
  .ip {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 4px 0 0 48px;
  }
  .head {
    display: grid;
    gap: 12px;
    padding-right: 32px;
  }
  .back {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    margin-left: -8px;
    border-radius: var(--r1);
    color: var(--ink-2);
    font-weight: 700;
  }
  .hrow {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .hcb {
    position: relative;
    flex: none;
    padding: 0;
    border: 0;
    background: none;
    border-radius: var(--r1);
    cursor: pointer;
  }
  .hcb:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 2px;
  }
  /* значок смены обложки: полупрозрачный, ярче при наведении — не мешает */
  .hcp {
    position: absolute;
    right: 5px;
    bottom: 5px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 99px;
    color: #fff;
    background: rgba(8, 9, 13, 0.4);
    border: 1px solid rgba(255, 255, 255, 0.16);
    opacity: 0.55;
    transition: opacity var(--t-micro) var(--ease);
  }
  .hcb:hover .hcp,
  .hcb:focus-visible .hcp {
    opacity: 1;
  }
  .hc {
    width: 128px;
    height: 72px;
    object-fit: cover;
    border-radius: var(--r1);
    overflow: hidden;
    flex: none;
  }
  span.hc > :global(*) {
    width: 100%;
    height: 100%;
  }
  .brow {
    display: flex;
    gap: 10px;
  }
  .gw {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
    padding: 12px 14px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.035);
  }
  /* подпись не сжимается в столбик «по слову в строке»: не влезают кнопки — уходят под неё */
  .gwt {
    flex: 1 1 180px;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .gw .seg {
    flex: none;
  }
  .gwt span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .ht {
    flex: 1;
    min-width: 0;
  }
  h1 {
    font-size: 30px;
    font-weight: 700;
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: 18px 32px 48px 0;
  }
  .tp {
    display: grid;
    gap: 16px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .ov {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 12px;
  }
  .stat {
    display: grid;
    gap: 6px;
    padding: 14px 16px;
  }
  .stat b {
    font-size: 18px;
  }
  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    color: var(--ac);
  }
  .banner span {
    flex: 1;
    color: var(--ink-2);
  }
  .sec {
    margin-top: 6px;
  }
  .worlds,
  .clist,
  .snaps {
    display: grid;
    gap: 6px;
  }
  .wr,
  .snap {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: rgba(14, 15, 21, 0.8);
    border: 1px solid var(--line);
  }
  .wn,
  .sn {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .wn span,
  .sn span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .ctop {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .seg {
    display: flex;
    gap: 6px;
    flex: 1;
  }
  .n {
    font-size: 11px;
    opacity: 0.7;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 10px;
    width: 220px;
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
  .crm {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .crm > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }
  .crow.off :global(.name) {
    color: var(--ink-3);
  }
  .cerr {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 6px 14px 10px;
    font-size: 12.5px;
    color: #ffb3b3;
    animation: pop var(--t-el) both;
  }
  .small {
    font-size: 12px;
  }
  .snapnew {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    color: var(--ac);
  }
  .snapnew .input {
    flex: 1;
  }
  .dotk {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--ink-4);
    flex: none;
  }
  .dotk.manual {
    background: var(--ac);
  }
  .dotk.safe {
    background: var(--ok);
  }
  .conf {
    font-size: 12px;
    color: var(--warn);
    max-width: 260px;
  }
  .sets {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(380px, 1fr));
    gap: 14px;
  }
  .box {
    display: grid;
    gap: 12px;
    padding: 16px;
    align-content: start;
  }
  .hint {
    font-size: 12.5px;
    color: var(--ok);
  }
  .hint.tight {
    color: #ff9b9b;
  }
  .hint.low {
    color: var(--warn);
  }
  .fld {
    display: grid;
    gap: 6px;
  }
  .fld > span {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .svc {
    display: grid;
    gap: 10px;
  }
  .sv {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 16px;
  }
  .sv .ic {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--r1);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .sv.danger .ic {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .st {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .st span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .folders {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-width: 50%;
    justify-content: flex-end;
  }
  .ask {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r1);
    color: var(--ac);
    font-weight: 700;
    border: 1px dashed var(--ac-line);
  }
</style>
