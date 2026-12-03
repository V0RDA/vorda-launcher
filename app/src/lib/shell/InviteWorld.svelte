<script lang="ts">
  // «Позвать в мир» на спящем экране (30.11, владелец: «со спящего экрана невозможно пригласить — продумай все сценарии»).
  // Раньше: список за кнопкой, галочки, кнопка «Отметь друзей», а дальше тишина. Теперь у каждого друга своя кнопка
  // «Позвать» в один клик и живой статус: ждём ответа → принял, ставит сборку → в мире; не ответил / не смог зайти →
  // «Позвать снова». Мир ещё не открыт — лаунчер откроет его сам (или дождётся, пока игрок зайдёт в мир).
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import { call, type Friend } from '../bridge';
  import { sfx } from '../sound/audio';

  let { slug, opened = false, onopen }: { slug: string; opened?: boolean; onopen?: () => Promise<boolean> } = $props();

  type Out = { to: string; status: 'pending' | 'accepted' | 'declined' | 'expired' | 'failed'; at: number };
  let friends = $state.raw<Friend[]>([]);
  let loaded = $state(false);
  let outgoing = $state.raw<Out[]>([]);
  let inWorld = $state.raw<string[]>([]);
  let sending = $state<Record<string, boolean>>({});
  let errors = $state<Record<string, string>>({});
  let waiting = $state(false);
  let cancelled = false;
  const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const ORDER: Record<string, number> = { playing: 0, online: 1, away: 2, offline: 3 };
  const list = $derived([...friends].sort((a, b) => (ORDER[a.presence] ?? 9) - (ORDER[b.presence] ?? 9) || a.nick.localeCompare(b.nick)));

  async function refresh() {
    const [o, l] = await Promise.all([
      call('invites_outgoing').catch(() => outgoing),
      call('world_guests').catch(() => inWorld),
    ]);
    outgoing = o;
    inWorld = l;
  }
  $effect(() => {
    let live = true;
    void call('friends_list').then((f) => live && (friends = f)).catch(() => {}).finally(() => (loaded = true));
    void refresh();
    const t = setInterval(() => document.visibilityState === 'visible' && void refresh(), 3000);
    return () => {
      live = false;
      cancelled = true;
      clearInterval(t);
    };
  });

  /** Что сейчас с другом: в мире, последнее приглашение (за 15 мин) или ничего */
  function stateOf(f: Friend): { k: 'world' | 'sending' | Out['status'] | 'none'; text: string } {
    // 01.12: в мире друга видно его ник в игре — у лицензии (Microsoft/Ely.by) он другой, чем ник VORDA
    const names = [f.nick, f.playingAs?.name].filter((n): n is string => !!n).map((n) => n.toLowerCase());
    if (inWorld.some((n) => names.includes(n.toLowerCase()))) return { k: 'world', text: 'В мире' };
    if (sending[f.id]) return { k: 'sending', text: waiting ? 'Ждём, когда ты зайдёшь в мир…' : 'Зовём…' };
    const last = outgoing.filter((o) => o.to === f.id && Date.now() - o.at < 15 * 60_000).sort((a, b) => b.at - a.at)[0];
    if (!last) return { k: 'none', text: '' };
    // 01.12 (владелец: «"Принял — ставит сборку" висит бесконечно, даже когда я уже в другой сборке»): принял, но за
    // 4 минуты в мире так и не появился — значит, не дошёл; можно позвать снова
    if (last.status === 'accepted' && Date.now() - last.at > 4 * 60_000) return { k: 'failed', text: 'Не зашёл в мир — позови снова' };
    const text = { pending: 'Позвали — ждём ответа', accepted: 'Принял — ставит сборку и заходит', declined: 'Отказался', expired: 'Не ответил', failed: 'Не смог зайти' }[last.status];
    return { k: last.status, text };
  }

  async function ensureOpen(): Promise<boolean> {
    if (opened || !onopen) return true;
    if (await onopen().catch(() => false)) return true;
    waiting = true;
    cancelled = false;
    const until = Date.now() + 10 * 60_000;
    try {
      while (!cancelled && Date.now() < until) {
        await pause(4000);
        if (cancelled) return false;
        if (await onopen().catch(() => false)) return true;
      }
      return false;
    } finally {
      waiting = false;
    }
  }

  async function invite(ids: string[]) {
    ids = ids.filter((id) => !sending[id]);
    if (!ids.length) return;
    for (const id of ids) {
      sending[id] = true;
      delete errors[id];
    }
    try {
      if (!(await ensureOpen())) {
        for (const id of ids) errors[id] = cancelled ? '' : 'Зайди в одиночный мир — тогда позовём.';
        return;
      }
      let ok = 0;
      for (const id of ids) {
        try {
          await call('friend_invite', { friendId: id, slug });
          ok++;
        } catch (e) {
          errors[id] = String((e as Error)?.message ?? e);
        }
      }
      if (ok) sfx('ready');
      await refresh();
    } finally {
      for (const id of ids) delete sending[id];
    }
  }
  const online = $derived(list.filter((f) => f.presence !== 'offline' && stateOf(f).k !== 'world'));
