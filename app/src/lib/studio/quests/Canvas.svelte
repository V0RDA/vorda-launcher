<!-- Холст главы: квесты на координатах FTB (клетка = 1), связи стрелками. Перетаскивание — двигать (шаг 0,5; с Alt —
     без шага), Shift + протяжка от квеста к квесту — связь, колесо — зум, протяжка по пустому — сдвиг, двойной щелчок —
     новый квест. Миникарта внизу справа. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { bounds, ns, questName } from './logic';
  import { questIcon, type Reg } from './registry';
  import type { Chapter, Quest } from './types';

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
  let lastChapter = '';

  const u = $derived(CELL * zoom);
  const byId = $derived(new Map(chapter.quests.map((q) => [q.id, q])));
  const sx = (x: number) => panX + x * u;
  const sy = (y: number) => panY + y * u;
  const shapeOf = (q: Quest) => q.shape || chapter.defaultShape || defaultShape || 'circle';
  const rad = (q: Quest) => (u * 0.84 * (q.size || 1)) / 2;

  const edges = $derived.by(() => {
    const out: { key: string; x1: number; y1: number; x2: number; y2: number; hot: boolean; dashed: boolean }[] = [];
    for (const q of chapter.quests) {
      if (q.hideLines) continue;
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

  export function focus(id: string): void {
    const q = byId.get(id);
    if (!q) return;
    panX = w / 2 - q.x * u;
    panY = h / 2 - q.y * u;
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

  function bgDown(e: PointerEvent) {
    if (e.button !== 0 && e.button !== 1) return;
    onselect(null);
    const [x, y] = local(e);
    pan = { sx: x, sy: y, px: panX, py: panY };
    el.setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    const [x, y] = local(e);
    if (drag) {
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
    if (readOnly) return;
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
  style="background-size:{28 * zoom}px {28 * zoom}px;background-position:{panX}px {panY}px"
>
  <svg class="edges" width={w} height={h}>
    <defs>
      <marker id="qa" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,1 L9,5 L0,9 z" fill="rgba(255,255,255,.4)" /></marker>
      <marker id="qh" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,1 L9,5 L0,9 z" fill="#ffc44d" /></marker>
    </defs>
    {#each edges as e (e.key)}
      <line x1={e.x1} y1={e.y1} x2={e.x2} y2={e.y2} class:hot={e.hot} stroke-dasharray={e.dashed ? '5 5' : undefined} marker-end="url(#{e.hot ? 'qh' : 'qa'})" />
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
    <div
      class="q"
      class:sel={q.id === selected}
      class:target={link?.over === q.id}
      style="left:{sx(q.x)}px;top:{sy(q.y)}px"
      role="button"
      tabindex="-1"
      onpointerdown={(e) => nodeDown(e, q)}
      ondblclick={(e) => e.stopPropagation()}
      title={name}
    >
      <div class="sh {shapeOf(q)}" style="width:{size}px;height:{size}px">
        <ItemIcon {slug} id={icon} size={Math.max(12, Math.round(size * 0.56))} missing={!!icon && !icon.startsWith('vorda_studio:') && !!namespaces && !namespaces.has(ns(icon))} fallback="quest" />
      </div>
      {#if mark}<span class="badge {mark}">!</span>{/if}
      {#if outside(q)}<span class="ext" title="Зависит от квестов из других глав: {outside(q)}">↪{outside(q)}</span>{/if}
      {#if u > 26}<span class="t" class:opt={q.optional} style="width:{Math.max(64, u * 2.2)}px;font-size:{u < 44 ? 10.5 : 11.5}px">{name}</span>{/if}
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
  <div class="hint">{readOnly ? 'Только просмотр' : 'Перетаскивай квесты · Shift — связь · колесо — зум · двойной щелчок — новый квест'}</div>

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
</div>

<style>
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
