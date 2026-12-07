<script lang="ts">
  // Приглашения в Студию друга — во «Входящих» над списком друзей. Опрос сайта раз в 15 с, пока страница открыта;
  // раздел на сайте выключен (404) — спрашиваем раз в 5 минут. В браузерном превью сайта нет — пусто.
  import { isTauri } from '$lib/bridge';
  import DuoInviteCard from './DuoInviteCard.svelte';
  import type { Step } from './guest';
  import type { DuoInvite } from './net';

  let items = $state<DuoInvite[]>([]);
  let steps = $state<Record<string, Step>>({});

  $effect(() => {
    if (!isTauri) return;
    let stop = false;
    let timer: ReturnType<typeof setTimeout>;
    const tick = async () => {
      let ok = true;
      try {
        const { duoInbox } = await import('./net');
        const got = await duoInbox();
        // принятое и то, что сейчас входит, не прячем, пока не закончили
        items = [...got, ...items.filter((x) => steps[x.id] && !got.some((g) => g.id === x.id) && steps[x.id].phase !== 'done')];
      } catch {
        ok = false;
      }
      if (!stop) timer = setTimeout(tick, ok ? 15_000 : 300_000);
    };
    void tick();
    return () => {
      stop = true;
      clearTimeout(timer);
    };
  });

  async function accept(inv: DuoInvite) {
    const { joinStudio } = await import('./guest');
    await joinStudio(inv, (s) => {
      steps = { ...steps, [inv.id]: s };
      if (s.phase === 'done') setTimeout(() => (items = items.filter((x) => x.id !== inv.id)), 2500);
    });
  }

  async function decline(inv: DuoInvite) {
    items = items.filter((x) => x.id !== inv.id);
    const { declineInvite } = await import('./net');
    await declineInvite(inv.id);
  }
</script>

{#if items.length}
  <div class="duo-inbox">
    {#each items as inv (inv.id)}
      <DuoInviteCard from={inv.from} packName={inv.pack.name} step={steps[inv.id] ?? null} onaccept={() => accept(inv)} ondecline={() => decline(inv)} />
    {/each}
  </div>
{/if}

<style>
  .duo-inbox {
    display: grid;
    gap: 8px;
    margin-bottom: 12px;
  }
</style>
