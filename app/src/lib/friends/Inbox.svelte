<script lang="ts">
  // «Входящие» над списком друзей (концепт «А»): приглашения в игру, просьбы позвать, заявки в друзья.
  // Висят сверху, пока не ответишь. Приглашение — тот же путь, что карточка InviteCard (invite_answer → acceptInvite).
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import { call, type FriendRef, type FriendRequest, type Invite } from '../bridge';
  import { app } from '../state/app.svelte';
  import { sfx } from '../sound/audio';
  import { friendsHub } from './hub.svelte';
  import { relTime } from '../logic/text';
  import DuoInbox from '../studio/duo/DuoInbox.svelte';

  let { reqs, onanswer, oncall }: { reqs: FriendRequest[]; onanswer: (r: FriendRequest, accept: boolean) => void; oncall: (f: FriendRef) => void } = $props();

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => {
      now = Date.now();
      friendsHub.prune(now);
    }, 1000);
    return () => clearInterval(t);
  });
  const invites = $derived(app.invites.filter((i) => i.expiresAt > now));
  const incoming = $derived(reqs.filter((r) => r.incoming));
  const outgoing = $derived(reqs.filter((r) => !r.incoming));
  const asks = $derived(friendsHub.asks);
  const total = $derived(invites.length + asks.length + (incoming.length ? 1 : 0));
  const mmss = (ms: number) => {
    const s = Math.max(0, Math.ceil(ms / 1000));
    return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
  };
  async function answer(i: Invite, accept: boolean) {
    app.dropInvite(i.id);
    await call('invite_answer', { id: i.id, accept }).catch(() => {});
    if (!accept) return sfx('back');
    sfx('select');
    void app.acceptInvite(i);
  }
</script>

