<script lang="ts">
  // Диагностика без запуска: проверка совместимости (та же, что у вкладки «Моды») + замечания для выпуска.
  import Icon from '$lib/icons/Icon.svelte';
  import type { Diagnosis } from './types';
  import { counts, tone } from './logic';

  let { diag, busy, onrun, onexport }: { diag: Diagnosis | null; busy: boolean; onrun: () => void; onexport: () => void } = $props();
  const c = $derived(counts(diag));
  const sign = { bad: '!', warn: '•', mut: 'i' };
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
      {#each diag.findings as f, i (i)}
        <div class="line">
          <span class="ico {tone(f)}">{sign[tone(f)]}</span>
          <div>
            <b>{f.title}</b>
            <small>{f.detail}</small>
            {#if f.mods.length && f.kind !== 'missing-dependency'}<small>{f.mods.slice(0, 6).join(', ')}{f.mods.length > 6 ? ` и ещё ${f.mods.length - 6}` : ''}</small>{/if}
          </div>
          {#if f.action === 'export'}<button class="btn sm ghost" onclick={onexport}>К выпуску</button>{:else if f.action === 'mods'}<span class="tag">вкладка «Моды»</span>{:else}<span></span>{/if}
        </div>
      {/each}
    </div>
    <p class="small muted">
      {#if c.fatal}С ошибками игра у игроков не запустится — исправь их на вкладке «Моды» (там же кнопка «Исправить»).{:else if c.warning}Предупреждения не мешают выпуску, но проверь их в пробном запуске.{:else}Можно делать пробный запуск.{/if}
    </p>
  {/if}
</div>
