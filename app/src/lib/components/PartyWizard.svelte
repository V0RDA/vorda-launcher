<script lang="ts">
  // «Создать пати» (волна 3): во что играем (сборка → мир или новый мир) → кого зовём → лобби со статусами →
  // «Запустить всем». Пати живёт и после закрытия окна: карточка лобби остаётся на странице «Друзья».
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import Avatar from './Avatar.svelte';
  import GenCover from './GenCover.svelte';
  import Empty from './Empty.svelte';
  import { app } from '../state/app.svelte';
  import { party } from '../state/party.svelte';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, type Friend, type Instance, type PartyTarget } from '../bridge';
  import { relTime } from '../logic/text';
  import { sfx } from '../sound/audio';

  let { onclose }: { onclose: () => void } = $props();

  let step = $state<'pack' | 'world' | 'friends'>('pack');
  let pack = $state<Instance | null>(null);
  let target = $state<PartyTarget | null>(null);
  let worldName = $state('Мир пати');
  let friends = $state<Friend[] | null>(null);
  let picked = $state<string[]>([]);
  let busy = $state(false);
  void call('friends_list').then((f) => (friends = f));

  const ready = $derived(app.sortedLibrary.filter((i) => i.state !== 'installing' && i.state !== 'error'));
  const ORDER = { playing: 0, online: 1, away: 2, offline: 3 };
  const sortedFriends = $derived((friends ?? []).slice().sort((a, b) => ORDER[a.presence] - ORDER[b.presence]));

  function choosePack(i: Instance) {
    pack = i;
    step = 'world';
    sfx('select');
  }
  function chooseWorld(t: PartyTarget) {
    target = t;
    step = 'friends';
    sfx('select');
  }
  function toggle(f: Friend) {
    picked = picked.includes(f.id) ? picked.filter((x) => x !== f.id) : [...picked, f.id];
    sfx(picked.includes(f.id) ? 'on' : 'off');
  }
  async function create() {
    if (!target) return;
    busy = true;
    try {
      await party.create($state.snapshot(target) as PartyTarget, [...picked]);
      onclose();
    } catch (e) {
      toasts.error('Пати не создалось', (e as Error).message);
    } finally {
      busy = false;
    }
  }
  const STEPS = [
    ['pack', 'Сборка'],
    ['world', 'Мир'],
    ['friends', 'Друзья'],
  ] as const;
  // Ничего не выбрано — можно закрыть по подложке и Esc; выбор сборки/мира/друзей не теряем случайным кликом
  const pristine = () => step === 'pack' && !busy;
  const idx = $derived(STEPS.findIndex(([k]) => k === step));
</script>

