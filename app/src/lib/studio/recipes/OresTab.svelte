<script lang="ts">
  // Студия: recipes — руды: сколько жил на чанк, на каких высотах, размер жилы. Сбоку шкала высот «было / стало».
  import Icon from '$lib/icons/Icon.svelte';
  import { Stepper, Segmented } from '$lib/ui';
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
  let width = $state(0);
  const y = (v: number) => `${((hi - Math.min(hi, Math.max(lo, v))) / (hi - lo)) * 100}%`;
  const h = (a: number, b: number) => `${(Math.max(0, Math.min(hi, b) - Math.max(lo, a)) / (hi - lo)) * 100}%`;
</script>

{#if !ok}
  <div class="card"><div class="hd"><h3>Руды</h3></div><p class="pad muted">Частоту руд датапаком можно менять с Minecraft 1.18. В {c.o?.minecraft} руды задаёт сам мод — пока нет.</p></div>
{:else}
  <div class="split" class:narrow={width > 0 && width < 760} bind:clientWidth={width}>
    <div class="card">
      <div class="hd">
        <h3>Руды</h3>
        <span class="grow"></span>
        <Segmented size="sm" value={dim} onchange={(v) => (dim = v)} options={Object.entries(DIMENSIONS).map(([d, t]) => ({ value: d, label: t }))} />
      </div>
      <div class="search"><Icon name="search" size={15} /><input class="input" bind:value={text} placeholder="Олово, diamond, мод…" /></div>
      <p class="small muted pad">Меняется только в новых чанках: уже открытая карта останется прежней. Работает с 1.18 и новее.</p>
      {#each rows as o (o.id)}
        {@const n = cur(o)}
        <div class="row" class:off={n.off} class:edited={n.edited}>
          <div class="rh">
            <ItemIcon id={o.blocks[0] ?? ''} size={30} />
            <div class="nm">
              <b>{c.title('feature', o.id)}</b>
              <small>{o.id}{o.known ? '' : ' · формат мода — частота примерная'}</small>
            </div>
            <span class="fq" title="Сколько жил на чанк">
              {#if n.off}<b class="down">выключена</b>{:else if n.per !== o.perChunk}<s>{freq(o.perChunk)}</s><i>→</i><b class:up={n.per > o.perChunk} class:down={n.per < o.perChunk}>{freq(n.per)}</b>{:else}<b>{freq(n.per)}</b>{/if}
            </span>
            <div class="acts">
              {#if n.edited}<button class="btn sm ghost" onclick={() => c.set(setOre(c.spec, { feature: o.id, perChunk: null, minY: null, maxY: null, size: null, off: false }))} aria-label="Как было" title="Как было"><Icon name="undo" size={13} /></button>{/if}
              <button class="btn sm ghost" onclick={() => change(o, { off: !n.off })} title={n.off ? 'Вернуть' : 'Выключить руду'}><Icon name={n.off ? 'eye' : 'x'} size={13} /></button>
            </div>
          </div>
          {#if !n.off}
            <div class="ctl">
              <Stepper size="sm" label="Жил на чанк" value={n.per} base={o.perChunk} min={0} step={o.perChunk < 1 ? 0.05 : 1} quick disabled={!o.known} onchange={(v) => change(o, { perChunk: v })} />
              <Stepper size="sm" label="Высота от, Y" value={n.min} base={o.minY} min={lo} max={n.max} int step={4} disabled={!o.known} onchange={(v) => change(o, { minY: v })} />
              <Stepper size="sm" label="до, Y" value={n.max} base={o.maxY} min={n.min} max={hi} int step={4} disabled={!o.known} onchange={(v) => change(o, { maxY: v })} />
              <Stepper size="sm" label="Размер жилы" value={n.size} base={o.size} min={1} max={64} int disabled={!o.known} onchange={(v) => change(o, { size: v })} />
            </div>
          {/if}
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
  .row {
    display: grid;
    gap: 8px;
    padding: 10px 16px;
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
  .rh {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) auto auto;
    gap: 10px;
    align-items: center;
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: block;
    font-size: 13.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nm small {
    display: block;
    font-size: 11px;
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fq {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .fq b {
    font-size: 15px;
    font-weight: 800;
  }
  .fq s,
  .fq i {
    font-size: 12px;
    font-style: normal;
    color: var(--ink-3);
  }
  .fq .up {
    color: var(--warn);
  }
  .fq .down {
    color: var(--ac);
  }
  .ctl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px 12px;
    padding-left: 40px;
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
  .split.narrow {
    grid-template-columns: 1fr;
  }
  .split.narrow .sc {
    height: 260px;
  }
  @media (max-width: 560px) {
    .ctl {
      padding-left: 0;
    }
  }
</style>
