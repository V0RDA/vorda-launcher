<script lang="ts">
  // «Первое впечатление»: настройки и клавиши для новичка, меню, серверы, стартовая книга. Всё уходит только в выпуск —
  // игра автора не меняется. Вкладка «Глазами игрока» (PlayerView) — как это увидит новичок.
  import { untrack } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api, fileBase64 } from './api';
  import { duoSaved } from '../duo/hook';
  import PlayerView from './PlayerView.svelte';
  import type { FirstRun, MenuKind, Overview } from './types';
  import { PRESETS, changedKeys, pagesFromText, pagesToText, shipTitle, validAddress } from './logic';
  import { keyAction, keyButton, keyGroup, optionLabel, optionValue, searchList } from './names';

  let { slug, o, onchange }: { slug: string; o: Overview; onchange: () => void } = $props();

  const clone = (x: FirstRun): FirstRun => JSON.parse(JSON.stringify(x));
  // Поля формы — снимок на момент открытия раздела
  let fr = $state<FirstRun>(untrack(() => clone(o.state.firstRun)));
  let bookText = $state(untrack(() => pagesToText(o.state.firstRun.book?.pages ?? [])));
  let saving = $state(false);
  let err = $state('');
  let view = $state<'setup' | 'player'>('setup');

  const st = $derived(o.firstRun);
  const changed = $derived(new Set(changedKeys(st.authorKeys).map(([k]) => k)));
  const conflictKeys = $derived(new Set(st.keyConflicts.map(([k]) => k)));
  // Поиск: по-русски, по-английски, по id и моду; опечатки и не та раскладка прощаются
  let keyQuery = $state('');
  let onlyChanged = $state(true);
  let optQuery = $state('');
  let showKeys = $state(12);
  let showOpts = $state(12);
  const keyRows = $derived(
    searchList(
      st.authorKeys.filter(([k]) => !onlyChanged || keyQuery.trim() || changed.has(k)),
      keyQuery,
      ([k, v]) => [keyAction(k, o.names), k.replace(/^key_/, ''), keyButton(v, o.names), keyGroup(k, o.names, o.keyMods)],
      ([k]) => changed.has(k),
    ),
  );
  const optRows = $derived(
    searchList(st.authorOptions, optQuery, ([k, v]) => [optionLabel(k, o.names), k, optionValue(k, v, o.names)], ([k]) => k in fr.overrides),
  );

  function toggleOverride(k: string, v: string, on: boolean) {
    if (on) fr.overrides[k] = v;
    else delete fr.overrides[k];
  }
  const badServer = $derived(fr.servers.find((s) => s.address.trim() && !validAddress(s.address)));

  async function save() {
    if (badServer) {
      err = `Адрес «${badServer.address}» выглядит неверно: только буквы, цифры, точки, дефис и порт через двоеточие.`;
      return;
    }
    err = '';
    saving = true;
    const pages = pagesFromText(bookText);
    const next: FirstRun = { ...fr, servers: fr.servers.filter((s) => s.address.trim()), book: pages.length ? { title: fr.book?.title ?? '', author: fr.book?.author ?? '', pages } : null };
    try {
      await api.save(slug, { firstRun: next });
      duoSaved(slug, 'publish');
      toasts.ok('Первое впечатление сохранено', 'Попадёт в следующий выпуск');
      onchange();
    } catch (e) {
      err = (e as Error).message;
    } finally {
      saving = false;
    }
  }

  async function pickMenu(kind: MenuKind, file: File | undefined) {
    if (!file) return;
    try {
      await api.menuFile(slug, kind, await fileBase64(file));
      onchange();
    } catch (e) {
      toasts.error('Файл не подошёл', (e as Error).message);
    }
  }

  async function clearMenu(kind: MenuKind) {
    try {
      await api.menuFile(slug, kind, null);
      onchange();
    } catch (e) {
      toasts.error('Не получилось убрать файл', (e as Error).message);
    }
  }

  // Карточки сворачиваются по заголовку. Длинные списки (настройки, клавиши) свёрнуты сразу —
  // кроме случая, когда в клавишах есть подсказка или конфликт: это надо увидеть.
  let shut = $state<Record<string, boolean>>(untrack(() => ({ opts: true, keys: !o.firstRun.suggestKeys.length && !o.firstRun.keyConflicts.length })));
  const fold = (k: string) => (shut[k] = !shut[k]);
  const FACES = ['Вперёд', 'Вправо', 'Назад', 'Влево', 'Вверх', 'Вниз'];
  const optCount = $derived(Object.keys(fr.overrides).filter((k) => !k.startsWith('key_')).length);
  const keySum = $derived(
    [changed.size ? `изменено ${changed.size}` : 'стандартные', conflictKeys.size ? `конфликтов ${conflictKeys.size}` : '', fr.authorKeys ? 'твои уйдут в выпуск' : ''].filter(Boolean).join(' · '),
  );
  const menuSum = $derived(
    [fr.menu.panorama && 'панорама', fr.menu.music && 'музыка', fr.menu.logo && 'логотип', st.icon && 'иконка'].filter(Boolean).join(', ') || 'как в обычной игре',
  );
  const srvSum = $derived(fr.servers.filter((x) => x.address.trim()).length);
  const bookSum = $derived(pagesFromText(bookText).length);

  function ensureBook() {
    fr.book ??= { title: 'Добро пожаловать', author: o.state.author, pages: [] };
  }
