<script lang="ts">
  // Полоса «Студия вдвоём» над панелью модуля: кто здесь и что правит, как идёт связь, журнал, конфликты,
  // «Позвать в Студию». Вставка в StudioPanel — одна строка: <DuoBar {slug} {pack} />.
  import Avatar from '$lib/components/Avatar.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import type { Friend } from '$lib/bridge';
  import { app } from '$lib/state/app.svelte';
  import { away, colorOf, conflictText, doingWhat } from './logic';
  import type { Me } from './session.svelte';
  import { duo, type PackInfo } from './store.svelte';
  import ConflictCard from './ConflictCard.svelte';
  import Journal from './Journal.svelte';
  import InviteDialog from './InviteDialog.svelte';

  let { slug, pack, me = null }: { slug: string; pack: PackInfo; me?: Me | null } = $props();

  const s = $derived(duo.sessions[slug] ?? null);
  const live = $derived(s?.status === 'live');
  const myself = $derived<Me | null>(me ?? (app.account ? { nick: app.account.nick, avatar: app.account.avatar } : null));
  const others = $derived(s && live ? s.members.filter((x) => x.nick !== s.me.nick) : []);
  const waiting = $derived(duo.waiting[slug] ?? null);
  const journalOpen = $derived(duo.journalFor === slug);

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 5000);
    return () => clearInterval(t);
  });

  // последняя правка друга — строкой на 6 секунд
  let flash = $state<{ by: string; label: string } | null>(null);
  let flashSeq = 0;
  $effect(() => {
    const r = s?.recent[0];
    if (!r || r.seq === flashSeq) return;
    flashSeq = r.seq;
    flash = { by: r.by, label: r.label };
    const t = setTimeout(() => (flash = null), 6000);
    return () => clearTimeout(t);
  });

  const PATH = { direct: 'напрямую', relay: 'через VORDA', local: 'в окне' } as const;
  const PATH_HINT = { direct: 'Правки идут напрямую между вашими компьютерами (WebRTC, шифрование DTLS).', relay: 'Напрямую не соединилось — правки идут через сервер VORDA, зашифрованные вашим общим ключом: сервер их прочитать не может.', local: 'Стенд: оба лаунчера в одном окне.' } as const;

  // строка о правке целиком — в подсказке: в полосе она в две строки и может не влезть
  const lineTitle = $derived(flash ? `${flash.by}: ${flash.label}` : others.map((x) => `${x.nick} ${doingWhat(x)}`).join(' · '));

  // конфликты: две карточки на виду, остальные под «Ещё N»; несколько — можно решить разом
  let allConflicts = $state(false);
  let resolving = $state(false);
  const conflictWho = $derived.by(() => {
    const who = [...new Set((s?.conflicts ?? []).map((c) => conflictText(c).who))];
    return who.length === 1 ? who[0] : 'друзей';
  });
  async function resolveAll(keepMine: boolean) {
    if (!s) return;
    resolving = true;
    try {
      for (const c of [...s.conflicts]) await s.resolve(c, keepMine);
    } finally {
      resolving = false;
    }
  }

  async function pick(f: Friend) {
    duo.inviteFor = null;
    if (!myself) return;
    await duo.invite(slug, myself, pack, f);
  }
</script>

