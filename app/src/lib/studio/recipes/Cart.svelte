<script lang="ts">
  // Студия: recipes — правая колонка: все изменения «было → стало», куда записать (миры / глобально / KubeJS) и «Применить».
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { changeCount, emptySpec, targetInfo } from './logic';
  import type { Target } from './types';

  let { busy, onapply, onundo }: { busy: '' | 'apply' | 'undo'; onapply: () => void; onundo: () => void } = $props();
  const c = useCtx();

  const r = $derived(c.report);
  const n = $derived(changeCount(c.spec));
  const dirty = $derived(JSON.stringify(c.spec) !== JSON.stringify(c.o?.applied ?? emptySpec()));
  const targets = $derived(c.o?.targets);
  const chosen = $derived<Exclude<Target, 'auto'>>(c.spec.target === 'auto' ? (targets?.recommended ?? 'worlds') : c.spec.target);
  const AREA: Record<string, string> = { recipe: 'Рецепт', remove: 'Убрать', unify: 'Материал', loot: 'Добыча', ore: 'Руда', spawn: 'Моб', trade: 'Торговля', stat: 'Характеристика' };
  let showFiles = $state(false);
  let openFile = $state<string | null>(null);

  function setTarget(t: Exclude<Target, 'auto'>) {
    c.set({ ...c.spec, target: t === targets?.recommended ? 'auto' : t });
  }
  const when = (iso: string) => (iso ? new Date(iso).toLocaleString('ru-RU', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }) : '');
</script>

