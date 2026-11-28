<!-- Голосовой: плашка в углу лаунчера (docs/features/voice.md). Входящий звонок — «Ответить/Отклонить»; в комнате —
     участники с подсветкой «говорит», громкость каждого (до 200 %), микрофон, звук, push-to-talk, позвать друга, выйти.
     Подсветка «говорит» — сменой цвета обводки, не анимацией: при «меньше движения» она тоже видна. -->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Avatar from '$lib/components/Avatar.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { call, type Friend } from '$lib/bridge';
  import { sfx } from '$lib/sound/audio';
  import { voice } from './voice.svelte';
  import { VOLUME } from './engine';
  import { loadVoiceSettings } from './flag';

  let now = $state(Date.now());
  let open = $state<string | null>(null);
  let inviting = $state(false);
  let friends = $state<Friend[] | null>(null);
  let settings = $state(false);
  const tick = setInterval(() => (now = Date.now()), 1000);
  onMount(() => void voice.init());
  onDestroy(() => clearInterval(tick));

  const clock = (ms: number) => {
    const s = Math.max(0, Math.floor(ms / 1000));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  };
  const keyName = (code: string) => code.replace(/^Key/, '').replace(/^Digit/, '').replace('Space', 'Пробел');
  const phaseText = (id: string, state: string) =>
    state === 'ringing' ? 'звоним…' : state === 'dropped' ? 'связь прервалась — ждём' : voice.phases[id] === 'connected' ? null : voice.phases[id] === 'failed' ? 'нет связи — пробуем снова' : 'соединяем…';
  const avatarId = (a: string | null) => (['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'].includes(a ?? '') ? a : 'traveler') as 'traveler';
  const avatarUrl = (u: string | null) => (u && /^\/api\/avatars\/[0-9a-f]{32}\.png$/.test(u) ? 'https://playvorda.ru' + u : null);

  async function startInvite() {
    inviting = !inviting;
    if (inviting && !friends) friends = await call('friends_list').catch(() => []);
  }
  const invitable = $derived((friends ?? []).filter((f) => f.presence !== 'offline' && !voice.room?.members.some((m) => m.id === f.id)));
</script>

