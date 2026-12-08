<script lang="ts">
  // Выпуск: файлы для Modrinth и CurseForge (ссылками, без чужих jar), черновик страницы проекта.
  // Заявка в каталог VORDA — этап 2, только с флагом VITE_VORDA_STUDIO_CATALOG (flag.ts, CatalogCard.svelte).
  import { untrack } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api } from './api';
  import { duoSaved } from '../duo/hook';
  import type { Overview, PageDraft, Plan, Target } from './types';
  import { bytes, foundText, licenseText, planGroups } from './logic';
  import { searchList } from './names';
  import { loadCatalogCard } from './flag';

  // cfOnly — моды только с CurseForge (FTB и т. п., из диагностики): с ними .mrpack для Modrinth не выпустить
  // guest — Студия вдвоём: страницу проекта правит, файлы для площадок и заявку в каталог делает только хозяин
  let { slug, o, locked, guest = false, cfOnly = [] }: { slug: string; o: Overview; locked: boolean; guest?: boolean; cfOnly?: string[] } = $props();

  let target = $state<Target>(untrack(() => (cfOnly.length ? 'curseforge' : 'modrinth')));
  let plan = $state<Plan | null>(null);
  let planBusy = $state(false);
  let busy = $state<string | null>(null);
  let page = $state<PageDraft | null>(null);
  let summary = $state(untrack(() => o.state.summary));
  let description = $state(untrack(() => o.state.description));
  let author = $state(untrack(() => o.state.author));

  let query = $state('');
  // Поиск по модам: название, файл, id, лицензия, где нашёлся — с опечатками
  const groups = $derived(
    (plan ? planGroups(plan) : [])
      .map((g) => ({ ...g, files: searchList(g.files, query, (f) => [f.name, f.file, f.license, licenseText(f), foundText(f), f.reason]) }))
      .filter((g) => g.files.length || !query.trim()),
  );
  // Группы плана сворачиваются: «Мешают» и «Внутри» раскрыты, длинная «Ссылкой» и «Не входят» — свёрнуты.
  // При поиске раскрыто всё, иначе найденное не видно.
  let shut = $state<Record<string, boolean>>({});
  const isShut = (g: { decision: string; files: unknown[] }) =>
    !query.trim() && (shut[g.decision] ?? (g.decision === 'skip' || (g.decision === 'link' && g.files.length > 30)));
  // в раскрытой группе — первые 40 строк, остальное по кнопке
  let full = $state<Record<string, boolean>>({});
  const TONE = { blocked: 'bad', embed: '', link: 'ok', skip: '' } as const;
  const SIGN = { blocked: '!', embed: '▣', link: '↗', skip: '–' } as const;

  async function check(t: Target) {
    target = t;
    plan = null;
    planBusy = true;
    try {
      plan = await api.exportPlan(slug, t);
    } catch (e) {
      toasts.error('Не удалось проверить файлы', (e as Error).message);
    } finally {
      planBusy = false;
    }
  }

  async function run(kind: string, job: () => Promise<string>, done: string) {
    busy = kind;
    try {
      const path = await job();
      toasts.ok(done, path, { label: 'Показать', run: () => void api.openOut(slug) });
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    } finally {
      busy = null;
    }
  }

  const save = (personal: boolean) =>
    run(personal ? 'personal' : 'export', async () => {
      const r = await api.export(slug, target, personal);
      return `${r.path} · ${bytes(r.bytes)}${r.icon ? ' · иконка рядом' : ''}`;
    }, personal ? 'Личная копия сохранена — выкладывать её нельзя' : `Файл для ${target === 'modrinth' ? 'Modrinth' : 'CurseForge'} готов`);

  async function savePage() {
    try {
      await api.save(slug, { summary, description, author });
      duoSaved(slug, 'publish');
      page = await api.page(slug);
    } catch (e) {
      toasts.error('Не сохранилось', (e as Error).message);
    }
  }

  async function copyPage() {
    if (!page) return;
    try {
      await navigator.clipboard.writeText(page.markdown);
      toasts.ok('Текст страницы скопирован');
    } catch {
      toasts.error('Не удалось скопировать');
    }
  }
