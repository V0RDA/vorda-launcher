<!-- Предпросмотр «Как в игре»: книга глазами игрока FTB Quests 2001 (1.20.1) — шрифт, рамки, формы, фон и значки из
     самой сборки (game/load.ts), отрисовка по исходнику мода (game/screen.ts). Живой: любая правка книги или темы сразу
     перерисовывает кадр. Наведение — подсказки как в игре, щелчок по квесту — окно квеста, полоска слева — список глав,
     протяжка — сдвиг, колесо — зум. Масштаб интерфейса 2/3/4 и размер окна игры — на выбор. -->
<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { parseTheme } from './game/ftb';
  import { McFont } from './game/font';
  import { parseLine } from './text';
  import { GameStore } from './game/load';
  import { Frame } from './game/raster';
  import { type Assets, type Hit, type View, drawTooltip, render, wanted } from './game/screen';
  import type { Book, ModInfo } from './types';

  let {
    slug,
    book,
    chIndex,
    theme = {},
    names,
    known,
    namespaces,
    mods,
    minecraft,
    lang = 'ru_ru',
    selected,
    onselect,
    onchapter,
  }: {
    slug: string;
    book: Book;
    chIndex: number;
    /** правки темы из Студии (ключ → значение) поверх темы сборки */
    theme?: Record<string, string>;
    names: Record<string, string>;
    /** id всех предметов сборки (null — список ещё не собран) */
    known: Set<string> | null;
    namespaces: Set<string> | null;
    mods: ModInfo[];
    minecraft: string;
    lang?: string;
    selected: string | null;
    onselect: (id: string | null) => void;
    onchapter: (i: number) => void;
  } = $props();

  const WINDOWS = [
    [1920, 1080],
    [1600, 900],
    [1366, 768],
    [1280, 720],
  ] as const;
  const saved = (k: string, d: number) => Number(localStorage.getItem(`studio.quests.game.${k}`) ?? d) || d;
  let scale = $state(saved('scale', 3));
  let win = $state(Math.min(saved('win', 0), WINDOWS.length - 1));
  /** 1:1 — пиксель окна игры = пиксель экрана: книга того же размера, что в игре (иначе окно 1920 вписано в панель и всё мельче) */
  let real = $state(localStorage.getItem('studio.quests.game.real') === '1');
  let dpr = $state(window.devicePixelRatio || 1);
  let stage = $state<HTMLDivElement | null>(null);
  let done = $state(false);
  let quest = $state<string | null>(null);
  let chapters = $state(false);
  let zoom = $state(16);
  let pan = $state<[number, number]>([0, 0]);
  let mouse = $state<[number, number] | null>(null);
  let notes = $state<string[]>([]);
  let loading = $state(true);
  let failed = $state('');

  const store = untrack(() => new GameStore(slug));
  let canvas = $state<HTMLCanvasElement | null>(null);
  let frame: Frame | null = null;
  let base: Uint8ClampedArray | null = null;
  let hits: Hit[] = [];
  let tip: ReturnType<typeof render>['tooltip'] = null;
  let hoverKey = '';
  let tick = $state(0);

  $effect(() => {
    localStorage.setItem('studio.quests.game.scale', String(scale));
    localStorage.setItem('studio.quests.game.win', String(win));
    localStorage.setItem('studio.quests.game.real', real ? '1' : '0');
  });

  // в 1:1 окно больше панели — показываем середину, где FTB открывает книгу и квест
  $effect(() => {
    void [real, win, dpr];
    const el = stage;
    if (!el || !real) return;
    requestAnimationFrame(() => {
      el.scrollLeft = (el.scrollWidth - el.clientWidth) / 2;
      el.scrollTop = (el.scrollHeight - el.clientHeight) / 2;
    });
  });

  untrack(() => store.base(lang))
    .catch((e) => (failed = String(e)))
    .finally(() => ((loading = false), tick++));

  // сменили главу или выбрали квест в Студии — как в игре: окно этого квеста
  $effect(() => {
    void chIndex;
    pan = [0, 0];
    chapters = false;
  });
  $effect(() => {
    const id = selected;
    untrack(() => {
      if (id && book.chapters[chIndex]?.quests.some((q) => q.id === id)) quest = id;
    });
  });

  const isKnown = (id: string): boolean | null => {
    const n = id.split(':')[0];
    if (namespaces && !namespaces.has(n)) return false;
    return known ? known.has(id) : null;
  };
  const modLine = $derived(mods.some((m) => /^(emi|jei|roughlyenoughitems|modnametooltip)$/.test(m.id)));
  const modNames = $derived(new Map([['minecraft', 'Minecraft'], ...mods.map((m) => [m.id, m.name] as [string, string])]));

  /** Тема: слои сборки без файла Студии + текущие правки поверх */
  function themeOf(values: Record<string, string>) {
    const layers = store.themeLayers.filter((l) => !l.trimStart().startsWith('// VORDA Студия: оформление'));
    const own = Object.entries(values).filter(([, v]) => v.trim());
    return parseTheme(own.length ? [...layers, `[*]\n${own.map(([k, v]) => `${k}: ${v}`).join('\n')}`] : layers);
  }

  let font: McFont | null = null;
  function assets(values: Record<string, string>): Assets {
    font ??= new McFont(store.providers, store.texOf);
    return {
      font,
      theme: themeOf(values),
      tex: store.texOf,
      item: store.itemOf,
      known: isKnown,
      lang: (k, fb) => store.lang[k] ?? fb,
      itemName: (id) => names[id] ?? id,
      modName: (n) => (modLine ? (modNames.get(n) ?? n) : null),
    };
  }

  /** id шрифтов в тексте главы (названия, подзаголовки, описания) и названиях глав */
  function fontsIn(b: Book, ch: Book['chapters'][number] | undefined): string[] {
    const out = new Set<string>();
    const scan = (s: string) => {
      if (!s.includes('"font"')) return;
      for (const sp of parseLine(s)) if (sp.font) out.add(sp.font);
    };
    for (const c of b.chapters) scan(c.title);
    if (ch) {
      ch.subtitle.forEach(scan);
      for (const q of ch.quests) {
        scan(q.title);
        scan(q.subtitle);
        q.description.forEach(scan);
      }
    }
    return [...out];
  }

  // полный кадр: книга, тема, масштаб, окно, состояние игрока, наведение (без подсказки)
  function draw() {
    if (!canvas || loading) return;
    const [W, H] = WINDOWS[win];
    if (!frame || frame.w !== W || frame.h !== H || frame.scale !== scale) {
      frame = new Frame(W, H, scale);
      canvas.width = W;
      canvas.height = H;
    }
    const snap = $state.snapshot(book) as Book;
    const a = assets($state.snapshot(theme) as Record<string, string>);
    const ch = snap.chapters[chIndex];
    const want = wanted(snap, ch, a.theme, isKnown);
    // шрифты из текста (JSON-строки с font): что уже есть — подключить, остальное догрузить
    const fids = fontsIn(snap, ch);
    for (const id of fids) {
      const fo = store.fontOf(id);
      if (fo) a.font.fonts.set(id, fo);
    }
    const noFont = fids.filter((id) => store.fontOf(id) === null).map((id) => `шрифт ${id}`);
    void store.fonts(fids).then((got) => got && tick++);
    const v: View = { chapter: chIndex, quest, mouse, chapters, done, zoom, pan, deferTooltip: true };
    frame.clear(0xff15171c); // мир за книгой не рисуем
    const d = render(frame, snap, v, a);
    hits = d.hits;
    tip = d.tooltip;
    base = frame.px.slice();
    hoverKey = keyAt(mouse);
    paint();
    // чего не хватило — догрузить и перерисовать; заметки — только про то, чего точно нет
    store.need(want.tex, want.items).then((got) => {
      if (got) tick++;
      else if (!store.busy) notes = [...d.notes, ...noFont];
    });
  }

  // подсказка поверх готового кадра: мышь двигается — кадр не пересчитываем
  function paint() {
    if (!canvas || !frame || !base) return;
    frame.px.set(base);
    if (tip && mouse && font) {
      frame.z = 950;
      drawTooltip(frame, font, tip, mouse[0], mouse[1]);
      frame.z = 0;
    }
    canvas.getContext('2d')!.putImageData(new ImageData(frame.px, frame.w, frame.h), 0, 0);
  }

  let raf = 0;
  $effect(() => {
    // всё, от чего зависит кадр (снимок книги и темы читает их целиком)
    void [tick, scale, win, done, quest, chapters, zoom, pan, canvas, chIndex];
    void JSON.stringify(book);
    void JSON.stringify(theme);
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(draw);
  });
  onDestroy(() => cancelAnimationFrame(raf));

  function topHit(m: [number, number] | null): Hit | null {
    if (!m) return null;
    for (let i = hits.length - 1; i >= 0; i--) {
      const h = hits[i];
      if (m[0] >= h.x && m[1] >= h.y && m[0] < h.x + h.w && m[1] < h.y + h.h) return h;
    }
    return null;
  }
  function keyAt(m: [number, number] | null) {
    const h = topHit(m);
    // в списке глав подсвечивается и шапка «Модпак»
    return h ? `${h.kind}:${h.id}:${h.kind === 'chapters' && m ? Math.floor(m[1] / 18) : ''}` : '';
  }

  function gui(e: PointerEvent | WheelEvent): [number, number] {
    const r = canvas!.getBoundingClientRect();
    const [W, H] = WINDOWS[win];
    // canvas вписан с сохранением пропорций (object-fit: contain); в 1:1 он ровно W×H пикселей и ox = oy = 0
    const k = Math.min(r.width / W, r.height / H);
    const ox = (r.width - W * k) / 2, oy = (r.height - H * k) / 2;
    return [Math.floor((e.clientX - r.left - ox) / k / scale), Math.floor((e.clientY - r.top - oy) / k / scale)];
  }

  let drag: { x: number; y: number; pan: [number, number]; moved: boolean } | null = null;
  function move(e: PointerEvent) {
    const m = gui(e);
    if (drag) {
      const dx = m[0] - drag.x, dy = m[1] - drag.y;
      if (Math.abs(dx) + Math.abs(dy) > 2) drag.moved = true;
      if (drag.moved) pan = [drag.pan[0] + dx, drag.pan[1] + dy];
      return;
    }
    mouse = m;
    const h = topHit(m);
    // ExpandChaptersButton: список выезжает при наведении на полоску и прячется, когда мышь ушла
    if (!quest && h?.kind === 'strip' && !chapters) chapters = true;
    else if (chapters && !(h && (h.kind === 'chapters' || h.kind === 'chapter'))) chapters = false;
    const k = keyAt(m);
    if (k !== hoverKey) {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(draw);
    } else paint();
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    const m = gui(e);
    const h = topHit(m);
    if (!quest && (!h || h.kind === 'image')) {
      drag = { x: m[0], y: m[1], pan: [...pan], moved: false };
      canvas!.setPointerCapture(e.pointerId);
    }
  }
  function up(e: PointerEvent) {
    if (e.button !== 0) return;
    const wasDrag = drag?.moved;
    drag = null;
    if (wasDrag) return;
    const h = topHit(gui(e));
    if (quest) {
      // ViewQuestPanel: щелчок мимо окна или по крестику закрывает его
      if (!h || h.kind === 'close' || (h.kind !== 'view' && h.kind !== 'task' && h.kind !== 'reward')) quest = null;
      return;
    }
    if (h?.kind === 'quest') {
      quest = h.id;
      onselect(h.id);
    } else if (h?.kind === 'chapter') {
      chapters = false;
      onchapter(Number(h.id));
    }
  }
  function wheel(e: WheelEvent) {
    if (quest) return;
    e.preventDefault();
    zoom = Math.max(4, Math.min(28, zoom + (e.deltaY < 0 ? 4 : -4)));
  }
  function leave() {
    if (drag) return;
    mouse = null;
    chapters = false;
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(draw);
  }

  const other = $derived(!/^1\.20(\.1)?$/.test(minecraft));