</script>

<div class="stack">
  <div class="seg view" role="group" aria-label="Вид">
    <button aria-pressed={view === 'setup'} onclick={() => (view = 'setup')}>Настройка</button>
    <button aria-pressed={view === 'player'} onclick={() => (view = 'player')}>Глазами игрока</button>
  </div>

  {#if view === 'player'}
    <PlayerView {slug} {o} {fr} {bookText} loader={o.loader} />
  {:else}
  <section class="card">
    <div class="hd"><h4>Настройки для новичка</h4><span class="grow"></span><span class="tag">options.txt</span></div>
    <div class="pad stack">
      <div class="seg" role="group" aria-label="Пресет">
        <button aria-pressed={fr.preset === ''} onclick={() => (fr.preset = '')}>Не задавать</button>
        {#each PRESETS as p (p.id)}
          <button aria-pressed={fr.preset === p.id} title={p.hint} onclick={() => (fr.preset = p.id)}>{p.title}</button>
        {/each}
      </div>
      <p class="small muted">{fr.preset ? PRESETS.find((p) => p.id === fr.preset)?.hint : 'Новый игрок получит настройки игры по умолчанию.'} Язык — русский, автопрыжок и диктор выключены. Твои настройки в игре не трогаем: это отдельный файл, он уйдёт только в выпуск.</p>
    </div>
  </section>

  <section class="card">
    <div class="hd">
      <button class="tgl" aria-expanded={!shut.opts} onclick={() => fold('opts')}>
        <Icon name={shut.opts ? 'down' : 'up'} size={16} /><h4>Отдельные настройки</h4><span class="sum">{optCount ? `${optCount} в выпуск` : 'ничего не берём из твоей игры'}</span>
      </button>
    </div>
    {#if shut.opts}
      <!-- свёрнуто: сводка в заголовке -->
    {:else if st.authorOptions.length === 0}
      <p class="pad small muted">В твоей игре пока нет файла настроек — запусти сборку один раз.</p>
    {:else}
      <div class="pad find">
        <input class="input" type="search" placeholder="Найти настройку: прорисовка, fov, звук…" bind:value={optQuery} oninput={() => (showOpts = 12)} />
      </div>
      <p class="pad small muted hint">Отметь, что взять из твоей игры поверх пресета. Отмеченные — наверху.</p>
      {#each optRows.slice(0, showOpts) as [k, v] (k)}
        <label class="line opt">
          <input type="checkbox" checked={k in fr.overrides} onchange={(e) => toggleOverride(k, v, (e.currentTarget as HTMLInputElement).checked)} />
          <div><b>{optionLabel(k, o.names)}</b><small class="id">{k}</small></div>
          <span class="val">{optionValue(k, v, o.names)}</span>
        </label>
      {:else}
        <p class="pad small muted">Ничего не нашлось.</p>
      {/each}
      {#if optRows.length > showOpts}<button class="btn sm ghost more" onclick={() => (showOpts += 30)}>Показать ещё {Math.min(30, optRows.length - showOpts)}</button>{/if}
    {/if}
  </section>

  <section class="card">
    <div class="hd">
      <button class="tgl" aria-expanded={!shut.keys} onclick={() => fold('keys')}>
        <Icon name={shut.keys ? 'down' : 'up'} size={16} /><h4>Клавиши</h4><span class="sum">{keySum}</span>
      </button>
      <span class="grow"></span>
      <label class="row small"><input type="checkbox" bind:checked={fr.authorKeys} /> Взять мои клавиши</label>
    </div>
    {#if !shut.keys}
    {#each st.suggestKeys.filter(([k]) => !(k in fr.overrides)) as [k, v, why] (k)}
      <div class="line sug">
        <span class="key">{keyButton(v, o.names)}</span>
        <div><b>{keyAction(k, o.names)} — назначить новичку?</b><small>{why}</small><small class="id">{k.replace(/^key_/, '')}</small></div>
        <button class="btn sm" onclick={() => (fr.overrides[k] = v)}>Назначить {keyButton(v, o.names)}</button>
      </div>
    {/each}
    {#if st.authorKeys.length === 0}
      <p class="pad small muted">В твоей игре пока нет файла настроек — запусти сборку один раз.</p>
    {:else}
      <div class="pad find row">
        <input class="input" type="search" placeholder="Найти клавишу: прыжок, квесты, F5…" bind:value={keyQuery} oninput={() => (showKeys = 12)} />
        <label class="row small nowrap"><input type="checkbox" bind:checked={onlyChanged} /> Только изменённые</label>
      </div>
      {#if !keyQuery.trim() && onlyChanged && changed.size === 0}
        <p class="pad small muted">Ты не менял клавиши — у игроков будут стандартные.</p>
      {/if}
      {#each keyRows.slice(0, showKeys) as [k, v] (k)}
        <div class="line">
          <span class="key">{keyButton(v, o.names)}</span>
          <div>
            <b>{keyAction(k, o.names)}</b>
            <small>{keyGroup(k, o.names, o.keyMods)}{#if conflictKeys.has(v)} · на этой клавише ещё одно действие — игроки запутаются{/if}</small>
            <small class="id">{k.replace(/^key_/, '')}</small>
          </div>
          {#if conflictKeys.has(v)}<span class="tag warn">конфликт</span>{:else if k in fr.overrides}<span class="tag ok">уйдёт в выпуск: {keyButton(fr.overrides[k], o.names)}</span>{:else if changed.has(k)}<span class="tag">{fr.authorKeys ? 'уйдёт в выпуск' : 'только у тебя'}</span>{:else}<span class="small muted">как обычно</span>{/if}
        </div>
      {:else}
        {#if keyQuery.trim()}<p class="pad small muted">Ничего не нашлось.</p>{/if}
      {/each}
      {#if keyRows.length > showKeys}<button class="btn sm ghost more" onclick={() => (showKeys += 30)}>Показать ещё {Math.min(30, keyRows.length - showKeys)}</button>{/if}
    {/if}
    {/if}
  </section>

  <section class="card">
    <div class="hd">
      <button class="tgl" aria-expanded={!shut.menu} onclick={() => fold('menu')}>
        <Icon name={shut.menu ? 'down' : 'up'} size={16} /><h4>Меню игры</h4><span class="sum">{menuSum}</span>
      </button>
      <span class="grow"></span>{#if st.menuMod}<span class="tag ok">{st.menuMod} есть</span>{:else}<span class="tag warn">FancyMenu нет</span>{/if}
    </div>
    {#if !shut.menu}
    <div class="line">
      <span class="ico" class:ok={st.panoramaFaces === 6}><Icon name="image" size={14} /></span>
      <div><b>Панорама</b><small>6 картинок PNG — стороны куба вокруг игрока, по кнопке на сторону. Выбрано: {st.panoramaFaces} из 6</small></div>
      <label class="row small"><input type="checkbox" bind:checked={fr.menu.panorama} /> В выпуск</label>
    </div>
    {#if fr.menu.panorama}
      <div class="faces pad">
        {#each FACES as face, i (i)}
          <label class="btn sm ghost" title="Сторона {i} — {face.toLowerCase()}">{face}<input type="file" accept="image/png" hidden onchange={(e) => pickMenu(`panorama_${i}` as MenuKind, (e.currentTarget as HTMLInputElement).files?.[0])} /></label>
        {/each}
      </div>
    {/if}
    <div class="line">
      <span class="ico" class:ok={st.music}><Icon name="music" size={14} /></span>
      <div><b>Музыка меню</b><small>{st.music ? 'Файл выбран' : 'Файл .ogg (Ogg Vorbis) — вместо музыки главного меню'}</small></div>
      <div class="row">
        <label class="btn sm ghost">Файл<input type="file" accept=".ogg,audio/ogg" hidden onchange={(e) => pickMenu('music', (e.currentTarget as HTMLInputElement).files?.[0])} /></label>
        <label class="row small"><input type="checkbox" bind:checked={fr.menu.music} /> В выпуск</label>
      </div>
    </div>
    <div class="line">
      <span class="ico" class:ok={st.logo}><Icon name="texture" size={14} /></span>
      <div><b>Логотип</b><small>PNG шире, чем выше, от 64 до 4096 точек, до 4 МБ — вместо надписи Minecraft. Раскладка картинки разная в разных версиях игры — проверь в пробном запуске</small></div>
      <div class="row">
        {#if st.logo}<button class="btn sm ghost" aria-label="Убрать логотип" onclick={() => clearMenu('logo')}><Icon name="x" size={14} /></button>{/if}
        <label class="btn sm ghost">Файл<input type="file" accept="image/png" hidden onchange={(e) => pickMenu('logo', (e.currentTarget as HTMLInputElement).files?.[0])} /></label>
        <label class="row small"><input type="checkbox" bind:checked={fr.menu.logo} /> В выпуск</label>
      </div>
    </div>
    <div class="line">
      <span class="ico" class:ok={st.icon}><Icon name="image" size={14} /></span>
      <div><b>Иконка сборки</b><small>Квадратный PNG от 64 до 1024 точек, до 1 МБ. Ляжет рядом с архивом выпуска и станет значком ресурспака меню</small></div>
      <div class="row">
        {#if st.icon}<button class="btn sm ghost" aria-label="Убрать иконку" onclick={() => clearMenu('icon')}><Icon name="x" size={14} /></button>{/if}
        <label class="btn sm ghost">{st.icon ? 'Заменить' : 'Файл'}<input type="file" accept="image/png" hidden onchange={(e) => pickMenu('icon', (e.currentTarget as HTMLInputElement).files?.[0])} /></label>
      </div>
    </div>
    <p class="pad small muted">Панорама, музыка и логотип работают без модов — ресурспаком, который включится у игрока сам. {st.menuMod ? `Кнопки и картинку на фоне настраивай в ${st.menuMod} прямо в игре — его настройки уйдут в выпуск вместе с config/.` : 'Кнопки меню, картинка вместо панорамы и видео — только с модом FancyMenu.'}</p>
    {/if}
  </section>

  <section class="card">
    <div class="hd">
      <button class="tgl" aria-expanded={!shut.srv} onclick={() => fold('srv')}>
        <Icon name={shut.srv ? 'down' : 'up'} size={16} /><h4>Серверы</h4><span class="sum">{srvSum ? `в списке ${srvSum}` : 'список пуст'}</span>
      </button>
      <span class="grow"></span><button class="btn sm ghost" onclick={() => { shut.srv = false; fr.servers.push({ name: '', address: '' }); }}><Icon name="plus" size={14} />Сервер</button>
    </div>
    {#if !shut.srv && fr.servers.length === 0}<p class="pad small muted">Список «Сетевая игра» у новичка будет пустым.</p>{/if}
    {#if !shut.srv}
    {#each fr.servers as s, i (i)}
      <div class="srv pad">
        <input class="input" placeholder="Название" bind:value={s.name} maxlength="64" />
        <input class="input" class:bad={s.address.trim() && !validAddress(s.address)} placeholder="адрес, например hub.playvorda.ru" bind:value={s.address} maxlength="255" />
        <button class="btn sm ghost" aria-label="Убрать" onclick={() => fr.servers.splice(i, 1)}><Icon name="x" size={14} /></button>
      </div>
    {/each}
    {/if}
  </section>

  <section class="card">
    <div class="hd">
      <button class="tgl" aria-expanded={!shut.book} onclick={() => fold('book')}>
        <Icon name={shut.book ? 'down' : 'up'} size={16} /><h4>Стартовая книга</h4><span class="sum">{bookSum ? `страниц ${bookSum}` : 'не выдаётся'}</span>
      </button>
      <span class="grow"></span>{#if st.kubejs}<span class="tag ok">KubeJS есть</span>{:else}<span class="tag warn">нужен KubeJS</span>{/if}
    </div>
    {#if !shut.book}
    <div class="pad stack">
      <p class="small muted">Книга появится у игрока в руках при первом входе в любой мир. Выдаёт её скрипт KubeJS{st.kubejs ? '' : ' — поставь мод KubeJS, иначе книги не будет'}.</p>
      <div class="srv2">
        <input class="input" placeholder="Название книги" value={fr.book?.title ?? ''} oninput={(e) => { ensureBook(); fr.book!.title = (e.currentTarget as HTMLInputElement).value; }} maxlength="32" />
        <input class="input" placeholder="Автор" value={fr.book?.author ?? ''} oninput={(e) => { ensureBook(); fr.book!.author = (e.currentTarget as HTMLInputElement).value; }} maxlength="32" />
      </div>
      <textarea class="input" placeholder={'Текст первой страницы\n---\nВторая страница'} bind:value={bookText}></textarea>
      <p class="small muted">Страницы разделяй строкой из трёх дефисов: ---</p>
      <div class="row">
        <span class="ico" class:ok={st.bookIcon}><Icon name="quest" size={14} /></span>
        <span class="small grow">{st.bookIcon ? 'Своя иконка книги выбрана — у игрока книга будет с ней' : 'Иконка книги — обычная. Своя: квадратный PNG 16, 32, 64 или 128 точек, до 256 КБ'}</span>
        {#if st.bookIcon}<button class="btn sm ghost" aria-label="Убрать иконку книги" onclick={() => clearMenu('book_icon')}><Icon name="x" size={14} /></button>{/if}
        <label class="btn sm ghost">{st.bookIcon ? 'Заменить' : 'Иконка'}<input type="file" accept="image/png" hidden onchange={(e) => pickMenu('book_icon', (e.currentTarget as HTMLInputElement).files?.[0])} /></label>
      </div>
    </div>
    {/if}
  </section>

  {#if st.notes.length}
    <div class="notes small muted">{#each st.notes as n (n)}<p><Icon name="info" size={13} /> {n}</p>{/each}</div>
  {/if}
  {#if err}<p class="err">{err}</p>{/if}
  <div class="row">
    <button class="btn primary" disabled={saving} onclick={save}>{saving ? 'Сохраняю…' : 'Сохранить'}</button>
    {#if st.ships.length}<span class="small muted">Сейчас в выпуск уходят: {st.ships.map(shipTitle).join(', ')}</span>{/if}
  </div>
  {/if}
</div>

<style>
  .view {
    justify-self: start;
  }
  .faces {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-left: 50px;
  }
  .srv {
    display: grid;
    grid-template-columns: 1fr 1.4fr auto;
    gap: 8px;
    padding-top: 0;
    padding-bottom: 8px;
  }
  .srv2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .find {
    padding-bottom: 6px;
  }
  .find .input {
    flex: 1;
    min-width: 0;
  }
  .hint {
    padding-top: 0;
    padding-bottom: 4px;
  }
  .nowrap {
    white-space: nowrap;
  }
  .opt {
    cursor: pointer;
  }
  .sug {
    background: var(--fill);
  }
  /* значение настройки бывает длинным (список ресурспаков) — переносится, а не раздвигает строку */
  .val {
    font-variant-numeric: tabular-nums;
    max-width: 240px;
    text-align: right;
    overflow-wrap: anywhere;
  }
  small.id {
    overflow-wrap: anywhere;
    color: var(--ink-4);
    font-family: var(--f-mono);
    font-size: 11px;
  }
  .more {
    margin: 4px 12px 10px;
  }
  /* узкая Студия: название и адрес сервера — друг под другом, книга — тоже */
  @container pub (max-width: 640px) {
    .srv {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .srv > :nth-child(2) {
      grid-column: 1;
    }
    .srv2 {
      grid-template-columns: minmax(0, 1fr);
    }
    .faces {
      padding-left: 16px;
    }
  }
  .notes p {
    display: flex;
    gap: 6px;
    align-items: baseline;
    margin: 0 0 4px;
  }
</style>