<!-- Студия вдвоём: приглашения править сборку друга (lib/studio/duo) -->
<DuoInbox />
{#if total || outgoing.length}
  <section class="inbox" aria-label="Входящие">
    {#if total}
      <div class="ih"><span class="lbl ac">Входящие</span><span class="c mono">{total}</span><span class="grow"></span><span class="hint">висят сверху, пока не ответишь</span></div>
    {/if}
    {#each invites as i (i.id)}
      <div class="ib inv">
        <Avatar id={i.from.avatar} user={i.from.id} size={36} ring="ok" />
        <div class="t"><b>{i.from.nick}</b> зовёт играть · {i.packName}<span>{i.world ? `мир «${i.world}» · ` : ''}приглашение сгорит через <b class="mono">{mmss(i.expiresAt - now)}</b></span></div>
        <div class="a">
          <button class="btn xs primary fx tight" onclick={() => answer(i, true)}><Icon name="play" size={13} />Принять</button>
          <button class="ibtn sm" onclick={() => answer(i, false)} title="Отклонить" aria-label="Отклонить приглашение {i.from.nick}"><Icon name="x" size={15} /></button>
        </div>
      </div>
    {/each}
    {#each asks as a (a.from.id)}
      <div class="ib">
        <Avatar id={a.from.avatar} src={a.from.avatarUrl ?? null} user={a.from.id} size={36} />
        <div class="t"><b>{a.from.nick}</b> просит позвать его к тебе<span>{relTime(a.at, now)} · позовёшь — приглашение придёт ему сразу</span></div>
        <div class="a">
          <button class="btn xs glass fx tight" onclick={() => (oncall(a.from), friendsHub.answered(a.from.id))}><Icon name="plus" size={13} />Позвать</button>
          <button class="btn xs ghost fx tight" onclick={() => friendsHub.answered(a.from.id, true)}>Не сейчас</button>
        </div>
      </div>
    {/each}
    {#if incoming.length}
      <div class="ib">
        <span class="ico2" aria-hidden="true"><Icon name="userPlus" size={18} /></span>
        <div class="t"><b>Заявки в друзья · {incoming.length}</b><span>{incoming.map((r) => `${r.nick} — ${relTime(r.sentAt, now)}`).join(' · ')}</span></div>
        <div class="a rqs">
          {#each incoming.slice(0, 3) as r (r.id)}
            <span class="rq">
              <Avatar id={r.avatar} user={r.id} size={24} /><b>{r.nick}</b>
              <button class="ibtn xs y" onclick={() => onanswer(r, true)} title="Принять" aria-label="Принять заявку {r.nick}"><Icon name="check" size={15} /></button>
              <button class="ibtn xs" onclick={() => onanswer(r, false)} title="Отклонить" aria-label="Отклонить заявку {r.nick}"><Icon name="x" size={14} /></button>
            </span>
          {/each}
        </div>
      </div>
      {#if incoming.length > 3}
        <div class="rest">
          {#each incoming.slice(3) as r (r.id)}
            <span class="rq"><Avatar id={r.avatar} user={r.id} size={24} /><b>{r.nick}</b><button class="ibtn xs y" onclick={() => onanswer(r, true)} aria-label="Принять заявку {r.nick}"><Icon name="check" size={15} /></button><button class="ibtn xs" onclick={() => onanswer(r, false)} aria-label="Отклонить заявку {r.nick}"><Icon name="x" size={14} /></button></span>
          {/each}
        </div>
      {/if}
    {/if}
    {#if outgoing.length}
      <div class="out">
        <span>Ждут ответа:</span>
        {#each outgoing as r (r.id)}<span class="oq">{r.nick}<button onclick={() => onanswer(r, false)} title="Отменить заявку" aria-label="Отменить заявку {r.nick}"><Icon name="x" size={12} /></button></span>{/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .inbox {
    flex: none;
    margin: 0 28px 8px;
    border-radius: 14px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    overflow: hidden;
    animation: ibin var(--t-panel, 0.32s) var(--ease-in, ease-out) both;
  }
  @keyframes ibin {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  .ih {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 12px 0 14px;
  }
  .lbl.ac {
    color: var(--ac);
  }
  .ih .c {
    font-size: 12px;
    color: var(--ink-4);
  }
  .grow {
    flex: 1;
  }
  .hint {
    font-size: 12px;
    color: var(--ink-4);
  }
  .ib {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
    min-height: 54px;
    padding: 6px 10px 6px 14px;
    border-top: 1px solid var(--line);
  }
  .ih + .ib {
    border-top-color: transparent;
  }
  .ib.inv {
    background: linear-gradient(90deg, color-mix(in srgb, var(--ac) 12%, transparent), transparent 55%);
  }
  .t {
    min-width: 0;
    font-size: 13.5px;
    line-height: 1.35;
  }
  .t > b {
    font-weight: 750;
  }
  .t > span {
    display: block;
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .t span b {
    color: var(--ink);
    font-weight: 650;
  }
  .a {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .ico2 {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ink-2);
  }
  .rq {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 3px 3px 4px;
    border-radius: 99px;
    background: var(--fill);
    font-size: 12.5px;
  }
  .rq b {
    font-weight: 700;
  }
  .rest {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 0 10px 10px 62px;
  }
  .btn.xs {
    height: 30px;
    padding: 0 11px;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    border-radius: 9px;
  }
  .ibtn.sm {
    width: 32px;
    height: 32px;
  }
  .ibtn.xs {
    width: 26px;
    height: 26px;
    border-radius: 99px;
  }
  .ibtn.y {
    color: var(--ok);
  }
  .ibtn.y:hover {
    background: var(--ok-soft);
  }
  .out {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-top: 1px solid var(--line);
    font-size: 12px;
    color: var(--ink-3);
  }
  .oq {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 4px 2px 8px;
    border-radius: 99px;
    background: var(--fill);
    color: var(--ink-2);
  }
  .oq button {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border: 0;
    border-radius: 99px;
    background: none;
    color: var(--ink-4);
    cursor: pointer;
  }
  .oq button:hover {
    background: var(--fill-2);
    color: var(--ink);
  }
</style>
