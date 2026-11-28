<script lang="ts">
  // L26 (OWNER 22.11): VORDA AI в «Собрать свою» — «Добавить ещё» к текущей корзине. Ряд карточек: иконка мода,
  // название, 1–2 значка «зачем», добавление одним кликом. Только совместимое с версией, загрузчиком и корзиной
  // (поиск совместимого + план ядра вместе с корзиной, см. aiSuggest.ts). Текст не нужен; «попросить своими
  // словами» свёрнуто в конце. Вставляется в Studio.svelte: <AiSuggest {target} cart={d.cart} onadd={…} />.
  import Icon from '../icons/Icon.svelte';
  import { contentApi, type ContentTarget } from '../bridge/content';
  import type { CartItem } from '../content/logic';
  import { suggest, suggestByText, type Suggestion } from './aiSuggest';
  import { ruQueries } from './ruQuery';
  import FullPackPicker from './FullPackPicker.svelte';
  import { sfx } from '../sound/audio';

  let {
    target,
    cart,
    onadd,
    onbuild,
  }: {
    target: ContentTarget | null;
    cart: CartItem[];
    onadd: (item: CartItem) => void;
    /** «Собрать целиком» → сразу собрать (OWNER 23.11); без него — только «В корзину» */
    onbuild?: (items: CartItem[], name: string, install: { key: string; kind: CartItem['kind']; title?: string | null }[] | null) => void;
  } = $props();

  let items = $state.raw<Suggestion[] | null>(null);
  let busy = $state(false);
  let text = $state('');
  let asked = $state.raw<Suggestion[] | null>(null);
  let asking = $state(false);
  let askError = $state<string | null>(null);
  /** Что поняли из просьбы — английские запросы (показываем игроку, что ищем) */
  const understood = $derived(ruQueries(text));

  // Пересчёт через 800 мс после изменения корзины или версии; устаревший ответ не показываем
  const sig = $derived(target ? `${target.minecraft}|${target.loader}|${target.loaderVersion ?? ''}#${cart.map((c) => c.key).join(',')}` : '');
  let last = '';
  let timer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const s = (last = sig);
    const t = target;
    const now = cart.map(({ key, kind, title }) => ({ key, kind, title }));
    clearTimeout(timer);
    if (!t || t.loader === 'vanilla') {
      items = [];
      return;
    }
    busy = true;
    timer = setTimeout(async () => {
      const r = await suggest(await contentApi(), t, now).catch(() => []);
      if (s === last) {
        items = r;
        busy = false;
      }
    }, 800);
    return () => clearTimeout(timer);
  });
  const shown = $derived((items ?? []).filter((s) => !cart.some((c) => c.key === s.key)));

  function add(s: Suggestion) {
    sfx('select');
    onadd({ key: s.key, kind: s.kind, title: s.title, icon: s.icon, from: 'ai' });
  }
  async function ask(e: Event) {
    e.preventDefault();
    if (!target || text.trim().length < 2) return;
    asking = true;
    askError = null;
    try {
      asked = await suggestByText(await contentApi(), target, cart.map(({ key, kind, title }) => ({ key, kind, title })), text);
    } catch (err) {
      asked = [];
      askError = (err as Error).message;
    } finally {
      asking = false;
    }
  }
</script>

{#snippet card(s: Suggestion, i: number)}
  <button class="sg fx" style:animation-delay="{i * 60}ms" onclick={() => add(s)} aria-label="Добавить {s.title}">
    <span class="ic">{#if s.icon}<img src={s.icon} alt="" width="40" height="40" loading="lazy" decoding="async" />{:else}<Icon name="puzzle" size={22} />{/if}</span>
    <b>{s.title}</b>
    <span class="why">{#each s.why.slice(0, 2) as w (w.label)}<span class="w"><Icon name={w.icon} size={12} />{w.label}</span>{/each}</span>
    <span class="plus"><Icon name="plus" size={14} /></span>
  </button>
{/snippet}

{#if target && target.loader !== 'vanilla'}
  <FullPackPicker {target} {cart} onadd={(list) => list.forEach((it) => onadd(it))} {onbuild} />
{/if}

{#if target && target.loader !== 'vanilla' && (busy || shown.length || asked)}
  <section class="ais" aria-label="VORDA AI советует добавить">
    <div class="hd"><Icon name="ai" size={16} /><b>Добавить ещё</b></div>
    <div class="row scroll-x">
      {#if busy && !shown.length}
        {#each [0, 1, 2, 3] as k (k)}<span class="sg sk" style:animation-delay="{k * 90}ms"></span>{/each}
      {:else}
        {#each shown as s, i (s.key)}{@render card(s, i)}{/each}
      {/if}
    </div>
    <details class="own">
      <summary>Попросить своими словами</summary>
      <form onsubmit={ask}>
        <input class="input" bind:value={text} maxlength="80" placeholder="Рюкзаки, пещеры…" aria-label="Что добавить" />
        <button class="btn sm fx" disabled={asking || text.trim().length < 2}>{asking ? 'Ищу…' : 'Найти'}</button>
      </form>
      {#if text.trim().length >= 2}<p class="muted small">{understood.length ? `Ищу: ${understood.join(', ')}` : 'Не понял слова — напиши тему («рюкзаки», «драконы») или название мода.'}</p>{/if}
      {#if asked}
        {#if asked.filter((s) => !cart.some((c) => c.key === s.key)).length}
          <div class="row scroll-x">{#each asked.filter((s) => !cart.some((c) => c.key === s.key)) as s, i (s.key)}{@render card(s, i)}{/each}</div>
        {:else}<p class="muted small">{askError ?? (understood.length ? `По запросу «${understood.join(', ')}» под Minecraft ${target.minecraft} ${target.loader} ничего нового не нашлось — попробуй другие слова.` : 'Не понял запрос — напиши по-другому.')}</p>{/if}
      {/if}
    </details>
  </section>
{/if}

<style>
  .ais {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r2);
    border: 1px solid var(--ac-line);
    background: linear-gradient(180deg, var(--ac-soft), transparent 70%);
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ac);
  }
  .hd b {
    color: #fff;
  }
  .row {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding-bottom: 4px;
    scrollbar-width: thin;
  }
  .sg {
    position: relative;
    flex: none;
    display: grid;
    justify-items: start;
    align-content: start;
    gap: 6px;
    width: 150px;
    min-height: 118px;
    padding: 10px;
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--fill);
    color: inherit;
    text-align: left;
    cursor: pointer;
    animation: pop var(--t-el) var(--ease-in) both;
    transition: transform var(--t-el), border-color var(--t-el);
  }
  .sg:hover {
    transform: translateY(-2px);
    border-color: var(--ac-line);
  }
  .sg.sk {
    cursor: default;
    animation: pulse 1.4s infinite;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 10px;
    overflow: hidden;
    background: var(--fill-2);
    color: var(--ac);
  }
  .ic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    image-rendering: pixelated;
  }
  .sg b {
    font-size: 13px;
    line-height: 1.2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .why {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .w {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 2px 6px;
    border-radius: 999px;
    background: var(--fill-2);
    font-size: 11px;
    color: var(--ink-2);
  }
  .plus {
    position: absolute;
    top: 8px;
    right: 8px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--ac);
    color: #111;
    transition: transform var(--t-el);
  }
  .sg:hover .plus {
    transform: scale(1.12);
  }
  .own summary {
    cursor: pointer;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .own form {
    display: flex;
    gap: 8px;
    margin: 8px 0;
  }
  .own .input {
    flex: 1;
  }
</style>