</script>

<div class="stack">
  {#if locked}<p class="err">Сначала исправь ошибки проверки — сборка у игроков не запустится.</p>{/if}

  {#if guest}
    <p class="small muted">Файлы для площадок и заявку в каталог делает хозяин сборки. Ты можешь править страницу проекта — он увидит правки сразу.</p>
  {:else}
  {#if loadCatalogCard}
    {#await loadCatalogCard() then m}<m.default {slug} {locked} />{/await}
  {/if}

  <section class="card">
    <div class="hd">
      <h4>Файлы для площадок</h4><span class="grow"></span>
      <div class="seg" role="group" aria-label="Площадка">
        <button aria-pressed={target === 'modrinth'} onclick={() => check('modrinth')}>Modrinth .mrpack</button>
        <button aria-pressed={target === 'curseforge'} onclick={() => check('curseforge')}>CurseForge .zip</button>
      </div>
    </div>
    {#if cfOnly.length}
      <p class="pad warnline"><Icon name="alert" size={14} /> <span><b>На Modrinth эту сборку не выпустить.</b> {cfOnly.join(', ')} — только на CurseForge, а лицензия не даёт класть такие моды в архив. Выпускай для CurseForge: там они пойдут ссылками.</span></p>
    {/if}
    <p class="pad small muted">Чужие моды в архив не кладём: в файле — ссылки на них, игрок скачает их с площадки. Внутрь идут конфиги, твои моды и моды, лицензия которых разрешает раздавать. Пак из «Перевода» и другие паки с пометкой «только для себя» не попадают даже в личную копию.</p>
    {#if !plan}
      <div class="pad"><button class="btn sm" disabled={planBusy} onclick={() => check(target)}><Icon name="shield" size={14} />{planBusy ? 'Ищу каждый мод на площадках…' : 'Проверить права и ссылки'}</button></div>
    {:else}
      <div class="pad row">
        <span class="tag ok">ссылкой {plan.links}</span><span class="tag sky">внутри {plan.embedded}</span>{#if plan.blocked}<span class="tag bad">мешают {plan.blocked}</span>{/if}
        {#if !plan.online}<span class="tag warn">нет связи с площадками — всё «не найдено»</span>{/if}
        <span class="grow"></span>
        <input class="input find" type="search" placeholder="Найти мод: название, файл, лицензия…" bind:value={query} />
      </div>
      {#if query.trim() && groups.length === 0}<p class="pad small muted">Ничего не нашлось.</p>{/if}
      {#each groups as g (g.decision)}
        {@const closed = isShut(g)}
        {@const list = full[g.decision] || query.trim() ? g.files : g.files.slice(0, 40)}
        <button class="fold-hd" aria-expanded={!closed} onclick={() => (shut[g.decision] = !closed)}>
          <span class="ico {TONE[g.decision]}">{SIGN[g.decision]}</span>
          <b>{g.title} · {g.files.length}</b>
          {#if closed && g.decision === 'link'}<span class="small muted">с ними всё в порядке</span>{/if}
          <span class="grow"></span>
          <Icon name={closed ? 'down' : 'up'} size={16} />
        </button>
        {#if !closed}
          <ul class="mods">
            {#each list as f (f.file)}
              <li>
                <div class="nm"><b>{f.name}{f.version ? ` ${f.version}` : ''}</b><small class="id">{f.file}</small></div>
                <div class="chips">
                  <span class="tag" title="Где есть">{foundText(f)}</span>
                  <span class="tag" class:ok={f.licenseClass === 'open'} class:warn={f.licenseClass === 'unknown'} class:bad={f.licenseClass === 'closed'} title="Лицензия">{licenseText(f)}</span>
                </div>
                {#if f.reason}<small class="why">{f.reason}</small>{/if}
              </li>
            {/each}
          </ul>
          {#if list.length < g.files.length}
            <div class="pad"><button class="link" onclick={() => (full[g.decision] = true)}>Показать ещё {g.files.length - list.length}</button></div>
          {/if}
        {/if}
      {/each}
      <div class="pad row">
        <button class="btn primary" disabled={locked || plan.blocked > 0 || busy !== null} onclick={() => save(false)}><Icon name="download" size={15} />{busy === 'export' ? 'Сохраняю…' : `Сохранить ${target === 'modrinth' ? '.mrpack' : '.zip'}`}</button>
        <button class="btn sm ghost" disabled={busy !== null} onclick={() => save(true)} title="Всё внутри, включая чужие jar. Только для себя.">{busy === 'personal' ? 'Сохраняю…' : 'Личная копия'}</button>
        <button class="btn sm ghost" onclick={() => api.openOut(slug)}><Icon name="folder" size={14} />Папка выпуска</button>
        {#if plan.blocked}<span class="small muted">Пока есть «мешают», выложить файл нельзя: убери эти моды, замени или получи разрешение автора.</span>{/if}
      </div>
    {/if}
  </section>
  {/if}

  <section class="card">
    <div class="hd"><h4>Страница проекта</h4><span class="grow"></span><span class="tag">черновик</span></div>
    <div class="pad stack">
      <input class="input" placeholder="Коротко: о чём сборка — одной фразой" bind:value={summary} maxlength="200" />
      <textarea class="input" placeholder="Во что тут играть: цель, атмосфера, чем отличается от других сборок" bind:value={description}></textarea>
      <input class="input" placeholder="Автор (ник)" bind:value={author} maxlength="60" />
      <div class="row">
        <button class="btn sm" onclick={savePage}><Icon name="list" size={14} />Собрать страницу</button>
        {#if page}<button class="btn sm ghost" onclick={copyPage}><Icon name="copy" size={14} />Скопировать текст</button>{/if}
      </div>
      {#if page}
        <pre class="md">{page.markdown}</pre>
        <p class="small muted">Скриншоты: {page.screenshots.length ? page.screenshots.join(', ') : 'нет — сделай в игре (F2), они попадут в заявку'}.</p>
      {/if}
    </div>
  </section>
</div>

<style>
  .warnline {
    display: flex;
    gap: 8px;
    align-items: baseline;
    margin: 0;
    color: var(--gold);
  }
  .warnline span {
    color: var(--ink-2);
  }
  .find {
    width: min(280px, 100%);
  }
  /* план выпуска — списком: название и файл слева, «где есть» и лицензия — метками, причина — строкой ниже.
     Узко — метки уходят под название; длинные имена файлов переносятся, а не раздвигают карточку. */
  .mods {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .mods li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 4px 12px;
    align-items: start;
    padding: 8px 16px 8px 50px;
    border-top: 1px solid var(--line);
  }
  .nm b {
    font-size: 13px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 4px;
    max-width: 260px;
  }
  .why {
    grid-column: 1 / -1;
    color: var(--ink-3);
    font-size: 12px;
    line-height: 1.4;
  }
  /* широкая Студия — метки в одну строку */
  @container pub (min-width: 1300px) {
    .chips {
      max-width: 440px;
    }
  }
  @container pub (max-width: 760px) {
    .mods li {
      grid-template-columns: minmax(0, 1fr);
      padding-left: 16px;
    }
    .chips {
      justify-content: flex-start;
      max-width: none;
    }
  }
  small.id {
    display: block;
    color: var(--ink-4);
    font-family: var(--f-mono);
    font-size: 11px;
    overflow-wrap: anywhere;
  }
  .md {
    margin: 0;
    max-height: 280px;
    overflow: auto;
    white-space: pre-wrap;
    background: var(--bg-3);
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 12px;
    font-size: 12.5px;
    line-height: 1.5;
  }
</style>
