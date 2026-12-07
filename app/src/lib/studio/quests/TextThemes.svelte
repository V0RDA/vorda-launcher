<!-- Цвета текста книги в один клик: названия квестов, подзаголовки и названия глав одним стилем (text.ts BOOK_TEXT_THEMES).
     Темы подобраны к наборам оформления (decor.ts PRESETS). Ключи перевода и подстановки не трогаются. До сохранения — «Вернуть». -->
<script lang="ts">
  import { PRESETS } from './decor';
  import { BOOK_TEXT_THEMES, type BookTextTheme, type Style, type TextCaps, rgbOf, restyleWhole } from './text';
  import { rememberTextTheme, textThemeOf } from './textenv.svelte';
  import type { Book } from './types';

  let { slug, book = $bindable(), chIndex, caps, readOnly = false }: { slug: string; book: Book; chIndex: number; caps: TextCaps; readOnly?: boolean } = $props();

  let pick = $state<string>('');
  let undo = $state<{ text: string; snap: Snap } | null>(null);
  const cur = $derived(pick || textThemeOf(slug) || '');

  type Snap = { ci: number; title: string; subtitle: string[]; quests: [string, string][] }[];

  const css = (st: Style) =>
    [`color:#${rgbOf(st.color).toString(16).padStart(6, '0')}`, st.bold && 'font-weight:700', st.italic && 'font-style:italic'].filter(Boolean).join(';');
  const decorName = (t: BookTextTheme) => PRESETS.find((p) => p.id === t.decor)?.name;

  function apply(t: BookTextTheme, all: boolean) {
    const idx = all ? book.chapters.map((_, i) => i) : [chIndex];
    const snap: Snap = idx.map((ci) => {
      const c = book.chapters[ci];
      return { ci, title: c.title, subtitle: [...c.subtitle], quests: c.quests.map((q) => [q.title, q.subtitle] as [string, string]) };
    });
    let n = 0;
    const re = (s: string, st: Style) => {
      if (!s.trim()) return s;
      const v = restyleWhole(s, st, caps);
      if (v !== s) n++;
      return v;
    };
    for (const ci of idx) {
      const c = book.chapters[ci];
      c.title = re(c.title, t.chapter);
      c.subtitle = c.subtitle.map((s) => re(s, t.subtitle));
      for (const q of c.quests) {
        q.title = re(q.title, t.title);
        q.subtitle = re(q.subtitle, t.subtitle);
      }
    }
    rememberTextTheme(slug, t.id);
    undo = { text: n ? `Перекрашено названий: ${n}${all ? ' во всей книге' : ' в главе'}.` : 'Менять нечего: названия уже такие или это ключи перевода.', snap };
  }

  function revert() {
    if (!undo) return;
    for (const s of undo.snap) {
      const c = book.chapters[s.ci];
      if (!c) continue;
      c.title = s.title;
      c.subtitle = s.subtitle;
      c.quests.forEach((q, i) => {
        if (s.quests[i]) [q.title, q.subtitle] = s.quests[i];
      });
    }
    undo = null;
  }
</script>

<section class="tt">
  <span class="lbl">Цвета текста книги</span>
  <div class="grid">
    {#each BOOK_TEXT_THEMES as t (t.id)}
      <button class="card fx" class:on={cur === t.id} disabled={readOnly} onclick={() => (pick = t.id)} title={decorName(t) ? `Под набор оформления «${decorName(t)}»` : 'Цвета Minecraft'}>
        <span class="nm">{t.name}</span>
        <span style={css(t.chapter)}>Глава</span>
        <span style={css(t.title)}>Название квеста</span>
        <span class="small" style={css(t.subtitle)}>подзаголовок · <b style={css(t.accent)}>акцент</b></span>
      </button>
    {/each}
  </div>
  {#if !readOnly}
    {@const t = BOOK_TEXT_THEMES.find((x) => x.id === cur)}
    <div class="acts">
      <button class="btn sm fx" disabled={!t} onclick={() => t && apply(t, true)}>Ко всей книге</button>
      <button class="btn sm ghost fx" disabled={!t} onclick={() => t && apply(t, false)}>К этой главе</button>
    </div>
  {/if}
  {#if undo}
    <p class="small muted">{undo.text} <button class="lnk" onclick={revert}>Вернуть</button></p>
  {/if}
  <p class="small muted">Акцент темы появится в «Стиль» у текста. {caps.hex ? '' : 'В этой версии нет своих цветов — возьмутся ближайшие из 16.'}</p>
</section>

<style>
  .tt {
    display: grid;
    gap: 8px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .card {
    display: grid;
    gap: 2px;
    text-align: left;
    padding: 8px 9px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: #1b1b1f;
    font: inherit;
    font-size: 12px;
    cursor: pointer;
    min-width: 0;
  }
  .card span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card.on {
    border-color: var(--ac-line);
    box-shadow: 0 0 0 1px var(--ac-line);
  }
  .nm {
    color: var(--ink-3);
    font-size: 11px;
  }
  .acts {
    display: flex;
    gap: 6px;
  }
  .lnk {
    border: 0;
    background: none;
    color: var(--ac, #8ab4ff);
    cursor: pointer;
    padding: 0;
    font: inherit;
    text-decoration: underline;
  }
</style>
