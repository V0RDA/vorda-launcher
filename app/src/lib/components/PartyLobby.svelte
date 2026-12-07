<script lang="ts">
  // Карточка своего пати: обложка сборки, куда идём, участники плитками со статусом, «Позвать ещё»
  // пустой плиткой и «Запустить всем». Полоса готовности — сколько из приглашённых уже на месте.
  import Icon from '../icons/Icon.svelte';
  import Avatar from './Avatar.svelte';
  import GenCover from './GenCover.svelte';
  import Switch from './Switch.svelte';
  import LinkPath from './LinkPath.svelte';
  import { party } from '../state/party.svelte';
  import { packCovers } from '../state/packCovers.svelte';
  import type { PartyMember } from '../bridge';
  // Голос пати (lib/voice) — за внутренним флагом: без него кнопки и модуля нет
  import { loadVoice } from '../voice/flag';
  import type * as VoiceMod from '../voice/voice.svelte';
  let V = $state.raw<typeof VoiceMod | null>(null);
  void loadVoice?.().then((m) => (V = m));

  let { oninvite }: { oninvite: () => void } = $props();
  const p = $derived(party.current!);
  // Поток ядра (party.rs): друзья в пати → «Запустить» → игра открывает мир → приглашение каждому (оно живёт 30 с,
  // поэтому раньше не шлём) → ответы. Подпись «позван» зависит от того, где сейчас пати.
  // 30.11 (обращение №5): «Принял, заходит» висело вечно — теперь «В мире», когда друг правда зашёл, и «Не смог зайти»,
  // если за 4 минуты его нет в мире (ядро: party.rs apply_world по строкам «… joined the game»)
  const STATE: Record<PartyMember['state'], string> = { host: 'Хост', invited: 'Ждём ответа', joined: 'Принял, заходит', ready: 'В мире', stuck: 'Не смог зайти', declined: 'Не придёт' };
  const label = (m: PartyMember) => (m.state !== 'invited' ? STATE[m.state] : p.state === 'gathering' ? 'Позовём при запуске' : p.state === 'starting' ? 'Ждёт, пока мир откроется' : 'Ждём ответа');
  const ready = $derived(p.members.filter((m) => m.state === 'ready').length);
  const waiting = $derived(p.members.filter((m) => m.state === 'invited').length);
  const installing = $derived(p.members.filter((m) => m.state === 'joined').length);
  const guests = $derived(p.members.filter((m) => m.state !== 'host' && m.state !== 'declined').length);
  const stuck = $derived(p.members.filter((m) => m.state === 'stuck').length);
  const where = $derived(p.target.kind === 'world' ? `Мир «${p.target.worldName}»` : p.target.kind === 'new_world' ? `Новый мир «${p.target.worldName}»` : 'Мир выберете в игре');
  const cover = $derived(packCovers.of(p.target.slug));
  // 01.12: пати уже запускали, а игра хоста закрыта — «Запустить всем снова» (ядро: party_start → party::restart)
  const again = $derived(p.state !== 'gathering' && party.canStart);
  const stage = $derived(
    again
      ? 'Игра закрыта — можно запустить всем снова'
      : p.state === 'gathering'
      ? guests
        ? `Друзей в пати: ${guests} — жми «Запустить»`
        : 'Позови друзей'
      : p.state === 'starting'
        ? 'Запускаем игру и открываем мир…'
        : waiting
          ? `Приглашения ушли — ждём ответа: ${waiting}`
          : installing
            ? `Заходят: ${installing}`
            : stuck
              ? `Не смог зайти: ${stuck} — позови ещё раз или напиши другу`
              : 'Вы в игре',
  );
</script>

