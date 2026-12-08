<!-- Студия: world — правка постройки в 3D. Поставить, убрать, заменить блок; линия и заливка; сундуки и печи с
     содержимым. Правки — отдельный слой (config.edits, в системе исходника): исходник не меняется, слой можно
     выключить и сбросить; при сохранении ядро запекает его в части датапака (studio_world/edits.rs).
     Мышь: левая — действие (тянуть — вращать), правая — сдвиг, колесо — ближе, средняя или Alt+клик — навести камеру на блок; «Срез» — спрятать всё выше. R — повернуть, F — верх/низ. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { WorldPreview } from '$lib/museum/world';
  import { api, nameOf } from './api';
  import ContainerSheet from './ContainerSheet.svelte';
  import { EditView, type Hit } from './editView';
  import {
    banned,
    boxVolume,
    containerSlots,
    dirOf,
    line,
    lookDir,
    MAX_BOX,
    MAX_OPS,
    nameOfState,
    newKey,
    opFromView,
    opsCount,
    placeStates,
    sizeText,
    toSource,
    turn,
    type EditGroup,
    type EditOp,
    type SlotItem,
    type V3,
  } from './edits';
  import { fullId, loadRecent, plainName, pushRecent, saveRecent } from './items';
  import KitPicker from './KitPicker.svelte';
  import Slot from './Slot.svelte';

  let {
    slug,
    world,
    rotation,
    edits = $bindable(),
    editsOn = $bindable(),
  }: { slug: string; world: WorldPreview; rotation: number; edits: EditGroup[]; editsOn: boolean } = $props();

  type Tool = 'place' | 'remove' | 'replace' | 'line' | 'fill' | 'stuff';
  const TOOLS: [Tool, string, string][] = [
    ['place', 'Поставить', 'Клик по грани — блок рядом'],
    ['remove', 'Убрать', 'Клик — блок станет воздухом'],
    ['replace', 'Заменить', 'Клик — блок станет выбранным'],
    ['line', 'Линия', 'Два клика — линия блоков'],
    ['fill', 'Заливка', 'Два клика — стена или пол'],
    ['stuff', 'Содержимое', 'Клик по сундуку, бочке или печи'],
  ];

  let canvas = $state<HTMLCanvasElement>();
  let view: EditView | null = null;
  let failed = $state('');
  let tool = $state<Tool>('place');
  let block = $state('minecraft:oak_planks');
  let turns = $state(0);
  let upper = $state(false);
  let air = $state(false); // линия/заливка воздухом
  let anchor = $state<V3 | null>(null);
  let anchorFace: V3 | null = null; // грань первого клика: лестница линией — по стене
  let hover = $state<Hit | null>(null);
  let picking = $state(false);
  let listOpen = $state(false);
  let sheet = $state<{ cell: V3; state: string; items: SlotItem[]; loot: string } | null>(null);
  let note = $state('');
  let blocks = $state<Set<string> | null>(null);
  let tick = $state(0);
  let rebuild = $state({ chunks: 0, ms: 0 });
  let looks = $state<'wait' | 'tex' | 'color'>('wait'); // текстуры игры пришли / их нет на этом ПК
  let confirmReset = $state(false);
  let clip = $state(0); // 0 — без среза; иначе высота среза + 1
  let height = $state(1);
  // отмена/повтор — снимки слоя (он маленький: не больше 5000 операций)
  let past: string[] = [];
  let future: string[] = [];
  let hist = $state(0);
  let lastLayer = '';
  const canUndo = $derived((void hist, past.length > 0));
  const canRedo = $derived((void hist, future.length > 0));

  const q = $derived(((rotation / 90) | 0) % 4);
  const has = (id: string) => !!blocks?.has(id);
  const label = (id: string) => {
    void tick;
    return nameOf(fullId(id)) ?? plainName(id);
  };
  const ops = $derived(opsCount(edits));

  onMount(() => {
    void api
      .blocks(slug)
      .then((b) => {
        blocks = new Set(b.filter((x) => !banned(x)));
        if (!blocks.has(block)) block = loadRecent(`${slug}.blocks`).find((x) => blocks!.has(x)) ?? b.find((x) => /planks$/.test(x)) ?? b[0] ?? block;
      })
      .catch((e) => (note = (e as Error).message));
  });

  // сцена: постройка и слой — заново только при смене постройки или поворота
  $effect(() => {
    const c = canvas;
    const w = world;
    const qq = q;
    if (!c) return;
    const v = EditView.create(c);
    if (!v) {
      failed = 'Видеокарта не дала WebGL — правка в 3D недоступна.';
      return;
    }
    const [snap, on] = untrack(() => [$state.snapshot(edits) as EditGroup[], editsOn] as const);
    lastLayer = JSON.stringify(snap) + on;
    if (!v.load(w, qq, snap, on)) {
      failed = 'Постройка слишком большая для правки в 3D: предпросмотр у неё упрощённый. Раздели её на части или правь в игре.';
      v.dispose();
      return;
    }
    failed = '';
    view = v;
    height = v.size[1];
    clip = 0;
    // только в превью разработки: камера для кадров «предпросмотр / игра»
    if (import.meta.env.DEV) (globalThis as { __vordaEdit?: unknown }).__vordaEdit = { view: v, redraw };
    rebuild = v.lastRebuild;
    redraw();
    untrack(() => {
      looks = 'wait';
      wantLook();
    });
    const ro = new ResizeObserver(redraw);
    ro.observe(c);
    return () => {
      ro.disconnect();
      v.dispose();
      view = null;
    };
  });

  // слой изменился (правка, отмена, выключение) — перестроить только задетые куски
  $effect(() => {
    const snap = $state.snapshot(edits) as EditGroup[];
    const on = editsOn;
    const key = JSON.stringify(snap) + on;
    if (!view || key === lastLayer) return;
    lastLayer = key;
    view.applyEdits(snap, on);
    rebuild = view.lastRebuild;
    redraw();
    untrack(wantLook);
  });

  // Текстуры блоков из игры и модов сборки: сразу после загрузки и когда правка добавила новый вид блока
  // (до ответа он нарисован цветом). Ответ для старой сцены не применяется — setLook сверяет палитру.
  let lookBusy = false;
  let lookTimer = 0;
  function wantLook() {
    const v = view;
    if (!v || looks === 'color' || lookBusy || v.textured >= v.palette.length) return;
    clearTimeout(lookTimer);
    lookTimer = window.setTimeout(async () => {
      if (v !== view) return;
      const pal = v.palette.slice();
      lookBusy = true;
      try {
        const l = await api.look(slug, pal);
        if (!l || !l.textures.length) looks = 'color';
        else if (v === view && (await v.setLook(l, pal))) {
          looks = 'tex';
          rebuild = v.lastRebuild;
          redraw();
        }
      } catch {
        looks = 'color';
      } finally {
        lookBusy = false;
      }
      if (v === view && v.palette.length > pal.length) wantLook();
    }, 200);
  }

  let raf = 0;
  function redraw() {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      view?.draw();
    });
  }

  function commit(next: EditGroup[]) {
    if (opsCount(next) > MAX_OPS) {
      note = `Правок больше ${MAX_OPS} — объедини их заливкой или сохрани часть.`;
      return false;
    }
    past = [...past.slice(-99), JSON.stringify($state.snapshot(edits))];
    future = [];
    hist++;
    edits = next;
    if (!editsOn) editsOn = true;
    note = '';
    return true;
  }
  function add(label: string, list: EditOp[]) {
    if (list.length) commit([...($state.snapshot(edits) as EditGroup[]), { key: newKey(), label, on: true, ops: list }]);
  }
  function undo() {
    const p = past.pop();
    if (p === undefined) return;
    future.push(JSON.stringify($state.snapshot(edits)));
    edits = JSON.parse(p);
    hist++;
  }
  function redo() {
    const f = future.pop();
    if (f === undefined) return;
    past.push(JSON.stringify($state.snapshot(edits)));
    edits = JSON.parse(f);
    hist++;
  }

  // --- что поставим и куда

  const inView = (p: V3) => !!view && p.every((c, i) => c >= 0 && c < view!.size[i]);
  function target(h: Hit): V3 {
    return tool === 'place' || ((tool === 'line' || tool === 'fill') && !air) ? [h.cell[0] + h.normal[0], h.cell[1] + h.normal[1], h.cell[2] + h.normal[2]] : h.cell;
  }
  function states(face: Hit['normal'] | null): [V3, string][] {
    if (!view) return [];
    const f = face ? dirOf(face) : 'up';
    const look = lookDir(view.forward());
    let list = placeStates(block, f, look, has, upper);
    // R поворачивает то, что не держится за стену (лестница и настенный факел смотрят от стены)
    if (turns) list = list.map(([o, s]) => [o, /wall_|ladder/.test(nameOfState(s)) ? s : Array.from({ length: turns }).reduce<string>((x) => turn(x), s)]);
    return list;
  }
  const single = (face: V3 | null = null) => states(face)[0]?.[1] ?? block;

  function act(h: Hit) {
    if (!view) return;
    const vs = view.size;
    const t = target(h);
    const name = label(block);
    if (tool === 'stuff') {
      const st = view.stateAt(h.cell);
      if (!containerSlots(st)) {
        note = 'Содержимое бывает у сундука, бочки, печи, воронки и раздатчика.';
        return;
      }
      openSheet(h.cell, st);
      return;
    }
    if (tool === 'remove') {
      if (!inView(t)) return;
      add(`Убрать: ${label(nameOfState(view.stateAt(t)) || 'блок')}`, [opFromView(t, t, '', q, vs)]);
      return;
    }
    if (tool === 'place' || tool === 'replace') {
      const list = states(tool === 'place' ? h.normal : null);
      if (!list.length) {
        note = /ladder|vine/.test(block) ? 'Лестницу ставят на стену — кликни по боковой грани.' : 'Сюда этот блок не ставится.';
        return;
      }
      const cells = list.map(([o, s]) => [[t[0] + o[0], t[1] + o[1], t[2] + o[2]] as V3, s] as const);
      if (!cells.every(([p]) => inView(p))) {
        note = 'Это за пределами постройки — ставь внутри её объёма.';
        return;
      }
      add(`${tool === 'place' ? 'Поставить' : 'Заменить на'}: ${name}`, cells.map(([p, s]) => opFromView(p, p, s, q, vs)));
      // поставили сундук — сразу спросить, что в нём
      const c = cells.find(([, s]) => containerSlots(s));
      if (c && tool === 'place') openSheet(c[0], c[1]);
      return;
    }
    // линия и заливка: первый клик — начало, второй — конец
    if (!inView(t)) return;
    if (!anchor) {
      anchor = t;
      anchorFace = h.normal;
      return;
    }
    const a = anchor;
    anchor = null;
    const s = air ? '' : single(anchorFace);
    const what = air ? 'воздух' : name;
    if (tool === 'line') add(`Линия ${line(a, t).length}: ${what}`, line(a, t).map((p) => opFromView(p, p, s, q, vs)));
    else if (boxVolume(a, t) > MAX_BOX) note = 'Заливка больше 64×64×64 — раздели её.';
    else add(`Заливка ${sizeText(a, t)}: ${what}`, [opFromView(a, t, s, q, vs)]);
  }

  // --- сундук: последняя правка с содержимым в этой клетке — начальное значение окна

  function openSheet(cell: V3, state: string) {
    if (!view) return;
    const src = toSource(cell, q, view.size);
    const same = (o: EditOp) => o.from.every((c, i) => c === src[i] && o.to[i] === c);
    let items: SlotItem[] = [];
    let loot = '';
    for (const g of edits) for (const o of g.ops) if (same(o) && (o.items.length || o.loot)) ({ items, loot } = o);
    sheet = { cell, state, items: $state.snapshot(items) as SlotItem[], loot };
  }
  function saveSheet(items: SlotItem[], loot: string) {
    if (!view || !sheet) return;
    const op = opFromView(sheet.cell, sheet.cell, sheet.state, q, view.size, { items, loot });
    const src = op.from;
    // прежнее содержимое этой клетки уходит: остаётся одна правка «что внутри»
    const only = (g: EditGroup) => g.ops.length === 1 && g.ops[0].from.every((c, i) => c === src[i] && g.ops[0].to[i] === c) && (g.ops[0].items.length > 0 || !!g.ops[0].loot);
    const rest = ($state.snapshot(edits) as EditGroup[]).filter((g) => !only(g));
    const name = /furnace|smoker/.test(sheet.state) ? 'Печь' : /barrel/.test(sheet.state) ? 'Бочка' : 'Сундук';
    const text = loot ? 'таблица добычи' : items.length ? `${items.reduce((s, i) => s + i.count, 0)} предм.` : 'пусто';
    commit([...rest, { key: newKey(), label: `${name}: ${text}`, on: true, ops: [op] }]);
    sheet = null;
  }

  // --- мышь и клавиши

  let down: { x: number; y: number; b: number; moved: boolean } | null = null;
  function pd(e: PointerEvent) {
    canvas?.setPointerCapture(e.pointerId);
    down = { x: e.clientX, y: e.clientY, b: e.button, moved: false };
  }
  function pm(e: PointerEvent) {
    if (!view || !canvas) return;
    if (down) {
      const dx = e.clientX - down.x,
        dy = e.clientY - down.y;
      if (!down.moved && Math.hypot(dx, dy) < 5) return;
      down.moved = true;
      down.x = e.clientX;
      down.y = e.clientY;
      if (down.b === 2 || e.shiftKey) view.panBy(dx, dy);
      else {
        view.cam.yaw += dx * 0.008;
        view.cam.pitch = Math.max(-0.2, Math.min(1.5, view.cam.pitch + dy * 0.008));
      }
      redraw();
      return;
    }
    const r = canvas.getBoundingClientRect();
    hover = view.pick(e.clientX - r.left, e.clientY - r.top);
    shine();
  }
  function pu(e: PointerEvent) {
    const d = down;
    down = null;
    if (!d || d.moved || !view || !canvas || sheet || picking) return;
    const r = canvas.getBoundingClientRect();
    const h = view.pick(e.clientX - r.left, e.clientY - r.top);
    // средняя кнопка или Alt+клик — навести камеру на блок (правка внутри, вместе со срезом)
    if (h && (d.b === 1 || (d.b === 0 && e.altKey))) {
      view.focus(h.cell);
      redraw();
      return;
    }
    if (d.b !== 0) return;
    if (h) act(h);
    hover = h;
    shine();
  }
  function wheel(e: WheelEvent) {
    if (!view) return;
    e.preventDefault();
    view.cam.dist = Math.max(4, Math.min(view.maxDist, view.cam.dist * Math.exp(e.deltaY * 0.0012)));
    redraw();
  }
  // подсветка: куда встанет блок, что уберём, линия или коробка заливки
  function shine() {
    if (!view) return;
    const h = hover;
    if (!h || sheet) view.highlight(null);
    else {
      const t = target(h);
      if (anchor && tool === 'fill') view.highlight(anchor, t, air);
      else if (anchor && tool === 'line') view.highlight(anchor, t, air);
      else if (tool === 'stuff') view.highlight(containerSlots(view.stateAt(h.cell)) ? h.cell : null);
      else view.highlight(inView(t) ? t : null, t, tool === 'remove');
    }
    redraw();
  }
  function key(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    if (/^(INPUT|SELECT|TEXTAREA)$/.test(el?.tagName ?? '') || picking || sheet) return;
    const k = e.key.toLowerCase();
    if ((e.ctrlKey || e.metaKey) && (k === 'z' || k === 'я')) {
      e.preventDefault();
      if (e.shiftKey) redo();
      else undo();
    } else if ((e.ctrlKey || e.metaKey) && (k === 'y' || k === 'н')) {
      e.preventDefault();
      redo();
    } else if (k === 'r' || k === 'к') turns = (turns + 1) % 4;
    else if (k === 'f' || k === 'а') upper = !upper;
    else if (k === 'escape') anchor = null;
    else return;
    shine();
  }

  function pickBlock(id: string) {
    block = id;
    turns = 0;
    saveRecent(`${slug}.blocks`, pushRecent(loadRecent(`${slug}.blocks`), id));
    picking = false;
    if (tool === 'remove' || tool === 'stuff') tool = 'place';
  }

  // --- список правок
  function toggle(i: number) {
    commit(($state.snapshot(edits) as EditGroup[]).map((g, j) => (j === i ? { ...g, on: !g.on } : g)));
  }
  function drop(i: number) {
    commit(($state.snapshot(edits) as EditGroup[]).filter((_, j) => j !== i));
  }
  function reset() {
    if (!confirmReset) {
      confirmReset = true;
      setTimeout(() => (confirmReset = false), 4000);
      return;
    }
    confirmReset = false;
    commit([]);
  }
  const hoverName = $derived.by(() => {
    void tick;
    if (!hover || !view || hover.cell[1] < 0) return '';
    const s = view.stateAt(hover.cell);
    return s ? label(nameOfState(s)) : '';
  });
  const preview = $derived(single());
  function setClip(v: number) {
    clip = v >= height ? 0 : v;
    view?.setClip(clip ? clip - 1 : Infinity);
    if (view) rebuild = view.lastRebuild;
    shine();
  }
