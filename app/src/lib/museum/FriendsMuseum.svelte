<script lang="ts">
  // «Музей друзей» на главной: свежие постройки друзей (нет — популярные у всех). Пусто — блок не показывается.
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Ribbon from '../components/Ribbon.svelte';
  import Thumb from './Thumb.svelte';
  import BuildSheet from './BuildSheet.svelte';
  import { museum, type Card } from './api';
  import { openBuild } from './thumbs';
  import { friendsHub } from '../friends/hub.svelte';
  import { go } from '../state/router.svelte';

  let items = $state<Card[]>([]);
  let label = $state('Музей друзей');
  let open = $state<string | null>(null);

  async function refresh() {
    try {
      const friends = await museum.friends();
      if (friends.length) {
        items = friends.slice(0, 12);
        label = 'Музей друзей';
        return;
      }
      items = (await museum.popular()).slice(0, 12);
      label = 'Популярное в музее';
    } catch {
      items = [];
    }
  }
  $effect(() => {
    untrack(() => void refresh());
  });
</script>

{#if items.length}
  <div class="row">
    <div class="lbl">{label} <span class="muted">· {items.length}</span>
      <button class="all fx" onclick={() => go({ name: 'museum' })}>Весь Музей<Icon name="next" size={14} /></button>
    </div>
    <Ribbon {label}>
      {#snippet children(track)}
        <div class="car" use:track role="list" aria-label={label}>
          {#each items as c (c.id)}
            <div class="tile" role="listitem">
              <button class="open fx" onclick={() => (open = c.id)} aria-label="{c.title} от {c.author.nickname}">
                <Thumb key={c.id} load={() => openBuild(c.id)} alt="" />
                <span class="tt">
                  <b>{c.title}</b>
                  <span class="muted">{c.author.nickname} · <Icon name="heart" size={12} />{c.likes}</span>
                </span>
              </button>
              {#if c.hosting}
                <!-- 04.12 (правило владельца): к другу в мир — только по приглашению -->
                <button class="go fx" onclick={() => friendsHub.askInvite({ id: c.author.id, nick: c.author.nickname, avatar: 'traveler' })} title="Мир {c.author.nickname} открыт — попроси позвать тебя">
                  <Icon name="send" size={14} />Попросить
                </button>
              {/if}
            </div>
          {/each}
        </div>
      {/snippet}
    </Ribbon>
  </div>
{/if}

{#if open}<BuildSheet source={{ kind: 'site', id: open }} onclose={() => (open = null)} onchange={refresh} />{/if}

<style>
  .row {
    display: grid;
    gap: 8px;
  }
  .car {
    display: flex;
    gap: 12px;
    padding: 6px 24px 6px 4px;
    margin-left: -4px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .lbl {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .all {
    margin-left: auto;
    margin-right: 24px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ac);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  .tile {
    position: relative;
    flex: 0 0 200px;
    border-radius: var(--r2);
    overflow: hidden;
    background: var(--fill);
  }
  .open {
    display: grid;
    width: 100%;
    text-align: left;
  }
  .open:hover {
    background: var(--fill-2);
  }
  .tt {
    display: grid;
    gap: 2px;
    padding: 8px 10px 10px;
  }
  .tt b {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tt .muted {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
  }
  .go {
    position: absolute;
    top: 8px;
    right: 8px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 10px;
    border-radius: 999px;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 12px;
    font-weight: 700;
  }
</style>
