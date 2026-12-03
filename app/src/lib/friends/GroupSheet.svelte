<script lang="ts">
  // Своя группа друзей («Школа», «Северяне»…): название и кто в ней. Видишь только ты — хранится в лаунчере.
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Sheet from '../components/Sheet.svelte';
  import type { Friend } from '../bridge';
  import { friendsHub } from './hub.svelte';
  import type { FriendGroup } from './list';

  let { friends, group, onclose }: { friends: Friend[]; group: FriendGroup | null; onclose: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(group?.name ?? '');
  // svelte-ignore state_referenced_locally
  let picked = $state<Set<string>>(new Set(group?.members ?? []));
  let q = $state('');
  const shown = $derived(
    friends
      .filter((f) => !q.trim() || f.nick.toLowerCase().includes(q.trim().toLowerCase()))
      .sort((a, b) => Number(picked.has(b.id)) - Number(picked.has(a.id)) || a.nick.localeCompare(b.nick))
      .slice(0, 120),
  );
  function toggle(id: string) {
    const n = new Set(picked);
    if (n.has(id)) n.delete(id);
    else n.add(id);
    picked = n;
  }
  function save(e: Event) {
    e.preventDefault();
    friendsHub.saveGroup({ id: group?.id ?? 'g' + Date.now().toString(36), name, members: [...picked] });
    onclose();
  }
  let sure = $state(false);
  function drop() {
    if (!group) return;
    if (!sure) return void (sure = true);
    friendsHub.dropGroup(group.id);
    onclose();
  }
</script>

<Sheet title={group ? `Группа «${group.name}»` : 'Новая группа'} {onclose} width={420}>
  <form class="gs" onsubmit={save}>
    <input class="input" bind:value={name} placeholder="Название: Школа, Северяне, Стримеры…" maxlength="24" aria-label="Название группы" />
    <p class="muted">Группы видишь только ты. Один друг может быть в нескольких.</p>
    <label class="srch"><Icon name="search" size={15} /><input bind:value={q} placeholder="Найти друга" aria-label="Найти друга" /></label>
    <div class="pick">
      {#each shown as f (f.id)}
        <button type="button" class="pi" class:on={picked.has(f.id)} aria-pressed={picked.has(f.id)} onclick={() => toggle(f.id)}>
          <Avatar id={f.avatar} src={f.avatarUrl ?? null} user={f.id} size={28} /><b>{f.nick}</b><span class="ck">{#if picked.has(f.id)}<Icon name="check" size={13} />{/if}</span>
        </button>
      {/each}
    </div>
    <div class="row">
      {#if group}<button type="button" class="btn sm danger fx" onclick={drop}>{sure ? 'Точно удалить?' : 'Удалить группу'}</button>{/if}
      <span class="grow"></span>
      <button class="btn sm primary fx" disabled={!name.trim()}><Icon name="check" size={15} />Сохранить · {picked.size}</button>
    </div>
  </form>
</Sheet>

<style>
  .gs {
    display: grid;
    gap: 10px;
  }
  .srch {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 10px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ink-3);
  }
  .srch input {
    flex: 1;
    border: 0;
    outline: none;
    background: none;
    color: var(--ink);
    font: inherit;
  }
  .pick {
    display: grid;
    gap: 2px;
    max-height: 320px;
    overflow-y: auto;
  }
  .pi {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 8px;
    border: 0;
    border-radius: 10px;
    background: none;
    color: var(--ink-2);
    font: inherit;
    cursor: pointer;
  }
  .pi:hover {
    background: var(--fill);
  }
  .pi b {
    flex: 1;
    text-align: left;
    font-weight: 650;
  }
  .ck {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
  }
  .pi.on .ck {
    background: var(--ac);
    color: var(--ac-ink);
    box-shadow: none;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 6px;
  }
  .grow {
    flex: 1;
  }
</style>
