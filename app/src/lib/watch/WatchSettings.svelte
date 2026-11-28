<script lang="ts">
  // Настройки → Аккаунт → «Трансляция для друзей». По умолчанию — «Никому».
  import { onMount } from 'svelte';
  import Switch from '../components/Switch.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, type Friend, type WatchMode } from '../bridge';
  import { watch } from './watch.svelte';

  let friends = $state<Friend[]>([]);
  onMount(() => {
    void watch.init();
    void call('friends_list').then((f) => (friends = f)).catch(() => undefined);
  });

  const mode = $derived(watch.prefs?.mode ?? 'off');
  const chosen = $derived(new Set(watch.prefs?.chosen ?? []));
  const MODES: { id: WatchMode; label: string; hint: string }[] = [
    { id: 'off', label: 'Никому', hint: 'Кнопки «Смотреть» у друзей нет' },
    { id: 'all', label: 'Все друзья', hint: 'Любой друг может открыть твою игру, пока ты играешь' },
    { id: 'chosen', label: 'Избранные', hint: 'Только друзья, которых ты отметишь ниже' },
    { id: 'ask', label: 'По запросу', hint: 'Друг просит — ты решаешь: «Разрешить» или «Не сейчас»' },
  ];
  const cur = $derived(MODES.find((m) => m.id === mode)!);

  function pickMode(m: WatchMode) {
    if (m === 'all' && watch.weak) m = 'ask';
    void watch.setMode(m);
  }
  function toggleFriend(id: string) {
    const next = new Set(chosen);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    void watch.setMode(mode, [...next]);
  }
</script>

<div class="seg" role="radiogroup" aria-label="Кто может смотреть твою игру">
  {#each MODES as m (m.id)}
    <button class="sg fx tight" role="radio" aria-checked={mode === m.id} class:on={mode === m.id} disabled={!watch.prefs || (m.id === 'all' && watch.weak)} onclick={() => pickMode(m.id)}>{m.label}</button>
  {/each}
</div>
<p class="muted small">{watch.weak && mode !== 'off' ? 'На твоём ПК показ только по запросу и для одного друга — чтобы игра не тормозила.' : cur.hint}</p>

{#if mode === 'chosen' || mode === 'ask'}
  <div class="fl">
    <span class="small muted">{mode === 'chosen' ? 'Кто может смотреть' : 'Всегда разрешать без запроса'}</span>
    {#each friends as f (f.id)}
      <button class="fi fx tight" role="checkbox" aria-checked={chosen.has(f.id)} onclick={() => toggleFriend(f.id)}>
        <Avatar id={f.avatar} size={26} /><span>{f.nick}</span><span class="cb" class:y={chosen.has(f.id)}>{#if chosen.has(f.id)}<Icon name="check" size={13} />{/if}</span>
      </button>
    {:else}
      <span class="small muted">Друзей пока нет.</span>
    {/each}
  </div>
{/if}

{#if mode !== 'off'}
  <Switch checked={watch.local.hideChat} label="Скрыть чат" hint="Чат закрывается до отправки — друг его не получит" onchange={(x) => watch.setLocal({ hideChat: x })} />
  <Switch checked={watch.local.hideNames} label="Скрыть ники других игроков" hint="Пока смотрят, ники над головами не видны и тебе. Нужен VORDA Nexus" onchange={(x) => watch.setLocal({ hideNames: x })} />
  <Switch checked={watch.local.test} label="Проверка: тестовая картинка" hint="Вместо игры — тестовый ролик" onchange={(x) => watch.setLocal({ test: x })} />
  {#if watch.viewers.length}
    <div class="now"><i></i><span>Тебя смотрят: <b>{watch.live}</b> · {watch.quality}</span><button class="btn sm danger fx" onclick={() => watch.stopAll()}><Icon name="stop" size={14} />Остановить</button></div>
  {/if}
  <p class="muted small">Картинка идёт напрямую между вами, через серверы VORDA — нет, и ничего не записывается. Как при звонке, друг узнает твой внешний IP.</p>
{/if}

<style>
  .seg {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .sg {
    height: 36px;
    padding: 0 14px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: var(--ink);
    font: 500 14px var(--f-text);
    cursor: pointer;
  }
  .sg.on {
    border-color: var(--ac-line);
    background: var(--ac-soft);
    color: var(--ac);
  }
  .sg:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .fl {
    display: grid;
    gap: 6px;
    max-height: 260px;
    overflow: auto;
  }
  .fi {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: 10px;
    border: 1px solid transparent;
    background: none;
    color: var(--ink);
    font: 14px var(--f-text);
    text-align: left;
    cursor: pointer;
  }
  .fi:hover {
    background: var(--fill);
  }
  .fi span:nth-child(2) {
    flex: 1;
  }
  .cb {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    border: 1px solid var(--line);
    display: grid;
    place-items: center;
  }
  .cb.y {
    background: var(--ac);
    border-color: var(--ac);
    color: var(--ac-ink);
  }
  .now {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--bad-soft);
  }
  .now span {
    flex: 1;
  }
  .now i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--bad);
  }
</style>
