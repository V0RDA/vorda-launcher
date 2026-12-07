<script lang="ts">
  // Аватарки над объектом, который сейчас правит друг (квест на холсте, строка в списке, рецепт).
  //   <DuoMarks {slug} m="quests" scope={'chapter:' + chapter.id} id={quest.id} />
  import Avatar from '$lib/components/Avatar.svelte';
  import { duo } from './store.svelte';
  import { colorOf, marksBy } from './logic';
  import type { ModuleId } from './types';

  let { slug, m, scope, id, size = 20 }: { slug: string; m: ModuleId; scope?: string; id: string; size?: number } = $props();

  const s = $derived(duo.sessions[slug] ?? null);
  const who = $derived(s?.status === 'live' ? (marksBy(s.members, s.me.nick, m, scope).get(id) ?? []) : []);
</script>

{#if who.length}
  <span class="marks" title={who.map((x) => x.nick).join(', ') + ' — правит'}>
    {#each who as x (x.nick)}
      <span class="ring" style:--c={colorOf(x.nick)}><Avatar id={x.avatar} src={x.avatarUrl ?? null} {size} /></span>
    {/each}
  </span>
{/if}

<style>
  .marks {
    display: inline-flex;
    pointer-events: none;
  }
  .ring {
    display: inline-flex;
    border-radius: 30%;
    box-shadow: 0 0 0 2px var(--c), 0 2px 6px rgba(0, 0, 0, 0.5);
  }
  .ring + .ring {
    margin-left: -6px;
  }
</style>
