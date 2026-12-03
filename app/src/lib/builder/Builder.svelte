<script lang="ts">
  // Сборщик своей сборки — шаг «Что добавить?» (docs/CONTENT-CATALOG.md §6).
  // Наборы и поиск → корзина с бейджами (план ядра пересчитывается сам) → «Собрать»: создание сборки,
  // установка одной кнопкой с прогрессом, итоговая проверка content_verify. «Пропустить» — пустая сборка.
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import ContentBrowser from '../content/ContentBrowser.svelte';
  import Tabs from '../components/Tabs.svelte';
  import ProjectView from '../content/ProjectView.svelte';
  import { call, type Verdict } from '../bridge';
  import { contentApi, type BuildProgress, type CatalogKind, type ContentHit, type ContentPlan, type ContentSet, type ContentTarget } from '../bridge/content';
  import {
    KIND_LABEL, buildAction, cartAdd, cartFromHit, cartRemove, cartRemoveSet, cartSignature, cartSummary, coreLoader, formatSize,
    loaderTitle, planBadge, planFor, plural, unfitKeys, type CartItem,
  } from '../content/logic';
  import { layer } from '../actions/layer';
  import { app } from '../state/app.svelte';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { VERDICT_LABEL } from '../logic/verdict';
  import { sfx } from '../sound/audio';
  import type { BuilderRequest } from './builderState.svelte';

  let { request, onclose }: { request: BuilderRequest; onclose: () => void } = $props();

  type Phase = 'pick' | 'install' | 'done';
  let phase = $state<Phase>('pick');
  let target = $state<ContentTarget | null>(null);
  let targetError = $state<string | null>(null);
  let cart = $state<CartItem[]>(untrack(() => request.items ?? []));
  let sets = $state<ContentSet[] | null>(null);
  let tab = $state<CatalogKind>('mod');
  let opened = $state<ContentHit | null>(null);

  let plan = $state<ContentPlan | null>(null);
  let planSig = $state('');
  let planning = $state(false);
  let planError = $state<string | null>(null);

  let progress = $state<BuildProgress | null>(null);
  // Сборщик пересоздаётся на каждый запрос ({#key} в BuilderHost) — начальные значения берём один раз.
  const start = untrack(() => request);
  let slug = $state<string | null>(start.mode === 'add' ? start.slug : null);
  /** новая сборка: OptiFine отмечен в поиске — включить сразу после создания (03.12) */
  let ofPicked = $state(false);
  let packName = $state(start.mode === 'add' ? start.name : '');
  let verdict = $state<Verdict | null>(null);
  let failure = $state<string | null>(null);
  let jobId = $state<string | null>(null);
  let packTitle = $state('');
  const defaultTitle = $derived(start.mode === 'create' ? `${loaderTitle(coreLoader(start.loader))} ${start.version}` : '');

  const TABS: CatalogKind[] = ['mod', 'resourcepack', 'shader', 'world', 'datapack', 'plugin'];

  // Цель: для новой сборки — из выбора версии, для существующей — из её описания в ядре.
  $effect(() => {
    void contentApi().then(async (api) => {
      try {
        target =
          request.mode === 'create'
            ? { minecraft: request.version, loader: coreLoader(request.loader), loaderVersion: request.loaderVersion, connector: false }
            : await api.target(request.slug);
        sets = await api.sets(target).catch(() => []);
      } catch (e) {
        targetError = (e as Error).message;
      }
    });
  });

  // План пересчитывается сам через 600 мс после изменения корзины.
  const sig = $derived(cartSignature(cart));
  let planTimer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const s = sig;
    const t = target;
    clearTimeout(planTimer);
    if (!t || !cart.length) {
      plan = null;
      planSig = s;
      return;
    }
    planTimer = setTimeout(async () => {
      planning = true;
      planError = null;
      try {
        const api = await contentApi();
        const r = await api.plan({ target: t, items: cart.map(({ key, kind, title }) => ({ key, kind, title })), slug: request.mode === 'add' ? request.slug : null });
        if (s === cartSignature(cart)) {
          plan = r;
          planSig = s;
        }
      } catch (e) {
        planError = (e as Error).message;
      } finally {
        planning = false;
      }
    }, 600);
    return () => clearTimeout(planTimer);
  });

  const fresh = $derived(plan && planSig === sig ? plan : null);
  const offline = $derived(!!planError && /связ|сеть|offline|network/i.test(planError));
  const act = $derived(buildAction(cart, fresh, planning || (!!cart.length && !fresh && !planError), offline));
  const keys = $derived(cart.map((c) => c.key));
  const title = $derived(request.mode === 'create' ? 'Что добавить в сборку?' : `Добавить в «${request.name}»`);

  function toggle(h: ContentHit) {
    sfx('select');
    cart = keys.includes(h.key) ? cartRemove(cart, [h.key]) : cartAdd(cart, [cartFromHit(h)]);
  }
  function toggleSet(s: ContentSet) {
    sfx('select');
    const has = cart.some((c) => c.from === s.id);
    cart = has ? cartRemoveSet(cart, s.id) : cartAdd(cart, s.items.map((i) => ({ key: i.key, kind: i.kind, title: i.title ?? i.key.slice(3), icon: null, from: s.id })));
  }

  async function primary() {
    if (!act.enabled) return;
    if (act.fix) {
      cart = cartRemove(cart, unfitKeys(cart, fresh));
      return;
    }
    await run(fresh?.install ?? []);
  }

  /** Создать (если новая) и поставить; пустой список — только создать. */
  async function run(items: ContentPlan['install']) {
    phase = 'install';
    failure = null;
    progress = { jobId: '', slug: slug ?? '', done: 0, total: items.length, current: request.mode === 'create' ? 'Создаём сборку…' : null, finished: false, results: [], error: null };
    try {
      if (!slug && request.mode === 'create') {
        const inst = await call('instance_create_vanilla', { version: request.version, loader: request.loader, loaderVersion: request.loaderVersion });
        slug = inst.slug;
        packName = inst.name;
        // Своё название — сразу после создания (ядро: library_rename)
        const wanted = packTitle.trim();
        if (wanted && wanted !== inst.name) {
          await (await contentApi()).rename(inst.slug, wanted).then(() => (packName = wanted)).catch(() => {});
        }
        await app.refreshLibrary();
        if (ofPicked) {
          progress = { ...progress!, current: 'OptiFine — скачиваем с optifine.net…' };
          await call('optifine_set', { slug: inst.slug, on: true }).catch((e) => toasts.error('OptiFine не включился', `${(e as Error).message} Включить можно в настройках сборки.`));
        }
      }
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
      jobId = await api.build(slug!, items);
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

  async function cancel() {
    if (jobId) await (await contentApi()).cancel(jobId);
  }

  function openPack(tabName: 'overview' | 'content') {
    if (!slug) return;
    onclose();
    go({ name: 'instance', slug, tab: tabName });
  }
  function closeAll() {
    if (phase === 'install') return toasts.show({ title: 'Установка идёт в фоне', text: 'Сборка появится в библиотеке, когда всё встанет.', icon: 'info' });
    onclose();
  }

  const failed = $derived(progress?.results.filter((r) => !r.ok) ?? []);
  const pct = $derived(progress && progress.total ? progress.done / progress.total : 0);
</script>

<div class="veil" aria-hidden="true"></div>
<div class="bd glass" role="dialog" aria-modal="true" aria-label={title} use:layer={{ close: closeAll, modal: true }}>
  <header class="hd">
    <div>
      {#if request.mode === 'create'}
        <ol class="steps" aria-label="Шаги">
          <li class="done"><Icon name="check" size={13} />Версия и загрузчик</li>
          <li class:cur={phase === 'pick'} class:done={phase !== 'pick'}>{#if phase !== 'pick'}<Icon name="check" size={13} />{/if}Что добавить</li>
          <li class:cur={phase !== 'pick'}>Сборка готова</li>
        </ol>
      {/if}
      <h2 class="disp">{phase === 'pick' ? title : phase === 'install' ? 'Собираем…' : 'Готово'}</h2>
      {#if target && phase === 'pick'}
        <p class="muted">Minecraft {target.minecraft} · {loaderTitle(target.loader)}{target.loaderVersion ? ` ${target.loaderVersion}` : ''}</p>
      {/if}
    </div>
    <button class="ibtn fx tight" onclick={closeAll} aria-label="Закрыть"><Icon name="x" /></button>
  </header>

  {#if targetError}
    <div class="err" role="alert"><Icon name="alert" size={18} /><span>{targetError}</span></div>
  {:else if phase === 'pick'}
    <div class="cols">
      <div class="left scroll">
        <section>
          <h3 class="lbl">Готовые наборы</h3>
          <div class="sets">
            {#if !sets}
              {#each Array(6) as _, i (i)}<div class="skel"></div>{/each}
            {:else if !sets.length}
              <p class="muted">Готовых наборов нет</p>
            {:else}
              {#each sets as s (s.id)}
                {@const on = cart.some((c) => c.from === s.id)}
                <button class="set fx" class:on disabled={s.fits === 0} onclick={() => toggleSet(s)} title={s.note ?? ''}>
                  <span class="si"><Icon name={s.icon as IconName} size={20} /></span>
                  <span class="st">
                    <b>{s.title}</b>
                    <span>{s.text}</span>
                    {#if s.fits > 0}<span class="inside">{s.items.slice(0, 3).map((i) => i.title ?? i.key.slice(3)).join(', ')}{s.items.length > 3 ? ` и ещё ${s.items.length - 3}` : ''}</span>{/if}
                    <span class="row3">
                      <span class="fitline {s.fits === 0 ? 'bad' : s.note ? 'warn' : 'ok'}">
                        {#if s.fits === 0}{s.note}{:else}{plural(s.fits, 'мод', 'мода', 'модов')}{s.sizeBytes ? ` · ${formatSize(s.sizeBytes)}` : ''}{s.note ? ' · не всё подходит' : ''}{/if}
                      </span>
                      {#if s.fits > 0}<span class="sa"><Icon name={on ? 'check' : 'plus'} size={14} />{on ? 'Добавлен' : 'Добавить'}</span>{/if}
                    </span>
                  </span>
                </button>
              {/each}
            {/if}
          </div>
        </section>

        <section>
          <h3 class="lbl">Или найди сам</h3>
          <Tabs tabs={TABS.map((k) => ({ id: k, label: KIND_LABEL[k] }))} bind:value={tab} label="Что искать" />
          {#if target}
            {#key tab}
              <ContentBrowser kind={tab} {target} picked={keys} action="Добавить" onaction={toggle} onopen={(h) => (opened = h)} compact slug={request.mode === 'add' ? slug : null} optifinePicked={ofPicked} onoptifine={(on) => (ofPicked = on)} />
            {/key}
          {/if}
        </section>
      </div>

      <aside class="cart">
        {#if request.mode === 'create'}
          <label class="name"><span class="lbl">Название</span><input class="input" bind:value={packTitle} placeholder={defaultTitle} maxlength="60" /></label>
        {/if}
        <div class="ch">
          <h3 class="lbl">Выбрано</h3>
          {#if cart.length}<button class="btn sm ghost fx tight" onclick={() => (cart = [])}>Очистить</button>{/if}
        </div>
        <p class="sum">{cartSummary(cart, fresh)}</p>
        <ul class="items scroll">
          {#if !cart.length}
            <li class="empty">
              <span>Пока пусто</span>
              {#if sets?.some((s) => s.id === 'optimization' && s.fits > 0)}
                <button class="btn sm fx" onclick={() => toggleSet(sets!.find((s) => s.id === 'optimization')!)}><Icon name="bolt" size={15} />Добавить «Оптимизацию»</button>
              {/if}
            </li>
          {/if}
          {#each cart as c, i (c.key)}
            {@const p = planFor(c, fresh, i)}
            {@const b = p ? planBadge(p.status) : null}
            <li class="it" class:bad={p?.status === 'no'}>
              <div class="row">
                <span class="nm" title={c.title}>{p?.title || c.title}</span>
                <button class="ibtn tight x" onclick={() => (cart = cartRemove(cart, [c.key]))} aria-label="Убрать {c.title}"><Icon name="x" size={14} /></button>
              </div>
              <div class="row2">
                <span class="tag">{KIND_LABEL[c.kind].replace(/ы$|и$/, '').toLowerCase()}</span>
                {#if b}<span class="tag {b.cls === 'info' ? 'ac' : b.cls === 'mute' ? '' : b.cls}">{b.label}</span>{:else if planning}<span class="tag">проверяем…</span>{/if}
                {#if p?.version}<span class="mono ver">{p.version}</span>{/if}
              </div>
              {#if p && p.status !== 'ok' && p.reason}<p class="why">{p.reason}</p>{/if}
            </li>
          {/each}
          {#if fresh?.added.length}
            <li class="sep">Добавим сами — нужны для работы</li>
            {#each fresh.added as d (d.key)}
              <li class="it dep">
                <div class="row"><span class="nm">{d.title}</span><span class="tag ac">нужен</span></div>
                {#if d.requiredBy.length}<p class="why muted">для {d.requiredBy.join(', ')}</p>{/if}
              </li>
            {/each}
          {/if}
        </ul>
        {#if planError}<p class="why" role="alert">{planError}</p>{:else if fresh}<p class="msg {fresh.ok ? 'ok' : 'bad'}">{fresh.message}</p>{/if}
        <div class="cf">
          {#if request.mode === 'create' && !cart.length}
            <button class="btn ghost fx" onclick={() => run([])} title="Пустая сборка">Пропустить</button>
          {/if}
          <button class="btn primary fx grow" disabled={!act.enabled} onclick={primary}>{act.label}</button>
        </div>
        {#if fresh && act.enabled && !act.fix}
          <p class="foot">{request.mode === 'create' ? 'Создадим сборку, скачаем' : 'Скачаем'} {plural(fresh.install.length, 'файл', 'файла', 'файлов')}{fresh.sizeBytes ? ` (≈ ${formatSize(fresh.sizeBytes)})` : ''} и проверим, что всё запустится.</p>
        {/if}
      </aside>
    </div>

    {#if opened}
      <div class="drawer glass" use:layer={{ close: () => (opened = null) }}>
        <button class="ibtn fx tight dx" onclick={() => (opened = null)} aria-label="Закрыть проект"><Icon name="x" /></button>
        <div class="scroll dbody">
          <ProjectView hit={opened} {target} action="Добавить" added={keys.includes(opened.key)} onaction={toggle} />
        </div>
      </div>
    {/if}
  {:else if phase === 'install' && progress}
    <div class="center">
      <div class="prog">
        <b>{progress.current ?? 'Проверяем сборку…'}</b>
        <span class="bar"><i style:transform="scaleX({pct})"></i></span>
        <span class="muted">{progress.done} из {progress.total}{failed.length ? ` · не встало: ${failed.length}` : ''}</span>
        <ul class="log scroll">
          {#each progress.results as r (r.key)}
            <li class={r.ok ? 'ok' : 'bad'}><Icon name={r.ok ? 'check' : 'alert'} size={14} /><b>{r.title}</b><span>{r.message}</span></li>
          {/each}
        </ul>
        {#if jobId}<button class="btn sm ghost fx" onclick={cancel}>Остановить</button>{/if}
      </div>
    </div>
  {:else}
    <div class="center">
      <div class="prog">
        {#if failure}
          <div class="err" role="alert"><Icon name="alert" size={18} /><div><b>Не получилось</b><span>{failure}</span></div></div>
        {:else}
          <div class="verdict {verdict?.level ?? 'ok'}">
            <Icon name={verdict?.level === 'fatal' ? 'alert' : 'check'} size={22} />
            <div>
              <b>{packName ? `«${packName}» — ` : ''}{VERDICT_LABEL[verdict?.level ?? 'ok']}</b>
              <span>
                {progress?.results.length ? `Поставлено: ${progress.results.length - failed.length} из ${progress.results.length}.` : 'Пустая сборка — моды добавишь во вкладке «Содержимое».'}
                {verdict?.level === 'fatal' ? ' Проблемный мод уже откатили, но проверка нашла, что исправить:' : ''}
              </span>
              {#each verdict?.issues.filter((x) => x.severity !== 'info').slice(0, 4) ?? [] as is (is.id)}<span class="why">• {is.title}{is.detail ? ` — ${is.detail}` : ''}</span>{/each}
            </div>
          </div>
          {#if failed.length}
            <ul class="log">
              {#each failed as r (r.key)}<li class="bad"><Icon name="alert" size={14} /><b>{r.title}</b><span>{r.message}</span></li>{/each}
            </ul>
          {/if}
        {/if}
        <div class="cf">
          {#if slug}
            <button class="btn ghost fx" onclick={() => openPack('content')}>Открыть содержимое</button>
            <button class="btn primary fx grow" onclick={() => openPack('overview')}><Icon name="play" size={16} />К сборке</button>
          {:else}
            <button class="btn fx grow" onclick={onclose}>Закрыть</button>
          {/if}
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-sheet);
    background: rgba(3, 4, 6, 0.6);
    animation: fadeIn var(--t-el) both;
  }
  .bd {
    position: fixed;
    inset: 16px;
    z-index: calc(var(--z-sheet) + 1);
    display: grid;
    grid-template-rows: auto 1fr;
    gap: 12px;
    padding: 20px 24px;
    border-radius: var(--r3, 16px);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    animation: pop var(--t-panel) var(--ease-in) both;
    overflow: hidden;
  }
  .hd {
    display: flex;
    justify-content: space-between;
    gap: 16px;
  }
  .hd h2 {
    margin: 0 0 4px;
    font-size: 24px;
  }
  .hd p {
    margin: 0;
    font-size: 13px;
    max-width: 880px;
  }
  .cols {
    display: grid;
    grid-template-columns: 1fr 360px;
    gap: 20px;
    min-height: 0;
  }
  .left {
    display: grid;
    gap: 20px;
    align-content: start;
    padding-right: 6px;
    min-height: 0;
  }
  section {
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
    height: 92px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .set {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px;
    text-align: left;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid transparent;
    transition:
      transform 180ms var(--ease),
      background-color var(--t-el),
      border-color var(--t-el);
  }
  .set:hover:not(:disabled) {
    transform: translateY(-2px);
    background: var(--fill-2);
  }
  .set.on {
    border-color: var(--ac-line);
    background: var(--ac-soft);
  }
  .set:disabled {
    opacity: 0.55;
  }
  .si {
    flex: none;
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: var(--r1);
    background: var(--bg-3);
    color: var(--ac);
  }
  .st {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .st span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .fitline.ok {
    color: var(--ok);
  }
  .fitline.warn {
    color: var(--warn);
  }
  .fitline.bad {
    color: #ffb3b3;
  }
  .sa {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
    font-size: 12px;
    font-weight: 700;
    color: var(--ac);
  }
  .row3 {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }
  .inside {
    color: var(--ink-2) !important;
  }
  .steps {
    display: flex;
    gap: 18px;
    margin: 0 0 8px;
    padding: 0;
    list-style: none;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-4);
  }
  .steps li {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .steps li.done {
    color: var(--ok);
  }
  .steps li.cur {
    color: var(--ink);
  }
  .name {
    display: grid;
    gap: 4px;
  }
  .name .input {
    height: 38px;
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
  .foot {
    margin: 0;
    font-size: 12px;
    color: var(--ink-3);
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .cart {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--glass-solid);
    border: 1px solid var(--line);
  }
  .ch {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .sum {
    margin: 0;
    font-size: 13px;
    color: var(--ink-2);
  }
  .items {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
    align-content: start;
    flex: 1;
    min-height: 0;
  }
  .it {
    display: grid;
    gap: 4px;
    padding: 8px 10px;
    border-radius: var(--r1);
    background: var(--fill);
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
  .cf {
    display: flex;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .drawer {
    position: absolute;
    top: 12px;
    right: 12px;
    bottom: 12px;
    width: min(760px, 70%);
    z-index: 3;
    border-radius: var(--r2);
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
  .center {
    display: grid;
    place-items: center;
    min-height: 0;
  }
  .prog {
    width: min(620px, 100%);
    display: grid;
    gap: 12px;
  }
  .log {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
    max-height: 320px;
    font-size: 13px;
  }
  .log li {
    display: flex;
    gap: 8px;
    align-items: baseline;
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
  .verdict,
  .err {
    display: flex;
    gap: 12px;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--ok-soft);
    color: var(--ok);
  }
  .verdict div,
  .err div {
    display: grid;
    gap: 4px;
  }
  .verdict span,
  .err span {
    color: var(--ink-2);
    font-size: 13px;
  }
  .verdict.warning {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .verdict.fatal,
  .err {
    background: var(--bad-soft);
    color: #ffb3b3;
  }
  @media (max-width: 1180px) {
    .cols {
      grid-template-columns: 1fr 320px;
    }
  }
</style>