</script>

<svelte:window onkeydown={key} />

<div class="e3">
  <canvas
    bind:this={canvas}
    aria-label="Постройка в 3D для правки: левая кнопка — действие, тянуть — вращать, правая — сдвиг, колесо — ближе, средняя кнопка или Alt+клик — навести камеру на блок"
    onpointerdown={pd}
    onpointermove={pm}
    onpointerup={pu}
    onpointerleave={() => {
      hover = null;
      shine();
    }}
    onwheel={wheel}
    oncontextmenu={(e) => e.preventDefault()}
    data-rebuild="{rebuild.chunks}:{rebuild.ms}"
  ></canvas>
  {#if failed}<p class="fail">{failed}</p>{/if}

  <div class="ebar" role="toolbar" aria-label="Инструменты правки">
    {#each TOOLS as [id, ru, hint] (id)}
      <button class="btn sm glass" class:on={tool === id} title={hint} aria-pressed={tool === id} onclick={() => ((tool = id), (anchor = null))}>{ru}</button>
    {/each}
  </div>
  <div class="etop">
    <button class="btn sm glass" disabled={!canUndo} title="Отменить (Ctrl+Z)" aria-label="Отменить" onclick={undo}>↶</button>
    <button class="btn sm glass" disabled={!canRedo} title="Повторить (Ctrl+Y)" aria-label="Повторить" onclick={redo}>↷</button>
    <button class="btn sm glass" class:on={listOpen} onclick={() => (listOpen = !listOpen)}>Правки{edits.length ? ` · ${edits.length}` : ''}</button>
  </div>

  <div class="dock">
    {#if tool !== 'remove' && tool !== 'stuff'}
      <button class="blk" onclick={() => (picking = !picking)} title="Выбрать блок">
        <Slot {slug} id={block} size={34} ontick={() => tick++} />
        <span class="nm"><b>{label(block)}</b><small class="mono">{preview.replace(/^minecraft:/, '')}</small></span>
      </button>
      <button class="btn sm glass" title="Повернуть (R)" onclick={() => ((turns = (turns + 1) % 4), shine())}>R · {turns * 90}°</button>
      <button class="btn sm glass" class:on={upper} title="Ступени, плиты, люки — верхняя половина (F)" onclick={() => ((upper = !upper), shine())}>Верх</button>
      {#if tool === 'line' || tool === 'fill'}<button class="btn sm glass" class:on={air} title="Линия или заливка воздухом" onclick={() => (air = !air)}>Воздухом</button>{/if}
    {/if}
    <span class="tag">{anchor ? 'Второй клик — конец, Esc — отмена' : (TOOLS.find((t) => t[0] === tool)?.[2] ?? '')}</span>
    <label class="clip" title="Срез по высоте: спрятать всё выше, чтобы править внутри"><span>Срез</span><input type="range" min="1" max={height} value={clip || height} oninput={(e) => setClip(+e.currentTarget.value)} aria-label="Срез по высоте" /><b class="mono">{clip ? clip - 1 : 'нет'}</b></label>
    {#if hoverName}<span class="tag">{hoverName}</span>{/if}
    {#if !editsOn && edits.length}<span class="tag warn">Слой правок выключен</span>{/if}
    {#if looks === 'color'}<span class="tag" title="Текстуры берутся из Minecraft этой сборки на ПК — запусти её один раз">Блоки цветом: игра ещё не скачана</span>{/if}
    {#if note}<span class="tag warn">{note}</span>{/if}
  </div>

  {#if picking}
    <div class="pick">
      {#if blocks}
        <KitPicker {slug} only={has} recentKey="{slug}.blocks" placeholder="Доски, ступени, сундук, лестница…" onpick={pickBlock} onclose={() => (picking = false)} />
      {:else}
        <p class="muted small">Читаю блоки игры и модов сборки…</p>
      {/if}
    </div>
  {/if}

  {#if listOpen}
    <aside class="list" aria-label="Правки">
      <div class="lh">
        <b>Правки</b>
        <span class="muted tiny">{edits.length} действий · {ops} операций</span>
        <span class="grow"></span>
        <label class="tg"><input type="checkbox" bind:checked={editsOn} /><span>Слой</span></label>
      </div>
      <p class="muted tiny">Поверх постройки, исходник не меняется. При сохранении правки запекаются в карту.</p>
      <ol>
        {#each edits as g, i (i)}
          <li class:off={!g.on || !editsOn}>
            <input type="checkbox" checked={g.on} aria-label="Включить: {g.label}" onchange={() => toggle(i)} />
            <span class="gl">{g.label}</span>
            <button class="x" aria-label="Удалить: {g.label}" onclick={() => drop(i)}>×</button>
          </li>
        {:else}
          <li class="muted tiny">Пока пусто: выбери инструмент и кликни по постройке.</li>
        {/each}
      </ol>
      {#if edits.length}<button class="btn sm ghost danger" onclick={reset}>{confirmReset ? 'Точно сбросить все?' : 'Сбросить все правки'}</button>{/if}
    </aside>
  {/if}

  {#if sheet}
    <ContainerSheet {slug} target={sheet.state} items={sheet.items} loot={sheet.loot} onsave={saveSheet} onclose={() => (sheet = null)} />
  {/if}
</div>

<style>
  .e3 {
    position: absolute;
    inset: 0;
    background: radial-gradient(120% 90% at 50% 0%, #182031, #07080c 70%);
  }
  canvas {
    width: 100%;
    height: 100%;
    display: block;
    touch-action: none;
    cursor: crosshair;
  }
  .fail {
    position: absolute;
    left: 12px;
    top: 50%;
    right: 12px;
    color: var(--ink-3);
    font-size: 13px;
    text-align: center;
  }
  .ebar {
    position: absolute;
    left: 10px;
    top: 52px;
    display: grid;
    gap: 4px;
    justify-items: stretch;
  }
  .etop {
    position: absolute;
    right: 10px;
    top: 10px;
    display: flex;
    gap: 5px;
  }
  .ebar .on,
  .etop .on,
  .dock .on {
    background: var(--fill-3);
    color: var(--ink);
    box-shadow: inset 0 0 0 1px rgba(255, 210, 122, 0.55);
  }
  .dock {
    position: absolute;
    left: 10px;
    bottom: 10px;
    right: 10px;
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
    pointer-events: none;
  }
  .dock > * {
    pointer-events: auto;
  }
  .dock .tag {
    pointer-events: none;
  }
  .clip {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 4px 9px;
    border-radius: 9px;
    background: rgba(12, 14, 19, 0.85);
    border: 1px solid var(--line-2);
    font-size: 12px;
  }
  .clip input {
    width: 110px;
  }
  .clip b {
    min-width: 26px;
    font-size: 11px;
    color: var(--ink-3);
  }
  .blk {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 4px 10px 4px 4px;
    border-radius: 10px;
    background: rgba(12, 14, 19, 0.85);
    border: 1px solid var(--line-2);
    color: inherit;
    cursor: pointer;
    text-align: left;
    max-width: 260px;
  }
  .nm {
    display: grid;
    min-width: 0;
  }
  .nm b {
    font-size: 13px;
    font-weight: 600;
  }
  .nm small {
    font-size: 10.5px;
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pick {
    position: absolute;
    left: 10px;
    bottom: 60px;
    width: min(340px, calc(100% - 20px));
    z-index: 4;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.5);
  }
  .list {
    position: absolute;
    right: 10px;
    top: 52px;
    bottom: 56px;
    width: min(290px, calc(100% - 20px));
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr) auto;
    gap: 6px;
    padding: 10px;
    border-radius: 12px;
    background: rgba(16, 18, 24, 0.95);
    border: 1px solid var(--line-2);
    z-index: 3;
  }
  .lh {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .grow {
    flex: 1;
  }
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
    overflow: auto;
    display: grid;
    gap: 2px;
    align-content: start;
  }
  li {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 3px 4px;
    border-radius: 6px;
    font-size: 12.5px;
  }
  li:hover {
    background: var(--fill);
  }
  li.off .gl {
    opacity: 0.45;
    text-decoration: line-through;
  }
  .gl {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .x {
    border: 0;
    background: none;
    color: var(--ink-3);
    cursor: pointer;
    font-size: 15px;
    line-height: 1;
    padding: 0 4px;
  }
  .x:hover {
    color: var(--ink);
  }
  .tg {
    display: flex;
    gap: 5px;
    align-items: center;
    font-size: 12.5px;
  }
  .danger {
    color: #ff9b8f;
  }
  .small {
    font-size: 12.5px;
  }
  .tiny {
    font-size: 11.5px;
  }
</style>