<section class="lob" aria-label="Твоё пати">
  <div class="hero">
    <div class="bg" aria-hidden="true">{#if cover}<img src={cover} alt="" onerror={() => packCovers.failed(cover)} />{:else}<GenCover name={p.target.name} loader="" compact />{/if}</div>
    <span class="ic"><Icon name="party" size={22} /></span>
    <div class="lt">
      <span class="lbl">Твоё пати</span>
      <b>{p.target.name}</b>
      <span class="wh"><Icon name="globe" size={14} />{where}</span>
    </div>
    <div class="prog">
      <span class="pn mono"><b>{ready + 1}</b>/{guests + 1}</span>
      <span class="pl">{stage}</span>
      <span class="pb"><i style="width: {((ready + 1) / Math.max(1, guests + 1)) * 100}%"></i></span>
    </div>
  </div>

  <ul class="mem">
    {#each p.members as m (m.id)}
      <li class="m {m.state}">
        <span class="ma"><Avatar id={m.avatar} user={m.id} size={44} ring={m.state === 'ready' || m.state === 'host' ? 'ok' : null} />
          {#if m.state === 'invited' && p.state !== 'gathering'}<i class="spin" aria-hidden="true"></i>{:else if m.state === 'ready' || m.state === 'host' || m.state === 'joined'}<span class="ok"><Icon name="check" size={11} /></span>{/if}
        </span>
        <b>{m.nick}</b>
        <span class="st">{label(m)}</span>
      </li>
    {/each}
    <li class="m add">
      <button class="addb fx" onclick={oninvite}><span class="plus"><Icon name="userPlus" size={20} /></span><b>Позвать ещё</b></button>
    </li>
  </ul>

  <!-- 05.12: кто из друзей играет напрямую и с каким пингом (VORDA Link «напрямую») -->
  <LinkPath compact />

  <!-- 01.12: пати — лобби «Поиска пати» (сайт), кто вступит — сразу в пати; выключить — только позванные друзья -->
  <div class="vis">
    <Switch checked={party.visible} label="Видно в «Поиске пати»" hint={!party.visible ? 'Скрыто — зайдут только друзья, которых ты позовёшь' : party.lobbyId ? 'Кто вступит в пати из «Поиска пати» — сразу окажется здесь' : 'Публикуем…'} onchange={(v) => party.setVisible(v)} />
  </div>

  <div class="foot">
    <button class="btn ghost fx tight" onclick={() => party.leave()}>Распустить</button>
    <!-- Голос пати: хост звонит всем, кто не отказался; участники пати — друзья хоста, между собой могут и не дружить -->
    {#if V && guests}
      <button class="btn glass fx tight" disabled={V.voice.inRoom || V.voice.busy} onclick={() => V?.voice.call(p.members.filter((m) => m.state !== 'host' && m.state !== 'declined').map((m) => m.id))}><Icon name="phone" size={16} />{V.voice.inRoom ? 'Голос идёт' : 'Голос пати'}</button>
    {/if}
    <span class="muted">{again ? 'Друзья получат приглашение снова, когда мир откроется' : p.state === 'gathering' ? 'Приглашения уйдут, когда мир откроется' : stuck ? 'Друг принял, но не зашёл — у него ошибка' : ready ? 'Друзья в мире' : 'Ждём друзей'}</span>
    <button class="btn big primary fx" disabled={!party.canStart} onclick={() => party.start()}><Icon name="play" />{again ? (guests ? 'Запустить всем снова' : 'Запустить снова') : guests ? `Запустить всем (${guests + 1})` : 'Запустить'}</button>
  </div>
</section>

<style>
  .lob {
    display: grid;
    gap: 14px;
    margin-bottom: 22px;
    max-width: 1100px;
    padding: 0 0 16px;
    border-radius: 22px;
    overflow: hidden;
    background: rgba(14, 15, 21, 0.92);
    border: 1px solid var(--ac-line);
    box-shadow: 0 18px 40px -26px var(--ac);
  }
  .hero {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 22px 20px 18px;
    isolation: isolate;
  }
  .bg {
    position: absolute;
    inset: 0;
    z-index: -1;
  }
  .bg img,
  .bg > :global(*) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .bg::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(12, 13, 19, 0.94) 20%, rgba(12, 13, 19, 0.45) 65%, rgba(12, 13, 19, 0.8)), linear-gradient(180deg, transparent 40%, rgba(14, 15, 21, 0.92));
  }
  .ic {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: 14px;
    background: var(--ac-soft);
    color: var(--ac);
    box-shadow: inset 0 0 0 1px var(--ac-line);
    flex: none;
  }
  .lt {
    flex: 1;
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .lt b {
    font-family: var(--f-disp);
    font-size: 20px;
    line-height: 1.15;
  }
  .wh {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .prog {
    display: grid;
    justify-items: end;
    gap: 4px;
    min-width: 200px;
  }
  .pn {
    font-size: 13px;
    color: var(--ink-3);
  }
  .pn b {
    font-size: 24px;
    font-weight: 800;
    color: #fff;
  }
  .pl {
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .pb {
    width: 100%;
    height: 6px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .pb i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--ac), #37d67a);
    transition: width var(--t-panel) var(--ease);
  }
  .mem {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 10px;
    list-style: none;
    padding: 0 20px;
    margin: 0;
  }
  .m {
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 14px 8px 12px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid rgba(255, 255, 255, 0.06);
    text-align: center;
    min-width: 0;
  }
  .m b {
    max-width: 100%;
    font-size: 13.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .m.ready,
  .m.host {
    border-color: rgba(55, 214, 122, 0.3);
    background: rgba(55, 214, 122, 0.06);
  }
  .m.ready .st,
  .m.host .st {
    color: var(--ok);
  }
  .m.joined .st {
    color: var(--ac);
  }
  .m.declined {
    opacity: 0.5;
  }
  .ma {
    position: relative;
    margin-bottom: 4px;
  }
  .ok {
    position: absolute;
    right: -2px;
    bottom: -2px;
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--ok);
    color: #062;
    box-shadow: 0 0 0 3px #12131a;
  }
  .st {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .m.add {
    padding: 0;
    border-style: dashed;
    border-color: rgba(255, 255, 255, 0.14);
    background: transparent;
  }
  .addb {
    display: grid;
    justify-items: center;
    gap: 4px;
    width: 100%;
    height: 100%;
    padding: 14px 8px 12px;
    border-radius: inherit;
  }
  .addb:hover {
    background: var(--ac-soft);
  }
  .plus {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-bottom: 4px;
    border-radius: 50%;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .vis {
    padding: 0 20px;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 20px;
  }
  .foot .muted {
    flex: 1;
    font-size: 13px;
  }
  .spin {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid var(--fill-3);
    border-top-color: var(--ac);
    background: #12131a;
    animation: spin 0.8s linear infinite;
  }
</style>