</script>

<svelte:window onresize={() => (dpr = window.devicePixelRatio || 1)} />

<div class="gp">
  <div class="bar">
    <span class="lbl">Интерфейс</span>
    <div class="seg">
      {#each [2, 3, 4] as s (s)}<button class:on={scale === s} onclick={() => (scale = s)} title="Масштаб интерфейса в настройках игры">{s}</button>{/each}
    </div>
    <select class="input sm" bind:value={win} title="Размер окна игры">
      {#each WINDOWS as [w, h], i (i)}<option value={i}>{w}×{h}</option>{/each}
    </select>
    <button class="btn sm ghost" class:on={real} onclick={() => (real = !real)} title={real ? 'Вписать окно игры в панель целиком' : 'Пиксель в пиксель: книга того же размера, что в игре на таком мониторе. Окно сдвигается полосами прокрутки'}>{real ? 'Окно целиком' : '1:1 как в игре'}</button>
    <div class="seg">
      <button class:on={!done} onclick={() => (done = false)}>Новый игрок</button>
      <button class:on={done} onclick={() => (done = true)}>Всё пройдено</button>
    </div>
    <span class="grow"></span>
    {#if zoom !== 16 || pan[0] || pan[1]}<button class="btn sm ghost fx" onclick={() => ((zoom = 16), (pan = [0, 0]))}>К центру</button>{/if}
  </div>
  <div class="stage" class:real bind:this={stage}>
    <canvas
      bind:this={canvas}
      style:width={real ? `${WINDOWS[win][0] / dpr}px` : null}
      style:height={real ? `${WINDOWS[win][1] / dpr}px` : null}
      class:busy={loading}
      onpointermove={move}
      onpointerdown={down}
      onpointerup={up}
      onpointerleave={leave}
      onwheel={wheel}
      oncontextmenu={(e) => e.preventDefault()}
    ></canvas>
    {#if loading}<div class="wait"><span class="spin"></span>Беру шрифт, тему и значки из сборки…</div>{/if}
    {#if failed}<div class="wait">Не прочитал ресурсы сборки: {failed}</div>{/if}
  </div>
  <div class="foot">
    <span>Рисует FTB Quests 2001 (Minecraft 1.20.1) по файлам сборки{other ? `; в ${minecraft} может отличаться` : ''}. Мир за книгой и анимация линий не показываются.</span>
    {#if notes.length}
      <span class="warn" title={notes.join('\n')}>Нет в сборке, нарисовано нейтрально — в игре может отличаться: {notes.slice(0, 3).join(', ')}{notes.length > 3 ? ` и ещё ${notes.length - 3}` : ''}</span>
    {/if}
  </div>
</div>

<style>
  .gp {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: #07080c;
  }
  .bar {
    /* глобальный .bar (design/base.css) — полоска прогресса: серый фон, height 4px, overflow hidden — сбрасываем */
    height: auto;
    overflow: visible;
    background: none;
    border-radius: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
  }
  .lbl {
    font-size: 12px;
    color: var(--ink-3);
  }
  .grow {
    flex: 1;
  }
  .seg {
    display: flex;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: var(--fill-2);
  }
  .seg button {
    height: 26px;
    min-width: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-3);
    font-weight: 650;
    font-size: 12px;
    cursor: pointer;
  }
  .seg button.on {
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
  }
  select.input.sm {
    width: auto;
    height: 30px;
    font-size: 12px;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    image-rendering: pixelated;
    cursor: default;
    touch-action: none;
  }
  .stage.real {
    overflow: auto;
    display: grid;
    place-items: safe center;
  }
  .stage.real canvas {
    position: static;
    object-fit: fill;
  }
  canvas.busy {
    opacity: 0.35;
  }
  .wait {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--ink-3);
    font-size: 13px;
  }
  .foot {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px 10px 8px;
    border-top: 1px solid var(--line);
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .warn {
    color: var(--warn);
  }
</style>
