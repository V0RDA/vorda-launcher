<script lang="ts">
  // Студия: recipes — руды: сколько жил на чанк, на каких высотах, размер жилы. Сбоку шкала высот «было / стало».
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { DIMENSIONS, freq, setOre } from './logic';
  import type { Ore, OreEdit } from './types';

  const c = useCtx();
  let dim = $state('minecraft:overworld');
  let text = $state('');
  let rows = $state<Ore[]>([]);
  let seq = 0;

  async function load() {
    const my = ++seq;
    try {
      const p = await c.query<Ore>({ what: 'ores', text, filter: dim, limit: 200 });
      if (my === seq) rows = p.rows;
    } catch {
      rows = [];
    }
  }
  $effect(() => {
    void c.rev;
    void dim;
    void text;
    const t = setTimeout(load, 200);
    return () => clearTimeout(t);
  });

  const ok = $derived(c.o?.fmt.ores ?? false);
  const edits = $derived(new Map(c.spec.ores.map((o) => [o.feature, o])));
  const lo = $derived(dim === 'minecraft:overworld' ? -64 : 0);
  const hi = $derived(dim === 'minecraft:overworld' ? 320 : dim === 'minecraft:the_nether' ? 128 : 256);

  function cur(o: Ore) {
    const e = edits.get(o.id);
    return { per: e?.off ? 0 : (e?.perChunk ?? o.perChunk), min: e?.minY ?? o.minY, max: e?.maxY ?? o.maxY, size: e?.size ?? o.size, off: !!e?.off, edited: !!e };
  }
  function change(o: Ore, patch: Partial<OreEdit>) {
    const e: OreEdit = { feature: o.id, perChunk: null, minY: null, maxY: null, size: null, off: false, ...(edits.get(o.id) ?? {}), ...patch };
    if (e.perChunk === o.perChunk) e.perChunk = null;
    if (e.minY === o.minY) e.minY = null;
    if (e.maxY === o.maxY) e.maxY = null;
    if (e.size === o.size) e.size = null;
    c.set(setOre(c.spec, e));
  }
  const val = (e: Event) => +(e.currentTarget as HTMLInputElement).value;
  const y = (v: number) => `${((hi - Math.min(hi, Math.max(lo, v))) / (hi - lo)) * 100}%`;
  const h = (a: number, b: number) => `${(Math.max(0, Math.min(hi, b) - Math.max(lo, a)) / (hi - lo)) * 100}%`;
</script>

