<script lang="ts">
  // «Глазами игрока» (вариант C концепта, вкладка внутри «Первого впечатления»): главное меню, настройки, серверы
  // и книга — как их получит новый игрок. Настройки — из сохранённого options.txt выпуска (ядро собирает его так же,
  // как для архива); серверы, книга и переключатели меню — из формы, сразу.
  import { onMount } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { api } from './api';
  import type { FirstRun, FirstRunPreview, Overview } from './types';
  import { pagesFromText } from './logic';
  import { optionsSummary } from './names';

  let { slug, o, fr, bookText, loader }: { slug: string; o: Overview; fr: FirstRun; bookText: string; loader: string } = $props();

  let p = $state<FirstRunPreview | null>(null);
  let err = $state('');
  let page = $state(0);

  onMount(async () => {
    try {
      p = await api.firstRunPreview(slug);
    } catch (e) {
      err = (e as Error).message;
    }
  });

  const ring = $derived(fr.menu.panorama && p ? p.menu.panorama.filter((x): x is string => !!x) : []);
  const logo = $derived(fr.menu.logo && p ? p.menu.logo : null);
  const music = $derived(fr.menu.music && o.firstRun.music);
  const rows = $derived(p ? optionsSummary(p.optionsTxt, o.names) : []);
  const bookIcon = $derived(p?.menu.bookIcon ?? null);
  const packIcon = $derived(p?.menu.icon ?? null);
  const pages = $derived(pagesFromText(bookText));
  const presetUnsaved = $derived(fr.preset !== o.state.firstRun.preset || fr.authorKeys !== o.state.firstRun.authorKeys);
  const servers = $derived(fr.servers.filter((s) => s.address.trim()));
  const modsButton = $derived(/forge|neoforge/i.test(loader));
  const bookOn = $derived(pages.length > 0 && o.firstRun.kubejs);

  $effect(() => {
    if (page >= pages.length) page = Math.max(0, pages.length - 1);
  });
</script>

