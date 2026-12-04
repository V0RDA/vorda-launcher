<script lang="ts" module>
  export type MenuAct = 'chat' | 'invite' | 'ask' | 'watch' | 'call' | 'gift' | 'report';
</script>

<script lang="ts">
  // Меню друга «⋯» (и по нажатию на голову в «Не в сети»): написать, позвать, попросить приглашение, подарить,
  // избранное, свои группы, жалоба/удаление. Окно — у кнопки, закрывается по Esc и щелчку мимо.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import Avatar from '../components/Avatar.svelte';
  import type { Friend } from '../bridge';
  import { relTime } from '../logic/text';
  import { friendsHub } from './hub.svelte';
  import { activityText } from './list';

  let {
    f,
    anchor,
    canWatch = null,
    onact,
    onclose,
  }: { f: Friend; anchor: HTMLElement; canWatch?: 'open' | 'ask' | null; onact: (a: MenuAct) => void; onclose: () => void } = $props();

  let el = $state<HTMLDivElement | null>(null);
  let pos = $state({ x: 0, y: 0 });
  $effect(() => {
    const r = anchor.getBoundingClientRect();
    const w = 260, h = el?.offsetHeight ?? 360;
    const x = Math.min(window.innerWidth - w - 12, Math.max(12, r.right - w));
    const below = r.bottom + 6 + h < window.innerHeight - 12;
    pos = { x, y: below ? r.bottom + 6 : Math.max(12, r.top - 6 - h) };
    el?.querySelector<HTMLButtonElement>('button')?.focus({ preventScroll: true });
  });
  $effect(() => {
    const a = anchor;
    const down = (e: PointerEvent) => {
      if (el && !el.contains(e.target as Node) && !a.contains(e.target as Node)) onclose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        const back = anchor; // после onclose() меню уже снято — якорь берём заранее
        onclose();
        back.focus?.();
      }
    };
    const t = setTimeout(() => window.addEventListener('pointerdown', down), 0);
    window.addEventListener('keydown', key, true);
    return () => {
      clearTimeout(t);
      window.removeEventListener('pointerdown', down);
      window.removeEventListener('keydown', key, true);
    };
  });
  const fav = $derived(friendsHub.favs.has(f.id));
  type Item = { a: MenuAct; icon: IconName; label: string; off?: boolean };
  const items = $derived.by(() => {
    const asked = friendsHub.askedRecently(f.id);
    const out: Item[] = [{ a: 'chat', icon: 'message', label: 'Написать' }];
    if (f.presence === 'playing') out.push({ a: 'ask', icon: 'send', label: asked ? 'Попросили приглашение' : 'Попросить приглашение', off: asked });
    if (f.presence !== 'offline') out.push({ a: 'invite', icon: 'plus', label: 'Позвать к себе' });
    if (canWatch) out.push({ a: 'watch', icon: 'eye', label: canWatch === 'ask' ? 'Попросить показать игру' : 'Смотреть игру' });
    if (f.presence !== 'offline') out.push({ a: 'call', icon: 'phone', label: 'Позвонить' });
    out.push({ a: 'gift', icon: 'gift', label: 'Подарить' });
    return out;
  });
  function toggleGroup(id: string) {
    const g = friendsHub.groups.find((x) => x.id === id);
    if (!g) return;
    friendsHub.saveGroup({ ...g, members: g.members.includes(f.id) ? g.members.filter((x) => x !== f.id) : [...g.members, f.id] });
  }
</script>

<div class="fm panel" bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px" role="menu" aria-label="Действия с {f.nick}">
  <div class="mh">
    <Avatar id={f.avatar} src={f.avatarUrl ?? null} user={f.id} size={36} ring={f.presence === 'offline' ? null : f.presence === 'away' ? 'warn' : 'ok'} />
    <div><b>{f.nick}</b><span>{f.presence === 'offline' ? (f.lastSeen ? `был ${relTime(f.lastSeen)}` : 'не в сети') : activityText(f)}</span></div>
  </div>
  {#each items as it (it.a)}
    <button role="menuitem" disabled={it.off} onclick={() => onact(it.a)}><Icon name={it.icon} size={16} />{it.label}</button>
  {/each}
  <div class="sep"></div>
  <button role="menuitemcheckbox" aria-checked={fav} onclick={() => friendsHub.toggleFav(f.id)}><Icon name="star" size={16} />{fav ? 'Убрать из избранных' : 'В избранные'}</button>
  {#each friendsHub.groups as g (g.id)}
    {@const on = g.members.includes(f.id)}
    <button role="menuitemcheckbox" aria-checked={on} class="gi" onclick={() => toggleGroup(g.id)}><span class="ck" class:on>{#if on}<Icon name="check" size={12} />{/if}</span>{g.name}</button>
  {/each}
  <div class="sep"></div>
  <button role="menuitem" class="bad" onclick={() => onact('report')}><Icon name="flag" size={16} />Пожаловаться или удалить…</button>
</div>

<style>
  .fm {
    position: fixed;
    z-index: var(--z-sheet, 60);
    width: 260px;
    max-height: calc(100vh - 24px);
    overflow-y: auto;
    padding: 6px;
    border-radius: 14px;
    background: var(--glass-solid, #11131a);
    box-shadow:
      0 18px 40px -12px rgba(0, 0, 0, 0.8),
      inset 0 0 0 1px var(--line-2);
    animation: fmin 0.16s var(--ease-in, ease-out) both;
  }
  @keyframes fmin {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
  }
  .mh {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px 10px;
  }
  .mh div {
    display: grid;
    min-width: 0;
  }
  .mh b {
    font-size: 14px;
  }
  .mh span {
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--ink-2);
    font: inherit;
    font-size: 13.5px;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }
  button:hover:not(:disabled),
  button:focus-visible {
    background: var(--fill);
    color: var(--ink);
    outline: none;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .bad:hover {
    color: #ffb3b3;
  }
  .sep {
    height: 1px;
    margin: 5px 6px;
    background: var(--line);
  }
  .ck {
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
  }
  .ck.on {
    background: var(--ac);
    color: var(--ac-ink);
    box-shadow: none;
  }
</style>
