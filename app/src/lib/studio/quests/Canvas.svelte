<!-- Холст главы: квесты на координатах FTB (клетка = 1), связи стрелками. Перетаскивание — двигать (шаг 0,5; с Alt —
     без шага), Shift + протяжка от квеста к квесту — связь, колесо — зум, протяжка по пустому — сдвиг, двойной щелчок —
     новый квест. Миникарта внизу справа.
     Как в игре: фон и цвета темы FTB, фигуры квестов текстурами FTB из сборки, картинки главы (ChapterImage) под квестами.
     Режим «Оформление» (decor): картинки двигаются, тянутся за угол и крутятся, подписи квестов скрыты — вид как в книге. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import DuoCursors from '$lib/studio/duo/DuoCursors.svelte';
  import DuoMarks from '$lib/studio/duo/DuoMarks.svelte';
  import { duoHere } from '$lib/studio/duo/hook';
  import { perf } from '$lib/state/perf.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { bounds, ns, questName } from './logic';
  import { questIcon, type Reg } from './registry';
  import { iconOf, texId, wantIcons } from './api';
  import { argb, cssColor, imageBox, imagesOf, parseBg, themeValue } from './decor';
  import type { Chapter, ChapterImage, Quest } from './types';

  let {
    slug,
    chapter,
    selected,
    marks,
    names,
    reg = null,
    namespaces,
    defaultShape,
    readOnly = false,
    theme = {},
    decor = false,
    imageSel = null,
    onimagesel = () => {},
    onimage = () => {},
    onselect,
    onlink,
    onadd,
    onlayout,
    onmove,
    onmoved,
  }: {
    slug: string;
    chapter: Chapter;
    selected: string | null;
    marks: Map<string, 'error' | 'warn'>;
    names: Record<string, string>;
    reg?: Reg | null;
    namespaces: Set<string> | null;
    defaultShape: string;
    readOnly?: boolean;
    /** своя тема книги (ключ → значение), пусто — тема мода */
    theme?: Record<string, string>;
    /** режим «Оформление»: правятся картинки главы */
    decor?: boolean;
    imageSel?: number | null;
    onimagesel?: (i: number | null) => void;
    onimage?: (i: number, patch: Partial<ChapterImage>) => void;
    onselect: (id: string | null) => void;
    onlink: (from: string, to: string) => void;
    onadd: (x: number, y: number) => void;
    onlayout: () => void;
    onmove: (id: string, x: number, y: number) => void;
    onmoved: () => void;
  } = $props();

  const CELL = 46;
  let w = $state(800);
  let h = $state(600);
  let zoom = $state(1);
  let panX = $state(120);
  let panY = $state(300);
  let el: HTMLDivElement;
  let drag: { id: string; sx: number; sy: number; qx: number; qy: number; moved: boolean } | null = null;
  let pan: { sx: number; sy: number; px: number; py: number } | null = null;
  let link = $state<{ from: string; x: number; y: number; over: string | null } | null>(null);
  let imgDrag: { i: number; mode: 'move' | 'size' | 'turn'; sx: number; sy: number; im: ChapterImage } | null = null;
  let lastChapter = '';

  const u = $derived(CELL * zoom);

  // ---- как в игре: текстуры сборки (фигуры FTB, фон темы, картинки главы)
  let texTick = $state(0);
  const tex = (path: string) => {
    void texTick;
    return path ? iconOf(texId(path)) : null;
  };
  const images = $derived(imagesOf(chapter).map((im, i) => ({ im, i })).sort((a, b) => a.im.order - b.im.order || a.i - b.i));
  const bg = $derived(parseBg(themeValue(theme, 'background')));
  const lineColor = $derived(cssColor(themeValue(theme, 'dependency_line_uncompleted_color')));
  const lineWidth = $derived(Math.max(1.5, Math.min(14, (parseFloat(themeValue(theme, 'dependency_line_thickness')) || 0.17) * u * 0.6)));
  const outlineColor = $derived(cssColor(themeValue(theme, 'quest_not_started_color')));
  const shapes = $derived([...new Set(chapter.quests.map((q) => shapeOf(q)))]);
  const shapeTex = (s: string, part: 'background' | 'outline') => (s === 'none' ? null : tex(`ftbquests:textures/shapes/${s}/${part}.png`));
  $effect(() => {
    const want = [bg.texture, ...images.map((x) => x.im.image), ...shapes.filter((s) => s !== 'none').flatMap((s) => ['background', 'outline', 'shape'].map((p) => `ftbquests:textures/shapes/${s}/${p}.png`))].filter(Boolean);
    wantIcons(slug, want.map(texId), () => texTick++);
  });
  // размеры картинок: анимированная полоса (высота кратна ширине) — показываем первый кадр, как игра
  let natural = $state<Record<string, [number, number]>>({});
  $effect(() => {
    for (const { im } of images) {
      const src = tex(im.image);
      if (!src || natural[src]) continue;
      const img = new Image();
      img.onload = () => (natural = { ...natural, [src]: [img.naturalWidth, img.naturalHeight] });
      img.src = src;
    }
  });
  const isStrip = (src: string) => {
    const n = natural[src];
    return !!n && n[1] > n[0] && n[1] % n[0] === 0;
  };
  const argbA = (c: string) => argb(c)?.a ?? 255;
  const hexColor = (c: number) => `#${(c & 0xffffff).toString(16).padStart(6, '0')}`;
  const byId = $derived(new Map(chapter.quests.map((q) => [q.id, q])));
  const sx = (x: number) => panX + x * u;
  const sy = (y: number) => panY + y * u;
  const shapeOf = (q: Quest) => q.shape || chapter.defaultShape || defaultShape || 'circle';
  const rad = (q: Quest) => (u * 0.84 * (q.size || 1)) / 2;

  const edges = $derived.by(() => {
    const out: { key: string; x1: number; y1: number; x2: number; y2: number; hot: boolean; dashed: boolean }[] = [];
    for (const q of chapter.quests) {
      if (q.hideLines || chapter.hideLines) continue;
      for (const d of q.deps) {
        const a = byId.get(d);
        if (!a) continue;
        const ax = sx(a.x);
        const ay = sy(a.y);
        const bx = sx(q.x);
        const by = sy(q.y);
        const len = Math.hypot(bx - ax, by - ay) || 1;
        const ra = rad(a) + 3;
        const rb = rad(q) + 6;
        if (len < ra + rb) continue;
        out.push({
          key: `${d}>${q.id}`,
          x1: ax + ((bx - ax) / len) * ra,
          y1: ay + ((by - ay) / len) * ra,
          x2: bx - ((bx - ax) / len) * rb,
          y2: by - ((by - ay) / len) * rb,
          hot: q.id === selected || d === selected,
          dashed: q.optional,
        });
      }
    }
    return out;
  });
  const outside = (q: Quest) => q.deps.filter((d) => !byId.has(d)).length;

  export function fit(): void {
    const b = bounds(chapter.quests);
    const bw = Math.max(b.x1 - b.x0, 4);
    const bh = Math.max(b.y1 - b.y0, 4);
    zoom = Math.max(0.3, Math.min(2.2, Math.min((w - 120) / (bw * CELL), (h - 140) / (bh * CELL))));
    const uu = CELL * zoom;
    panX = w / 2 - ((b.x0 + b.x1) / 2) * uu;
    panY = h / 2 - ((b.y0 + b.y1) / 2) * uu;
  }

  /** квест, к которому перешли из проверки: мигает рамкой (без мигания — при уменьшенной анимации) */
  let flash = $state<string | null>(null);
  let flashT: ReturnType<typeof setTimeout> | undefined;
  /** Квест в центр. После смены главы холст мог ещё не получить новую главу или размер — дождёмся пары кадров;
   *  и fit() новой главы не должен увести вид обратно. */
  export function focus(id: string, blink = false, tries = 12): void {
    const q = byId.get(id);
    if (!q || w <= 0) {
      if (tries > 0) requestAnimationFrame(() => focus(id, blink, tries - 1));
      return;
    }
    lastChapter = chapter.id;
    panX = w / 2 - q.x * u;
    panY = h / 2 - q.y * u;
    if (blink) {
      flash = id;
      clearTimeout(flashT);
      flashT = setTimeout(() => (flash = null), 2200);
    }
  }

  $effect(() => {
    if (chapter.id !== lastChapter && w > 0) {
      lastChapter = chapter.id;
      queueMicrotask(fit);
    }
  });

  function local(e: PointerEvent | WheelEvent | MouseEvent): [number, number] {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  function nodeDown(e: PointerEvent, q: Quest) {
    if (e.button !== 0) return;
    e.stopPropagation();
    onselect(q.id);
    if (readOnly) return;
    const [x, y] = local(e);
    if (e.shiftKey) {
      link = { from: q.id, x, y, over: null };
    } else {
      drag = { id: q.id, sx: x, sy: y, qx: q.x, qy: q.y, moved: false };
    }
    el.setPointerCapture(e.pointerId);
  }

  function imageDown(e: PointerEvent, i: number, mode: 'move' | 'size' | 'turn') {
    if (e.button !== 0 || !decor) return;
    e.stopPropagation();
    onimagesel(i);
    if (readOnly) return;
    const im = imagesOf(chapter)[i];
    const [x, y] = local(e);
    imgDrag = { i, mode, sx: x, sy: y, im: { ...im } };
    el.setPointerCapture(e.pointerId);
  }

  function imageMove(e: PointerEvent, x: number, y: number) {
    if (!imgDrag) return;
    const { im, i } = imgDrag;
    const b = imageBox(im);
    const snap = (v: number, step: number) => (e.altKey ? Math.round(v * 100) / 100 : Math.round(v / step) * step);
    if (imgDrag.mode === 'move') {
      onimage(i, { x: snap(im.x + (x - imgDrag.sx) / u, 0.125), y: snap(im.y + (y - imgDrag.sy) / u, 0.125) });
    } else if (imgDrag.mode === 'size') {
      // тянем за угол: от центра, с сохранением пропорций (Alt — свободно)
      const cx = sx(b.cx);
      const cy = sy(b.cy);
      const a = (-im.rotation * Math.PI) / 180;
      const dx = x - cx;
      const dy = y - cy;
      const lx = Math.abs(dx * Math.cos(a) - dy * Math.sin(a)) / u;
      const ly = Math.abs(dx * Math.sin(a) + dy * Math.cos(a)) / u;
      let w = Math.max(0.1, lx * 2);
      let h = Math.max(0.1, ly * 2);
      if (!e.altKey) {
        const k = Math.max(w / im.width, h / im.height);
        w = im.width * k;
        h = im.height * k;
      }
      const patch: Partial<ChapterImage> = { width: snap(w, 0.05), height: snap(h, 0.05) };
      if (im.corner) {
        patch.x = b.cx - (patch.width ?? w) / 2;
        patch.y = b.cy - (patch.height ?? h) / 2;
      }
      onimage(i, patch);
    } else {
      const ang = (Math.atan2(y - sy(b.cy), x - sx(b.cx)) * 180) / Math.PI + 90;
      let r = e.altKey ? Math.round(ang) : Math.round(ang / 15) * 15;
      if (r > 180) r -= 360;
      onimage(i, { rotation: r });
    }
  }

  function bgDown(e: PointerEvent) {
    if (e.button !== 0 && e.button !== 1) return;
    onselect(null);
    if (decor) onimagesel(null);
    const [x, y] = local(e);
    pan = { sx: x, sy: y, px: panX, py: panY };
    el.setPointerCapture(e.pointerId);
  }

  let hereAt = 0;
  function move(e: PointerEvent) {
    const [x, y] = local(e);
    // Студия вдвоём: где я на холсте (клетки FTB), не чаще 20 раз в секунду
    const now = performance.now();
    if (now - hereAt > 50) {
      hereAt = now;
      const sq = selected ? byId.get(selected) : undefined;
      duoHere(slug, { m: 'quests', scope: 'chapter:' + chapter.id, sel: selected ?? undefined, cur: [(x - panX) / u, (y - panY) / u], doing: sq ? `правит квест «${questName(sq, names)}»` : undefined });
    }
    if (imgDrag) {
      imageMove(e, x, y);
    } else if (drag) {
      const q = byId.get(drag.id);
      if (!q) return;
      const dx = (x - drag.sx) / u;
      const dy = (y - drag.sy) / u;
      if (!drag.moved && Math.hypot(x - drag.sx, y - drag.sy) < 3) return;
      drag.moved = true;
      const step = e.altKey ? 0.05 : 0.5;
      onmove(q.id, Math.round((drag.qx + dx) / step) * step, Math.round((drag.qy + dy) / step) * step);
    } else if (pan) {
      panX = pan.px + x - pan.sx;
      panY = pan.py + y - pan.sy;
    } else if (link) {
      const over = chapter.quests.find((q) => Math.hypot(sx(q.x) - x, sy(q.y) - y) <= rad(q) + 4);
      link = { ...link, x, y, over: over && over.id !== link.from ? over.id : null };
    }
  }

  function up() {
    if (drag?.moved) onmoved();
    if (link?.over) onlink(link.from, link.over);
    drag = null;
    pan = null;
    link = null;
    imgDrag = null;
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    const [x, y] = local(e);
    const k = Math.exp(-e.deltaY * 0.0015);
    const nz = Math.max(0.25, Math.min(3, zoom * k));
    const f = nz / zoom;
    panX = x - (x - panX) * f;
    panY = y - (y - panY) * f;
    zoom = nz;
  }

  function dbl(e: MouseEvent) {
    if (readOnly || decor) return;
    const [x, y] = local(e);
    onadd((x - panX) / u, (y - panY) / u);
  }

  function zoomBy(k: number) {
    const nz = Math.max(0.25, Math.min(3, zoom * k));
    const f = nz / zoom;
    panX = w / 2 - (w / 2 - panX) * f;
    panY = h / 2 - (h / 2 - panY) * f;
    zoom = nz;
  }

  // миникарта
  const MW = 170;
  const MH = 104;
  const mini = $derived.by(() => {
    const b = bounds(chapter.quests);
    const pad = 1.5;
    const bw = b.x1 - b.x0 + pad * 2;
    const bh = b.y1 - b.y0 + pad * 2;
    const s = Math.min(MW / bw, MH / bh);
    const ox = (MW - bw * s) / 2 - (b.x0 - pad) * s;
    const oy = (MH - bh * s) / 2 - (b.y0 - pad) * s;
    return { s, ox, oy };
  });
  function miniClick(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const gx = (e.clientX - r.left - mini.ox) / mini.s;
    const gy = (e.clientY - r.top - mini.oy) / mini.s;
    panX = w / 2 - gx * u;
    panY = h / 2 - gy * u;
  }
</script>

<div
  class="cv"
  bind:this={el}
  bind:clientWidth={w}
  bind:clientHeight={h}
  role="application"
  aria-label="Холст главы"
  onpointerdown={bgDown}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onwheel={wheel}
  ondblclick={dbl}
  class:decor
  style="background-size:{28 * zoom}px {28 * zoom}px;background-position:{panX}px {panY}px"
>
  {#if tex(bg.texture)}
    <!-- фон книги: плитка темы FTB, стоит на месте, как в игре (tile_size — в пикселях интерфейса, ×2) -->
    <div class="tb" style="background-image:url({tex(bg.texture)});background-size:{bg.tile * 2}px;opacity:{(argbA(bg.color) / 255).toFixed(3)};background-color:{cssColor(bg.color.replace(/^#../, '#FF'), '#fff')}"></div>
  {/if}
  <div class="imgs">
    {#each images as { im, i } (i)}
      {@const b = imageBox(im)}
      {@const src = tex(im.image)}
      <div
        class="im"
        class:sel={decor && imageSel === i}
        class:dev={im.dev}
        style="left:{sx(b.cx)}px;top:{sy(b.cy)}px;width:{im.width * u}px;height:{im.height * u}px;transform:translate(-50%,-50%) rotate({im.rotation}deg);opacity:{im.alpha / 255}"
        title={im.hover.filter(Boolean).join('\n') || undefined}
        role="presentation"
        onpointerdown={(e) => imageDown(e, i, 'move')}
      >
        {#if src}
          <div class="px" style="background-image:url({src});background-size:{isStrip(src) ? '100% auto' : '100% 100%'}"></div>
          {#if (im.color & 0xffffff) !== 0xffffff}<div class="tint" style="background:{hexColor(im.color)};-webkit-mask-image:url({src});mask-image:url({src});mask-size:{isStrip(src) ? '100% auto' : '100% 100%'}"></div>{/if}
        {:else}
          <div class="nopx" title="Нет текстуры {im.image}">?</div>
        {/if}
        {#if decor && imageSel === i && !readOnly}
          <span class="hd sz" role="presentation" onpointerdown={(e) => imageDown(e, i, 'size')} title="Размер (Alt — без пропорций)"></span>
          <span class="hd rt" role="presentation" onpointerdown={(e) => imageDown(e, i, 'turn')} title="Поворот (шаг 15°, Alt — свободно)"></span>
        {/if}
      </div>
    {/each}
  </div>
  <svg class="edges" width={w} height={h}>
    <defs>
      <marker id="qa" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="4" markerHeight="4" orient="auto"><path d="M0,1 L9,5 L0,9 z" fill={lineColor} /></marker>
      <marker id="qh" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,1 L9,5 L0,9 z" fill="#ffc44d" /></marker>
    </defs>
    {#each edges as e (e.key)}
      <line x1={e.x1} y1={e.y1} x2={e.x2} y2={e.y2} class:hot={e.hot} style={e.hot ? undefined : `stroke:${lineColor};stroke-width:${lineWidth}px`} stroke-dasharray={e.dashed ? '5 5' : undefined} marker-end="url(#{e.hot ? 'qh' : 'qa'})" />
    {/each}
    {#if link}
      {@const a = byId.get(link.from)}
      {#if a}<line class="hot" x1={sx(a.x)} y1={sy(a.y)} x2={link.x} y2={link.y} stroke-dasharray="4 4" />{/if}
    {/if}
  </svg>

  {#each chapter.quests as q (q.id)}
    {@const size = u * 0.84 * (q.size || 1)}
    {@const mark = marks.get(q.id)}
    {@const icon = questIcon(q, reg)}
    {@const name = questName(q, names)}
    {@const sb = shapeTex(shapeOf(q), 'background')}
    {@const so = shapeTex(shapeOf(q), 'outline')}
    {@const sm = shapeOf(q) === 'none' ? null : tex(`ftbquests:textures/shapes/${shapeOf(q)}/shape.png`)}
    <div
      class="q"
      class:sel={q.id === selected}
      class:flash={q.id === flash}
      class:still={!perf.motion}
      class:target={link?.over === q.id}
      style="left:{sx(q.x)}px;top:{sy(q.y)}px"
      role="button"
      tabindex="-1"
      onpointerdown={(e) => nodeDown(e, q)}
      ondblclick={(e) => e.stopPropagation()}
      title={name}
    >
      <div class="sh {shapeOf(q)}" class:ftb={!!sb && !!so} style="width:{size}px;height:{size}px">
        {#if sb && so}
          <!-- как рисует FTB: фигура тёмно-серая, внутри белый градиент, контур — цветом темы -->
          <i class="mk base" style="-webkit-mask-image:url({sm ?? sb});mask-image:url({sm ?? sb})"></i>
          <i class="mk glow" style="-webkit-mask-image:url({sb});mask-image:url({sb})"></i>
          <i class="mk line" style="-webkit-mask-image:url({so});mask-image:url({so});background:{q.id === selected ? '#ffc44d' : outlineColor}"></i>
        {/if}
        <ItemIcon {slug} id={icon} size={Math.max(12, Math.round(size * 0.56))} missing={!!icon && !icon.startsWith('vorda_studio:') && !!namespaces && !namespaces.has(ns(icon))} fallback="quest" />
      </div>
      {#if mark}<span class="badge {mark}">!</span>{/if}
      <span class="duo"><DuoMarks {slug} m="quests" scope={'chapter:' + chapter.id} id={q.id} size={18} /></span>
      {#if outside(q)}<span class="ext" title="Зависит от квестов из других глав: {outside(q)}">↪{outside(q)}</span>{/if}
      {#if u > 26 && !decor}<span class="t" class:opt={q.optional} style="width:{Math.max(64, u * 2.2)}px;font-size:{u < 44 ? 10.5 : 11.5}px">{name}</span>{/if}
    </div>
  {/each}

  {#if !chapter.quests.length}
    <div class="empty"><b>Глава пустая</b><span>Двойной щелчок — новый квест. Или «Черновик главы по моду» слева.</span></div>
  {/if}

  <div class="tools" onpointerdown={(e) => e.stopPropagation()} ondblclick={(e) => e.stopPropagation()} role="toolbar" tabindex="-1">
    <button class="btn sm ghost fx" onclick={() => zoomBy(1 / 1.25)} aria-label="Отдалить"><Icon name="minus" size={14} /></button>
    <span class="mono z">{Math.round(zoom * 100)}%</span>
    <button class="btn sm ghost fx" onclick={() => zoomBy(1.25)} aria-label="Приблизить"><Icon name="plus" size={14} /></button>
    <button class="btn sm ghost fx" onclick={fit}><Icon name="fullscreen" size={14} />Вписать</button>
    {#if !readOnly}
      <button class="btn sm ghost fx" onclick={onlayout} title="Разложить по зависимостям: колонка — шаг"><Icon name="grid" size={14} />Разложить</button>
      <button class="btn sm ghost fx" onclick={() => onadd((w / 2 - panX) / u, (h / 2 - panY) / u)}><Icon name="plus" size={14} />Квест</button>
    {/if}
  </div>
  <div class="hint">{readOnly ? 'Только просмотр' : decor ? 'Оформление: как в игре · картинку — тащи, за угол — размер, за кружок — поворот · Delete — убрать' : 'Перетаскивай квесты · Shift — связь · колесо — зум · двойной щелчок — новый квест'}</div>

  {#if chapter.quests.length > 1}
    <div class="mini" onpointerdown={(e) => e.stopPropagation()} onclick={miniClick} role="presentation" style="width:{MW}px;height:{MH}px">
      {#each chapter.quests as q (q.id)}
        <i class:s={q.id === selected} style="left:{mini.ox + q.x * mini.s}px;top:{mini.oy + q.y * mini.s}px"></i>
      {/each}
      <b
        style="left:{mini.ox + (-panX / u) * mini.s}px;top:{mini.oy + (-panY / u) * mini.s}px;width:{(w / u) * mini.s}px;height:{(h / u) * mini.s}px"
      ></b>
    </div>
  {/if}
  <DuoCursors {slug} m="quests" scope={'chapter:' + chapter.id} place={(c) => (sx(c[0]) >= 0 && sx(c[0]) <= w && sy(c[1]) >= 0 && sy(c[1]) <= h ? { x: sx(c[0]), y: sy(c[1]) } : null)} />
</div>

<style>
  .duo {
    position: absolute;
    left: 50%;
    top: -6px;
    transform: translate(-50%, -100%);
    pointer-events: none;
    z-index: 3;
  }
  .duo:empty {
    display: none;
  }
  .cv {
    position: relative;
    overflow: hidden;
    background-color: #07080c;
    background-image: radial-gradient(rgba(255, 255, 255, 0.07) 1px, transparent 1.4px);
    touch-action: none;
    user-select: none;
    cursor: grab;
    min-height: 0;
  }
  .edges {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  /* фон темы FTB: плитка × цвет (умножение), прозрачность — из цвета */
  .tb {
    position: absolute;
    inset: 0;
    background-repeat: repeat;
    background-blend-mode: multiply;
    image-rendering: pixelated;
    pointer-events: none;
  }
  .imgs {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .im {
    position: absolute;
    pointer-events: none;
  }
  .cv.decor .im {
    pointer-events: auto;
    cursor: move;
  }
  .cv.decor .im:hover {
    outline: 1px dashed rgba(255, 196, 77, 0.55);
  }
  .im.sel {
    outline: 1.5px solid #ffc44d;
    outline-offset: 1px;
  }
  .im.dev {
    filter: saturate(0.4);
  }
  .im .px,
  .im .tint {
    position: absolute;
    inset: 0;
    background-repeat: no-repeat;
    background-position: top center;
    image-rendering: pixelated;
  }
  .im .tint {
    mix-blend-mode: multiply;
    mask-repeat: no-repeat;
    -webkit-mask-repeat: no-repeat;
    mask-position: top center;
  }
  .nopx {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: #ff9b9b;
    font: 700 12px var(--f-mono);
    box-shadow: inset 0 0 0 1px rgba(255, 120, 120, 0.5);
  }
  .hd {
    position: absolute;
    width: 11px;
    height: 11px;
    background: #ffc44d;
    box-shadow: 0 0 0 2px #07080c;
  }
  .hd.sz {
    right: -6px;
    bottom: -6px;
    cursor: nwse-resize;
  }
  .hd.rt {
    left: calc(50% - 6px);
    top: -22px;
    border-radius: 50%;
    cursor: grab;
  }
  .cv.decor .q {
    pointer-events: none;
  }
  line {
    stroke: rgba(255, 255, 255, 0.24);
    stroke-width: 2;
  }
  line.hot {
    stroke: #ffc44d;
    stroke-width: 2.4;
  }
  .q {
    position: absolute;
    transform: translate(-50%, -50%);
    display: grid;
    justify-items: center;
    cursor: pointer;
  }
  .sh {
    display: grid;
    place-items: center;
    background: #1b1e27;
    box-shadow: inset 0 0 0 2px rgba(255, 255, 255, 0.16);
    border-radius: 50%;
    transition: box-shadow 0.12s;
  }
  .sh.square {
    border-radius: 4px;
  }
  .sh.rsquare,
  .sh.heart {
    border-radius: 28%;
  }
  .sh.hexagon {
    border-radius: 0;
    clip-path: polygon(25% 4%, 75% 4%, 100% 50%, 75% 96%, 25% 96%, 0 50%);
    background: #262316;
  }
  .sh.diamond {
    border-radius: 0;
    clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%);
  }
  .sh.pentagon {
    border-radius: 0;
    clip-path: polygon(50% 0, 100% 38%, 82% 100%, 18% 100%, 0 38%);
  }
  .sh.octagon {
    border-radius: 0;
    clip-path: polygon(30% 0, 70% 0, 100% 30%, 100% 70%, 70% 100%, 30% 100%, 0 70%, 0 30%);
  }
  .sh.gear {
    box-shadow:
      inset 0 0 0 2px rgba(255, 255, 255, 0.16),
      0 0 0 3px #07080c,
      0 0 0 5px rgba(255, 255, 255, 0.14);
  }
  .q:hover .sh {
    box-shadow: inset 0 0 0 2px rgba(255, 255, 255, 0.4);
  }
  /* фигура текстурами FTB: без своих рамок и обрезки */
  .sh.ftb,
  .q:hover .sh.ftb,
  .q.sel .sh.ftb,
  .q.target .sh.ftb {
    position: relative;
    background: none;
    box-shadow: none;
    clip-path: none;
    border-radius: 0;
  }
  .sh.ftb > :global(*) {
    position: relative;
  }
  .mk {
    position: absolute !important;
    inset: 0;
    -webkit-mask-size: 100% 100%;
    mask-size: 100% 100%;
    -webkit-mask-repeat: no-repeat;
    mask-repeat: no-repeat;
  }
  .mk.base {
    background: #212121;
  }
  .mk.glow {
    background: rgba(255, 255, 255, 0.59);
  }
  .q.sel .sh.ftb {
    filter: drop-shadow(0 0 8px rgba(255, 196, 77, 0.55));
  }
  /* переход из проверки: рамка вокруг квеста; мигает трижды, при уменьшенной анимации — просто горит */
  .q.flash::after {
    content: '';
    position: absolute;
    inset: -8px;
    border: 2px solid var(--warn);
    border-radius: 12px;
    pointer-events: none;
    animation: qflash 0.7s ease-in-out 3;
  }
  .q.flash.still::after {
    animation: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .q.flash::after {
      animation: none;
    }
  }
  @keyframes qflash {
    50% {
      opacity: 0.15;
    }
  }
  .q.target .mk.line {
    background: var(--ok) !important;
  }
  .q.sel .sh {
    box-shadow:
      inset 0 0 0 2px #ffc44d,
      0 0 22px rgba(255, 196, 77, 0.45);
  }
  .q.sel .sh.hexagon,
  .q.sel .sh.diamond,
  .q.sel .sh.pentagon,
  .q.sel .sh.octagon {
    background: #4a3a14;
  }
  .q.target .sh {
    box-shadow: inset 0 0 0 2px var(--ok);
  }
  .t {
    position: absolute;
    top: calc(100% + 4px);
    left: 50%;
    transform: translateX(-50%);
    text-align: center;
    line-height: 1.2;
    /* длинное название — в две строки, целиком — в подсказке при наведении */
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
    font-size: 11.5px;
    font-weight: 650;
    color: var(--ink-2);
    text-shadow: 0 1px 3px #000;
    pointer-events: none;
  }
  .q.sel .t {
    color: var(--ink);
  }
  .t.opt {
    font-style: italic;
    color: var(--ink-3);
  }
  .badge {
    position: absolute;
    top: -4px;
    right: -6px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font: 800 10px var(--f-mono);
    color: #111;
  }
  .badge.error {
    background: var(--bad);
  }
  .badge.warn {
    background: var(--warn);
  }
  .ext {
    position: absolute;
    left: -10px;
    top: -6px;
    font: 700 10px var(--f-mono);
    color: var(--ink-3);
    background: #12141b;
    border-radius: 6px;
    padding: 0 4px;
  }
  .tools {
    position: absolute;
    left: 12px;
    bottom: 12px;
    display: flex;
    gap: 4px;
    align-items: center;
    padding: 5px;
    border-radius: 12px;
    background: rgba(12, 13, 18, 0.9);
    box-shadow: 0 0 0 1px var(--line-2);
    cursor: default;
  }
  .z {
    font-size: 12px;
    min-width: 42px;
    text-align: center;
    color: var(--ink-3);
  }
  .hint {
    position: absolute;
    left: 12px;
    top: 10px;
    font-size: 11.5px;
    color: var(--ink-4);
    pointer-events: none;
  }
  .empty {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    gap: 6px;
    text-align: center;
    color: var(--ink-3);
    pointer-events: none;
  }
  .mini {
    position: absolute;
    right: 12px;
    top: 12px;
    border-radius: 10px;
    background: rgba(12, 13, 18, 0.9);
    box-shadow: 0 0 0 1px var(--line-2);
    overflow: hidden;
    cursor: pointer;
  }
  .mini i {
    position: absolute;
    width: 5px;
    height: 5px;
    margin: -2.5px 0 0 -2.5px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.4);
  }
  .mini i.s {
    background: #ffc44d;
  }
  .mini b {
    position: absolute;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1.5px rgba(255, 196, 77, 0.8);
    pointer-events: none;
  }
</style>
