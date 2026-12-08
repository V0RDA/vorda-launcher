<!-- ИИ-агент квестов: автор выбирает моды и голос книги, Студия собирает скелет глав из рецептов сборки, сайт пишет
     план и тексты (лимит: всем 5 запросов в сутки, с VORDA+ — 10). Результат — черновики глав на холсте; в книгу глава
     попадает, только когда автор её примет и сохранит. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { onMount } from 'svelte';
  import { ai, AiError, AI_SIZES, applyAi, leftText, skeletonOf, VOICES, type AiStatus, type Skeleton } from './ai';
  import { api } from './api';
  import { BOOK_TEXT_THEMES, type TextCaps } from './text';
  import { toBody } from './toBody';
  import type { Chapter, ModInfo } from './types';

  let {
    slug,
    mods,
    pack,
    caps,
    theme: theme0,
    onresult,
    onclose,
  }: {
    slug: string;
    mods: ModInfo[];
    pack: { name: string; minecraft: string; loader: string };
    caps: TextCaps;
    theme: string;
    onresult: (chapters: Chapter[], book: { title: string; story: string }) => void;
    onclose: () => void;
  } = $props();

  const LIBS = ['ftbquests', 'kubejs', 'jei', 'emi', 'rei', 'ftblibrary', 'architectury', 'cloth_config', 'rhino', 'minecraft', 'forge', 'neoforge', 'fabric', 'geckolib', 'curios', 'balm', 'puzzleslib', 'moonlight', 'citadel'];
  const candidates = $derived(mods.filter((m) => !LIBS.includes(m.id)));
  let status = $state<AiStatus | 'login' | null | undefined>(undefined);
  let picked = $state<string[]>([]);
  let prompt = $state('');
  let voice = $state('adventure');
  let size = $state(16);
  let rewards = $state<0 | 1 | 2>(1);
  let theme = $state('');
  let filter = $state('');
  let stage = $state<'' | 'recipes' | 'write'>('');
  let error = $state('');
  let skipped = $state<string[]>([]);
  const shown = $derived(candidates.filter((m) => !filter || (m.name + ' ' + m.id).toLowerCase().includes(filter.toLowerCase())));
  const ready = $derived(status && status !== 'login' ? status : null);
  const left = $derived(ready ? leftText(ready) : null);
  const total = $derived(Math.min(AI_SIZES.quests, picked.length * size));

  onMount(async () => {
    theme = theme0 || 'vanilla';
    status = await ai.status();
  });

  function toggle(id: string) {
    picked = picked.includes(id) ? picked.filter((x) => x !== id) : picked.length < AI_SIZES.chapters ? [...picked, id] : picked;
  }

  async function run() {
    error = '';
    skipped = [];
    stage = 'recipes';
    try {
      const per = Math.min(size, Math.floor(AI_SIZES.quests / Math.max(1, picked.length)), AI_SIZES.questsPerChapter);
      const drafts: { ch: Chapter; sk: Skeleton }[] = [];
      for (const id of picked) {
        const name = mods.find((m) => m.id === id)?.name ?? id;
        try {
          const ch = await api.draft(slug, { namespace: id, title: name, size: per, rewards: 0, russian: true });
          const sk = skeletonOf(ch, id, name);
          if (sk.quests.length >= 2) drafts.push({ ch, sk });
          else skipped = [...skipped, name];
        } catch {
          skipped = [...skipped, name];
        }
      }
      if (!drafts.length) throw new Error('У выбранных модов в этой сборке нет рецептов с их предметами — главе не из чего вырасти. Выбери другие моды.');
      stage = 'write';
      const res = await ai.generate({
        prompt: prompt.trim(),
        voice,
        pack: { name: pack.name, mc: pack.minecraft, loader: pack.loader, mods: candidates.slice(0, 60).map((m) => m.name) },
        chapters: drafts.map((d) => d.sk),
      });
      if (ready) ready.limits = res.limits;
      const tag = Date.now().toString(36);
      const out = res.chapters.map((c) => {
        const d = drafts.find((x) => x.sk.key === c.key)!;
        return applyAi(d.ch, d.sk, c, { caps, rewards, theme, tag });
      });
      onresult(out, res.book);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      if (e instanceof AiError && e.limits && ready) ready.limits = e.limits;
    } finally {
      stage = '';
    }
  }
</script>