{#if voice.rings.length && !voice.inRoom}
  {@const r = voice.rings[0]}
  <aside class="vd ring" aria-live="assertive" aria-label="Входящий звонок">
    <div class="who">
      <span class="halo"><Avatar id={avatarId(r.from.avatar)} src={avatarUrl(r.from.avatarUrl)} size={46} /></span>
      <div class="wt">
        <b>{r.from.nickname}</b>
        <span>{r.kind === 'lobby' ? 'зовёт в голос лобби' : r.inside > 1 ? `зовёт в голосовой · там ${r.inside}` : 'зовёт в голосовой'}</span>
      </div>
    </div>
    <div class="row">
      <button class="btn primary fx tight grow" disabled={voice.busy} onclick={() => voice.answer(r, true)}><Icon name="phone" size={16} />Ответить</button>
      <button class="btn glass fx tight" onclick={() => voice.answer(r, false)}><Icon name="x" size={16} />Отклонить</button>
    </div>
  </aside>
{:else if voice.inRoom && voice.room}
  <aside class="vd" class:compact={voice.compact} aria-label="Голосовой">
    <header>
      <span class="ic" class:live={voice.phase === 'connected'}><Icon name="phone" size={16} /></span>
      <div class="ht">
        <b title={voice.title}>{voice.room.kind === 'lobby' ? 'Голос лобби' : voice.title}</b>
        <span class="mono">{voice.phase === 'connected' ? clock(now - (voice.startedAt ?? now)) : 'ждём ответа…'}</span>
      </div>
      <button class="ibtn fx tight" onclick={() => (voice.compact = !voice.compact)} aria-label={voice.compact ? 'Развернуть' : 'Свернуть'} title={voice.compact ? 'Развернуть' : 'Свернуть'}><Icon name={voice.compact ? 'up' : 'down'} size={16} /></button>
    </header>

    {#if !voice.compact}
      <ul class="people">
        {#each voice.room.members as m (m.id)}
          {@const me = m.id === voice.meId}
          {@const talking = !!voice.speaking[m.id]}
          <li class:talking class:dim={m.state !== 'joined'}>
            <button class="pm" disabled={me} onclick={() => (open = open === m.id ? null : m.id)} aria-expanded={open === m.id} aria-label={me ? 'Это ты' : `Громкость ${m.nickname}`}>
              <span class="av" class:on={talking}><Avatar id={avatarId(m.avatar)} src={avatarUrl(m.avatarUrl)} size={34} /></span>
              <span class="nm">
                <b>{m.nickname}{#if me}<small> · ты</small>{/if}</b>
                {#if me}
                  <small>{voice.muted ? 'микрофон выключен' : voice.settings.mode === 'ptt' ? `держи ${keyName(voice.settings.pttKey)} или клавишу в игре` : talking ? 'говоришь' : 'микрофон открыт'}</small>
                {:else if phaseText(m.id, m.state)}
                  <small>{phaseText(m.id, m.state)}</small>
                {:else if !me && voice.volumeOf(m.id) !== 100}
                  <small>громкость {voice.volumeOf(m.id)} %</small>
                {/if}
              </span>
              {#if (me && voice.muted) || (!me && m.muted)}<span class="mut" title="Микрофон выключен"><Icon name="micOff" size={14} /></span>{/if}
            </button>
            {#if open === m.id && !me}
              <label class="vol">
                <Icon name="volume" size={14} />
                <input type="range" min={VOLUME.min} max={VOLUME.max} step={VOLUME.step} value={voice.volumeOf(m.id)} oninput={(e) => voice.setVolume(m.id, Number(e.currentTarget.value))} aria-label="Громкость {m.nickname}, процентов" />
                <span class="mono">{voice.volumeOf(m.id)}%</span>
              </label>
            {/if}
          </li>
        {/each}
      </ul>

      {#if inviting}
        <div class="inv">
          {#if friends === null}<small>Загружаем друзей…</small>
          {:else if !invitable.length}<small>Сейчас в сети некого позвать.</small>
          {:else}
            {#each invitable.slice(0, 8) as f (f.id)}
              <button class="fi fx" onclick={() => (voice.call([f.id]), sfx('select'))}><Avatar id={f.avatar} src={f.avatarUrl ?? null} size={24} />{f.nick}<Icon name="plus" size={14} /></button>
            {/each}
          {/if}
        </div>
      {/if}
    {/if}

    <div class="ctl">
      <button class="cb fx" class:off={voice.muted} onclick={() => voice.toggleMute()} aria-pressed={voice.muted} title={voice.muted ? 'Включить микрофон' : 'Выключить микрофон'}><Icon name={voice.muted ? 'micOff' : 'mic'} size={18} /></button>
      <button class="cb fx" class:off={voice.deaf} onclick={() => voice.toggleDeaf()} aria-pressed={voice.deaf} title={voice.deaf ? 'Включить звук' : 'Выключить звук (и микрофон)'}><Icon name={voice.deaf ? 'mute' : 'volume'} size={18} /></button>
      {#if voice.settings.mode === 'ptt'}
        <button class="cb fx ptt" class:on={voice.pttDown} onpointerdown={() => voice.ptt(true)} onpointerup={() => voice.ptt(false)} onpointerleave={() => voice.ptt(false)} title="Держи, чтобы говорить">PTT</button>
      {/if}
      {#if voice.room.kind === 'call'}
        <button class="cb fx" class:on={inviting} onclick={startInvite} title="Позвать друга"><Icon name="userPlus" size={18} /></button>
      {/if}
      <button class="cb fx" onclick={() => (settings = true)} title="Настройки голосового"><Icon name="settings" size={18} /></button>
      <button class="cb fx end" onclick={() => voice.leave()} title="Выйти из голосового"><Icon name="phone" size={18} />Выйти</button>
    </div>
  </aside>
{/if}

{#if settings && loadVoiceSettings}
  {#await loadVoiceSettings() then M}<M.default sheet onclose={() => (settings = false)} />{/await}
{/if}

<style>
  .vd {
    position: fixed;
    left: 18px;
    bottom: 18px;
    z-index: calc(var(--z-toast) - 1);
    width: 300px;
    display: grid;
    gap: 10px;
    padding: 12px;
    border-radius: 18px;
    background: rgba(14, 15, 21, 0.94);
    border: 1px solid var(--line-2);
    box-shadow: 0 20px 44px -22px rgba(0, 0, 0, 0.8);
    backdrop-filter: blur(14px);
  }
  .vd.ring {
    border-color: var(--ok);
    box-shadow: 0 0 0 3px var(--ok-soft), 0 20px 44px -22px rgba(0, 0, 0, 0.8);
  }
  .who {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .halo {
    border-radius: 50%;
    box-shadow: 0 0 0 3px var(--ok);
    display: grid;
  }
  .wt,
  .ht {
    display: grid;
    min-width: 0;
    flex: 1;
  }
  .wt b,
  .ht b {
    font-family: var(--f-disp);
    font-size: 16px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .wt span,
  .ht span {
    color: var(--ink-3);
    font-size: 12.5px;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    background: var(--fill-2);
    color: var(--ink-3);
  }
  .ic.live {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .people {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
    max-height: 290px;
    overflow: auto;
  }
  .pm {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px;
    border-radius: 12px;
    background: transparent;
    border: 0;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .pm:hover:not(:disabled) {
    background: var(--fill);
  }
  .pm:disabled {
    cursor: default;
  }
  .dim {
    opacity: 0.6;
  }
  .av {
    display: grid;
    border-radius: 50%;
    box-shadow: 0 0 0 2px transparent;
    transition: box-shadow 0.12s var(--ease);
  }
  .av.on {
    box-shadow: 0 0 0 2px var(--ok), 0 0 14px 2px var(--ok-soft);
  }
  .nm {
    display: grid;
    flex: 1;
    min-width: 0;
  }
  .nm b {
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm small {
    color: var(--ink-3);
    font-size: 12px;
  }
  .mut {
    color: var(--bad);
    display: grid;
  }
  .vol {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 8px 8px 50px;
    color: var(--ink-3);
    font-size: 12px;
  }
  .vol input {
    flex: 1;
    accent-color: var(--ac);
  }
  .inv {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px;
    border-radius: 12px;
    background: var(--fill);
  }
  .inv small {
    color: var(--ink-3);
  }
  .fi {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px 4px 4px;
    border-radius: 999px;
    background: var(--fill-2);
    border: 1px solid var(--line);
    color: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  .ctl {
    display: flex;
    gap: 6px;
  }
  .cb {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 38px;
    height: 38px;
    padding: 0 10px;
    border-radius: 12px;
    background: var(--fill-2);
    border: 1px solid var(--line);
    color: var(--ink-2);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  .cb:hover {
    color: var(--ink);
  }
  .cb.off {
    background: var(--bad-soft);
    color: var(--bad);
    border-color: transparent;
  }
  .cb.on {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .cb.ptt {
    font-weight: 700;
    letter-spacing: 0.04em;
  }
  .cb.end {
    margin-left: auto;
    background: var(--bad);
    color: #fff;
    border-color: transparent;
  }
  .compact .ctl .cb:not(.end):not(:first-child) {
    display: none;
  }
</style>