</script>

<section class="iw" aria-label="Позвать друзей в мир">
  <div class="hd">
    <b><Icon name="friends" size={16} />Позвать в мир</b>
    {#if online.length > 1}<button class="btn sm fx" onclick={() => invite(online.map((f) => f.id))}>Позвать всех в сети · {online.length}</button>{/if}
  </div>
  {#if waiting}
    <p class="hint"><Icon name="clock" size={14} />Зайди в одиночный мир — как только он загрузится, VORDA откроет его и позовёт друзей. <button class="lk fx" onclick={() => (cancelled = true)}>Не ждать</button></p>
  {/if}
  {#if !loaded}
    <p class="muted small">Загружаем друзей…</p>
  {:else if !list.length}
    <p class="muted small">Друзей пока нет — добавь их во вкладке «Друзья», и звать можно будет отсюда в один клик.</p>
  {:else}
    <ul>
      {#each list as f (f.id)}
        {@const s = stateOf(f)}
        <li class="row">
          <Avatar id={f.avatar} user={f.id} size={32} ring={f.presence === 'online' || f.presence === 'playing' ? 'ok' : null} />
          <span class="nm"><b>{f.nick}</b><small class:ok={s.k === 'world' || s.k === 'accepted'} class:bad={s.k === 'failed'}>{s.text || (f.presence === 'offline' ? 'Не в сети — увидит приглашение, когда зайдёт' : (f.activity ?? 'В сети'))}</small></span>
          {#if s.k === 'world'}
            <span class="tag ok"><Icon name="check" size={13} />В мире</span>
          {:else if s.k === 'sending'}
            <span class="tag">…</span>
          {:else if s.k === 'pending' || s.k === 'accepted'}
            <span class="tag">{s.k === 'accepted' ? 'Заходит' : 'Ждём'}</span>
          {:else}
            <button class="btn sm fx" class:primary={f.presence !== 'offline'} onclick={() => invite([f.id])}>{s.k === 'none' ? 'Позвать' : 'Позвать снова'}</button>
          {/if}
        </li>
        {#if errors[f.id]}<li class="err">{errors[f.id]}</li>{/if}
      {/each}
    </ul>
    <p class="muted small">Друг нажмёт «Принять» — у него сама поставится такая же сборка, и он зайдёт к тебе в мир.</p>
  {/if}
</section>

<style>
  .iw { display: grid; gap: 8px; width: min(460px, 100%); text-align: left; padding: 12px; border-radius: var(--r2); background: rgba(255, 255, 255, 0.04); border: 1px solid var(--line); }
  .hd { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .hd b { display: inline-flex; align-items: center; gap: 6px; font-size: 14px; }
  ul { display: grid; gap: 2px; margin: 0; padding: 0; list-style: none; max-height: 280px; overflow: auto; }
  .row { display: flex; align-items: center; gap: 10px; padding: 6px 6px; border-radius: var(--r1); }
  .row:hover { background: rgba(255, 255, 255, 0.05); }
  .nm { display: grid; flex: 1; min-width: 0; line-height: 1.25; }
  .nm small { color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11.5px; }
  .nm small.ok, .tag.ok { color: var(--ok); }
  .nm small.bad { color: var(--bad); }
  .tag { display: inline-flex; gap: 4px; align-items: center; font-size: 12px; color: var(--muted); padding: 0 6px; }
  .err { padding: 0 6px 4px 48px; font-size: 12px; color: var(--bad); }
  .hint { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin: 0; font-size: 12.5px; }
  .lk { color: var(--ac); font-size: 12.5px; }
  .small { font-size: 12px; margin: 0; }
</style>
