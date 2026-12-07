<script lang="ts">
  // Выпуск: заявка в каталог VORDA (модерация командой), файлы для Modrinth и CurseForge (ссылками, без чужих jar),
  // черновик страницы проекта.
  import { untrack } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api } from './api';
  import type { Overview, PageDraft, Plan, Target } from './types';
  import { bytes, foundText, licenseText, planGroups } from './logic';

  let { slug, o, locked }: { slug: string; o: Overview; locked: boolean } = $props();

  let target = $state<Target>('modrinth');
  let plan = $state<Plan | null>(null);
  let planBusy = $state(false);
  let busy = $state<string | null>(null);
  let page = $state<PageDraft | null>(null);
  let summary = $state(untrack(() => o.state.summary));
  let description = $state(untrack(() => o.state.description));
  let author = $state(untrack(() => o.state.author));

  const groups = $derived(plan ? planGroups(plan) : []);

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
      return `${r.path} · ${bytes(r.bytes)}`;
    }, personal ? 'Личная копия сохранена — выкладывать её нельзя' : `Файл для ${target === 'modrinth' ? 'Modrinth' : 'CurseForge'} готов`);

  async function savePage() {
    try {
      await api.save(slug, { summary, description, author });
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

  <section class="card">
    <div class="hd"><h4>Каталог VORDA</h4><span class="grow"></span><span class="tag gold">с модерацией</span></div>
    <div class="pad stack">
      <p class="small muted">Лаунчер соберёт заявку: файл сборки (моды — ссылками на Modrinth), описание, скриншоты, итоги проверок. Команда проверит сборку на стенде и добавит в каталог — тогда появится значок «Проверено VORDA». Отправка с сайта пока не подключена: заявка сохраняется папкой, её передаёшь команде.</p>
      <div class="row">
        <button class="btn primary" disabled={locked || busy !== null} onclick={() => run('sub', () => api.submission(slug), 'Заявка собрана')}><Icon name="send" size={15} />{busy === 'sub' ? 'Собираю…' : 'Собрать заявку'}</button>
        <button class="btn sm ghost" onclick={() => api.openOut(slug)}><Icon name="folder" size={14} />Папка выпуска</button>
      </div>
    </div>
  </section>

  <section class="card">
    <div class="hd">
      <h4>Файлы для площадок</h4><span class="grow"></span>
      <div class="seg" role="group" aria-label="Площадка">
        <button aria-pressed={target === 'modrinth'} onclick={() => check('modrinth')}>Modrinth .mrpack</button>
        <button aria-pressed={target === 'curseforge'} onclick={() => check('curseforge')}>CurseForge .zip</button>
      </div>
    </div>
    <p class="pad small muted">Чужие моды в архив не кладём: в файле — ссылки на них, игрок скачает их с площадки. Внутрь идут конфиги, твои моды и моды, лицензия которых разрешает раздавать.</p>
    {#if !plan}
      <div class="pad"><button class="btn sm" disabled={planBusy} onclick={() => check(target)}><Icon name="shield" size={14} />{planBusy ? 'Ищу каждый мод на площадках…' : 'Проверить права и ссылки'}</button></div>
    {:else}
      <div class="pad row">
        <span class="tag ok">ссылкой {plan.links}</span><span class="tag sky">внутри {plan.embedded}</span>{#if plan.blocked}<span class="tag bad">мешают {plan.blocked}</span>{/if}
        {#if !plan.online}<span class="tag warn">нет связи с площадками — всё «не найдено»</span>{/if}
      </div>
      {#each groups as g (g.decision)}
        {#if g.decision !== 'link' || g.files.length <= 30}
          <table class="t">
            <thead><tr><th>{g.title} · {g.files.length}</th><th>Где есть</th><th>Лицензия</th><th>Почему</th></tr></thead>
            <tbody>
              {#each g.files as f (f.file)}
                <tr><td>{f.name}{f.version ? ` ${f.version}` : ''}</td><td>{foundText(f)}</td><td>{licenseText(f)}</td><td class="muted">{f.reason}</td></tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p class="pad small muted">{g.title}: {g.files.length} модов — с ними всё в порядке.</p>
        {/if}
      {/each}
      <div class="pad row">
        <button class="btn primary" disabled={locked || plan.blocked > 0 || busy !== null} onclick={() => save(false)}><Icon name="download" size={15} />{busy === 'export' ? 'Сохраняю…' : `Сохранить ${target === 'modrinth' ? '.mrpack' : '.zip'}`}</button>
        <button class="btn sm ghost" disabled={busy !== null} onclick={() => save(true)} title="Всё внутри, включая чужие jar. Только для себя.">{busy === 'personal' ? 'Сохраняю…' : 'Личная копия'}</button>
        {#if plan.blocked}<span class="small muted">Пока есть «мешают», выложить файл нельзя: убери эти моды, замени или получи разрешение автора.</span>{/if}
      </div>
    {/if}
  </section>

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