{#if !ok}
  <div class="card"><div class="hd"><h3>Руды</h3></div><p class="pad muted">Частоту руд датапаком можно менять с Minecraft 1.18. В {c.o?.minecraft} руды задаёт сам мод — пока нет.</p></div>
{:else}
  <div class="split">
    <div class="card">
      <div class="hd">
        <h3>Руды</h3>
        <span class="grow"></span>
        {#each Object.entries(DIMENSIONS) as [d, t] (d)}
          <button class="chip" class:on={dim === d} onclick={() => (dim = d)}>{t}</button>
        {/each}
      </div>
      <div class="search"><Icon name="search" size={15} /><input class="input" bind:value={text} placeholder="Олово, diamond, мод…" /></div>
      <p class="small muted pad">Меняется только в новых чанках: уже открытая карта останется прежней. Работает с 1.18 и новее.</p>
      <div class="head small muted"><span></span><span>Руда</span><span>Жил на чанк</span><span>Высота, Y</span><span>Размер</span><span></span></div>
      {#each rows as o (o.id)}
        {@const n = cur(o)}
        <div class="row" class:off={n.off} class:edited={n.edited}>
          <ItemIcon id={o.blocks[0] ?? ''} size={28} />
          <div class="nm">
            <b>{c.title('feature', o.id)}</b>
            <small>{o.id}{o.known ? '' : ' · формат мода — частота примерная'}</small>
          </div>
          <div class="per">
            <input class="range" type="range" min="0" max={Math.max(32, Math.ceil(o.perChunk * 3))} step={o.perChunk < 1 ? 0.05 : 1} value={n.per} disabled={n.off || !o.known} oninput={(e) => change(o, { perChunk: val(e) })} aria-label="Жил на чанк" />
            <small>{#if n.per !== o.perChunk}<s>{freq(o.perChunk)}</s> {/if}{freq(n.per)}</small>
          </div>
          <div class="ys">
            <input class="input n" type="number" value={n.min} disabled={n.off || !o.known} onchange={(e) => change(o, { minY: val(e) })} aria-label="Нижняя высота" />…<input class="input n" type="number" value={n.max} disabled={n.off || !o.known} onchange={(e) => change(o, { maxY: val(e) })} aria-label="Верхняя высота" />
          </div>
          <input class="input n" type="number" min="1" max="64" value={n.size} disabled={n.off || !o.known} onchange={(e) => change(o, { size: val(e) })} aria-label="Размер жилы" />
          <div class="acts">
            {#if n.edited}<button class="btn sm ghost" onclick={() => c.set(setOre(c.spec, { feature: o.id, perChunk: null, minY: null, maxY: null, size: null, off: false }))} aria-label="Как было"><Icon name="undo" size={13} /></button>{/if}
            <button class="btn sm ghost" onclick={() => change(o, { off: !n.off })} title={n.off ? 'Вернуть' : 'Выключить руду'}><Icon name={n.off ? 'eye' : 'x'} size={13} /></button>
          </div>
        </div>
      {:else}
        <p class="pad muted">Нет руд в этом измерении.</p>
      {/each}
    </div>

    <div class="card scale">
      <div class="hd"><h4>Высоты</h4><span class="muted small">было · стало</span></div>
      <div class="sc">
        <div class="axis">
          {#each [hi, Math.round((hi + lo) / 2), 0, lo].filter((v, i, a) => a.indexOf(v) === i && v >= lo) as v (v)}
            <span style:top={y(v)}>{v}</span>
          {/each}
        </div>
        <div class="bars">
          {#each rows.slice(0, 14) as o (o.id)}
            {@const n = cur(o)}
            <div class="col" title={c.title('feature', o.id)}>
              <i class="was" style:top={y(o.maxY)} style:height={h(o.minY, o.maxY)}></i>
              {#if !n.off}<i class="now" class:moved={n.min !== o.minY || n.max !== o.maxY} style:top={y(n.max)} style:height={h(n.min, n.max)}></i>{/if}
              <span class="ico"><ItemIcon id={o.blocks[0] ?? ''} size={16} /></span>
            </div>
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .split {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 210px;
    gap: 12px;
    align-items: start;
  }
  .pad {
    padding: 0 16px 10px;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 16px 8px;
    color: var(--ink-3);
  }
  .search .input {
    flex: 1;
  }
  .head,
  .row {
    display: grid;
    grid-template-columns: 28px minmax(140px, 1fr) minmax(130px, 190px) 128px 56px 64px;
    gap: 10px;
    align-items: center;
    padding: 6px 16px;
  }
  .head {
    border-top: 1px solid var(--line);
    padding-top: 8px;
    font-weight: 700;
  }
  .row {
    border-top: 1px solid var(--line);
  }
  .row.edited {
    background: linear-gradient(90deg, var(--ac-soft), transparent 70%);
  }
  .row.off .nm,
  .row.off :global(.item) {
    opacity: 0.4;
  }
  .row.off .nm b {
    text-decoration: line-through;
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: block;
    font-size: 13.5px;
  }
  .nm small {
    display: block;
    font-size: 11px;
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .per {
    display: grid;
    gap: 2px;
  }
  .per small {
    font-size: 11.5px;
    color: var(--ink-2);
  }
  .per s {
    color: var(--ink-3);
  }
  .range {
    width: 100%;
    accent-color: var(--ac);
  }
  .ys {
    display: flex;
    align-items: center;
    gap: 2px;
    color: var(--ink-3);
  }
  .input.n {
    width: 58px;
    padding-left: 6px;
    padding-right: 4px;
  }
  .acts {
    display: flex;
    justify-content: flex-end;
  }
  .sc {
    display: grid;
    grid-template-columns: 34px 1fr;
    gap: 6px;
    padding: 6px 16px 34px;
    height: 420px;
  }
  .axis {
    position: relative;
    font-size: 11px;
    color: var(--ink-3);
    font-variant-numeric: tabular-nums;
  }
  .axis span {
    position: absolute;
    right: 0;
    transform: translateY(-50%);
  }
  .bars {
    position: relative;
    display: flex;
    gap: 4px;
    border-left: 1px solid var(--line-2);
    background: repeating-linear-gradient(to bottom, transparent 0 calc(25% - 1px), var(--line) calc(25% - 1px) 25%);
  }
  .col {
    position: relative;
    flex: 1;
    min-width: 10px;
  }
  .col i {
    position: absolute;
    left: 15%;
    right: 15%;
    border-radius: 3px;
  }
  .col .was {
    border: 1px dashed var(--ink-3);
    background: var(--fill);
  }
  .col .now {
    background: var(--ac);
    opacity: 0.55;
  }
  .col .now.moved {
    opacity: 0.9;
  }
  .ico {
    position: absolute;
    bottom: -26px;
    left: 50%;
    transform: translateX(-50%);
  }
  @media (max-width: 1100px) {
    .split {
      grid-template-columns: 1fr;
    }
  }
</style>