{#if s || myself}
  <section class="duo" class:live aria-label="Студия вдвоём">
    <div class="bar">
      <span class="ttl"><Icon name="friends" size={16} />Вдвоём</span>

      {#if s && live}
        <span class="avs">
          {#each s.members as x (x.nick)}
            <span class="av" class:away={x.nick !== s.me.nick && away(x, now)} style:--c={colorOf(x.nick)} title={x.host ? `${x.nick} — хозяин сборки` : x.nick}>
              <Avatar id={x.avatar} src={x.avatarUrl ?? null} size={26} />
              {#if x.host}<i class="crown"><Icon name="crown" size={10} /></i>{/if}
            </span>
          {/each}
        </span>
      {/if}

      <span class="line" title={lineTitle || null}>
        {#if flash}
          <span class="flash"><b style:color={colorOf(flash.by)}>{flash.by}</b>: {flash.label}</span>
        {:else if waiting}
          <span class="wait"><i class="pulse"></i>Ждём ответа {waiting}…</span>
        {:else if others.length}
          {#each others as x, i (x.nick)}
            {#if i}<span class="sepdot">·</span>{/if}
            <span class:dim={away(x, now)}><b style:color={colorOf(x.nick)}>{x.nick}</b> {doingWhat(x)}{away(x, now) ? ' (отошёл)' : ''}</span>
          {/each}
        {:else if s && live}
          <span class="dim">Ты один в Студии. Друг увидит всё, что ты меняешь, как только зайдёт.</span>
        {:else if s?.status === 'connecting'}
          <span class="wait"><i class="pulse"></i>Входим в Студию друга…</span>
        {:else if s?.status === 'closed' && s.note}
          <span class="dim">{s.note}</span>
        {:else}
          <span class="dim">Правьте сборку вместе: квесты, мир, рецепты, перевод, выпуск.</span>
        {/if}
      </span>

      {#if s && live && s.path && others.length}
        <span class="path" class:relay={s.path === 'relay'} title={PATH_HINT[s.path]}>
          <i></i>{PATH[s.path]}
        </span>
      {/if}

      {#if s && live}
        <button class="btn sm ghost" aria-expanded={journalOpen} onclick={() => (duo.journalFor = journalOpen ? null : slug)}>
          <Icon name="history" size={14} />Журнал{#if s.journal.length}<span class="n">{s.journal.length}</span>{/if}
        </button>
      {/if}
      {#if (!s || s.status === 'closed' || s.host) && !waiting}
        <button class="btn sm" class:primary={!others.length} disabled={!myself} onclick={() => (duo.inviteFor = slug)} title="Позвать в Студию" aria-label="Позвать в Студию">
          <Icon name="plus" size={14} />{others.length ? '' : 'Позвать в Студию'}
        </button>
      {/if}
      {#if s && live}
        <button class="btn sm ghost" onclick={() => duo.leave(slug)} title={s.host ? 'Закрыть Студию для всех гостей' : 'Выйти из Студии друга'}>
          {s.host ? 'Закрыть' : 'Выйти'}
        </button>
      {/if}
    </div>

    {#if s && s.note && live}
      <p class="note"><Icon name="alert" size={14} />{s.note}<button class="x" onclick={() => (s.note = '')} aria-label="Скрыть">×</button></p>
    {/if}

    {#if s && s.conflicts.length}
      <div class="cfs">
        {#if s.conflicts.length > 1}
          <div class="cfhd">
            <b>Вы оба меняли одно и то же · {s.conflicts.length}</b>
            <button class="btn sm" disabled={resolving} onclick={() => resolveAll(true)}>Оставить всё моё</button>
            <button class="btn sm ghost" disabled={resolving} onclick={() => resolveAll(false)}>Взять всё у {conflictWho}</button>
          </div>
        {/if}
        {#each allConflicts ? s.conflicts : s.conflicts.slice(0, 2) as c (c.op.id)}
          <ConflictCard {c} {s} />
        {/each}
        {#if s.conflicts.length > 2}
          <button class="btn sm ghost more" aria-expanded={allConflicts} onclick={() => (allConflicts = !allConflicts)}>
            <Icon name={allConflicts ? 'up' : 'down'} size={14} />{allConflicts ? 'Свернуть' : `Ещё ${s.conflicts.length - 2}`}
          </button>
        {/if}
      </div>
    {/if}

    {#if s && journalOpen}
      <div class="journal"><Journal {s} /></div>
    {/if}
  </section>
{/if}

{#if duo.inviteFor === slug}
  <InviteDialog {s} onpick={pick} onclose={() => (duo.inviteFor = null)} />
{/if}

<style>
  .duo {
    border: 1px solid var(--line);
    background: var(--bg-2);
    border-radius: var(--r3);
    padding: 8px 10px;
    display: grid;
    /* minmax(0, …): иначе длинная строка о правке (nowrap) раздвигала колонку за край Студии */
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    margin-bottom: 14px;
    container-type: inline-size;
  }
  .duo.live {
    border-color: var(--line-2);
  }
  .bar {
    /* глобальный .bar (design/base.css) — полоска прогресса: серый фон, height 4px, overflow hidden — сбрасываем */
    height: auto;
    overflow: visible;
    background: none;
    border-radius: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    min-height: 34px;
  }
  .bar > :global(*) {
    flex: none;
  }
  .ttl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font: 600 12.5px var(--f-text);
    color: var(--ink-3);
    padding: 0 2px;
  }
  .avs {
    display: inline-flex;
  }
  .av {
    position: relative;
    display: inline-flex;
    border-radius: 30%;
    box-shadow: 0 0 0 2px var(--c);
    transition: opacity 0.3s;
  }
  .av + .av {
    margin-left: 6px;
  }
  .av.away {
    opacity: 0.45;
  }
  .crown {
    position: absolute;
    right: -5px;
    top: -6px;
    color: var(--warn);
    display: inline-flex;
  }
  .bar > .line {
    flex: 1 1 0;
    min-width: 0;
    font-size: 13px;
    line-height: 1.35;
    color: var(--ink-2);
    /* длинная подпись правки — до двух строк, целиком в подсказке */
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  /* узкая Студия: строка о правке — отдельным рядом под кнопками */
  @container (max-width: 640px) {
    .bar > .line {
      order: 9;
      flex-basis: 100%;
    }
  }
  .line b {
    font-weight: 600;
  }
  .dim {
    color: var(--ink-4);
  }
  .sepdot {
    color: var(--ink-4);
    margin: 0 6px;
  }
  .flash {
    animation: fade 0.25s ease-out;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .wait {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-3);
  }
  .pulse {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ac);
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .pulse,
    .flash {
      animation: none;
    }
  }
  .path {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .path i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
  }
  .path.relay i {
    background: var(--warn);
  }
  .n {
    margin-left: 6px;
    font: 600 11px var(--f-mono);
    color: var(--ink-3);
  }
  .note {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 12.5px;
    color: var(--warn);
  }
  .note .x {
    margin-left: auto;
    background: none;
    border: 0;
    color: var(--ink-4);
    font-size: 16px;
    cursor: pointer;
  }
  .cfs {
    display: grid;
    gap: 8px;
  }
  .cfhd {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .cfhd b {
    flex: 1 1 220px;
    font: 600 13px var(--f-text);
    color: var(--warn);
  }
  .more {
    justify-self: start;
  }
  .journal {
    border-top: 1px solid var(--line);
    padding-top: 10px;
  }
</style>
