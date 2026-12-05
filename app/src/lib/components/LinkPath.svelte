<script lang="ts">
  // 05.12, VORDA Link «напрямую» (ядро: link/direct.rs, link_direct_status): как идёт игра с другом — напрямую между
  // компьютерами или через сервер VORDA — и пинг. Гостю — своя строка, хосту — кто из друзей напрямую.
  // Опрос раз в 5 с, только пока строка на экране; пусто (не в мире друга, мир не открыт) — ничего не рисуем.
  import { call, type LinkDirectStatus } from '../bridge';

  let { compact = false }: { compact?: boolean } = $props();
  let s = $state.raw<LinkDirectStatus | null>(null);

  $effect(() => {
    let alive = true;
    const load = () => call('link_direct_status').then((v) => alive && (s = v)).catch(() => {});
    void load();
    const t = setInterval(load, 5000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  });

  const ms = (v: number | null | undefined) => (typeof v === 'number' && v > 0 ? `${v} мс` : '');
  const guest = $derived(s?.guest ?? null);
  const hosts = $derived(s?.host ?? []);
</script>

{#if guest}
  <p class="lp {guest.path}" class:compact title={guest.path === 'direct' ? 'Игра идёт напрямую между вашими компьютерами, без сервера VORDA посередине' : 'Напрямую не вышло (так бывает за некоторыми роутерами) — игра идёт через сервер VORDA'}>
    <i aria-hidden="true"></i>
    {#if guest.path === 'direct'}
      <b>Напрямую</b>{#if ms(guest.ms)}<span class="mono">{ms(guest.ms)}</span>{/if}
    {:else}
      <b>Через сервер VORDA</b>{#if ms(guest.relay_ms)}<span class="mono">до сервера {ms(guest.relay_ms)}</span>{/if}
    {/if}
  </p>
{/if}
{#if hosts.length}
  <p class="lp direct" class:compact>
    <i aria-hidden="true"></i>
    <b>Напрямую</b>
    <span>{hosts.map((h) => `${h.nick ?? 'друг'}${ms(h.ms) ? ' · ' + ms(h.ms) : ''}`).join(', ')}</span>
  </p>
{/if}

<style>
  .lp {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 0 0;
    font-size: 13px;
    color: var(--text-2, rgba(255, 255, 255, 0.72));
  }
  .lp.compact {
    font-size: 12px;
  }
  .lp i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: none;
    background: var(--warn, #e0a94a);
  }
  .lp.direct i {
    background: var(--ok, #5ad18a);
  }
  .lp b {
    font-weight: 600;
    color: var(--text-1, #fff);
  }
  .mono {
    font-variant-numeric: tabular-nums;
  }
</style>
