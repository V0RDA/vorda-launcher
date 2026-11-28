<script lang="ts">
  // Диалог NPC как в игре: модель говорит (анимация talk), реплика печатается, ответы — кнопками.
  // То же дерево реплик получает мод (окно диалога Genesis Runtime).
  import { untrack } from 'svelte';
  import Creature3D from './Creature3D.svelte';
  import { playSound } from './sfx';
  import { perf } from '../state/perf.svelte';
  import type { GNpc, DialogNode } from './types';
  type Ch = NonNullable<DialogNode['choices']>[number];

  let { npc }: { npc: GNpc } = $props();
  let node = $state(untrack(() => npc.dialog.start));
  let shown = $state('');
  let note = $state<string | null>(null);
  const cur = $derived(npc.dialog.nodes[node]);

  $effect(() => {
    const text = cur?.text ?? '';
    shown = '';
    if (!perf.motion) { shown = text; return; }
    let i = 0;
    const id = setInterval(() => {
      i += 2;
      shown = text.slice(0, i);
      if (i >= text.length) clearInterval(id);
    }, 24);
    return () => clearInterval(id);
  });

  const ACTION: Record<string, string> = { give: 'Ты получаешь', trade: 'Открывается торговля', quest: 'Новое задание', cutscene: 'Начинается катсцена', end: 'Разговор окончен' };
  function pick(c: Ch) {
    playSound('ui_pop', undefined, { volume: 0.5 });
    if (c.action) {
      note = ACTION[c.action.type] + (c.action.ref && c.action.type === 'give' ? ': ' + c.action.ref.replace(/_/g, ' ') + (c.action.count ? ' ×' + c.action.count : '') : '');
      if (!c.next) setTimeout(() => { node = npc.dialog.start; note = null; }, 2200);
    }
    if (c.next) node = c.next;
  }
</script>

<div class="dlg">
  {#if npc.geometry && npc.animations}
    <div class="who"><Creature3D geometry={npc.geometry} animations={npc.animations} anim="talk" size={210} spin={false} yaw={-18} /></div>
  {/if}
  <div class="box">
    <div class="nm"><b>{npc.name.ru}</b>{#if npc.title}<span>{npc.title}</span>{/if}</div>
    <p class="game" class:mood={cur?.mood === 'scared' || cur?.mood === 'angry'}>{shown}<span class="caret"></span></p>
    {#if note}
      <div class="note">{note}</div>
    {:else}
      <div class="ch">
        {#each cur?.choices ?? [] as c, i (i)}
          <button class="opt" onclick={() => pick(c)} style:--d="{i * 70}ms"><span class="mono">{i + 1}</span>{c.text}</button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .dlg {
    display: flex;
    align-items: flex-end;
    gap: 8px;
  }
  .who {
    flex: none;
    margin-bottom: -8px;
  }
  .box {
    flex: 1;
    display: grid;
    gap: 10px;
    padding: 16px 18px;
    border-radius: var(--r2);
    background: linear-gradient(180deg, rgba(14, 15, 21, 0.92), rgba(8, 9, 13, 0.96));
    border: 1px solid rgba(242, 163, 108, 0.3);
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.6), inset 0 1px 0 rgba(255, 255, 255, 0.06);
    min-height: 170px;
  }
  .nm {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .nm b {
    color: #ffd2ad;
    font-size: 15px;
  }
  .nm span {
    font-size: 12px;
    color: var(--ink-4);
  }
  p {
    margin: 0;
    font-size: 14px;
    line-height: 1.55;
    color: var(--ink);
    min-height: 44px;
  }
  p.mood {
    color: #ffd6d6;
  }
  .caret {
    display: inline-block;
    width: 7px;
    height: 14px;
    margin-left: 2px;
    vertical-align: -2px;
    background: var(--ac);
    animation: blink 1s steps(1) infinite;
  }
  .ch {
    display: grid;
    gap: 6px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-radius: 9px;
    text-align: left;
    font-size: 13.5px;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid transparent;
    animation: optIn 0.4s var(--d) var(--ease-in) both;
    transition:
      background var(--t-micro),
      border-color var(--t-micro),
      color var(--t-micro),
      transform var(--t-micro);
  }
  .opt:hover {
    color: #fff;
    background: rgba(242, 163, 108, 0.12);
    border-color: rgba(242, 163, 108, 0.4);
    transform: translateX(3px);
  }
  .opt span {
    color: var(--ac);
    font-size: 12px;
  }
  .note {
    padding: 9px 12px;
    border-radius: 9px;
    font-size: 13px;
    color: var(--ok);
    background: var(--ok-soft);
    animation: optIn 0.3s var(--ease-in) both;
  }
  @keyframes blink {
    50% {
      opacity: 0;
    }
  }
  @keyframes optIn {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
