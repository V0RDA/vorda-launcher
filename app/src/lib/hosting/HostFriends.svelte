<script lang="ts">
  // Кого пускает сервер 24/7: хозяина и принятых друзей VORDA (белый список агент пишет перед каждым запуском) или всех.
  // «Позвать» — сообщение другу в чате VORDA с адресом; новый друг — заявка по нику (после принятия он в списке).
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Switch from '../components/Switch.svelte';
  import { call, type Friend, type HostServer } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { s, onchange }: { s: HostServer; onchange: (s: HostServer) => void } = $props();
  let friends = $state<Friend[] | null>(null);
  let nick = $state('');
  let adding = $state(false);
  let saving = $state(false);
  const invited = $state<Record<string, boolean>>({});
  // svelte-ignore state_referenced_locally
  let open = $state(s.access === 'everyone');

  void call('friends_list')
    .then((f) => (friends = f))
    .catch(() => (friends = []));

  async function setAccess(v: boolean) {
    saving = true;
    const r = await call('hosting_access', { id: s.id, access: v ? 'everyone' : 'friends' }).catch((e) => ({ ok: false as const, message: String(e?.message ?? e) }));
    saving = false;
    if (!r.ok) {
      open = !v;
      return toasts.error('Не сохранилось', r.message);
    }
    onchange(r.value);
    toasts.ok(v ? 'Сервер открыт всем' : 'Только друзья', v ? 'Зайти по адресу может любой игрок. Будить спящий сервер — тоже.' : 'Зайти могут только ты и твои друзья в VORDA.');
  }
  async function invite(f: Friend) {
    if (!s.address) return toasts.error('Адреса пока нет', 'Адрес появится, когда сервер достроится.');
    const text = `Заходи на мой сервер «${s.name}»: ${s.address} (Minecraft ${s.minecraft ?? ''}${s.packName ? `, сборка ${s.packName}` : ''}). Если сервер спит — просто зайди, он проснётся.`;
    const r = await call('chat_send', { friendId: f.id, text }).then(
      () => true,
      () => false,
    );
    if (!r) return toasts.error('Сообщение не отправилось', 'Проверь интернет и попробуй ещё раз.');
    invited[f.id] = true;
    sfx('notify');
    toasts.ok(`${f.nick} позван`, 'Адрес сервера ушёл в чат VORDA.');
  }
  async function add(e: Event) {
    e.preventDefault();
    const n = nick.trim();
    if (!n) return;
    adding = true;
    const r = await call('friend_add', { nick: n }).catch(() => ({ ok: false as const, message: undefined }));
    adding = false;
    if (!r.ok) return toasts.error('Заявка не ушла', ('message' in r && r.message) || 'Проверь ник.');
    nick = '';
    toasts.ok('Заявка отправлена', `Когда ${n} примет её, он сможет заходить на сервер.`);
  }
</script>

<div class="hfr">
  <div class="panel card">
    <h2 class="lbl">Кто может зайти</h2>
    <Switch bind:checked={open} disabled={saving} label="Пускать всех по адресу" hint={open ? 'Любой игрок с адресом зайдёт на сервер и сможет разбудить его (платишь ты)' : 'Только ты и принятые друзья VORDA — по нику'} onchange={setAccess} />
    {#if s.address}
      <p class="muted small">Адрес для Minecraft: <span class="kbd">{s.address}</span> · «Сетевая игра» → «По адресу». Спящий сервер проснётся, когда друг зайдёт.</p>
    {/if}
    <form class="add" onsubmit={add}>
      <input class="input" bind:value={nick} maxlength="16" placeholder="Ник друга в VORDA" aria-label="Ник друга" />
      <button class="btn sm fx" disabled={adding || !nick.trim()}><Icon name="plus" size={16} />Добавить в друзья</button>
    </form>
  </div>

  <div class="panel card">
    <h2 class="lbl">Друзья — {friends?.length ?? '…'}</h2>
    {#if friends === null}
      <p class="muted small">Загружаем друзей…</p>
    {:else if !friends.length}
      <p class="muted small">Пока нет друзей в VORDA. Добавь друга по нику — после принятия заявки он сможет заходить на сервер.</p>
    {:else}
      <ul>
        {#each friends as f (f.id)}
          <li>
            <Avatar id={f.avatar} user={f.id} size={30} />
            <span class="nm">{f.nick}<span class="muted small">{f.presence === 'offline' ? 'не в сети' : f.activity || 'в сети'}</span></span>
            <button class="btn sm fx" disabled={invited[f.id]} onclick={() => invite(f)}><Icon name={invited[f.id] ? 'check' : 'send'} size={15} />{invited[f.id] ? 'Позван' : 'Позвать'}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

<style>
  .hfr {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 14px;
    align-items: start;
  }
  .card {
    display: grid;
    gap: 10px;
    padding: 16px;
  }
  .small {
    font-size: 12.5px;
  }
  .add {
    display: flex;
    gap: 8px;
  }
  .add .input {
    height: 36px;
  }
  ul {
    padding: 0;
    margin: 0;
    list-style: none;
    display: grid;
    gap: 6px;
    max-height: 360px;
    overflow: hidden auto;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 4px;
  }
  .nm {
    flex: 1;
    display: grid;
    min-width: 0;
    font-weight: 650;
    font-size: 14px;
  }
</style>
