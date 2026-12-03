<script lang="ts">
  // Конструктор сборки — экран во вкладке «Сборки» (OWNER-22-11, L7). Три шага: версия → загрузчик → что добавить.
  // Справа всё время видна «Твоя сборка»: обложка, название, корзина с проверкой совместимости (план ядра
  // пересчитывается сам), главная кнопка и «что дальше». Сменил версию с полной корзиной — план проверит всё заново.
  // «Чистый Minecraft» — здесь же: «Без модов» на шаге загрузчика. Черновик живёт, пока открыт лаунчер.
  import { untrack, type Snippet } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import ModIcon from '../components/ModIcon.svelte';
  import type { IconName } from '../icons/icons';
  import { CATALOG_TABS } from '../content/KindTabs.svelte';
  import GenCover from '../components/GenCover.svelte';
  import CoverPicker from './CoverPicker.svelte';
  import { setLocalCover } from '../logic/localCovers';
  import LoaderVersionPicker from '../components/LoaderVersionPicker.svelte';
  import ContentBrowser from '../content/ContentBrowser.svelte';
  import ProjectView from '../content/ProjectView.svelte';
  import { call, type Loader, type OptiFineVersion, type Verdict } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { contentApi, type BuildProgress, type CatalogKind, type ContentHit, type ContentPlan, type ContentSet, type ContentTarget, type Addon, type AddonList } from '../bridge/content';
  import {
    KIND_LABEL, buildAction, cartAdd, cartFromHit, cartRemove, cartRemoveSet, cartSignature, cartSummary, coreLoader, formatSize,
    planBadge, planFor, plural, unfitKeys, replacements, cartReplace,
  } from '../content/logic';
  import { defaultVersion, type LoaderVersion } from '../logic/loaderVersions';
  import { formatCount, type CartItem } from '../content/logic';
  import { VERDICT_LABEL } from '../logic/verdict';
  import { layer } from '../actions/layer';
  import { app } from '../state/app.svelte';
  import { go } from '../state/router.svelte';
  import { sfx } from '../sound/audio';
  import { draft } from './builderState.svelte';
  import AiSuggest from './AiSuggest.svelte';
  import { LOADER_TEXT, MOD_LOADERS, nextSteps, recommendLoader, releases, stepOf, versionTiles, addonBase, addonFrom, orphans, shortVersion, type ModLoader, type StudioStep, shortWhy, summarizeBuild } from './studio';

  let { tabs }: { tabs?: Snippet } = $props();
  const d = draft;

  // ---------- Шаг 1: версия ----------
  let versions = $state<string[]>([]);
  let vq = $state('');
  void call('minecraft_versions')
    .then((v) => (versions = releases(v)))
    .catch(() => {});
  const tiles = $derived(versionTiles(versions));
  const otherVersions = $derived(versions.filter((v) => !tiles.some((t) => t.v === v) && (!vq.trim() || v.includes(vq.trim()))).slice(0, 40));

  function pickVersion(v: string) {
    sfx('select');
    if (d.version !== v) {
      d.version = v;
      d.loaderVersion = null;
      if (d.loader && d.loader !== 'Vanilla') lvOpen = false;
    }
    d.want = d.loader ? 'content' : 'loader';
  }

  // ---------- Шаг 2: загрузчик — что есть для этой версии ----------
  type Avail = { state: 'loading' | 'ok' | 'none' | 'failed'; rec: string | null };
  let avail = $state<Record<ModLoader, Avail>>({ Fabric: { state: 'loading', rec: null }, Forge: { state: 'loading', rec: null }, NeoForge: { state: 'loading', rec: null }, Quilt: { state: 'loading', rec: null } });
  let lvOpen = $state(false);
  let lvStatus = $state<'loading' | 'ready' | 'failed' | 'none'>('loading');
  $effect(() => {
    const mc = d.version;
    if (!mc) return;
    for (const l of MOD_LOADERS) {
      avail[l] = { state: 'loading', rec: null };
      void call('loader_version_list', { minecraft: mc, loader: l })
        .then((r: LoaderVersion[]) => {
          if (d.version !== mc) return;
          avail[l] = r.length ? { state: 'ok', rec: defaultVersion(r) } : { state: 'none', rec: null };
        })
        .catch(() => d.version === mc && (avail[l] = { state: 'failed', rec: null }));
    }
  });
  const okLoaders = $derived(MOD_LOADERS.filter((l) => avail[l].state === 'ok'));
  const advised = $derived(d.version ? recommendLoader(d.version, MOD_LOADERS.some((l) => avail[l].state === 'loading') ? null : okLoaders) : null);
  // Выбранный загрузчик пропал для новой версии — сбросим выбор
  $effect(() => {
    const l = d.loader;
    if (l && l !== 'Vanilla' && avail[l].state === 'none') {
      d.loader = null;
      d.loaderVersion = null;
    }
  });
  // Версия загрузчика по умолчанию — рекомендуемая (её же показывает список «Другая версия»)
  $effect(() => {
    const l = d.loader;
    if (l && l !== 'Vanilla' && !d.loaderVersion && avail[l].rec) d.loaderVersion = avail[l].rec;
  });

  // «Minecraft + OptiFine» (владелец 03.12): есть ли OptiFine для этой версии (список BMCLAPI через ядро)
  let ofList = $state<OptiFineVersion[]>([]);
  let ofFor = $state<string | null>(null);
  $effect(() => {
    const mc = d.version;
    ofList = [];
    if (!mc) return;
    void call('optifine_versions', { minecraft: mc })
      .then((r) => {
        if (d.version !== mc) return;
        ofList = r;
        ofFor = mc;
      })
      .catch(() => {});
  });
  const ofBest = $derived(ofList.find((v) => !v.preview) ?? ofList[0] ?? null);
  // Сменили версию, а OptiFine для неё нет — остаётся просто «Без модов»
  $effect(() => {
    if (d.optifine && ofFor === d.version && !ofList.length) d.optifine = false;
  });
  function pickOptiFine() {
    pickLoader('Vanilla');
    d.optifine = true;
  }

  function pickLoader(l: Loader) {
    if (l !== 'Vanilla' && avail[l].state === 'none') return;
    sfx('select');
    d.optifine = false;
    if (d.loader !== l) {
      d.loader = l;
      d.loaderVersion = l === 'Vanilla' ? null : avail[l].rec;
      lvOpen = false;
      // Под чистый Minecraft остаются только ресурспаки
      if (l === 'Vanilla') {
        d.cart = d.cart.filter((c) => c.kind === 'resourcepack' || c.kind === 'world' || c.kind === 'shader');
      }
    }
    d.want = 'content';
  }

  // ---------- Шаг 3: что добавить ----------
  const step = $derived(stepOf({ version: d.version, loader: d.loader, want: d.want }));
  const vanilla = $derived(d.loader === 'Vanilla');
  const target = $derived<ContentTarget | null>(d.version && d.loader ? { minecraft: d.version, loader: coreLoader(d.loader), loaderVersion: d.loaderVersion, connector: false, optifine: d.optifine } : null);
  const tkey = $derived(target ? `${target.minecraft}|${target.loader}|${target.loaderVersion ?? ''}` : '');
  let sets = $state<ContentSet[] | null>(null);
  let setsErr = $state<string | null>(null);
  // Последние ключи — обычные переменные: ответ, пришедший после ухода со вкладки, не читает реактивное
  let lastT = '';
  let lastSig = '';
  $effect(() => {
    const t = target;
    const k = (lastT = tkey);
    sets = null;
    setsErr = null;
    if (!t || t.loader === 'vanilla') return;
    void contentApi()
      .then((api) => api.sets(t))
      .then((s) => k === lastT && (sets = s))
      .catch((e) => k === lastT && ((sets = []), (setsErr = (e as Error).message)));
  });
  const KINDS: CatalogKind[] = ['mod', 'resourcepack', 'shader', 'world', 'datapack', 'plugin'];
  // Без модов — ресурспаки и готовые карты. Вкладок нет (24.11): главный тип сразу, остальные — раскрываются ниже.
  // С OptiFine — ещё и шейдеры
  const kinds = $derived(vanilla ? ((d.optifine ? ['resourcepack', 'shader', 'world'] : ['resourcepack', 'world']) as CatalogKind[]) : KINDS);
  const primary = $derived(kinds[0]);
  const extras = $derived(kinds.slice(1));
  const KIND_ICON = Object.fromEntries(CATALOG_TABS.map((t) => [t.id, t.icon])) as Record<CatalogKind, IconName>;
  let more = $state<Partial<Record<CatalogKind, boolean>>>({});
  let opened = $state<ContentHit | null>(null);

  // План ядра пересчитывается сам через 600 мс после изменения корзины или версии
  let plan = $state<ContentPlan | null>(null);
  let planSig = $state('');
  let planning = $state(false);
  let planError = $state<string | null>(null);
  const sig = $derived(`${tkey}#${cartSignature(d.cart)}`);
  let planTimer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const s = (lastSig = sig);
    const t = target;
    const items = d.cart.map(({ key, kind, title }) => ({ key, kind, title }));
    clearTimeout(planTimer);
    if (!t || !items.length) {
      plan = null;
      planSig = s;
      planError = null;
      return;
    }
    planTimer = setTimeout(async () => {
      planning = true;
      planError = null;
      try {
        const r = await (await contentApi()).plan({ target: t, items, slug: null });
        if (s === lastSig) {
          plan = r;
          planSig = s;
        }
      } catch (e) {
        if (s === lastSig) planError = (e as Error).message;
      } finally {
        planning = false;
      }
    }, 600);
    return () => clearTimeout(planTimer);
  });
  const fresh = $derived(plan && planSig === sig ? plan : null);
  const offline = $derived(!!planError && /связ|сеть|offline|network/i.test(planError));
  const act = $derived(buildAction(d.cart, fresh, planning || (!!d.cart.length && !fresh && !planError), offline));
  const keys = $derived(d.cart.map((c) => c.key));
  const bad = $derived(unfitKeys(d.cart, fresh).length);

  function toggle(h: ContentHit) {
    sfx('select');
    d.cart = keys.includes(h.key) ? cartRemove(d.cart, [h.key]) : cartAdd(d.cart, [cartFromHit(h)]);
  }
  function toggleSet(s: ContentSet) {
    sfx('select');
    const has = d.cart.some((c) => c.from === s.id);
    d.cart = has ? cartRemoveSet(d.cart, s.id) : cartAdd(d.cart, s.items.map((i) => ({ key: i.key, kind: i.kind, title: i.title ?? i.key.slice(3), icon: null, from: s.id })));
  }

  // ---------- Аддоны к модам (L23) ----------
  // Ядро (`catalog_addons`) отдаёт только точно подходящие аддоны. Для модов, выбранных поиском, ищем сами (по одному,
  // чтобы не упереться в лимит Modrinth); у модов из наборов — по кнопке «Аддоны».
  type AddonInfo = { loading: boolean; list: AddonList | null; error: string | null };
  let addonInfo = $state<Record<string, AddonInfo>>({});
  let openAddons = $state<string | null>(null);
  const akey = (base: string) => `${tkey}|${base}`;
  const infoOf = (base: string): AddonInfo | undefined => addonInfo[akey(base)];
  let addonQueue: Promise<unknown> = Promise.resolve();
  function loadAddons(c: { key: string; title: string }) {
    const t = target;
    const k = akey(c.key);
    if (!t || vanilla || addonInfo[k]) return;
    addonInfo[k] = { loading: true, list: null, error: null };
    addonQueue = addonQueue.then(() =>
      contentApi()
        .then((api) => api.addons(c.key, c.title, t))
        .then((list) => (addonInfo[k] = { loading: false, list, error: null }))
        .catch((e) => (addonInfo[k] = { loading: false, list: null, error: (e as Error).message })),
    );
  }
  $effect(() => {
    for (const c of d.cart) if (c.kind === 'mod' && c.from === 'search') untrack(() => loadAddons(c));
  });
  function showAddons(c: { key: string; title: string }) {
    sfx('select');
    loadAddons(c);
    openAddons = openAddons === c.key ? null : c.key;
    if (openAddons) requestAnimationFrame(() => document.getElementById(`cart-${c.key}`)?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }));
  }
  function toggleAddon(base: CartItem, a: Addon) {
    sfx('select');
    if (keys.includes(a.key)) d.cart = cartRemove(d.cart, [a.key]);
    else {
      d.bases[base.key] = { ...base };
      d.cart = cartAdd(d.cart, [{ key: a.key, kind: 'mod', title: a.title, icon: a.icon, from: addonFrom(base.key) }]);
    }
  }
  const orphaned = $derived(orphans(d.cart));
  const orphanOf = (c: CartItem) => {
    const b = addonBase(c.from);
    return b && !keys.includes(b) ? (d.bases[b]?.title ?? 'базовый мод') : null;
  };
  function dropOrphans(o: { keys: string[] }) {
    sfx('off');
    d.cart = cartRemove(d.cart, o.keys);
  }
  function restoreBase(base: string) {
    const b = d.bases[base];
    if (!b) return;
    sfx('select');
    d.cart = cartAdd(d.cart, [b]);
  }

  // ---------- Сборка ----------
  type Phase = 'edit' | 'install' | 'done';
  let phase = $state<Phase>('edit');
  let progress = $state<BuildProgress | null>(null);
  let slug = $state<string | null>(null);
  let made = $state('');
  /** Обложка созданной сборки (для экрана «Готово») и лист выбора обложки */
  let madeCover = $state<string | null>(null);
  let coverOpen = $state(false);
  let verdict = $state<Verdict | null>(null);
  let failure = $state<string | null>(null);
  let jobId = $state<string | null>(null);
  const defaultName = $derived(d.loader && d.version ? (vanilla ? `Minecraft ${d.version}${d.optifine ? ' + OptiFine' : ''}` : `${d.loader} ${d.version}`) : 'Моя сборка');
  const shownName = $derived(d.name.trim() || defaultName);

  /** Главная кнопка: убрать неподходящее, собрать с модами или создать пустую/чистую. */
  const main = $derived.by(() => {
    if (!d.version) return { label: 'Сначала выбери версию', enabled: false, run: () => {} };
    if (!d.loader) return { label: 'Теперь выбери загрузчик', enabled: false, run: () => {} };
    if (!d.cart.length) return { label: vanilla ? `Создать Minecraft ${d.version}${d.optifine ? ' + OptiFine' : ''}` : 'Создать без модов', enabled: !(d.loader !== 'Vanilla' && lvStatus === 'loading' && lvOpen), run: () => run([]) };
    if (act.fix)
      return {
        label: act.label,
        enabled: true,
        run: () => {
          // равноценные замены — на месте оригиналов; убираем только то, чему замены нет
          const reps = replacements(d.cart, fresh);
          d.cart = cartRemove(cartReplace(d.cart, reps), unfitKeys(d.cart, fresh).filter((k) => !reps.some((r) => r.key === k)));
          sfx('select');
        },
      };
    return { label: act.label, enabled: act.enabled, run: () => run(fresh?.install ?? []) };
  });
  // «Собрать целиком» VORDA AI (OWNER 23.11, FullPackPicker): готовый список установки — собираем сразу;
  // игрок что-то убрал или корзина поменялась — сначала план, потом та же главная кнопка (если всё подходит).
  let autoBuild = $state(false);
  function buildPack(items: CartItem[], name: string, install: ContentPlan['install'] | null) {
    d.cart = cartAdd(d.cart, items);
    if (!d.name.trim()) d.name = name;
    if (install) void run(install);
    else autoBuild = true;
  }
  $effect(() => {
    if (!autoBuild || !fresh || planning) return;
    autoBuild = false;
    if (main.enabled && !act.fix) main.run();
  });
  const files = $derived(fresh && !bad ? fresh.install.length : 0);
  const next = $derived(nextSteps({ loader: d.loader, files, sizeText: fresh && fresh.sizeBytes > 0 ? formatSize(fresh.sizeBytes) : null, hasCart: !!d.cart.length, bad }));

  async function run(items: ContentPlan['install']) {
    if (!d.version || !d.loader) return;
    phase = 'install';
    failure = null;
    verdict = null;
    jobId = null;
    sfx('open');
    progress = { jobId: '', slug: '', done: 0, total: items.length, current: 'Создаём сборку…', finished: false, results: [], error: null };
    try {
      // OptiFine: «Minecraft + OptiFine» или отмечен в поиске модов (03.12) — на любом загрузчике, где он есть
      const withOf = d.optifine;
      const inst = await call('instance_create_vanilla', { version: d.version, loader: d.loader, loaderVersion: d.loader === 'Vanilla' ? null : d.loaderVersion });
      slug = inst.slug;
      // «Minecraft + OptiFine»: включить до шейдеров (план ядра тогда ставит их «через OptiFine»)
      if (withOf) {
        progress = { ...progress!, current: 'OptiFine — скачиваем с optifine.net…' };
        await call('optifine_set', { slug: inst.slug, on: true }).catch((e) => toasts.error('OptiFine не включился', `${(e as Error).message} Включить можно в настройках сборки.`));
      }
      made = inst.name;
      // своя обложка — у лаунчера (ядро обложку не задаёт)
      if (d.cover) setLocalCover(inst.slug, d.cover);
      madeCover = d.cover;
      d.cover = null;
      const wanted = d.name.trim();
      if (wanted && wanted !== inst.name) await (await contentApi()).rename(inst.slug, wanted).then(() => (made = wanted)).catch(() => {});
      // Сборка создана — черновик пустеет, чтобы, вернувшись во вкладку, не собрать её второй раз
      d.cart = [];
      d.name = '';
      await app.refreshLibrary();
      if (!items.length) return finish();
      const api = await contentApi();
      const off = await api.onBuild((p) => {
        if (jobId && p.jobId !== jobId) return;
        progress = p;
        if (p.finished) {
          off();
          void finish();
        }
      });
      jobId = await api.build(inst.slug, items);
    } catch (e) {
      failure = (e as Error).message;
      phase = 'done';
      sfx('error');
    }
  }
  async function finish() {
    await app.refreshLibrary();
    verdict = slug ? await call('instance_verify', { slug }).catch(() => null) : null;
    phase = 'done';
    sfx(verdict?.level === 'fatal' || progress?.results.some((r) => !r.ok) ? 'error' : 'ready');
  }
  async function stop() {
    if (jobId) await (await contentApi()).cancel(jobId);
  }
  function again() {
    d.reset();
    madeCover = null;
    phase = 'edit';
    slug = null;
    progress = null;
    sfx('select');
  }
  const failed = $derived(progress?.results.filter((r) => !r.ok) ?? []);
  const summary = $derived(summarizeBuild(progress?.results ?? []));
  const pct = $derived(progress && progress.total ? progress.done / progress.total : 0);

  const STEPS: { id: StudioStep; n: number; title: string; icon: IconName }[] = [
    { id: 'version', n: 1, title: 'Версия', icon: 'cube' },
    { id: 'loader', n: 2, title: 'Загрузчик', icon: 'layers' },
    { id: 'content', n: 3, title: 'Что добавить', icon: 'puzzle' },
  ];
  const stepValue = $derived<Record<StudioStep, string | null>>({
    version: d.version ? `Minecraft ${d.version}` : null,
    loader: d.loader ? (vanilla ? 'Без модов' : `${d.loader}${d.loaderVersion ? ` ${d.loaderVersion}` : ''}`) : null,
    content: d.cart.length ? plural(d.cart.length, 'позиция', 'позиции', 'позиций') : null,
  });
  const reachable = (s: StudioStep) => s === 'version' || (s === 'loader' && !!d.version) || (s === 'content' && !!d.version && !!d.loader);
  function goStep(s: StudioStep) {
    if (!reachable(s)) return;
    sfx('move');
    d.want = s;
  }
  const loaderIcon = (l: Loader): IconName => (l === 'Vanilla' ? 'cube' : (l.toLowerCase() as IconName));
