<script lang="ts">
  // «Позвать в Студию»: только друзья из списка, только по приглашению. Друг получает копию сборки (моды — у него).
  import Sheet from '$lib/components/Sheet.svelte';
  import Avatar from '$lib/components/Avatar.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { call, type Friend } from '$lib/bridge';
  import { activityText } from '$lib/friends/list';
  import { MAX_GUESTS, type DuoSession } from './session.svelte';

  let { s, onpick, onclose }: { s: DuoSession | null; onpick: (f: Friend) => void; onclose: () => void } = $props();

  let friends = $state<Friend[] | null>(null);
  let failed = $state('');
  let q = $state('');

  $effect(() => {
    call('friends_list')
      .then((x) => (friends = x))
      .catch((e: Error) => (failed = e.message || 'Не получилось загрузить друзей.'));
  });

  const RANK = { online: 0, playing: 1, away: 2, offline: 3 } as const;
  const inside = $derived(new Set(s?.members.map((m) => m.nick) ?? []));
  const full = $derived((s?.members.filter((m) => !m.host).length ?? 0) >= MAX_GUESTS);
  const list = $derived(
    (friends ?? [])
      .filter((f) => !q.trim() || f.nick.toLowerCase().includes(q.trim().toLowerCase()))
      .sort((a, b) => RANK[a.presence] - RANK[b.presence] || a.nick.localeCompare(b.nick)),
  );
  // занятие по-русски, как в «Друзьях» (сайт отдаёт служебное «discover», «library»… — тест 08.12)
  const presence = (f: Friend) => (f.presence === 'offline' ? 'не в сети — увидит, когда зайдёт' : activityText(f));
</script>

<Sheet title="Позвать в Студию" onclose={onclose} width={420}>
  <div class="inv">
    <p class="lead">
      Друг откроет эту сборку в своей Студии, и вы будете править её вместе: квесты, мир, рецепты, перевод, выпуск. Моды скачаются у него сами. Войти можно только по твоему приглашению.
    </p>
    <input class="input" placeholder="Найти друга" bind:value={q} data-autofocus />
    {#if failed}
      <p class="muted">{failed}</p>
    {:else if !friends}
      <p class="muted">Загружаю друзей…</p>
    {:else if !friends.length}
      <p class="muted">В списке друзей пока никого. Добавь друга на странице «Друзья» — и позови его сюда.</p>
    {:else}
      {#if full}<p class="warn"><Icon name="info" size={14} />В Студии уже {MAX_GUESTS} гостя — больше позвать нельзя.</p>{/if}
      <ul>
        {#each list as f (f.id)}
          <li>
            <Avatar id={f.avatar} src={f.avatarUrl ?? null} size={34} ring={f.presence === 'online' || f.presence === 'playing' ? 'ok' : null} />
            <div class="tx">
              <b>{f.nick}</b>
              <small>{presence(f)}</small>
            </div>
            {#if inside.has(f.nick)}
              <span class="in">уже здесь</span>
            {:else}
              <button class="btn sm primary" disabled={full} onclick={() => onpick(f)}>Позвать</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</Sheet>

<style>
  .inv {
    display: grid;
    gap: 12px;
  }
  .lead {
    margin: 0;
    color: var(--ink-3);
    font-size: 13px;
    line-height: 1.5;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px;
    border-radius: var(--r1);
  }
  li:hover {
    background: var(--fill);
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .tx b {
    overflow-wrap: anywhere;
    font-weight: 600;
    font-size: 14px;
  }
  .tx small {
    color: var(--ink-4);
    font-size: 12px;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  .in {
    color: var(--ok);
    font-size: 12px;
  }
  .warn {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--warn);
    font-size: 12.5px;
    margin: 0;
  }
</style>
