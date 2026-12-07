<script lang="ts">
  // Кабинет автора (заготовка): установки, запуски, «дошли до меню», вылеты выпущенной сборки — только суммы из
  // анонимной статистики лаунчера. Пока сайт их не считает — честно говорим, почему пусто.
  import { onMount } from 'svelte';
  import { api } from './api';
  import type { Stats } from './types';

  let { slug }: { slug: string } = $props();
  let s = $state<Stats | null>(null);
  let err = $state('');

  onMount(async () => {
    try {
      s = await api.stats(slug);
    } catch (e) {
      err = (e as Error).message;
    }
  });

  const pct = (x: number | null | undefined) => (x == null ? '—' : `${(x * 100).toFixed(x < 0.1 ? 1 : 0).replace('.', ',')} %`);
  const num = (x: number | null | undefined) => (x == null ? 'меньше 10' : x.toLocaleString('ru-RU'));
  const h = (arr: number[], v: number) => `${Math.max(6, (v / Math.max(1, ...arr)) * 100)}%`;
</script>

{#if err}
  <p class="err">{err}</p>
{:else if !s}
  <p class="small muted">Загружаю…</p>
{:else if !s.available}
  <section class="card pad stack" style="padding-top:14px">
    <span class="lbl">Кабинет автора</span>
    <p class="small">{s.reason}</p>
    <p class="small muted">Что здесь будет: установки, запуски, сколько игроков дошли до меню, доля вылетов и их причины по группам краш-доктора, разрез по версиям. Только суммы по всем игрокам — без ников и устройств; группы меньше 10 не показываем.</p>
  </section>
{:else}
  <div class="stack">
    <p class="small muted">Сумма по всем игрокам за {s.days} дней из анонимной статистики лаунчера. Кто именно играл, не знаем и не показываем.</p>
    <div class="tiles">
      <div class="card pad tile"><span class="lbl">Установки</span><span class="big-n">{num(s.installs)}</span>
        {#if s.daily}<div class="spark">{#each s.daily.installs as v, i (i)}<i style="height:{h(s.daily.installs, v)}"></i>{/each}</div>{/if}</div>
      <div class="card pad tile"><span class="lbl">Запуски</span><span class="big-n">{num(s.launches)}</span></div>
      <div class="card pad tile"><span class="lbl">Дошли до меню</span><span class="big-n">{pct(s.menuRate)}</span><span class="small muted">из запусков</span></div>
      <div class="card pad tile"><span class="lbl">Вылеты</span><span class="big-n bad">{pct(s.crashRate)}</span>
        {#if s.daily}<div class="spark bad">{#each s.daily.crashes as v, i (i)}<i style="height:{h(s.daily.crashes, v)}"></i>{/each}</div>{/if}</div>
    </div>
    <div class="two">
      {#if s.byVersion?.length}
        <section class="card">
          <div class="hd"><h4>По версиям</h4></div>
          <table class="t">
            <thead><tr><th>Версия</th><th>Запуски</th><th>До меню</th><th>Вылеты</th></tr></thead>
            <tbody>{#each s.byVersion as v (v.version)}<tr><td>{v.version}</td><td class:muted={v.launches == null}>{num(v.launches)}</td><td>{pct(v.menuRate)}</td><td>{pct(v.crashRate)}</td></tr>{/each}</tbody>
          </table>
        </section>
      {/if}
      {#if s.crashGroups?.length}
        <section class="card">
          <div class="hd"><h4>Почему падает</h4></div>
          {#each s.crashGroups as g (g.title)}
            <div class="line"><span class="ico bad">{Math.round(g.share * 100)}</span><div><b>{g.title}</b><small>{g.hint}</small></div><span></span></div>
          {/each}
        </section>
      {/if}
    </div>
    <p class="small muted">Это превью на примерных числах: в лаунчере раздел заработает, когда сайт начнёт считать запуски по сборкам каталога.</p>
  </div>
{/if}

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  .tile {
    display: grid;
    gap: 8px;
    padding-top: 14px;
    align-content: start;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .spark {
    display: flex;
    gap: 3px;
    align-items: flex-end;
    height: 40px;
  }
  .spark i {
    flex: 1;
    background: linear-gradient(180deg, #7cc4ff, rgba(124, 196, 255, 0.25));
    border-radius: 3px 3px 0 0;
  }
  .spark.bad i {
    background: linear-gradient(180deg, var(--bad), rgba(255, 107, 107, 0.2));
  }
  .bad {
    color: var(--bad);
  }
  @media (max-width: 1100px) {
    .tiles {
      grid-template-columns: 1fr 1fr;
    }
    .two {
      grid-template-columns: 1fr;
    }
  }
</style>
