<!-- Черновик главы по моду: квесты и связи — из рецептов сборки (с правками KubeJS). Ничего не пишет, пока автор
     не нажмёт «В книгу» и потом «Сохранить». -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { onMount } from 'svelte';
  import { api } from './api';
  import ItemIcon from './ItemIcon.svelte';
  import { questName } from './logic';
  import type { Chapter, DraftOptions, ModInfo } from './types';

  let { slug, mods, lang, onaccept, onclose }: { slug: string; mods: ModInfo[]; lang: string; onaccept: (c: Chapter) => void; onclose: () => void } = $props();

  const candidates = $derived(mods.filter((m) => !['ftbquests', 'kubejs', 'jei', 'emi', 'rei', 'ftblibrary', 'architectury', 'cloth_config', 'rhino'].includes(m.id)));
  let o = $state<DraftOptions>({ namespace: '', title: '', size: 16, rewards: 1, russian: true });
  let result = $state<Chapter | null>(null);
  let busy = $state(false);
  let error = $state('');

  onMount(() => {
    o.russian = lang !== 'en_us';
    if (candidates.length) o.namespace = candidates[0].id;
  });

  async function build() {
    busy = true;
    error = '';
    try {
      const title = o.title || mods.find((m) => m.id === o.namespace)?.name || o.namespace;
      result = await api.draft(slug, { ...$state.snapshot(o), title });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      result = null;
    } finally {
      busy = false;
    }
  }
  const steps = $derived(result ? new Set(result.quests.map((q) => q.x)).size : 0);
</script>

<div class="scrim" onpointerdown={(e) => e.target === e.currentTarget && onclose()} role="presentation">
  <div class="dlg panel" role="dialog" aria-modal="true" aria-labelledby="dr-h">
    <header>
      <h3 id="dr-h" class="disp">Черновик главы по моду</h3>
      <span class="tag">по рецептам сборки</span>
      <span class="grow"></span>
      <button class="btn sm ghost fx" onclick={onclose}>Esc</button>
    </header>
    <div class="cols">
      <aside>
        <span class="lbl">Мод</span>
        <select class="input" bind:value={o.namespace}>
          {#each candidates as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
        </select>
        <span class="lbl">Название главы</span>
        <input class="input" bind:value={o.title} placeholder={mods.find((m) => m.id === o.namespace)?.name ?? ''} />
        <span class="lbl">Размер</span>
        <div class="seg">
          {#each [[8, 'Начало'], [16, 'Середина'], [40, 'Вся линия']] as [n, t] (n)}<button class:on={o.size === n} onclick={() => (o.size = n as number)}>{t}</button>{/each}
        </div>
        <span class="lbl">Награды</span>
        <div class="seg">
          {#each [[0, 'Нет'], [1, 'Скромные'], [2, 'Щедрые']] as [n, t] (n)}<button class:on={o.rewards === n} onclick={() => (o.rewards = n as 0 | 1 | 2)}>{t}</button>{/each}
        </div>
        <span class="lbl">Описания</span>
        <div class="seg">
          <button class:on={o.russian} onclick={() => (o.russian = true)}>По-русски</button>
          <button class:on={!o.russian} onclick={() => (o.russian = false)}>English</button>
        </div>
        <p class="small muted note">
          Квест — предмет мода, связь — «из чего делается» по рецептам этой сборки. Названия квестов берутся из предметов, в описании —
          для чего предмет нужен дальше. Тексты потом правишь сам.
        </p>
        <button class="btn primary fx" disabled={busy || !o.namespace} onclick={build}><Icon name="wand" size={16} />{busy ? 'Читаю рецепты…' : result ? 'Пересобрать' : 'Собрать'}</button>
      </aside>
      <div class="res">
        {#if error}
          <p class="err">{error}</p>
        {:else if result}
          <div class="meta"><span class="tag">{result.quests.length} квестов · {steps} шагов</span></div>
          <div class="list scroll">
            {#each result.quests as q (q.id)}
              {@const it = q.tasks[0]?.item}
              <div class="card">
                <span class="ic"><ItemIcon {slug} id={it?.id} size={22} /></span>
                <div><b>{questName(q)}</b><small>{q.deps.length ? `после ${q.deps.length}` : 'с начала'}{q.rewards.length ? ` · ${q.rewards.length} нагр.` : ''}</small></div>
              </div>
            {/each}
          </div>
          <div class="go">
            <span class="small muted">Глава появится в книге как новая. Расставлена по шагам — можно двигать.</span>
            <span class="grow"></span>
            <button class="btn primary fx" onclick={() => result && onaccept(result)}>В книгу →</button>
          </div>
        {:else}
          <p class="muted empty">Выбери мод и нажми «Собрать». Первый раз Студия читает рецепты всех модов — это до минуты.</p>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(3, 4, 6, 0.72);
    backdrop-filter: blur(6px);
    display: grid;
    place-items: center;
  }
  .dlg {
    width: min(1000px, calc(100vw - 48px));
    height: min(620px, calc(100vh - 80px));
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    padding: 0;
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--line);
  }
  h3 {
    margin: 0;
    font-size: 18px;
  }
  .grow {
    flex: 1;
  }
  .cols {
    display: grid;
    grid-template-columns: 280px minmax(0, 1fr);
    min-height: 0;
  }
  aside {
    display: grid;
    align-content: start;
    gap: 8px;
    padding: 16px 20px;
    border-right: 1px solid var(--line);
  }
  .seg {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: var(--fill-2);
  }
  .seg button {
    height: 30px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-3);
    font-weight: 650;
    font-size: 12.5px;
    cursor: pointer;
  }
  .seg button.on {
    background: var(--fill-3, rgba(255, 255, 255, 0.1));
    color: var(--ink);
  }
  .note {
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--fill-2);
    margin: 4px 0;
  }
  .res {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    gap: 10px;
    padding: 16px 20px;
    min-height: 0;
  }
  .list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 8px;
    align-content: start;
    overflow: auto;
  }
  .card {
    display: flex;
    gap: 9px;
    align-items: center;
    padding: 8px 10px;
    border-radius: 12px;
    background: #12141b;
    box-shadow: inset 0 0 0 1px var(--line-2);
    min-width: 0;
  }
  .card div {
    min-width: 0;
  }
  .card b {
    display: block;
    font-size: 12.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .ic {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: #1b1d25;
    display: grid;
    place-items: center;
    flex: none;
  }
  .go {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .empty,
  .err {
    align-self: center;
    text-align: center;
    grid-row: 1 / -1;
  }
  .err {
    color: #ff9b9b;
  }
</style>