<aside class="cart card">
  <div class="hd">
    <h3>Изменения</h3>
    {#if n}<span class="cnt">{n}</span>{/if}
    <span class="grow"></span>
    {#if c.saving}<Icon name="loader" size={14} />{/if}
  </div>

  <div class="list">
    {#each r?.changes ?? [] as ch, i (ch.area + ch.id + i)}
      <div class="ch">
        {#if ch.icon}<ItemIcon id={ch.icon} size={24} />{:else}<span class="mark"></span>{/if}
        <div>
          <small class="lbl">{AREA[ch.area] ?? ch.area}</small>
          <b>{ch.title}</b>
          <span class="wn"><s>{ch.was}</s> <Icon name="next" size={11} /> <em>{ch.now}</em></span>
          <small class="works">{ch.works}</small>
        </div>
      </div>
    {:else}
      <p class="empty small muted">Пока ничего не изменено. Правки копятся здесь и ничего не трогают, пока не нажмёшь «Применить».</p>
    {/each}
  </div>

  {#if r?.warnings.length}
    <div class="warn small">{#each r.warnings as w (w)}<p>{w}</p>{/each}</div>
  {/if}
  {#if r?.error && !(c.guest && r.errorWhere)}<div class="err small">{r.error}</div>{/if}

  {#if targets && !c.guest}
    <div class="where">
      <span class="lbl">Куда записать</span>
      {#each ['kubejs', 'global', 'worlds'] as const as t (t)}
        {@const info = targetInfo(t, targets)}
        <button class="tg" class:on={chosen === t} disabled={!info.available} onclick={() => setTarget(t)}>
          <span class="rad"></span>
          <span class="tx">
            <b>{info.title} {#if t === targets.recommended}<i>лучше всего</i>{/if}</b>
            {#if chosen === t}<small>{info.text}</small>{/if}
          </span>
          <span class="bd" class:no={!info.available}>{info.badge}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if r?.files.length}
    <button class="files-t small" onclick={() => (showFiles = !showFiles)}>
      <Icon name={showFiles ? 'down' : 'next'} size={12} />{r.files.length} {r.files.length === 1 ? 'файл' : 'файлов'} в сборке
    </button>
    {#if showFiles}
      <div class="files">
        {#each r.files as f (f.path)}
          <button class="f" onclick={() => (openFile = openFile === f.path ? null : f.path)}>
            <span class="st {f.status}">{f.status === 'new' ? '+' : f.status === 'removed' ? '−' : '~'}</span><code>{f.path}</code>
          </button>
          {#if openFile === f.path && f.preview}<pre>{f.preview}</pre>{/if}
        {/each}
      </div>
    {/if}
  {/if}

  <div class="acts">
    {#if c.guest}
      <p class="small muted">Правишь вместе с хозяином сборки: твои правки сразу уходят ему. Куда записать и «Применить» в игре решает он.</p>
    {:else}
      <button class="btn primary big" disabled={!dirty || !!r?.error || busy !== '' || c.saving} onclick={onapply}>
        {#if busy === 'apply'}<Icon name="loader" size={16} />Записываю…{:else}<Icon name="check" size={16} />Применить{/if}
      </button>
      {#if dirty && c.o}
        <button class="btn sm ghost" disabled={busy !== ''} onclick={() => c.set(structuredClone($state.snapshot(c.o?.applied ?? emptySpec())))}>Отменить несохранённое</button>
      {/if}
      {#if c.o?.canUndo}
        <button class="btn sm ghost" disabled={busy !== ''} onclick={onundo}><Icon name="undo" size={13} />Откатить применённое{c.o.appliedAt ? ` (${when(c.o.appliedAt)})` : ''}</button>
      {/if}
      <small class="muted">Перед записью — снимок в «Машине времени». Пишем только внутрь сборки, свои файлы помечены <code>vorda_studio</code>.</small>
    {/if}
  </div>
</aside>

<style>
  .cart {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    max-height: calc(100vh - 120px);
  }
  .cnt {
    min-width: 22px;
    height: 22px;
    padding: 0 7px;
    border-radius: 99px;
    background: var(--ac);
    color: var(--ac-ink);
    display: grid;
    place-items: center;
    font-size: 12px;
    font-weight: 800;
  }
  .grow {
    flex: 1;
  }
  .list {
    overflow-y: auto;
    min-height: 120px;
    flex: 1 1 auto;
  }
  .ch {
    display: grid;
    grid-template-columns: 24px minmax(0, 1fr);
    gap: 10px;
    padding: 8px 16px;
    border-top: 1px solid var(--line);
    animation: in var(--t-el, 0.2s) var(--ease, ease-out);
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .ch b {
    display: block;
    font-size: 13px;
    line-height: 1.35;
  }
  .ch .lbl {
    font-size: 10px;
  }
  .wn {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    font-size: 12.5px;
    margin-top: 2px;
    min-width: 0;
    /* длинные id рецептов без пробелов переносятся, а не раздвигают корзину */
    overflow-wrap: anywhere;
  }
  .wn s,
  .wn em {
    min-width: 0;
  }
  .wn s {
    color: var(--ink-3);
  }
  .wn em {
    font-style: normal;
    font-weight: 700;
    color: var(--ac);
  }
  .works {
    display: block;
    font-size: 11px;
    color: var(--ink-3);
    margin-top: 2px;
  }
  .mark {
    width: 10px;
    height: 10px;
    margin: 7px;
    border-radius: 50%;
    background: var(--ac);
  }
  .empty {
    padding: 4px 16px 14px;
  }
  .warn,
  .err {
    margin: 8px 16px 0;
    padding: 8px 10px;
    border-radius: 10px;
  }
  .warn {
    background: var(--warn-soft);
  }
  .err {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .where {
    display: grid;
    gap: 6px;
    padding: 12px 16px 4px;
    border-top: 1px solid var(--line);
    margin-top: 8px;
  }
  .tg {
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: start;
    padding: 7px 10px;
    border-radius: 12px;
    background: var(--fill);
    border: 1px solid transparent;
    text-align: left;
    color: inherit;
    cursor: pointer;
  }
  .tg:disabled {
    cursor: default;
    opacity: 0.55;
  }
  .tg.on {
    border-color: var(--ac-line, var(--ac));
    background: var(--ac-soft);
  }
  .rad {
    width: 14px;
    height: 14px;
    margin-top: 2px;
    border-radius: 50%;
    border: 2px solid var(--ink-4);
  }
  .tg.on .rad {
    border-color: var(--ac);
    box-shadow: inset 0 0 0 3px var(--bg-2);
    background: var(--ac);
  }
  .tx b {
    display: block;
    font-size: 13px;
  }
  .tx i {
    font-style: normal;
    font-size: 10.5px;
    font-weight: 700;
    color: var(--ok);
    margin-left: 4px;
  }
  .tx small {
    display: block;
    font-size: 11.5px;
    line-height: 1.4;
    color: var(--ink-3);
    margin-top: 2px;
  }
  .bd {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--ok);
    white-space: nowrap;
  }
  .bd.no {
    color: var(--ink-4);
  }
  .files-t {
    display: flex;
    align-items: center;
    gap: 4px;
    margin: 8px 16px 0;
    background: none;
    border: 0;
    color: var(--ink-3);
    cursor: pointer;
    padding: 0;
  }
  .files {
    max-height: 200px;
    overflow: auto;
    margin: 6px 16px 0;
  }
  .f {
    display: flex;
    gap: 6px;
    width: 100%;
    background: none;
    border: 0;
    color: var(--ink-2);
    text-align: left;
    padding: 2px 0;
    cursor: pointer;
  }
  .f code,
  pre,
  .acts code {
    font-family: var(--f-mono);
    font-size: 11px;
  }
  .f code {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .st {
    width: 12px;
    font-weight: 800;
  }
  .st.new {
    color: var(--ok);
  }
  .st.removed {
    color: var(--bad);
  }
  .st.changed {
    color: var(--warn);
  }
  pre {
    margin: 2px 0 6px;
    padding: 8px;
    border-radius: 8px;
    background: var(--bg-3);
    max-height: 160px;
    overflow: auto;
    white-space: pre-wrap;
  }
  .acts {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    padding: 12px 16px 16px;
  }
  /* длинные подписи («Откатить применённое (8 декабря в 21:34)») переносятся, а не раздвигают корзину */
  .acts .btn {
    min-width: 0;
    white-space: normal;
    text-align: center;
  }
  .acts .btn.sm {
    height: auto;
    min-height: 32px;
    padding-block: 6px;
  }
  .acts small {
    font-size: 11px;
    line-height: 1.4;
  }
</style>
