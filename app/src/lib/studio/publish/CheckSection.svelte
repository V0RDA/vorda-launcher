<script lang="ts">
  // Диагностика без запуска: проверка совместимости (та же, что у вкладки «Моды») + замечания для выпуска.
  // Находки — группами по важности: ошибки и предупреждения раскрыты, заметки свёрнуты (длинный список не мешает).
  import Icon from '$lib/icons/Icon.svelte';
  import type { Diagnosis, Finding } from './types';
  import { counts, tone } from './logic';

  let { diag, busy, onrun, onexport }: { diag: Diagnosis | null; busy: boolean; onrun: () => void; onexport: () => void } = $props();
  const c = $derived(counts(diag));
  const sign = { bad: '!', warn: '•', mut: 'i' };
  const GROUPS = [
    { t: 'bad', title: 'Ошибки', hint: 'с ними у игроков не запустится' },
    { t: 'warn', title: 'Предупреждения', hint: 'выпуску не мешают' },
    { t: 'mut', title: 'Заметки', hint: 'для сведения' },
  ] as const;
  const groups = $derived(GROUPS.map((g) => ({ ...g, list: (diag?.findings ?? []).filter((f) => tone(f) === g.t) })).filter((g) => g.list.length));
  // свёрнутые группы; заметки — свёрнуты сразу
  let shut = $state<Record<string, boolean>>({ mut: true });
  // «и ещё N» у модов находки — раскрывается
  let allMods = $state<Record<number, boolean>>({});
  const modsOf = (f: Finding, i: number) => (allMods[i] ? f.mods : f.mods.slice(0, 6));
</script>

<div class="stack">
  <div class="row">
    <span class="lbl">Диагностика без запуска</span>
    <span class="grow"></span>
    {#if diag}<span class="small muted">{diag.mods} модов · {(diag.elapsedMs / 1000).toFixed(1).replace('.', ',')} с</span>{/if}
    <button class="btn sm" disabled={busy} onclick={onrun}><Icon name="refresh" size={14} />{busy ? 'Проверяю…' : 'Проверить'}</button>
  </div>
  {#if !diag}
    <p class="small muted">{busy ? 'Читаю моды: зависимости, версии, загрузчик, дубли, лицензии…' : 'Проверки ещё не было.'}</p>
  {:else}
    <div class="card">
      {#if diag.findings.length === 0}
        <div class="line"><span class="ico ok"><Icon name="check" size={13} /></span><div><b>Всё в порядке</b><small>Зависимости, версии и загрузчик сходятся</small></div><span></span></div>
      {/if}
      {#each groups as g (g.t)}
        <button class="fold-hd" aria-expanded={!shut[g.t]} onclick={() => (shut[g.t] = !shut[g.t])}>
          <span class="ico {g.t}">{sign[g.t]}</span>
          <b>{g.title} · {g.list.length}</b>
          <span class="small muted">{g.hint}</span>
          <span class="grow"></span>
          <Icon name={shut[g.t] ? 'down' : 'up'} size={16} />
        </button>
        {#if !shut[g.t]}
          {#each g.list as f (diag.findings.indexOf(f))}
            {@const i = diag.findings.indexOf(f)}
            <div class="line">
              <span class="ico {tone(f)}">{sign[tone(f)]}</span>
              <div>
                <b>{f.title}</b>
                <small>{f.detail}</small>
                {#if f.mods.length && f.kind !== 'missing-dependency'}
                  <small>{modsOf(f, i).join(', ')}{#if f.mods.length > 6}{' '}<button class="link" onclick={() => (allMods[i] = !allMods[i])}>{allMods[i] ? 'свернуть' : `и ещё ${f.mods.length - 6}`}</button>{/if}</small>
                {/if}
              </div>
              {#if f.action === 'export'}<button class="btn sm ghost" onclick={onexport}>К выпуску</button>{:else if f.action === 'mods'}<span class="tag">вкладка «Моды»</span>{:else}<span></span>{/if}
            </div>
          {/each}
        {/if}
      {/each}
    </div>
    <p class="small muted">
      {#if c.fatal}С ошибками игра у игроков не запустится — исправь их на вкладке «Моды» (там же кнопка «Исправить»).{:else if c.warning}Предупреждения не мешают выпуску, но проверь их в пробном запуске.{:else}Можно делать пробный запуск.{/if}
    </p>
  {/if}
</div>
