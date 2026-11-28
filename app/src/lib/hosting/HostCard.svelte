<script lang="ts">
  // L15. Карточка сервера в списке «Мои серверы»: рисунок-блок с лампочками по состоянию, статус, адрес в один клик,
  // игроки и сколько игры хватит, «Разбудить / Усыпить» прямо отсюда, клик по карточке — экран сервера.
  import Icon from '../icons/Icon.svelte';
  import HostArt from './HostArt.svelte';
  import { call, type HostServer } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { hoursText, statusOf } from './logic';

  let { s, k = 0, onopen, onchange, onshort }: { s: HostServer; k?: number; onopen: () => void; onchange: (s: HostServer) => void; onshort: (need: number) => void } = $props();
  const st = $derived(statusOf(s));
  const on = $derived(s.state === 'running' || s.state === 'starting');
  let busy = $state(false);

  async function toggle() {
    busy = true;
    const r = await call(on ? 'hosting_stop' : 'hosting_start', { id: s.id }).catch((x) => ({ ok: false as const, message: String(x?.message ?? x), code: 'error' as const }));
    busy = false;
    if (r.ok) {
      onchange(r.value);
      sfx(on ? 'sleep' : 'wake');
    } else if ('code' in r && r.code === 'short') {
      onshort(Math.ceil(s.perHour));
      toasts.error('Не хватает вордов', r.message);
    } else toasts.error(on ? 'Сервер не уснул' : 'Сервер не проснулся', r.message);
  }
  async function copy() {
    if (!s.address) return;
    await navigator.clipboard?.writeText(s.address).catch(() => {});
    sfx('copy');
    toasts.ok('Адрес скопирован', `${s.address} — в Minecraft: «Сетевая игра» → «По адресу».`);
  }
</script>

<article class="hc panel t-{st.tone}" style:animation-delay="{k * 60}ms" aria-label="Сервер {s.name}">
  <button class="art" onclick={onopen} tabindex="-1" aria-hidden="true"><HostArt tone={st.tone} size={64} /></button>
  <div class="body">
    <header>
      <h3 class="disp"><button class="nm" onclick={onopen}>{s.name}</button></h3>
      <span class="tag {st.tone === 'idle' ? '' : st.tone}"><span class="dot {st.tone === 'idle' ? '' : st.tone}"></span>{st.label}</span>
    </header>
    <span class="muted meta">«{s.plan.name}» · {s.plan.ram} ГБ · {s.minecraft ? `Minecraft ${s.minecraft}` : 'Minecraft'}{s.packName ? ` · ${s.packName}` : ''}</span>
    <div class="facts">
      {#if s.state === 'running'}<span><Icon name="user" size={14} />{s.players} из {s.plan.players}</span>{/if}
      <span title="Сколько игры хватит на балансе"><Icon name="clock" size={14} />≈ {hoursText(s.playMinutes)}</span>
      {#if s.address}<button class="addr" onclick={copy} title="Скопировать адрес"><Icon name="copy" size={13} /><span class="mono">{s.address}</span></button>{/if}
    </div>
  </div>
  <div class="acts">
    {#if s.state === 'sleeping' || on}
      <button class="btn sm fx" class:primary={!on} disabled={busy} onclick={toggle}><Icon name={on ? 'sleep' : 'play'} size={15} />{busy ? '…' : on ? 'Усыпить' : 'Разбудить'}</button>
    {/if}
    <button class="btn sm ghost fx" onclick={onopen}>Открыть<Icon name="next" size={15} /></button>
  </div>
</article>

<style>
  .hc {
    --tc: var(--ok);
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 16px;
    border-radius: 16px;
    transition:
      transform var(--t-el) var(--ease),
      border-color var(--t-el);
    animation: pop 0.35s var(--ease) both;
  }
  .hc:hover {
    transform: translateY(-2px);
    border-color: var(--line-2);
  }
  .t-warn {
    --tc: var(--warn);
  }
  .t-bad {
    --tc: var(--bad);
  }
  .t-idle {
    --tc: var(--ink-4);
  }
  .art {
    display: grid;
    place-items: center;
    width: 76px;
    height: 76px;
    border-radius: 14px;
    background: radial-gradient(circle at 50% 60%, color-mix(in srgb, var(--tc) 18%, transparent), transparent 70%), var(--fill);
    flex: none;
  }
  .body {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 4px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .nm {
    font: inherit;
    color: inherit;
    text-align: left;
  }
  .nm:hover {
    text-decoration: underline;
  }
  h3 {
    min-width: 0;
    font-size: 17px;
    font-weight: 800;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    font-size: 12.5px;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 14px;
    margin-top: 2px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .facts span,
  .addr {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .addr {
    padding: 2px 8px;
    border-radius: 8px;
    background: var(--fill);
    color: var(--ink-2);
    font-size: 12.5px;
  }
  .addr:hover {
    background: var(--fill-2);
    color: var(--ink);
  }
  .acts {
    display: flex;
    gap: 6px;
    flex: none;
  }
  @media (max-width: 720px) {
    .hc {
      flex-wrap: wrap;
    }
  }
</style>