</script>

{#snippet addonsHint(h: ContentHit)}
  {#if h.kind === 'mod' && !vanilla && keys.includes(h.key)}
    {@const c = d.cart.find((x) => x.key === h.key)}
    {@const inf = infoOf(h.key)}
    {@const n = inf?.list?.items.length ?? 0}
    {#if c && !addonBase(c.from)}
      {#if n}
        <button class="abtn wide fx tight" onclick={() => showAddons(c)}><Icon name="puzzle" size={14} />Аддоны · {n}</button>
      {:else if inf?.loading}
        <span class="aload"><span class="spin"></span>Ищем аддоны…</span>
      {:else if !inf}
        <button class="abtn ghost wide fx tight" onclick={() => showAddons(c)}><Icon name="puzzle" size={14} />Аддоны</button>
      {/if}
    {/if}
  {/if}
{/snippet}

<aside class="side scroll" aria-label="Шаги">
  <span class="lbl">Собрать свою</span>
  <ol class="steps">
    {#each STEPS as s (s.id)}
      {@const done = !!stepValue[s.id] && s.id !== 'content'}
      <li>
        <button class="st fx tight" class:cur={phase === 'edit' && step === s.id} class:done disabled={!reachable(s.id) || phase !== 'edit'} onclick={() => goStep(s.id)} aria-current={step === s.id ? 'step' : undefined}>
          <span class="n">{#if done}<Icon name="check" size={14} />{:else}{s.n}{/if}</span>
          <span class="sv"><b>{s.title}</b><small>{stepValue[s.id] ?? (s.id === 'content' ? 'Моды, наборы, шейдеры' : 'Не выбрано')}</small></span>
        </button>
      </li>
    {/each}
  </ol>
  <button class="vanilla fx" class:on={vanilla} disabled={phase !== 'edit'} onclick={() => (d.version ? pickLoader('Vanilla') : ((d.loader = 'Vanilla'), (d.want = 'version'), sfx('select')))}>
    <span class="vi"><Icon name="cube" size={18} /></span>
    <span><b>Чистый Minecraft</b></span>
  </button>
</aside>

<section class="studio">
  {@render tabs?.()}
  <div class="body">
    {#if phase === 'edit'}
      <div class="stage scroll">
        {#key step}
          <div class="pane">
            {#if step === 'version'}
              <header class="ph">
                <span class="kicker">Шаг 1 из 3</span>
                <h2 class="disp">С какой версии начнём?</h2>
              </header>
              <div class="vgrid">
                {#each tiles as t, i (t.v)}
                  <button class="vt fx" class:on={d.version === t.v} style:--i={i} onclick={() => pickVersion(t.v)}>
                    <span class="vn">{t.v}</span>
                    <span class="vnote">{t.note}</span>
                    {#if t.tag}<span class="vtag">{t.tag}</span>{/if}
                    {#if d.version === t.v}<span class="vok"><Icon name="check" size={14} /></span>{/if}
                  </button>
                {/each}
              </div>
              {#if versions.length > tiles.length}
                <div class="other">
                  <label class="vsearch"><Icon name="search" size={16} /><input class="si" bind:value={vq} placeholder="Другая версия" aria-label="Найти версию Minecraft" /></label>
                  <div class="chips">
                    {#each otherVersions as v (v)}<button class="chip fx tight" class:on={d.version === v} onclick={() => pickVersion(v)}>{v}</button>{:else}<span class="muted small">Такой версии нет</span>{/each}
                  </div>
                </div>
              {/if}
            {:else if step === 'loader'}
              <header class="ph">
                <span class="kicker">Шаг 2 из 3 · Minecraft {d.version}</span>
                <h2 class="disp">На чём запускать моды?</h2>
              </header>
              <div class="lgrid">
                {#each MOD_LOADERS as l, i (l)}
                  {@const a = avail[l]}
                  <button class="lc fx" class:on={d.loader === l} class:off={a.state === 'none'} style:--i={i} disabled={a.state === 'none'} onclick={() => pickLoader(l)}>
                    <span class="li"><Icon name={loaderIcon(l)} size={22} /></span>
                    <span class="lt">
                      <b>{l}{#if advised === l}<em>советуем</em>{/if}</b>
                      <span>{LOADER_TEXT[l]}</span>
                      <small class={a.state}>
                        {#if a.state === 'loading'}Проверяем версии…{:else if a.state === 'ok'}{a.rec} — рекомендуемая{:else if a.state === 'none'}Нет для Minecraft {d.version}{:else}Без сети — версию выберет лаунчер{/if}
                      </small>
                    </span>
                    {#if d.loader === l}<span class="vok"><Icon name="check" size={14} /></span>{/if}
                  </button>
                {/each}
                <button class="lc wide fx" class:on={vanilla && !d.optifine} style:--i={4} onclick={() => pickLoader('Vanilla')}>
                  <span class="li"><Icon name="cube" size={22} /></span>
                  <span class="lt"><b>Без модов</b><span>{LOADER_TEXT.Vanilla}</span></span>
                  {#if vanilla && !d.optifine}<span class="vok"><Icon name="check" size={14} /></span>{/if}
                </button>
                {#if ofBest}
                  <!-- Отдельный OptiFine, как у TLauncher (03.12): ванильный Minecraft + OptiFine, без Forge -->
                  <button class="lc wide fx" class:on={vanilla && d.optifine} style:--i={5} onclick={pickOptiFine}>
                    <span class="li"><Icon name="sun" size={22} /></span>
                    <span class="lt"><b>Minecraft + OptiFine</b><span>Без модов, но с шейдерами, зумом и тонкой графикой. Скачивается с optifine.net</span><small class="ok">{ofBest.title}{ofBest.preview ? ' — предварительная' : ''}</small></span>
                    {#if vanilla && d.optifine}<span class="vok"><Icon name="check" size={14} /></span>{/if}
                  </button>
                {/if}
              </div>
            {:else}
              <header class="ph">
                <span class="kicker">Шаг 3 из 3 · Minecraft {d.version} · {vanilla ? (d.optifine ? 'без модов + OptiFine' : 'без модов') : `${d.loader}${d.loaderVersion ? ` ${d.loaderVersion}` : ''}`}</span>
                <h2 class="disp">{vanilla ? (d.optifine ? 'Добавить шейдеры, ресурспаки или карты?' : 'Добавить ресурспаки или карты?') : 'Что добавить?'}</h2>
              </header>
              {#if !vanilla}
                {#if d.loader}
                  <div class="lv">
                    <span>Версия {d.loader}: <b class="mono">{d.loaderVersion ?? 'выберет лаунчер'}</b></span>
                    <button class="mini fx tight" onclick={() => (lvOpen = !lvOpen)}>{lvOpen ? 'Свернуть' : 'Другая версия'}</button>
                  </div>
                  {#if lvOpen}
                    <div class="lvp">
                      {#key d.version + d.loader}
                        <LoaderVersionPicker minecraft={d.version!} loader={d.loader as ModLoader} bind:value={d.loaderVersion} bind:status={lvStatus} />
                      {/key}
                    </div>
                  {/if}
                {/if}
                <section class="blk">
                  <h3 class="lbl">Готовые наборы</h3>
                  <div class="sets">
                    {#if !sets}
                      {#each Array(6) as _, i (i)}<div class="skel"></div>{/each}
                    {:else if !sets.length}
                      <p class="muted small">{setsErr ? 'Наборы не загрузились' : 'Готовых наборов нет'}</p>
                    {:else}
                      {#each sets as s, i (s.id)}
                        {@const on = d.cart.some((c) => c.from === s.id)}
                        <button class="set fx" class:on disabled={s.fits === 0} style:--i={i} onclick={() => toggleSet(s)} title={s.note ?? ''}>
                          <span class="si"><Icon name={s.icon as IconName} size={20} /></span>
                          <span class="stx">
                            <b>{s.title}</b>
                            <span>{s.text}</span>
                            {#if s.fits > 0}<span class="inside">{s.items.slice(0, 3).map((x) => x.title ?? x.key.slice(3)).join(', ')}{s.items.length > 3 ? ` и ещё ${s.items.length - 3}` : ''}</span>{/if}
                            <span class="row3">
                              <span class="fitline {s.fits === 0 ? 'bad' : s.note ? 'warn' : 'ok'}">{#if s.fits === 0}{s.note}{:else}{plural(s.fits, 'мод', 'мода', 'модов')}{s.sizeBytes ? ` · ${formatSize(s.sizeBytes)}` : ''}{s.note ? ' · не всё подходит' : ''}{/if}</span>
                              {#if s.fits > 0}<span class="sa"><Icon name={on ? 'check' : 'plus'} size={14} />{on ? 'Добавлен' : 'Добавить'}</span>{/if}
                            </span>
                          </span>
                        </button>
                      {/each}
                    {/if}
                  </div>
                </section>
                <!-- L26: VORDA AI советует, что добавить к корзине (только совместимое, проверка планом ядра) -->
                <AiSuggest {target} cart={d.cart} onadd={(it) => (d.cart = cartAdd(d.cart, [it]))} onbuild={buildPack} />
              {/if}
              <!-- 24.11: без вкладок — главный тип открыт сразу, остальные раскрываются под ним (поиск грузится только у открытых) -->
              <section class="blk">
                <h3 class="lbl">{vanilla ? 'Ресурспаки' : 'Или найди сам'}</h3>
                {#if target}
                  {#key primary + tkey}
                    <ContentBrowser kind={primary} {target} picked={keys} action="Добавить" onaction={toggle} onopen={(h) => (opened = h)} compact extra={addonsHint} featured optifinePicked={d.optifine} onoptifine={(on) => (d.optifine = on)} />
                  {/key}
                {/if}
              </section>
              {#if target}
                <section class="blk more">
                  <h3 class="lbl">Ещё в сборку</h3>
                  {#each extras as k (k)}
                    {@const n = d.cart.filter((c) => c.kind === k).length}
                    <div class="xk" class:on={more[k]}>
                      <button class="xh fx" aria-expanded={!!more[k]} onclick={() => (more[k] = !more[k])}>
                        <span class="xi"><Icon name={KIND_ICON[k]} size={18} /></span>
                        <span class="xt"><b>{KIND_LABEL[k]}</b></span>
                        {#if n}<span class="tag ac">{n} в сборке</span>{/if}
                        <span class="xc"><Icon name="down" size={16} /></span>
                      </button>
                      {#if more[k]}
                        <div class="xb">
                          {#key k + tkey}
                            <ContentBrowser kind={k} {target} picked={keys} action="Добавить" onaction={toggle} onopen={(h) => (opened = h)} compact optifinePicked={d.optifine} onoptifine={(on) => (d.optifine = on)} />
                          {/key}
                        </div>
                      {/if}
                    </div>
                  {/each}
                </section>
              {/if}
            {/if}
          </div>
        {/key}
      </div>
    {:else}
      <div class="stage center">
        <div class="run">
          <div class="cv big" class:done={phase !== 'install'}>{#if madeCover}<img src={madeCover} alt="" />{:else}<GenCover name={made || shownName} loader={vanilla ? 'Minecraft' : (d.loader ?? '')} version={d.version ?? ''} modCount={progress?.results.length || null} />{/if}</div>
          {#if phase === 'install' && progress}
            <h2 class="disp">Собираем «{made || shownName}»</h2>
            <b class="cur">{progress.current ?? 'Проверяем сборку…'}</b>
            <span class="pbar"><i style:transform="scaleX({progress.total ? pct : 0.08})"></i></span>
            <span class="muted">{progress.total ? `${progress.done} из ${progress.total}` : 'Готовим папку и загрузчик'}{failed.length ? ` · не встало: ${failed.length}` : ''}</span>
            {#if progress.results.length}
              <ul class="log scroll">
                {#each progress.results.slice(-5) as r (r.key)}<li class={r.ok ? 'ok' : 'bad'}><Icon name={r.ok ? (r.replacedBy ? 'swap' : 'check') : 'alert'} size={14} /><b>{r.title}</b><span>{r.replacedBy ? `→ ${r.replacedBy}` : r.ok ? r.message : shortWhy(r.message)}</span></li>{/each}
              </ul>
            {/if}
            {#if jobId}<button class="btn sm ghost fx" onclick={stop}>Остановить</button>{/if}
          {:else if failure}
            <div class="res bad" role="alert"><Icon name="alert" size={20} /><div><b>Не получилось</b><span>{failure}</span></div></div>
            <div class="acts">
              <button class="btn primary fx" onclick={() => (phase = 'edit')}>Вернуться к сборке</button>
            </div>
          {:else}
            <!-- итог сверху; проблемы — по причинам и свёрнуты; кнопки — отдельной строкой внизу (владелец 27.11) -->
            <div class="res {verdict?.level ?? 'ok'}">
              <Icon name={verdict?.level === 'fatal' ? 'alert' : 'check'} size={20} />
              <div>
                <b>«{made}» — {VERDICT_LABEL[verdict?.level ?? 'ok']}</b>
                {#if summary.total}
                  <span class="nums"><b>{summary.ok}</b> из {summary.total} поставлено{#if summary.replaced}{' · '}<b>{summary.replaced}</b> заменено{/if}{#if summary.failed}{' · '}<b class="badn">{summary.failed}</b> не встало{/if}</span>
                {:else}
                  <span>{vanilla ? 'Чистый Minecraft уже в Библиотеке.' : 'Пустая сборка — моды добавишь во вкладке «Содержимое».'}</span>
                {/if}
                {#each verdict?.issues.filter((x) => x.severity !== 'info').slice(0, 2) ?? [] as is (is.id)}<span class="why">{is.title}</span>{/each}
              </div>
            </div>
            {#if summary.groups.length}
              <div class="groups2 scroll">
                {#each summary.groups as g (g.id)}
                  <details class="rg {g.id}">
                    <summary><Icon name={g.id === 'replaced' ? 'swap' : 'alert'} size={15} /><span class="rt">{g.title}</span><span class="rs">показать</span><Icon name="down" size={14} /></summary>
                    {#if g.why}<p class="rw">{g.why}</p>{/if}
                    <ul>{#each g.items as it (it.key)}<li><b>{it.title}</b><span>{it.text}</span></li>{/each}</ul>
                  </details>
                {/each}
              </div>
            {/if}
            <div class="acts">
              {#if slug}
                {#if verdict?.level === 'fatal'}
                  <button class="btn primary fx" onclick={() => go({ name: 'instance', slug: slug!, tab: 'content' })}><Icon name="wrench" size={16} />Разобраться</button>
                {:else}
                  <button class="btn primary fx" onclick={() => void app.launch(slug!)}><Icon name="play" size={16} />Играть</button>
                {/if}
                <button class="btn glass fx" onclick={() => go({ name: 'instance', slug: slug! })}>Открыть сборку</button>
              {/if}
              <button class="btn ghost fx" onclick={again}><Icon name="plus" size={16} />Собрать ещё одну</button>
            </div>
          {/if}
        </div>
      </div>
    {/if}

    {#if phase === 'edit'}
      <aside class="cart" aria-label="Твоя сборка">
        {#key shownName + (d.loader ?? '') + (d.version ?? '')}
          <!-- обложка: нажать — своя картинка или готовый кадр; кнопка полупрозрачная, ярче при наведении -->
          <button class="cv pick" onclick={() => ((coverOpen = true), sfx('open'))} aria-label="Сменить обложку сборки" title="Сменить обложку">
            {#if d.cover}<img src={d.cover} alt="" />{:else}<GenCover name={shownName} loader={d.loader === 'Vanilla' ? 'Minecraft' : (d.loader ?? '')} version={d.version ?? ''} modCount={d.cart.length || null} />{/if}
            <span class="cvb"><Icon name="image" size={13} />Обложка</span>
          </button>
        {/key}
        <label class="name"><span class="lbl">Название</span><input class="input" bind:value={d.name} placeholder={defaultName} maxlength="60" /></label>
        <div class="ch">
          <h3 class="lbl">Внутри</h3>
          {#if d.cart.length}<button class="mini fx tight" onclick={() => ((d.cart = []), sfx('off'))}>Очистить</button>{/if}
        </div>
        <p class="sum">{d.cart.length ? cartSummary(d.cart, fresh) : vanilla ? 'Только игра — без модов' : 'Пока пусто'}{#if planning}<span class="chk"><span class="spin"></span>проверяем</span>{/if}</p>
        {#each orphaned as o (o.base)}
          <div class="orphans" role="status">
            <Icon name="alert" size={16} />
            <span>«{d.bases[o.base]?.title ?? 'Базовый мод'}» убран, а {o.keys.length > 1 ? `${plural(o.keys.length, 'аддону', 'аддонам', 'аддонам')} он нужен` : 'аддону он нужен'} — добавим его сами как зависимость или убери и аддоны.</span>
            <div class="oa">
              <button class="mini fx tight" onclick={() => dropOrphans(o)}>Убрать {o.keys.length > 1 ? 'аддоны' : 'аддон'}</button>
              {#if d.bases[o.base]}<button class="mini fx tight" onclick={() => restoreBase(o.base)}>Вернуть мод</button>{/if}
            </div>
          </div>
        {/each}
        <ul class="items scroll">
          {#each d.cart as c, i (c.key)}
            {@const p = planFor(c, fresh, i)}
            {@const b = p ? planBadge(p.status) : null}
            <li class="it" class:bad={p?.status === 'no'} class:orph={!!orphanOf(c)} id="cart-{c.key}">
              <div class="row">
                <span class="nm" title={c.title}>{p?.title || c.title}</span>
                <button class="ibtn tight x" onclick={() => ((d.cart = cartRemove(d.cart, [c.key])), sfx('off'))} aria-label="Убрать {c.title}"><Icon name="x" size={14} /></button>
              </div>
              <div class="row2">
                <span class="tag">{KIND_LABEL[c.kind].replace(/ы$|и$/, '').toLowerCase()}</span>
                {#if b}<span class="tag {b.cls === 'info' ? 'ac' : b.cls === 'mute' ? '' : b.cls}">{b.label}</span>{/if}
                {#if p?.version}<span class="mono ver">{p.version}</span>{/if}
              </div>
              {#if p && p.status !== 'ok' && p.reason}<p class="why">{p.reason}</p>{/if}
              {#if p?.status === 'no' && p.alternative}
                {@const alt = p.alternative}
                <button class="btn sm fx swap" onclick={() => ((d.cart = cartReplace(d.cart, [{ key: c.key, alt }])), sfx('select'))} title="{alt.title}{alt.version ? ` ${alt.version}` : ''} делает то же самое и встаёт на эту версию">
                  <Icon name="swap" size={14} /><span class="swl">Заменить на {alt.title}</span>
                </button>
              {/if}
              {#if orphanOf(c)}<p class="why muted">Аддон к «{orphanOf(c)}» — его убрали из сборки</p>{/if}
              {#if c.kind === 'mod' && !vanilla && !addonBase(c.from)}
                {@const inf = infoOf(c.key)}
                {@const n = inf?.list?.items.length ?? 0}
                {#if inf?.loading}
                  <span class="aload"><span class="spin"></span>Ищем аддоны…</span>
                {:else if n}
                  <button class="abtn fx tight" class:on={openAddons === c.key} aria-expanded={openAddons === c.key} onclick={() => showAddons(c)}>
                    <Icon name="puzzle" size={14} />Аддоны · {n}<Icon name={openAddons === c.key ? 'up' : 'down'} size={13} tone="mono" />
                  </button>
                {:else if !inf && c.from !== 'search'}
                  <button class="abtn ghost fx tight" onclick={() => showAddons(c)}><Icon name="puzzle" size={14} />Аддоны</button>
                {:else if inf && openAddons === c.key}
                  <span class="aload">{inf.error ?? inf.list?.notice ?? 'Аддонов под эту версию нет'}</span>
                {/if}
                {#if openAddons === c.key && n}
                  <ul class="addons">
                    <li class="ah">Подходят к Minecraft {d.version} · {d.loader}</li>
                    {#each inf!.list!.items as a, j (a.key)}
                      {@const on = keys.includes(a.key)}
                      <li class="ad" style:--i={j}>
                        <span class="aico"><ModIcon src={a.icon} title={a.title} size={28} /></span>
                        <span class="at"><b title={a.title}>{a.title}</b><small>{#if a.curated}<em>VORDA</em>{/if}{shortVersion(a.version)}{a.downloads ? ` · ${formatCount(a.downloads)}` : ''}</small></span>
                        <button class="aadd fx tight" class:on onclick={() => toggleAddon(c, a)} aria-label={on ? `Убрать ${a.title}` : `Добавить ${a.title}`}><Icon name={on ? 'check' : 'plus'} size={14} tone="mono" /></button>
                      </li>
                    {/each}
                  </ul>
                {/if}
              {/if}
            </li>
          {:else}
            <li class="empty">
              {#if !d.loader}
                Сначала выбери версию и загрузчик
              {:else if vanilla}
                Пока пусто
              {:else}
                <span>Пока пусто</span>
                {#if sets?.some((s) => s.id === 'optimization' && s.fits > 0)}
                  <button class="btn sm glass fx" onclick={() => toggleSet(sets!.find((s) => s.id === 'optimization')!)}><Icon name="bolt" size={15} />Добавить «Оптимизацию»</button>
                {/if}
              {/if}
            </li>
          {/each}
          {#if fresh?.added.length}
            <li class="sep">Добавим сами — без них моды не работают</li>
            {#each fresh.added as dep (dep.key)}
              <li class="it dep">
                <div class="row"><span class="nm">{dep.title}</span><span class="tag ac">нужен</span></div>
                {#if dep.requiredBy.length}<p class="why muted">для {dep.requiredBy.join(', ')}</p>{/if}
              </li>
            {/each}
          {/if}
        </ul>
        {#if planError}<p class="why" role="alert">{planError}</p>{:else if fresh}<p class="msg {fresh.ok ? 'ok' : 'bad'}">{fresh.message}</p>{/if}
        <button class="btn primary big fx go" disabled={!main.enabled} onclick={main.run}>{main.label}</button>
        <ol class="next" aria-label="Что дальше">
          {#each next as n, i (n)}<li style:--i={i}>{n}</li>{/each}
        </ol>
      </aside>
    {/if}
  </div>
</section>

{#if opened && target}
  <div class="drawer glass" use:layer={{ close: () => (opened = null) }}>
    <button class="ibtn fx tight dx" onclick={() => (opened = null)} aria-label="Закрыть"><Icon name="x" /></button>
    <div class="scroll dbody">
      <ProjectView hit={opened} {target} action="Добавить" added={keys.includes(opened.key)} onaction={toggle} />
    </div>
  </div>
{/if}

{#if coverOpen}
  <CoverPicker value={d.cover} onpick={(c) => (d.cover = c)} onclose={() => ((coverOpen = false), sfx('close'))} />
{/if}

<style>
  /* ---------- Шаги слева (та же колонка, что у фильтров каталога) ---------- */
  .side {
    min-height: 0;
    padding: 8px 12px 48px 0;
    display: grid;
    align-content: start;
    gap: 14px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
    position: relative;
  }
  .steps::before {
    content: '';
    position: absolute;
    left: 23px;
    top: 26px;
    bottom: 26px;
    width: 2px;
    background: var(--line-2);
  }
  .st {
    position: relative;
    display: flex;
    gap: 12px;
    align-items: center;
    width: 100%;
    padding: 9px 10px;
    border-radius: var(--r2);
    text-align: left;
    border: 1px solid transparent;
    transition:
      background-color var(--t-el),
      border-color var(--t-el);
  }
  .st:hover:not(:disabled) {
    background: var(--fill);
  }
  .st:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .st.cur {
    background: var(--fill-2);
    border-color: var(--ac-line);
  }
  .n {
    flex: none;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    font-weight: 800;
    font-size: 13px;
    background: var(--bg-3);
    color: var(--ink-3);
    box-shadow: inset 0 0 0 1px var(--line-2);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .st.cur .n {
    background: var(--ac);
    color: var(--ac-ink);
    box-shadow: 0 0 0 4px var(--ac-soft);
  }
  .st.done .n {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .sv {
    display: grid;
    min-width: 0;
  }
  .sv b {
    font-size: 14px;
  }
  .sv small {
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .vanilla {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px;
    border-radius: var(--r2);
    text-align: left;
    background: var(--fill);
    border: 1px dashed var(--line-2);
    transition:
      background-color var(--t-el),
      border-color var(--t-el);
  }
  .vanilla:hover:not(:disabled) {
    background: var(--fill-2);
  }
  .vanilla.on {
    border-style: solid;
    border-color: var(--ac-line);
  }
  .vanilla span:last-child {
    display: grid;
  }
  .vi {
    flex: none;
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--bg-3);
    color: var(--ac);
  }

  /* ---------- Основная часть ---------- */
  .studio {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 20px;
    padding: 10px 24px 0 0;
  }
  .stage {
    min-height: 0;
    padding: 6px 4px 48px 0;
  }
  .pane {
    display: grid;
    gap: 18px;
    align-content: start;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .ph {
    display: grid;
    gap: 6px;
  }
  .ph h2 {
    margin: 0;
    font-size: 28px;
  }
  .kicker {
    font-size: 12px;
    font-weight: 800;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--ac);
  }

  /* Плитки версий: номер крупно игровым шрифтом */
  .vgrid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 10px;
  }
  .vt,
  .lc,
  .set {
    position: relative;
    text-align: left;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    animation: pop var(--t-panel) var(--ease-in) both;
    animation-delay: calc(var(--i, 0) * 40ms);
    transition:
      transform 180ms var(--ease),
      background-color var(--t-el),
      border-color var(--t-el),
      box-shadow var(--t-el);
  }
  .vt:hover,
  .lc:hover:not(:disabled),
  .set:hover:not(:disabled) {
    transform: translateY(-3px);
    background: var(--fill-2);
  }
  .vt:active,
  .lc:active:not(:disabled),
  .set:active:not(:disabled) {
    transform: translateY(-1px) scale(0.985);
  }
  .vt.on,
  .lc.on,
  .set.on {
    background: var(--ac-soft);
    border-color: var(--ac-line);
    box-shadow: 0 10px 28px -14px var(--ac);
  }
  .vt {
    display: grid;
    gap: 6px;
    align-content: start;
    min-height: 112px;
    padding: 14px;
    overflow: hidden;
  }
  .vn {
    font-family: var(--f-game);
    font-size: 26px;
    line-height: 1;
    color: var(--ink);
  }
  .vt.on .vn {
    color: var(--ac);
  }
  .vnote {
    font-size: 13px;
    color: var(--ink-3);
  }
  .vtag {
    justify-self: start;
    margin-top: 2px;
    padding: 2px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 800;
    color: var(--ok);
    background: var(--ok-soft);
  }
  .vok {
    position: absolute;
    top: 10px;
    right: 10px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: var(--ac);
    color: var(--ac-ink);
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .other {
    display: grid;
    gap: 10px;
  }
  .vsearch {
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 360px;
    height: 38px;
    padding: 0 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--ink-3);
  }
  .vsearch:focus-within {
    border-color: var(--ac-line);
  }
  .si {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    background: none;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    padding: 5px 10px;
    border-radius: 8px;
    font-family: var(--f-mono);
    font-size: 13px;
    background: var(--fill);
    color: var(--ink-2);
  }
  .chip:hover {
    background: var(--fill-2);
  }
  .chip.on {
    background: var(--ac);
    color: var(--ac-ink);
  }

  /* Загрузчики */
  .lgrid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }
  .lc {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 14px;
  }
  .lc.wide {
    grid-column: 1 / -1;
    border-style: dashed;
  }
  .lc.wide.on {
    border-style: solid;
  }
  .lc.off {
    opacity: 0.45;
  }
  .li {
    flex: none;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--bg-3);
    color: var(--ac);
  }
  .lc.on .li {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .lt {
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .lt b {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 16px;
  }
  .lt em {
    font-style: normal;
    font-size: 11px;
    font-weight: 800;
    padding: 2px 7px;
    border-radius: 6px;
    color: var(--ok);
    background: var(--ok-soft);
  }
  .lt > span {
    font-size: 13px;
    color: var(--ink-3);
  }
  .lt small {
    font-size: 12px;
    font-family: var(--f-mono);
    color: var(--ink-4);
  }
  .lt small.ok {
    color: var(--ok);
  }
  .lt small.none {
    color: #ffb3b3;
  }
  .lt small.loading {
    animation: pulse 1.2s ease-in-out infinite;
  }

  /* Шаг 3 */
  .lv {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 13px;
    color: var(--ink-3);
  }
  .lv b {
    color: var(--ink);
  }
  .lvp {
    max-width: 520px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .mini {
    font-size: 12px;
    font-weight: 700;
    color: var(--ac);
    padding: 4px 6px;
    border-radius: 6px;
  }
  .blk {
    display: grid;
    gap: 10px;
  }
  h3 {
    margin: 0;
  }
  .small {
    font-size: 12px;
    margin: 0;
  }
  .sets {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 10px;
  }
  .skel {
    height: 96px;
    border-radius: var(--r2);
    background: var(--fill);
    animation: pulse 1.4s ease-in-out infinite;
  }
  .set {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px;
  }
  .set:disabled {
    opacity: 0.55;
  }
  .set .si {
    flex: none;
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: var(--r1);
    background: var(--bg-3);
    color: var(--ac);
  }
  .stx {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .stx span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .inside {
    color: var(--ink-2) !important;
  }
  .row3 {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }
  .fitline.ok {
    color: var(--ok) !important;
  }
  .fitline.warn {
    color: var(--warn) !important;
  }
  .fitline.bad {
    color: #ffb3b3 !important;
  }
  .sa {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
    font-weight: 700;
    color: var(--ac) !important;
  }

  /* ---------- «Твоя сборка» справа ---------- */
  .cart {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    margin-bottom: 16px;
    padding: 14px;
    border-radius: var(--r3);
    background: var(--glass-solid);
    border: 1px solid var(--line);
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .cv {
    flex: none;
    aspect-ratio: 16 / 7;
    border-radius: var(--r2);
    overflow: hidden;
    animation: fadeIn var(--t-el) both;
  }
  .cv img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .cv.pick {
    position: relative;
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    cursor: pointer;
    color: inherit;
  }
  .cvb {
    position: absolute;
    right: 8px;
    bottom: 8px;
    display: inline-flex;
    gap: 5px;
    align-items: center;
    padding: 4px 9px;
    border-radius: 99px;
    font-size: 11.5px;
    font-weight: 600;
    color: #fff;
    background: rgba(8, 9, 13, 0.38);
    border: 1px solid rgba(255, 255, 255, 0.16);
    backdrop-filter: blur(6px);
    opacity: 0.6;
    transition: opacity var(--t-micro) var(--ease), background var(--t-micro) var(--ease);
  }
  .cv.pick:hover .cvb,
  .cv.pick:focus-visible .cvb {
    opacity: 1;
    background: rgba(8, 9, 13, 0.62);
  }
  .cv.pick:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 2px;
  }
  .cv.big {
    width: min(420px, 100%);
    aspect-ratio: 16 / 9;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.5);
  }
  /* итог: обложка меньше — список и кнопки помещаются на 1280×720 */
  .cv.big.done {
    width: min(300px, 100%);
  }
  .name {
    display: grid;
    gap: 4px;
  }
  .name .input {
    height: 38px;
  }
  .ch {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .sum {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 13px;
    color: var(--ink-2);
  }
  .chk {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-4);
  }
  .spin {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
  }
  .items {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
    align-content: start;
    flex: 1;
    min-height: 60px;
  }
  .it {
    display: grid;
    gap: 4px;
    padding: 8px 10px;
    border-radius: var(--r1);
    background: var(--fill);
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .it.bad {
    background: var(--bad-soft);
  }
  .it.dep {
    background: transparent;
    border: 1px dashed var(--line-2);
  }
  .row,
  .row2 {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .row {
    justify-content: space-between;
  }
  .nm {
    font-size: 13px;
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .x {
    width: 26px;
    height: 26px;
  }
  .ver {
    font-size: 11px;
    color: var(--ink-4);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .why {
    margin: 0;
    font-size: 12px;
    color: #ffb3b3;
  }
  .why.muted {
    color: var(--ink-3);
  }
  .empty {
    display: grid;
    gap: 10px;
    justify-items: start;
    padding: 12px;
    border-radius: var(--r1);
    border: 1px dashed var(--line-2);
    font-size: 13px;
    color: var(--ink-3);
  }
  .sep {
    margin-top: 6px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .msg {
    margin: 0;
    font-size: 13px;
  }
  .msg.ok {
    color: var(--ok);
  }
  .msg.bad {
    color: var(--warn);
  }
  .go {
    width: 100%;
    justify-content: center;
  }
  .next {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 4px;
    counter-reset: n;
    font-size: 12px;
    color: var(--ink-3);
  }
  .next li {
    counter-increment: n;
    display: flex;
    gap: 8px;
    animation: fadeIn var(--t-el) both;
    animation-delay: calc(var(--i) * 60ms);
  }
  .next li::before {
    content: counter(n);
    flex: none;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 5px;
    font-size: 10px;
    font-weight: 800;
    background: var(--fill-2);
    color: var(--ink-2);
  }

  /* ---------- Аддоны (L23) ---------- */
  .abtn {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
    padding: 4px 10px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 800;
    color: var(--ac);
    background: var(--ac-soft);
    border: 1px solid var(--ac-line);
    animation: addon-in 420ms var(--ease-in) both;
    transition:
      background-color var(--t-el),
      transform 160ms var(--ease);
  }
  .abtn:hover {
    transform: translateY(-1px);
    background: color-mix(in srgb, var(--ac) 24%, transparent);
  }
  .abtn.on {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .abtn.ghost {
    background: transparent;
    border-color: var(--line-2);
    color: var(--ink-3);
  }
  .abtn.wide {
    margin-top: -2px;
  }
  @keyframes addon-in {
    from {
      opacity: 0;
      transform: translateY(4px) scale(0.92);
    }
    60% {
      transform: scale(1.04);
    }
  }
  .aload {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-4);
  }
  .addons {
    list-style: none;
    margin: 4px 0 0;
    padding: 6px;
    display: grid;
    gap: 2px;
    max-height: 280px;
    overflow-y: auto;
    border-radius: var(--r1);
    background: rgba(0, 0, 0, 0.25);
    animation: fadeIn var(--t-el) both;
  }
  .ah {
    padding: 2px 4px 6px;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-4);
  }
  .ad {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px;
    border-radius: 6px;
    animation: pop var(--t-el) var(--ease-in) both;
    animation-delay: calc(min(var(--i), 10) * 30ms);
  }
  .ad:hover {
    background: var(--fill);
  }
  .aico {
    flex: none;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 7px;
    overflow: hidden;
    background: var(--bg-3);
    color: var(--ink-3);
  }
  .at {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .at b {
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .at small {
    font-size: 11px;
    font-family: var(--f-mono);
    color: var(--ink-4);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .at em {
    font-style: normal;
    font-family: var(--f-text);
    font-weight: 800;
    margin-right: 6px;
    color: var(--ok);
  }
  .aadd {
    flex: none;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    background: var(--fill-2);
    color: var(--ink);
    transition: background-color var(--t-el);
  }
  .aadd:hover {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .aadd.on {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .it.orph {
    box-shadow: inset 3px 0 0 var(--warn);
  }
  .orphans {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 8px;
    padding: 10px;
    border-radius: var(--r1);
    font-size: 12px;
    color: var(--warn);
    background: var(--warn-soft);
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .orphans span {
    color: var(--ink-2);
  }
  .oa {
    grid-column: 2;
    display: flex;
    gap: 8px;
  }
  :global(:root[data-gfx='low']) :is(.abtn, .ad, .addons, .orphans) {
    animation: none !important;
  }

  /* ---------- Сборка идёт / готово ---------- */
  .center {
    display: grid;
    place-items: center;
    grid-column: 1 / -1;
  }
  .run {
    width: min(620px, 100%);
    display: grid;
    gap: 12px;
    justify-items: center;
    text-align: center;
  }
  .run h2 {
    margin: 6px 0 0;
    font-size: 24px;
  }
  .cur {
    font-size: 14px;
  }
  .pbar {
    position: relative;
    width: 100%;
    height: 8px;
    border-radius: 4px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .pbar i {
    position: absolute;
    inset: 0;
    transform-origin: left;
    background: var(--ac);
    transition: transform var(--t-panel) var(--ease);
  }
  .pbar::after {
    content: '';
    position: absolute;
    inset: 0;
    width: 40%;
    background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.25), transparent);
    animation: shine 1.6s linear infinite;
  }
  .log {
    list-style: none;
    margin: 0;
    padding: 0;
    width: 100%;
    display: grid;
    gap: 4px;
    max-height: 260px;
    font-size: 13px;
    text-align: left;
  }
  .log li {
    display: flex;
    gap: 8px;
    align-items: baseline;
    animation: fadeIn var(--t-el) both;
  }
  .log li.ok {
    color: var(--ok);
  }
  .log li.bad {
    color: #ffb3b3;
  }
  .log span {
    color: var(--ink-3);
  }
  .res {
    display: flex;
    gap: 12px;
    width: 100%;
    padding: 14px;
    text-align: left;
    border-radius: var(--r2);
    background: var(--ok-soft);
    color: var(--ok);
    animation: pop var(--t-panel) var(--ease-in) both;
  }
  .res div {
    display: grid;
    gap: 4px;
  }
  .res span {
    font-size: 13px;
    color: var(--ink-2);
  }
  .res.warning {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .res.fatal,
  .res.bad {
    background: var(--bad-soft);
    color: #ffb3b3;
  }
  /* итог: проблемы по причинам, свёрнуты; список прокручивается сам, кнопки под ним — без наложения */
  .nums {
    font-size: 14px;
    color: var(--ink-2);
  }
  .nums b {
    color: var(--ink);
  }
  .nums .badn {
    color: #ffb3b3;
  }
  .groups2 {
    display: grid;
    gap: 6px;
    width: 100%;
    max-height: min(320px, 30vh);
    overflow: auto;
    text-align: left;
  }
  .rg {
    border-radius: var(--r2);
    border: 1px solid var(--line);
    background: var(--fill);
  }
  .rg summary {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 12px;
    cursor: pointer;
    list-style: none;
    font-size: 13.5px;
    color: #ffb3b3;
  }
  .rg summary::-webkit-details-marker {
    display: none;
  }
  .rg.replaced summary {
    color: var(--ok);
  }
  .rt {
    flex: 1;
    min-width: 0;
    font-weight: 700;
  }
  .rs {
    font-size: 12px;
    color: var(--ink-3);
  }
  .rg[open] .rs {
    visibility: hidden;
  }
  .rg[open] summary :global(svg:last-child) {
    transform: rotate(180deg);
  }
  .rw {
    margin: 0 12px 6px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .rg ul {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 0 12px 10px;
    list-style: none;
  }
  .rg li {
    display: grid;
    grid-template-columns: minmax(110px, 34%) 1fr;
    gap: 10px;
    font-size: 12.5px;
  }
  .rg li b {
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rg li span {
    color: var(--ink-3);
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .it .swap {
    justify-self: start;
    max-width: 100%;
    margin-top: 2px;
    color: var(--ok);
    border-color: color-mix(in srgb, var(--ok) 40%, transparent);
  }
  .swl {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    margin-top: 6px;
  }

  /* Проект открыт поверх (как в окне сборщика) */
  .drawer {
    position: fixed;
    top: calc(var(--top-h) + 16px);
    right: 16px;
    bottom: 16px;
    width: min(760px, 60vw);
    z-index: var(--z-sheet);
    border-radius: var(--r3);
    box-shadow: -20px 0 60px rgba(0, 0, 0, 0.5);
    animation: slideIn var(--t-panel) var(--ease-in) both;
    display: grid;
  }
  .dbody {
    padding: 20px;
    min-height: 0;
  }
  .dx {
    position: absolute;
    top: 10px;
    right: 10px;
    z-index: 1;
  }
  @keyframes slideIn {
    from {
      transform: translateX(24px);
      opacity: 0;
    }
  }

  @media (max-width: 1240px) {
    .body {
      grid-template-columns: minmax(0, 1fr) 300px;
    }
    .lgrid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  /* Слабый ПК: без каскадного появления, подъёмов и бликов — только смена цвета */
  :global(:root[data-gfx='low']) :is(.vt, .lc, .set, .it, .pane, .cart, .side, .next li, .log li, .vok, .res, .cv) {
    animation: none !important;
  }
  :global(:root[data-gfx='low']) :is(.vt, .lc, .set):hover {
    transform: none;
  }
  /* «Ещё в сборку»: раскрывающиеся разделы вместо вкладок */
  .more {
    gap: 8px;
  }
  .xk {
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    transition: border-color var(--t-el), background-color var(--t-el);
  }
  .xk.on {
    border-color: var(--ac-line);
    background: var(--bg-2);
  }
  .xh {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 10px 12px;
    text-align: left;
    border-radius: var(--r2);
  }
  .xh:hover {
    background: var(--fill-2);
  }
  .xi {
    flex: none;
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: var(--r1);
    background: var(--bg-3);
  }
  .xt {
    display: grid;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }
  .xc {
    flex: none;
    color: var(--ink-3);
    transition: transform 180ms var(--ease);
  }
  .xk.on .xc {
    transform: rotate(180deg);
  }
  .xb {
    padding: 4px 12px 12px;
  }
  :global(:root[data-gfx='low']) .pbar::after {
    display: none;
  }
</style>
