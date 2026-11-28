<script lang="ts" module>
  import type { IconName } from '../icons/icons';
  export type DropItem = { value: string | null; label: string; icon?: IconName; hint?: string; tone?: string };
  export type DropGroup = { label?: string; items: DropItem[] };
</script>

<script lang="ts">
  // Свой выпадающий список вместо нативного <select> (22.11, L4): группы, поиск, значки, клавиатура.
  // Открытие и выбор — только transform/opacity; на «Для слабых ПК» без тени и анимаций.
  import { tick } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { sfx } from '../sound/audio';

  let {
    value = $bindable(null),
    groups,
    label,
    icon,
    search = false,
    searchHint = 'Найти…',
    onchange,
  }: {
    value?: string | null;
    groups: DropGroup[];
    /** Подпись для экранного диктора */
    label: string;
    /** Значок на кнопке, если у выбранного пункта нет своего */
    icon?: IconName;
    search?: boolean;
    searchHint?: string;
    onchange?: (v: string | null) => void;
  } = $props();

  const uid = 'dd' + Math.random().toString(36).slice(2, 8);
  let open = $state(false);
  let up = $state(false);
  let q = $state('');
  let active = $state(0);
  let root: HTMLDivElement = $state()!;
  let btn: HTMLButtonElement = $state()!;
  let listEl: HTMLDivElement | undefined = $state();
  let qEl: HTMLInputElement | undefined = $state();

  const all = $derived(groups.flatMap((g) => g.items));
  const current = $derived(all.find((i) => i.value === value) ?? all[0]);
  const shown = $derived.by(() => {
    const t = q.trim().toLowerCase();
    if (!t) return groups;
    return groups.map((g) => ({ ...g, items: g.items.filter((i) => i.value !== null && i.label.toLowerCase().includes(t)) })).filter((g) => g.items.length);
  });
  /** Плоский список видимых пунктов — для стрелок */
  const flat = $derived(shown.flatMap((g) => g.items));

  async function show() {
    if (open) return;
    // Вниз, если хватает места до низа ближайшей прокрутки; иначе вверх
    const r = btn.getBoundingClientRect();
    const box = (btn.closest('.scroll') as HTMLElement | null)?.getBoundingClientRect() ?? { top: 0, bottom: innerHeight };
    up = box.bottom - r.bottom < 260 && r.top - box.top > box.bottom - r.bottom;
    open = true;
    sfx('open');
    active = Math.max(0, flat.findIndex((i) => i.value === value));
    await tick();
    if (search) qEl?.focus();
    else listEl?.focus();
    scrollToActive();
  }
  function hide(focusBtn = true) {
    if (!open) return;
    open = false;
    q = '';
    if (focusBtn) btn?.focus();
  }
  function pick(i: DropItem) {
    const changed = i.value !== value;
    value = i.value;
    sfx(changed ? 'select' : 'close');
    hide();
    if (changed) onchange?.(i.value);
  }
  function scrollToActive() {
    listEl?.querySelector<HTMLElement>(`#${uid}-${active}`)?.scrollIntoView({ block: 'nearest' });
  }
  function key(e: KeyboardEvent) {
    if (!open) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        e.stopPropagation();
        void show();
      }
      return;
    }
    const n = flat.length;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation(); // Esc закрывает список, а не уводит назад со страницы
      hide();
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      e.stopPropagation();
      if (!n) return;
      active = (active + (e.key === 'ArrowDown' ? 1 : -1) + n) % n;
      sfx('move');
      scrollToActive();
    } else if (e.key === 'Home' || e.key === 'End') {
      if (e.target === qEl) return;
      e.preventDefault();
      active = e.key === 'Home' ? 0 : n - 1;
      scrollToActive();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      if (flat[active]) pick(flat[active]);
    } else if (e.key === 'Tab') {
      hide(false);
    }
  }
  $effect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      if (!root.contains(e.target as Node)) hide(false);
    };
    window.addEventListener('pointerdown', away, true);
    return () => window.removeEventListener('pointerdown', away, true);
  });
  // Поиск сбрасывает подсветку на первый найденный
  $effect(() => {
    q;
    active = 0;
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="dd" class:open bind:this={root} onkeydown={key}>
  <button
    bind:this={btn}
    type="button"
    class="dd-btn fx tight"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={uid}
    aria-label="{label}: {current?.label ?? ''}"
    onclick={() => (open ? hide() : void show())}
  >
    {#if current?.icon ?? icon}<span class="ico" style:color={current?.tone}><Icon name={(current?.icon ?? icon)!} size={18} /></span>{/if}
    <span class="cur">{current?.label ?? ''}</span>
    <span class="chev"><Icon name="down" size={16} /></span>
  </button>

  {#if open}
    <div class="pop" class:up role="presentation">
      {#if search}
        <label class="q">
          <Icon name="search" size={16} />
          <input bind:this={qEl} bind:value={q} type="text" placeholder={searchHint} aria-label="Поиск: {label}" aria-controls={uid} aria-activedescendant={flat[active] ? `${uid}-${active}` : undefined} />
        </label>
      {/if}
      <div bind:this={listEl} id={uid} class="list scroll" role="listbox" tabindex="-1" aria-label={label} aria-activedescendant={flat[active] ? `${uid}-${active}` : undefined}>
        {#each shown as g, gi (g.label ?? gi)}
          {#if g.label}<div class="gl" role="presentation">{g.label}</div>{/if}
          {#each g.items as it (it.value ?? '∅')}
            {@const idx = flat.indexOf(it)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div
              id="{uid}-{idx}"
              class="opt"
              class:act={idx === active}
              class:sel={it.value === value}
              role="option"
              tabindex="-1"
              aria-selected={it.value === value}
              onclick={() => pick(it)}
              onpointermove={() => (active = idx)}
            >
              {#if it.icon}<span class="ico" style:color={it.tone}><Icon name={it.icon} size={18} /></span>{/if}
              <span class="tx"><b>{it.label}</b>{#if it.hint}<small>{it.hint}</small>{/if}</span>
              <span class="ok"><Icon name="check" size={16} /></span>
            </div>
          {/each}
        {:else}
          <div class="none">Ничего не нашлось</div>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .dd {
    position: relative;
  }
  .dd-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 40px;
    padding: 0 10px 0 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    font-weight: 650;
    transition:
      background-color var(--t-el),
      border-color var(--t-el);
  }
  .dd-btn:hover {
    background: rgba(255, 255, 255, 0.08);
    border-color: var(--line-2);
  }
  .open .dd-btn {
    border-color: var(--ac-line);
    background: rgba(255, 255, 255, 0.08);
  }
  .ico {
    display: grid;
    place-items: center;
    color: var(--ac);
  }
  .cur {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chev {
    color: var(--ink-3);
    transition: transform var(--t-el) var(--ease);
  }
  .open .chev {
    transform: rotate(180deg);
  }

  .pop {
    position: absolute;
    z-index: 20;
    left: 0;
    right: 0;
    top: calc(100% + 6px);
    min-width: 200px;
    padding: 6px;
    border-radius: var(--r2);
    background: #12131b;
    border: 1px solid var(--line-2);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
    transform-origin: top center;
    animation: dd-in 170ms var(--ease-in) both;
  }
  .pop.up {
    top: auto;
    bottom: calc(100% + 6px);
    transform-origin: bottom center;
    animation-name: dd-up;
  }
  @keyframes dd-in {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.97);
    }
  }
  @keyframes dd-up {
    from {
      opacity: 0;
      transform: translateY(6px) scale(0.97);
    }
  }
  .q {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 10px;
    margin-bottom: 4px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    color: var(--ink-3);
  }
  .q input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    background: none;
    color: var(--ink);
  }
  .q input::placeholder {
    color: var(--ink-4);
  }
  .list {
    max-height: 264px;
    display: grid;
    gap: 1px;
  }
  .list:focus {
    outline: none;
  }
  .gl {
    padding: 8px 10px 4px;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-4);
  }
  .gl:not(:first-child) {
    margin-top: 4px;
    border-top: 1px solid var(--line);
  }
  .opt {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 34px;
    padding: 5px 10px 5px 12px;
    border-radius: 7px;
    cursor: pointer;
    color: var(--ink-2);
    transition: background-color var(--t-micro);
  }
  /* Выбранный пункт — акцентная полоска слева и галочка */
  .opt::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 7px;
    bottom: 7px;
    width: 3px;
    border-radius: 2px;
    background: var(--ac);
    transform: scaleY(0);
    transition: transform var(--t-el) var(--ease);
  }
  .opt.act {
    background: var(--fill-2);
    color: #fff;
  }
  .opt.sel {
    color: #fff;
  }
  .opt.sel::before {
    transform: none;
  }
  .opt .ico {
    color: var(--ink-3);
  }
  .opt.sel .ico,
  .opt.act .ico {
    color: var(--ac);
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .tx b {
    font-weight: 650;
  }
  .tx small {
    font-size: 11.5px;
    color: var(--ink-4);
    line-height: 1.3;
  }
  .ok {
    color: var(--ac);
    opacity: 0;
    transform: scale(0.6);
    transition:
      opacity var(--t-micro),
      transform var(--t-el) var(--ease);
  }
  .opt.sel .ok {
    opacity: 1;
    transform: none;
  }
  .none {
    padding: 12px 10px;
    color: var(--ink-4);
    font-size: 13px;
  }
  :global(:root[data-gfx='low']) .pop {
    box-shadow: none;
    animation: none;
  }
</style>