<div class="veil" onpointerdown={() => pristine() && onclose()} aria-hidden="true"></div>
<div class="pw panel" role="dialog" aria-modal="true" aria-labelledby="pw-t" use:layer={{ close: onclose, modal: true, canDismiss: pristine }}>
  <div class="hd">
    <span class="ic"><Icon name="party" size={22} /></span>
    <div>
      <div class="lbl">Создать пати</div>
      <h2 id="pw-t" class="disp">{step === 'pack' ? 'Во что играем?' : step === 'world' ? 'В каком мире?' : 'Кого зовём?'}</h2>
    </div>
    <button class="lib fx tight" onclick={() => (onclose(), go({ name: 'library' }))} title="Открыть библиотеку"><Icon name="library" size={16} />Библиотека</button>
    <button class="ibtn x" onclick={onclose} aria-label="Закрыть"><Icon name="x" size={18} /></button>
  </div>

  <ol class="steps" aria-label="Шаги">
    {#each STEPS as [k, l], n (k)}
      <li class:on={n === idx} class:done={n < idx}>
        <span class="n">{#if n < idx}<Icon name="check" size={12} />{:else}{n + 1}{/if}</span>{l}
        {#if n === 0 && pack && n < idx}<em>· {pack.name}</em>{/if}
        {#if n === 1 && target && n < idx}<em>· {target.kind === 'world' ? target.worldName : target.kind === 'new_world' ? 'новый мир' : 'без мира'}</em>{/if}
      </li>
    {/each}
  </ol>

  <div class="body scroll">
    {#if step === 'pack'}
      {#if ready.length}
        <div class="packs">
          {#each ready as i (i.slug)}
            <button class="pk fx" onclick={() => choosePack(i)}>
              <span class="cv">{#if i.cover}<img src={i.cover} alt="" width="200" height="112" loading="lazy" />{:else}<GenCover name={i.name} loader={i.loader} version={i.version} modCount={i.modCount} compact />{/if}</span>
              <b>{i.name}</b>
              <span class="muted">{i.loader} {i.version} · миров: {i.worlds.length}</span>
            </button>
          {/each}
        </div>
      {:else}
        <Empty icon="library" title="Нет готовых сборок" action={{ label: 'Открыть каталог', icon: 'packs', run: () => (onclose(), go({ name: 'packs' })) }} />
      {/if}
    {:else if step === 'world' && pack}
      <div class="worlds">
        <form class="wn new" onsubmit={(e) => (e.preventDefault(), chooseWorld({ kind: 'new_world', slug: pack!.slug, name: pack!.name, worldName: worldName.trim() || 'Мир пати' }))}>
          <span class="wi"><Icon name="plus" size={20} /></span>
          <span class="wt"><b>Новый мир</b></span>
          <input class="input" bind:value={worldName} maxlength="32" aria-label="Название нового мира" />
          <button class="btn primary fx tight">Выбрать</button>
        </form>
        {#each pack.worlds as w (w.id)}
          <button class="wn fx" onclick={() => chooseWorld({ kind: 'world', slug: pack!.slug, name: pack!.name, worldId: w.id, worldName: w.name })}>
            <span class="wi"><Icon name="worlds" size={20} /></span>
            <span class="wt"><b>{w.name}</b><span>{w.mode} · {relTime(w.lastPlayed)}</span></span>
            <Icon name="next" size={16} />
          </button>
        {/each}
        <button class="wn fx" onclick={() => chooseWorld({ kind: 'pack', slug: pack!.slug, name: pack!.name })}>
          <span class="wi"><Icon name="gamepad" size={20} /></span>
          <span class="wt"><b>Без мира</b></span>
          <Icon name="next" size={16} />
        </button>
      </div>
    {:else}
      {#if friends === null}
        <p class="muted">Загружаем друзей…</p>
      {:else if !friends.length}
        <Empty icon="friends" title="Друзей пока нет" />
      {:else}
        <p class="muted hint">Без VORDA+ — ты и 2 друга, с VORDA+ — ты и 6.</p>
        <div class="fl">
          {#each sortedFriends as f (f.id)}
            {@const on = picked.includes(f.id)}
            <button class="fi fx" class:on role="checkbox" aria-checked={on} onclick={() => toggle(f)}>
              <Avatar id={f.avatar} user={f.id} size={36} ring={f.presence === 'offline' ? null : f.presence === 'away' ? 'warn' : 'ok'} />
              <span class="ft"><b>{f.nick}</b><span>{f.presence === 'offline' ? 'Не в сети — увидит приглашение при входе' : (f.activity ?? 'В сети')}</span></span>
              <span class="ck">{#if on}<Icon name="check" size={14} />{/if}</span>
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </div>

  <div class="acts">
    {#if step !== 'pack'}<button class="btn fx" onclick={() => (step = step === 'friends' ? 'world' : 'pack')}><Icon name="back" size={16} />Назад</button>{/if}
    <span class="grow"></span>
    {#if step === 'friends'}
      <button class="btn big primary fx" disabled={busy} onclick={create}><Icon name="send" />{picked.length ? `Создать и позвать (${picked.length})` : 'Создать пати'}</button>
    {/if}
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(3, 4, 6, 0.72);
    animation: fadeIn var(--t-el) both;
  }
  .pw {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(760px, calc(100vw - 32px));
    height: min(640px, calc(100vh - 64px));
    transform: translate(-50%, -50%);
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr) auto;
    gap: 14px;
    padding: 22px;
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7);
    animation: pwIn var(--t-panel) var(--ease-in) both;
  }
  .hd {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .hd > div {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  h2 {
    font-size: 20px;
    font-weight: 700;
  }
  .lib {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--r1);
    background: var(--fill);
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .lib:hover {
    background: var(--fill-2);
    color: #fff;
  }
  .steps {
    display: flex;
    gap: 6px;
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px 6px 6px;
    border-radius: 999px;
    background: var(--fill);
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-3);
    min-width: 0;
  }
  .steps li.on {
    background: var(--ac-soft);
    color: #fff;
  }
  .steps li.done {
    color: var(--ok);
  }
  .steps em {
    font-style: normal;
    font-weight: 600;
    color: var(--ink-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 160px;
  }
  .n {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--fill-2);
    font-size: 11px;
    flex: none;
  }
  .body {
    min-height: 0;
  }
  .packs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 12px;
  }
  .pk {
    display: grid;
    gap: 4px;
    padding: 8px 8px 10px;
    border-radius: var(--r2);
    background: var(--fill);
    text-align: left;
  }
  .pk:hover {
    background: var(--fill-2);
  }
  .pk .muted {
    font-size: 12px;
  }
  .cv {
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: var(--r1);
    overflow: hidden;
    margin-bottom: 4px;
  }
  .cv img,
  .cv > :global(*) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .worlds,
  .fl {
    display: grid;
    gap: 8px;
  }
  .wn,
  .fi {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--fill);
    text-align: left;
  }
  button.wn:hover,
  .fi:hover {
    background: var(--fill-2);
  }
  .wn.new {
    flex-wrap: wrap;
    border: 1px solid var(--ac-line);
  }
  .wn.new .input {
    width: 180px;
  }
  .wi {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--r1);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .wt,
  .ft {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .wt span,
  .ft span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .fi.on {
    background: var(--ac-soft);
  }
  .ck {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    border: 2px solid var(--line-2);
    color: var(--ac-ink);
    flex: none;
  }
  .fi.on .ck {
    background: var(--ac);
    border-color: var(--ac);
  }
  .hint {
    margin-bottom: 10px;
    font-size: 13px;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .grow {
    flex: 1;
  }
  @keyframes pwIn {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 16px)) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }
</style>