<div class="pv stack">
    <div class="title" class:std={ring.length === 0}>
      {#if ring.length}
        <!-- Кольцо панорамы 0→1→2→3 и снова 0: игрок видит медленный поворот, как в игре -->
        <div class="ring" style="--n:{ring.length}">
          {#each [...ring, ring[0]] as src, i (i)}<img {src} alt="" draggable="false" />{/each}
        </div>
      {/if}
      <div class="veil"></div>
      <div class="mc">
        {#if logo}<img class="logo-img" src={logo} alt="Логотип сборки" />{:else}<div class="logo">MINECRAFT</div>{/if}
        <div class="btns">
          <span class="mb">Одиночная игра</span>
          <span class="mb">Сетевая игра</span>
          {#if modsButton}<span class="mb">Моды</span>{/if}
          <div class="pair"><span class="mb">Настройки…</span><span class="mb">Выйти</span></div>
        </div>
      </div>
      <span class="ver">Minecraft {o.minecraft}{o.state.versionDraft || o.lastRelease ? ` · ${o.state.name} ${o.state.versionDraft || o.lastRelease?.version}` : ''}</span>
      <span class="chips">
        {#if ring.length === 0}<span class="tag">{fr.menu.panorama ? `панорама: выбрано ${o.firstRun.panoramaFaces} из 6 — пока стандартная` : 'стандартная панорама'}</span>{/if}
        <span class="tag" class:gold={music}><Icon name="music" size={12} />{music ? 'своя музыка меню' : 'музыка Minecraft'}</span>
        {#if packIcon}<span class="tag gold"><img class="pi" src={packIcon} alt="" />иконка сборки</span>{/if}
      </span>
    </div>

    <p class="small muted">Панорама, логотип и музыка — ресурспаком сборки, он включится у игрока сам, модов не нужно. {o.firstRun.menuMod ? `Кнопки и картинку на фоне настраивай в ${o.firstRun.menuMod} — уходят в выпуск с config/.` : 'Свои кнопки, картинка вместо панорамы и видео — только с модом FancyMenu, в сборке его нет.'}</p>

  <div class="cols">
    <section class="card">
      <div class="hd"><h4>Настройки новичка</h4></div>
      {#if err}
        <p class="pad err">{err}</p>
      {:else if !p}
        <p class="pad small muted">Собираю options.txt…</p>
      {:else}
        <dl class="kv small pad">
          {#each rows as [k, v] (k)}<dt>{k}</dt><dd>{v}</dd>{/each}
        </dl>
        {#if presetUnsaved}<p class="pad small muted"><Icon name="info" size={13} /> Пресет и клавиши показаны по сохранённому — нажми «Сохранить», чтобы увидеть новые.</p>{/if}
      {/if}
    </section>

    <section class="card">
      <div class="hd"><h4>Сетевая игра</h4><span class="grow"></span><span class="tag">{servers.length}</span></div>
      {#if servers.length === 0}
        <p class="pad small muted">Список пуст — игрок добавит сервер сам.</p>
      {:else}
        {#each servers as s, i (i)}
          <div class="line"><span class="ico"><Icon name="globe" size={13} /></span><div><b>{s.name || 'Сервер Minecraft'}</b><small class="mono">{s.address}</small></div><span></span></div>
        {/each}
      {/if}
    </section>

    <section class="card">
      <div class="hd">{#if bookIcon}<img class="bi" src={bookIcon} alt="Иконка книги" />{/if}<h4>Книга в руках</h4><span class="grow"></span>{#if !o.firstRun.kubejs}<span class="tag warn">нужен KubeJS</span>{/if}</div>
      {#if pages.length === 0}
        <p class="pad small muted">Книги нет — игрок появится с пустыми руками.</p>
      {:else}
        <div class="pad">
          <div class="book" class:off={!bookOn}>
            {#if page === 0}<span class="bt">{fr.book?.title || 'Без названия'}</span><span class="ba">{fr.book?.author ? `автор: ${fr.book.author}` : ''}</span>{/if}
            <p>{pages[page]}</p>
            <span class="pn">Стр. {page + 1} из {pages.length}</span>
          </div>
          {#if pages.length > 1}
            <div class="row turn">
              <button class="btn sm ghost" disabled={page === 0} aria-label="Предыдущая страница" onclick={() => page--}><Icon name="back" size={14} /></button>
              <button class="btn sm ghost" disabled={page >= pages.length - 1} aria-label="Следующая страница" onclick={() => page++}><Icon name="next" size={14} /></button>
            </div>
          {/if}
          {#if !bookOn}<p class="small muted">Без KubeJS книга не выдаётся — игрок её не увидит.</p>{/if}
        </div>
      {/if}
    </section>
  </div>
</div>

<style>
  .pi {
    width: 12px;
    height: 12px;
    border-radius: 2px;
  }
  .bi {
    width: 20px;
    height: 20px;
    image-rendering: pixelated;
    margin-right: 6px;
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 12px;
    align-items: start;
  }
  .title {
    position: relative;
    aspect-ratio: 16 / 9;
    border-radius: 14px;
    overflow: hidden;
    background: #0d1117;
    box-shadow: inset 0 0 0 1px var(--line);
    isolation: isolate;
    container-type: inline-size;
  }
  .title.std {
    /* Стандартная панорама — своей картинки нет, показываем нейтральное небо, а не выдуманный мир */
    background: linear-gradient(180deg, #5d7fae 0%, #93b3d6 46%, #4b5a46 47%, #2c3427 100%);
  }
  .ring {
    position: absolute;
    inset: 0 auto 0 0;
    height: 100%;
    display: flex;
    animation: turn calc(var(--n) * 22s) linear infinite;
  }
  .ring img {
    height: 100%;
    aspect-ratio: 1;
    object-fit: cover;
    filter: blur(1.5px) saturate(1.05);
    user-select: none;
  }
  @keyframes turn {
    to {
      transform: translateX(calc(-100% * var(--n) / (var(--n) + 1)));
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ring {
      animation: none;
    }
  }
  .veil {
    position: absolute;
    inset: 0;
    background: radial-gradient(ellipse at 50% 45%, transparent 40%, rgba(0, 0, 0, 0.45));
  }
  .mc {
    position: absolute;
    inset: 0;
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 6cqw;
    padding-bottom: 3cqw;
  }
  .logo {
    font: 900 8cqw / 1 var(--f-display, system-ui);
    letter-spacing: 0.04em;
    color: #c9c9c9;
    text-shadow:
      0 0.5cqw 0 #555,
      0 1cqw 0 #2a2a2a,
      0 1.6cqw 3cqw rgba(0, 0, 0, 0.5);
  }
  .logo-img {
    max-width: 62%;
    max-height: 26%;
    object-fit: contain;
    image-rendering: pixelated;
    filter: drop-shadow(0 6px 12px rgba(0, 0, 0, 0.5));
  }
  .btns {
    display: grid;
    gap: 1cqw;
    width: 46cqw;
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1cqw;
  }
  .mb {
    display: block;
    text-align: center;
    padding: 1.1cqw 0;
    font-size: max(9px, 2.1cqw);
    line-height: 1.2;
    color: #e8e8e8;
    background: linear-gradient(180deg, #8a8a8a, #6c6c6c);
    border: max(1px, 0.3cqw) solid #1e1e1e;
    box-shadow:
      inset 0 2px 0 rgba(255, 255, 255, 0.28),
      inset 0 -2px 0 rgba(0, 0, 0, 0.3);
    text-shadow: 1px 1px 0 #3a3a3a;
  }
  .ver {
    position: absolute;
    left: 10px;
    bottom: 8px;
    font-size: 11px;
    color: #fff;
    text-shadow: 1px 1px 0 #000;
    /* подпись версии и метки внизу кадра делят ширину пополам — на узком кадре не наезжают друг на друга */
    max-width: calc(50% - 16px);
    overflow-wrap: anywhere;
  }
  .chips {
    position: absolute;
    right: 10px;
    bottom: 8px;
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    justify-content: flex-end;
    max-width: calc(50% - 16px);
  }
  .chips .tag {
    backdrop-filter: blur(6px);
    background: rgba(10, 12, 16, 0.55);
  }
  .book {
    position: relative;
    display: grid;
    gap: 6px;
    min-height: 150px;
    padding: 14px 16px 26px;
    border-radius: 6px;
    background: linear-gradient(180deg, #efe3c4, #e2d2ab);
    color: #2b2216;
    box-shadow:
      inset 0 0 0 1px rgba(80, 60, 30, 0.35),
      0 6px 16px rgba(0, 0, 0, 0.3);
  }
  .book.off {
    opacity: 0.55;
  }
  .book p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .bt {
    font-weight: 800;
    font-size: 13px;
    text-align: center;
  }
  .ba {
    font-size: 11px;
    text-align: center;
    color: #6b5a3c;
  }
  .pn {
    position: absolute;
    right: 12px;
    bottom: 7px;
    font-size: 10.5px;
    color: #6b5a3c;
  }
  .turn {
    justify-content: center;
    margin-top: 8px;
  }
  .mono {
    font-family: var(--f-mono, ui-monospace, monospace);
    overflow-wrap: anywhere;
  }
</style>
