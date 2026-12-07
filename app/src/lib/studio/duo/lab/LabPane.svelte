<script lang="ts">
  // Одна сторона стенда: полоса «Вдвоём» и упрощённый холст главы — через те же вставки, что получат панели модулей
  // (duoSaved / duoHere / onDuoChanged, DuoCursors, DuoMarks). Холст здесь свой, учебный: настоящий — у модуля квестов.
  import type { Snippet } from 'svelte';
  import DuoBar from '../DuoBar.svelte';
  import DuoCursors from '../DuoCursors.svelte';
  import DuoMarks from '../DuoMarks.svelte';
  import { duoHere, duoSaved, onDuoChanged } from '../hook';
  import type { MockCore } from '../mockcore';
  import type { Me } from '../session.svelte';
  import { duo, type PackInfo } from '../store.svelte';

  let { slug, core, me, pack, title, host = false, empty }: { slug: string; core: MockCore; me: Me; pack: PackInfo; title: string; host?: boolean; empty?: Snippet } = $props();

  type Q = { id: string; title: string; x: number; y: number; rewards: { id: string; item: string; count: number }[] };
  let ver = $state(0);
  $effect(() => {
    const a = onDuoChanged(slug, 'quests', () => ver++);
    const b = onDuoChanged(slug, 'world', () => ver++);
    return () => (a(), b());
  });
  const chapter = $derived.by(() => {
    void ver;
    const c = (core.docs.quests as { chapters?: { id: string; title: string; quests: Q[] }[] } | undefined)?.chapters?.[0];
    return c ? structuredClone($state.snapshot(c)) : null;
  });
  const world = $derived.by(() => {
    void ver;
    return core.docs.world ? (structuredClone($state.snapshot(core.docs.world)) as unknown) as { rules: Record<string, boolean | number>; spawn: number[] } : null;
  });

  const CX = 132;
  const CY = 88;
  const OX = 80;
  const OY = 50;
  const toPx = (c: [number, number]) => ({ x: OX + c[0] * CX, y: OY + c[1] * CY });

  let drag = $state<{ id: string; dx: number; dy: number; x: number; y: number } | null>(null);
  let sel = $state<string | null>(null);
  let rename = $state<{ id: string; text: string } | null>(null);
  let box = $state<HTMLElement>();

  const scope = $derived(chapter ? `chapter:${chapter.id}` : '');
  const doing = $derived(chapter ? `правит главу «${chapter.title}»` : '');

  function cell(e: PointerEvent): [number, number] {
    const r = box!.getBoundingClientRect();
    return [Math.round(((e.clientX - r.left - OX) / CX) * 20) / 20, Math.round(((e.clientY - r.top - OY) / CY) * 20) / 20];
  }

  function edit(path: string, value: unknown, m: 'quests' | 'world' = 'quests') {
    core.edit(m, path, value);
    ver++;
    duoSaved(slug, m);
  }

  function move(e: PointerEvent) {
    const c = cell(e);
    if (drag) {
      drag.x = Math.round((c[0] - drag.dx) * 2) / 2;
      drag.y = Math.round((c[1] - drag.dy) * 2) / 2;
    }
    duoHere(slug, { m: 'quests', scope, sel: drag?.id ?? sel ?? undefined, cur: c, doing: drag ? `двигает квест` : doing });
  }

  function down(e: PointerEvent, q: Q) {
    if (rename) return;
    const c = cell(e);
    sel = q.id;
    drag = { id: q.id, dx: c[0] - q.x, dy: c[1] - q.y, x: q.x, y: q.y };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function up() {
    if (!drag) return;
    const q = chapter?.quests.find((x) => x.id === drag!.id);
    if (q && (q.x !== drag.x || q.y !== drag.y)) {
      core.edit('quests', `chapters[${chapter!.id}].quests[${q.id}].x`, drag.x);
      edit(`chapters[${chapter!.id}].quests[${q.id}].y`, drag.y);
    }
    drag = null;
  }

  function commitRename() {
    if (!rename || !chapter) return;
    const q = chapter.quests.find((x) => x.id === rename!.id);
    if (q && rename.text.trim() && rename.text.trim() !== q.title) edit(`chapters[${chapter.id}].quests[${q.id}].title`, rename.text.trim());
    rename = null;
  }
</script>

<div class="pane">
  <header><span class="dot"></span>{title}</header>
  {#if host || duo.sessions[slug]}<DuoBar {slug} {pack} {me} />{/if}

  {#if chapter}
    <div class="board">
      <div class="chapter">Глава «{chapter.title}» <small>— тяни квесты, двойной щелчок — название</small></div>
      <div class="canvas" bind:this={box} onpointermove={move} onpointerleave={() => duoHere(slug, { m: 'quests', scope, doing })} role="application" aria-label="Холст главы">
        {#each chapter.quests as q (q.id)}
          {@const at = drag?.id === q.id ? toPx([drag.x, drag.y]) : toPx([q.x, q.y])}
          <div class="q" class:sel={sel === q.id} class:dragging={drag?.id === q.id} style:left="{at.x}px" style:top="{at.y}px" onpointerdown={(e) => down(e, q)} onpointerup={up} ondblclick={() => (rename = { id: q.id, text: q.title })} role="button" tabindex="0">
            <span class="ico"></span>
            {#if rename?.id === q.id}
              <!-- svelte-ignore a11y_autofocus -->
              <input class="ren" bind:value={rename.text} autofocus onkeydown={(e) => e.key === 'Enter' ? commitRename() : e.key === 'Escape' ? (rename = null) : null} onblur={commitRename} />
            {:else}
              <span class="qt">{q.title}</span>
            {/if}
            {#each q.rewards as r (r.id)}
              <span class="rw">
                <button onclick={(e) => (e.stopPropagation(), edit(`chapters[${chapter.id}].quests[${q.id}].rewards[${r.id}].count`, Math.max(1, r.count - 1)))} onpointerdown={(e) => e.stopPropagation()}>−</button>
                {r.count}× хлеб
                <button onclick={(e) => (e.stopPropagation(), edit(`chapters[${chapter.id}].quests[${q.id}].rewards[${r.id}].count`, r.count + 1))} onpointerdown={(e) => e.stopPropagation()}>+</button>
              </span>
            {/each}
            <span class="mk"><DuoMarks {slug} m="quests" {scope} id={q.id} size={18} /></span>
          </div>
        {/each}
        <DuoCursors {slug} m="quests" {scope} place={(c) => toPx(c)} />
      </div>
    </div>
    {#if world}
      <div class="world">
        <b>Мир и спавн</b>
        <label><input type="checkbox" checked={!!world.rules.doDaylightCycle} onchange={(e) => edit('rules.doDaylightCycle', e.currentTarget.checked, 'world')} /> Смена дня и ночи</label>
        <label>Скорость роста <input class="input num" type="number" min="0" max="100" value={world.rules.randomTickSpeed} onchange={(e) => edit('rules.randomTickSpeed', Number(e.currentTarget.value), 'world')} /></label>
        <span class="sp">Спавн: {world.spawn.join(', ')}</span>
      </div>
    {/if}
  {:else}
    {@render empty?.()}
  {/if}
</div>

<style>
  .pane {
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: var(--r3);
    padding: 14px;
    display: grid;
    gap: 4px;
    align-content: start;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    font: 600 13px var(--f-text);
    color: var(--ink-3);
    margin-bottom: 8px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ok);
  }
  .board {
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--bg-2);
    overflow: hidden;
  }
  .chapter {
    padding: 10px 12px;
    font-weight: 600;
    font-size: 13.5px;
    border-bottom: 1px solid var(--line);
  }
  .chapter small {
    font-weight: 400;
    color: var(--ink-4);
  }
  .canvas {
    position: relative;
    height: 330px;
    background-image: radial-gradient(circle, rgba(255, 255, 255, 0.07) 1px, transparent 1px);
    background-size: 22px 22px;
    user-select: none;
    touch-action: none;
  }
  .q {
    position: absolute;
    transform: translate(-50%, -50%);
    display: grid;
    justify-items: center;
    gap: 4px;
    width: 118px;
    cursor: grab;
  }
  .q.dragging {
    cursor: grabbing;
    z-index: 3;
  }
  .ico {
    width: 40px;
    height: 40px;
    border-radius: 10px;
    background: linear-gradient(160deg, #6b5532, #3d2f1c);
    box-shadow: inset 0 0 0 2px rgba(255, 255, 255, 0.12), 0 4px 10px rgba(0, 0, 0, 0.4);
  }
  .q.sel .ico {
    box-shadow: inset 0 0 0 2px var(--ac), 0 4px 10px rgba(0, 0, 0, 0.4);
  }
  .qt {
    font-size: 12px;
    text-align: center;
    line-height: 1.25;
  }
  .ren {
    width: 112px;
    font: 12px var(--f-text);
    background: var(--bg-3);
    color: var(--ink);
    border: 1px solid var(--ac-line);
    border-radius: 6px;
    padding: 2px 4px;
  }
  .rw {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--ink-3);
  }
  .rw button {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    border: 1px solid var(--line-2);
    background: var(--fill);
    color: var(--ink);
    cursor: pointer;
    line-height: 1;
  }
  .mk {
    position: absolute;
    top: -12px;
    right: 22px;
  }
  .world {
    margin-top: 10px;
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    align-items: center;
    font-size: 13px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--bg-2);
  }
  .world label {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--ink-2);
  }
  .num {
    width: 64px;
    padding: 4px 8px;
  }
  .sp {
    color: var(--ink-4);
  }
</style>
