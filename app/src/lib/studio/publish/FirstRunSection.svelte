<script lang="ts">
  // «Первое впечатление»: настройки и клавиши для новичка, меню, серверы, стартовая книга. Всё уходит только в выпуск —
  // игра автора не меняется. Вкладка «Глазами игрока» (PlayerView) — как это увидит новичок.
  import { untrack } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api, fileBase64 } from './api';
  import PlayerView from './PlayerView.svelte';
  import type { FirstRun, MenuKind, Overview } from './types';
  import { PRESETS, actionLabel, changedKeys, keyLabel, pagesFromText, pagesToText, shipTitle, validAddress } from './logic';

  let { slug, o, onchange }: { slug: string; o: Overview; onchange: () => void } = $props();

  const clone = (x: FirstRun): FirstRun => JSON.parse(JSON.stringify(x));
  // Поля формы — снимок на момент открытия раздела
  let fr = $state<FirstRun>(untrack(() => clone(o.state.firstRun)));
  let bookText = $state(untrack(() => pagesToText(o.state.firstRun.book?.pages ?? [])));
  let saving = $state(false);
  let err = $state('');
  let view = $state<'setup' | 'player'>('setup');

  const st = $derived(o.firstRun);
  const keys = $derived(changedKeys(st.authorKeys));
  const conflictKeys = $derived(new Set(st.keyConflicts.map(([k]) => k)));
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
      <h4>Клавиши</h4><span class="grow"></span>
      <label class="row small"><input type="checkbox" bind:checked={fr.authorKeys} /> Взять мои клавиши</label>
    </div>
    {#if keys.length === 0}
      <p class="pad small muted">Ты не менял клавиши — у игроков будут стандартные.</p>
    {:else}
      {#each keys.slice(0, 12) as [k, v] (k)}
        <div class="line">
          <span class="key">{keyLabel(v)}</span>
          <div><b>{actionLabel(k)}</b>{#if conflictKeys.has(v)}<small>На этой клавише ещё одно действие — игроки запутаются</small>{/if}</div>
          {#if conflictKeys.has(v)}<span class="tag warn">конфликт</span>{:else}<span class="tag">{fr.authorKeys ? 'уйдёт в выпуск' : 'только у тебя'}</span>{/if}
        </div>
      {/each}
      {#if keys.length > 12}<p class="pad small muted">и ещё {keys.length - 12}</p>{/if}
    {/if}
  </section>

  <section class="card">
    <div class="hd"><h4>Меню игры</h4><span class="grow"></span>{#if st.menuMod}<span class="tag ok">{st.menuMod} есть</span>{:else}<span class="tag warn">FancyMenu нет</span>{/if}</div>
    <div class="line">
      <span class="ico" class:ok={st.panoramaFaces === 6}><Icon name="image" size={14} /></span>
      <div><b>Панорама</b><small>6 картинок — стороны куба (0 — вперёд, 1 — вправо, 2 — назад, 3 — влево, 4 — вверх, 5 — вниз). Выбрано: {st.panoramaFaces} из 6</small></div>
      <label class="row small"><input type="checkbox" bind:checked={fr.menu.panorama} /> В выпуск</label>
    </div>
    {#if fr.menu.panorama}
      <div class="faces pad">
        {#each [0, 1, 2, 3, 4, 5] as i (i)}
          <label class="btn sm ghost">{i}<input type="file" accept="image/png" hidden onchange={(e) => pickMenu(`panorama_${i}` as MenuKind, (e.currentTarget as HTMLInputElement).files?.[0])} /></label>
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
      <div><b>Логотип</b><small>PNG вместо надписи Minecraft. Раскладка картинки разная в разных версиях игры — проверь в пробном запуске</small></div>
      <div class="row">
        <label class="btn sm ghost">Файл<input type="file" accept="image/png" hidden onchange={(e) => pickMenu('logo', (e.currentTarget as HTMLInputElement).files?.[0])} /></label>
        <label class="row small"><input type="checkbox" bind:checked={fr.menu.logo} /> В выпуск</label>
      </div>
    </div>
    <p class="pad small muted">Панорама, музыка и логотип работают без модов — ресурспаком, который включится у игрока сам. {st.menuMod ? `Кнопки и картинку на фоне настраивай в ${st.menuMod} прямо в игре — его настройки уйдут в выпуск вместе с config/.` : 'Кнопки меню, картинка вместо панорамы и видео — только с модом FancyMenu.'}</p>
  </section>

  <section class="card">
    <div class="hd"><h4>Серверы</h4><span class="grow"></span><button class="btn sm ghost" onclick={() => fr.servers.push({ name: '', address: '' })}><Icon name="plus" size={14} />Сервер</button></div>
    {#if fr.servers.length === 0}<p class="pad small muted">Список «Сетевая игра» у новичка будет пустым.</p>{/if}
    {#each fr.servers as s, i (i)}
      <div class="srv pad">
        <input class="input" placeholder="Название" bind:value={s.name} maxlength="64" />
        <input class="input" class:bad={s.address.trim() && !validAddress(s.address)} placeholder="адрес, например hub.playvorda.ru" bind:value={s.address} maxlength="255" />
        <button class="btn sm ghost" aria-label="Убрать" onclick={() => fr.servers.splice(i, 1)}><Icon name="x" size={14} /></button>
      </div>
    {/each}
  </section>

  <section class="card">
    <div class="hd"><h4>Стартовая книга</h4><span class="grow"></span>{#if st.kubejs}<span class="tag ok">KubeJS есть</span>{:else}<span class="tag warn">нужен KubeJS</span>{/if}</div>
    <div class="pad stack">
      <p class="small muted">Книга появится у игрока в руках при первом входе в любой мир. Выдаёт её скрипт KubeJS{st.kubejs ? '' : ' — поставь мод KubeJS, иначе книги не будет'}.</p>
      <div class="srv2">
        <input class="input" placeholder="Название книги" value={fr.book?.title ?? ''} oninput={(e) => { ensureBook(); fr.book!.title = (e.currentTarget as HTMLInputElement).value; }} maxlength="32" />
        <input class="input" placeholder="Автор" value={fr.book?.author ?? ''} oninput={(e) => { ensureBook(); fr.book!.author = (e.currentTarget as HTMLInputElement).value; }} maxlength="32" />
      </div>
      <textarea class="input" placeholder={'Текст первой страницы\n---\nВторая страница'} bind:value={bookText}></textarea>
      <p class="small muted">Страницы разделяй строкой из трёх дефисов: ---</p>
    </div>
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
  .notes p {
    display: flex;
    gap: 6px;
    align-items: baseline;
    margin: 0 0 4px;
  }
</style>
