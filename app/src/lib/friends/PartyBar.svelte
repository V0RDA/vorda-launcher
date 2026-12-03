<script lang="ts">
  // Пати внизу списка друзей (концепт «А»): кто в пати и говорит, микрофон, «Выйти», «Запустить всем».
  // Пати — твоя (ядро party.rs): «Запустить» открывает твой мир и само зовёт участников. Без пати — «Создать пати».
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import { party } from '../state/party.svelte';
  import { app } from '../state/app.svelte';
  import type * as VoiceMod from '../voice/voice.svelte';

  let { V, onmore, oncreate, onsearch }: { V: typeof VoiceMod | null; onmore: () => void; oncreate: () => void; onsearch: () => void } = $props();

  const p = $derived(party.current);
  const STATE: Record<string, string> = { host: 'хозяин', invited: 'позван', joined: 'зашёл', ready: 'в мире', stuck: 'не смог зайти', declined: 'отказался' };
  const members = $derived(p ? p.members.filter((m) => m.state !== 'declined') : []);
  const inVoice = $derived(!!V?.voice.inRoom);
  const speaking = (id: string) => !!V?.voice.speaking[id];
  const running = $derived(app.game.state === 'running' || app.game.state === 'preparing');
  let leaving = $state(false);
  async function leave() {
    if (!leaving) return void (leaving = true);
    leaving = false;
    await party.leave();
  }
</script>

{#if p}
  <div class="pb" class:voice={inVoice}>
    <div class="pt">
      <span class="lbl ok">Твоя пати{inVoice ? ' · голос' : ''}</span>
      <span class="pn">{p.target.name}{p.target.kind !== 'pack' ? ` · мир «${p.target.worldName}»` : ''}</span>
    </div>
    <span class="sep" aria-hidden="true"></span>
    <div class="pm" aria-label="Участники пати">
      {#each members.slice(0, 7) as m (m.id)}
        <span class="mem {m.state}" class:talk={speaking(m.id)} title="{m.nick} — {STATE[m.state] ?? m.state}">
          <Avatar id={m.avatar} src={m.avatarUrl ?? null} user={m.id} size={34} ring={m.state === 'ready' || m.state === 'joined' || m.state === 'host' ? 'ok' : m.state === 'stuck' ? 'warn' : null} />
        </span>
      {/each}
      {#if members.length > 7}<span class="more mono">+{members.length - 7}</span>{/if}
      <button class="pslot fx tight" onclick={onmore} title="Позвать в пати" aria-label="Позвать в пати"><Icon name="plus" size={16} /></button>
    </div>
    <span class="grow"></span>
    {#if inVoice && V}
      <button class="ibtn fx tight" class:on={!V.voice.muted} onclick={() => V?.voice.toggleMute()} title={V.voice.muted ? 'Включить микрофон' : 'Выключить микрофон'} aria-pressed={!V.voice.muted}><Icon name={V.voice.muted ? 'micOff' : 'mic'} size={18} /></button>
    {/if}
    <button class="btn sm ghost fx tight" onclick={leave} onblur={() => (leaving = false)}>{leaving ? 'Точно выйти?' : 'Выйти'}</button>
    {#if party.canStart}
      <button class="btn sm primary fx tight" onclick={() => party.start()}><Icon name="play" size={16} />{p.state === 'gathering' ? 'Запустить всем' : 'Запустить всем снова'}</button>
    {:else}
      <button class="btn sm glass fx tight" disabled><Icon name="gamepad" size={16} />{running ? 'Мир открыт' : 'Запускаем…'}</button>
    {/if}
  </div>
{:else}
  <div class="pb idle">
    <div class="pt">
      <span class="lbl">Пати</span>
      <span class="pn">Собери друзей в одну сборку — мир откроется сам, приглашения уйдут сами</span>
    </div>
    <span class="grow"></span>
    <button class="btn sm ghost fx tight" onclick={onsearch}><Icon name="gamepad" size={15} />Поиск пати</button>
    <button class="btn sm glass fx tight" onclick={oncreate}><Icon name="party" size={15} />Создать пати</button>
  </div>
{/if}

<style>
  .pb {
    flex: none;
    display: flex;
    align-items: center;
    gap: 14px;
    margin: 8px 20px 16px 28px;
    padding: 10px 12px 10px 16px;
    border-radius: 16px;
    background: linear-gradient(90deg, rgba(107, 224, 196, 0.1), rgba(107, 224, 196, 0.02) 40%), var(--bg-2);
    box-shadow: inset 0 0 0 1px rgba(107, 224, 196, 0.28);
    animation: pbin var(--t-panel, 0.32s) var(--ease-in, ease-out) both;
  }
  @keyframes pbin {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .pb.idle {
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .pt {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .lbl.ok {
    color: var(--ok);
  }
  .pn {
    font-size: 12.5px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sep {
    width: 1px;
    height: 30px;
    background: var(--line);
    flex: none;
  }
  .pm {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .mem {
    position: relative;
    border-radius: 50%;
    transition: box-shadow 0.2s;
  }
  .mem.invited :global(.av) {
    opacity: 0.55;
  }
  .mem.talk {
    box-shadow: 0 0 0 2px var(--ok);
  }
  .more {
    font-size: 12px;
    color: var(--ink-3);
  }
  .pslot {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border: 0;
    border-radius: 50%;
    background: none;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
    color: var(--ink-3);
    cursor: pointer;
  }
  .pslot:hover {
    color: var(--ink);
    box-shadow: inset 0 0 0 1.5px var(--ink-3);
  }
  .grow {
    flex: 1;
  }
  .ibtn.on {
    color: var(--ok);
  }
</style>