<div class="scrim" use:toBody onpointerdown={(e) => e.target === e.currentTarget && !stage && onclose()} role="presentation">
  <div class="dlg panel" role="dialog" aria-modal="true" aria-labelledby="ai-h">
    <header>
      <h3 id="ai-h" class="disp">ИИ-агент квестов</h3>
      <span class="tag">тексты по рецептам сборки</span>
      <span class="grow"></span>
      {#if left}
        <span class="left" class:none={ready && ready.limits.day.left <= 0}>{left.left}</span>
        {#if left.plus}<span class="plus">{left.plus}</span>{/if}
      {/if}
      <button class="btn sm ghost fx" disabled={!!stage} onclick={onclose}>Esc</button>
    </header>

    {#if status === undefined}
      <p class="muted center">Спрашиваю сайт…</p>
    {:else if status === 'login'}
      <p class="center">Войди в аккаунт VORDA — агент квестов работает через сайт: всем 5 запросов в день.</p>
    {:else if status === null}
      <p class="center muted">Агент квестов сейчас недоступен: нет связи с сайтом или он ещё не включён. Черновик главы по рецептам работает и без него.</p>
    {:else if ready}
      <div class="cols">
        <aside>
          <span class="lbl">Моды — по главе на каждый (до {AI_SIZES.chapters})</span>
          <input class="input" bind:value={filter} placeholder="Найти мод" />
          <div class="mods scroll">
            {#each shown as m (m.id)}
              <button class="mod" class:on={picked.includes(m.id)} disabled={!picked.includes(m.id) && picked.length >= AI_SIZES.chapters} onclick={() => toggle(m.id)}>
                <span class="box">{#if picked.includes(m.id)}<Icon name="check" size={12} />{/if}</span>{m.name}
              </button>
            {/each}
          </div>
          <span class="lbl">Размер главы</span>
          <div class="seg">
            {#each [[8, 'Начало'], [16, 'Середина'], [30, 'Вся линия']] as [n, t] (n)}<button class:on={size === n} onclick={() => (size = n as number)}>{t}</button>{/each}
          </div>
          <span class="lbl">Награды</span>
          <div class="seg">
            {#each [[0, 'Нет'], [1, 'Скромные'], [2, 'Щедрые']] as [n, t] (n)}<button class:on={rewards === n} onclick={() => (rewards = n as 0 | 1 | 2)}>{t}</button>{/each}
          </div>
        </aside>
        <div class="main">
          <span class="lbl">О чём книга</span>
          <textarea class="input" rows="3" maxlength={AI_SIZES.prompt} bind:value={prompt} placeholder="Например: деревня на краю пустоши, игрок восстанавливает мастерскую деда. Без магии, побольше еды."></textarea>
          <span class="lbl">Голос</span>
          <div class="voices">
            {#each VOICES as v (v.id)}
              <button class="voice" class:on={voice === v.id} onclick={() => (voice = v.id)}><b>{v.name}</b><small>{v.hint}</small></button>
            {/each}
          </div>
          <span class="lbl">Цвет текста</span>
          <div class="themes">
            <button class="th" class:on={theme === ''} onclick={() => (theme = '')}>Без цвета</button>
            {#each BOOK_TEXT_THEMES as t (t.id)}<button class="th" class:on={theme === t.id} onclick={() => (theme = t.id)}>{t.name}</button>{/each}
          </div>
          <div class="grow"></div>
          {#if error}<p class="err">{error}</p>{/if}
          {#if skipped.length}<p class="small muted">Без рецептов, пропущены: {skipped.join(', ')}.</p>{/if}
          {#if !ready.allowed && ready.text}<p class="err">{ready.text}</p>{/if}
          <div class="go">
            <span class="small muted">
              {#if stage === 'recipes'}Читаю рецепты сборки…{:else if stage === 'write'}ИИ пишет главы — до двух минут. Окно можно не трогать.{:else}{picked.length ? `${picked.length} гл. · до ${total} квестов. Предметы — только из сборки, тексты потом правишь сам.` : 'Отметь моды слева.'}{/if}
            </span>
            <span class="grow"></span>
            <button class="btn primary fx" disabled={!!stage || !picked.length || !ready.allowed} onclick={run}><Icon name="wand" size={16} />{stage ? 'Пишу…' : 'Написать главы'}</button>
          </div>
        </div>
      </div>
    {/if}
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
    height: min(640px, calc(100vh - 64px));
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
  .left {
    font-size: 12.5px;
    font-weight: 650;
    color: var(--ink-2);
  }
  .left.none {
    color: #ffb27a;
  }
  .plus {
    font-size: 12px;
    color: var(--ink-4);
  }
  .center {
    align-self: center;
    justify-self: center;
    max-width: 460px;
    text-align: center;
  }
  .cols {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    min-height: 0;
  }
  aside {
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr) auto auto auto auto;
    gap: 8px;
    padding: 14px 20px;
    border-right: 1px solid var(--line);
    min-height: 0;
  }
  .mods {
    display: grid;
    align-content: start;
    gap: 2px;
    overflow-y: auto;
    min-height: 0;
  }
  .mod {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--ink-2);
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }
  .mod:hover:not(:disabled) {
    background: var(--fill-2);
  }
  .mod.on {
    color: var(--ink);
    background: var(--fill-2);
  }
  .mod:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .box {
    width: 16px;
    height: 16px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
    display: grid;
    place-items: center;
    flex: none;
  }
  .mod.on .box {
    background: var(--gold, #e8b64c);
    color: #17130a;
    box-shadow: none;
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
  .main {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 20px 16px;
    min-height: 0;
    overflow-y: auto;
  }
  textarea {
    resize: vertical;
    min-height: 70px;
    font: inherit;
  }
  .voices {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
  }
  .voice {
    display: grid;
    gap: 2px;
    padding: 9px 10px;
    border: 0;
    border-radius: 12px;
    background: #12141b;
    box-shadow: inset 0 0 0 1px var(--line-2);
    color: var(--ink-2);
    text-align: left;
    cursor: pointer;
  }
  .voice b {
    font-size: 13px;
  }
  .voice small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .voice.on {
    box-shadow: inset 0 0 0 1.5px var(--gold, #e8b64c);
    color: var(--ink);
  }
  .themes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .th {
    padding: 5px 10px;
    border: 0;
    border-radius: 99px;
    background: var(--fill-2);
    color: var(--ink-3);
    font-size: 12px;
    cursor: pointer;
  }
  .th.on {
    background: var(--fill-3, rgba(255, 255, 255, 0.12));
    color: var(--ink);
  }
  .go {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .err {
    color: #ff9b9b;
    margin: 0;
  }
</style>
