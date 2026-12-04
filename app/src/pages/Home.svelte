<script lang="ts">
  // Главная (ТЗ §4.1, максимум 4 блока): сцена дня, персонаж, «Мои сборки», полоса «Сейчас»
  // и одна строка VORDA AI.
  import { friendsHub } from '$lib/friends/hub.svelte';
  import { onDestroy } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import Avatar from '$lib/components/Avatar.svelte';
  import Empty from '$lib/components/Empty.svelte';
  import Character from '$lib/character/Character.svelte';
  import GenCover from '$lib/components/GenCover.svelte';
  import Cover from '$lib/components/Cover.svelte';
  import Ribbon from '$lib/components/Ribbon.svelte';
  import Portal from '$lib/fx/Portal.svelte';
  import { cardStatus } from '$lib/logic/cardStatus';
  import { coverSrcset } from '$lib/logic/covers';
  import { recReason } from '$lib/logic/nowStrip';
  import { quests } from '$lib/state/quests.svelte';
  import { questGo, questState } from '$lib/logic/quests';
  import VordMark from '$lib/components/VordMark.svelte';
  import { prefs } from '$lib/state/prefs.svelte';
  import { layer } from '$lib/actions/layer';
  import { app } from '$lib/state/app.svelte';
  import { ui } from '$lib/state/ui.svelte';
  import { builder } from '$lib/builder/builderState.svelte';
  import { go } from '$lib/state/router.svelte';
  import { perf } from '$lib/state/perf.svelte';
  import { pointer } from '$lib/state/pointer.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { cardFx } from '$lib/fx/particles';
  import { call, type Friend, type PackSummary } from '$lib/bridge';
  import { playTime, plural, relTime } from '$lib/logic/text';
  import { fitFor } from '$lib/logic/filters';
  import { sfx } from '$lib/sound/audio';
  import { homeLook } from '$lib/workshop/homeLook';
  import { homeWear, needsMannequin, readLook, type HomeWear } from '$lib/workshop/homeWear';
  // WebGL2-манекен (cosmetics-hd): одна сцена вместо сотен 3D-слоёв; без WebGL2 — неподвижный CSS-манекен
  import GlMannequin from '$lib/workshop/gl/GlMannequin.svelte';
  import { loadClips, type Clip } from '$lib/workshop/clip';
  import { familyOf } from '$lib/workshop/dances';
  import WinterBanner from '$lib/components/WinterBanner.svelte';
  import { season } from '$lib/state/season.svelte';
  import { launchPortal } from '$lib/fx/launchPortal';
  import LinkSwitch from '$lib/components/LinkSwitch.svelte';
  import ChatCard from '$lib/components/ChatCard.svelte';
  import { chatConcept } from '$lib/state/chatConcept.svelte';

  // Персонаж одет в образ из Мастерской; клик — его эмоция; минуту без дела — садится на землю
  let look = $state<{ skin: string; cape: string | null }>({ skin: '/skins/arcanist.png', cape: '/skins/cape-sakura.png' });
  void homeLook().then((l) => (look = l)).catch(() => {});
  // Надеты вещи (шляпа, одежда, крылья, питомец, аура, Skin+) — главная рисует тот же манекен, что Мастерская,
  // со всеми вещами (03.12: «не отображается косметика, которую я поставил»). Клик — эмоция из образа клипом мода.
  let wear = $state.raw<HomeWear | null>(null);
  if (needsMannequin(readLook())) void homeWear().then((w) => (wear = w?.dressed ? w : null)).catch(() => {});
  let wearMove = $state<{ id: string; sub: string } | null>(null);
  let wearClip = $state.raw<Clip | null>(null);
  let wearTimer: ReturnType<typeof setTimeout> | undefined;
  let clipsP: Promise<Record<string, Clip>> | null = null;
  async function wearEmote() {
    if (!wear) return;
    const id = wear.emote && wear.emote !== 'Idle' ? wear.emote : 'wave';
    clipsP ??= loadClips().catch(() => ({}));
    const c = (await clipsP)[id] ?? null;
    clearTimeout(wearTimer);
    wearClip = c;
    wearMove = { id, sub: wear.emote === id ? wear.emoteSub : '' };
    // клип играет свою длину (до 8 с), CSS-хореография без клипа — 3 с
    wearTimer = setTimeout(() => ((wearMove = null), (wearClip = null)), Math.min(8, c?.len ?? 3) * 1000);
  }
  onDestroy(() => clearTimeout(wearTimer));
  // манекен поворачивается к курсору, как персонаж главной (Character track)
  const wearYaw = $derived(perf.rich && perf.motion && !wearMove ? -28 + pointer.mx * 22 : -28);
  const EMOTE_FOR: Record<string, string> = { wave: 'wave', nod: 'nod', shrug: 'shrug', facepalm: 'shrug', think: 'shrug', spin: 'spin', walk: 'walk', slash: 'punch', victory: 'cheer', pump: 'cheer', heart: 'wave', salute: 'wave', clap: 'cheer', zen: 'stretch', sit: 'stretch', bow: 'nod' };
  function charEmote() {
    let id = '';
    try {
      id = (JSON.parse(localStorage.getItem('vorda.workshop.look') || '{}') as { emote?: string }).emote ?? '';
    } catch {
      /* нет образа — «ура» */
    }
    const fam = id && id !== 'Idle' ? familyOf(id) : '';
    ui.cue('emote', EMOTE_FOR[fam] ?? (fam ? 'dance' : 'cheer'));
    sitting = false;
    idleAt = Date.now();
  }
  let sitting = $state(false);
  let idleAt = Date.now();
  $effect(() => {
    const wake = () => {
      idleAt = Date.now();
      if (sitting) sitting = false;
    };
    window.addEventListener('pointermove', wake, { passive: true });
    window.addEventListener('keydown', wake);
    const t = setInterval(() => {
      if (!sitting && Date.now() - idleAt > 60_000 && !portal && app.game.state !== 'running') sitting = true;
    }, 5000);
    return () => {
      window.removeEventListener('pointermove', wake);
      window.removeEventListener('keydown', wake);
      clearInterval(t);
    };
  });

  const cur = $derived(app.current);
  const list = $derived(app.sortedLibrary);
  let world = $state<string | null>(null);
  let worldOpen = $state(false);
  let moreOpen = $state(false);
  let windup = $state(false);
  // Кнопки-открыватели меню: повторный клик по ним закрывает, на них возвращается фокус после Esc
  let worldBtn = $state<HTMLButtonElement | null>(null);
  let moreBtn = $state<HTMLButtonElement | null>(null);
  /**
   * Портал запуска: full — прыжок персонажа; calm — спокойнее (системное «уменьшение движения» или слабый ПК):
   * персонаж плавно опускается в портал; short — короткая вспышка, только если игрок сам выбрал «Меньше движения».
   */
  let portal = $state<null | 'full' | 'calm' | 'short'>(null);

  $effect(() => {
    world = cur?.worlds.slice().sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0))[0]?.id ?? null;
  });
  // world: id (папка) существующего мира; NEW — «Новый мир»: игра откроет главное меню
  const NEW = '\u0000new';
  const worldName = $derived(world === NEW ? 'Новый мир' : (cur?.worlds.find((w) => w.id === world)?.name ?? 'Без входа в мир'));

  // Полоса «Сейчас»: только реальные данные, пустые карточки не показываем
  let friend = $state<Friend | null>(null);
  let rec = $state<PackSummary | null>(null);
  // Battle Pass на главной (владелец 29.11: «вынеси сюда вместо чего-то, полоской прохождения») — вместо «Совета», пока идёт сезон
  let pass = $state.raw<import('$lib/bridge/monetize').PassView | null>(null);
  void call('pass_get').then((p) => (pass = p)).catch(() => {});
  const passOn = $derived(!!pass && pass.state !== 'over');
  const passNext = $derived(pass ? pass.tiers.find((t) => t.level === Math.min(pass!.levels, pass!.level + 1)) ?? null : null);
  const passPct = $derived(pass ? (pass.level >= pass.levels ? 100 : Math.round(((pass.xp % pass.xpPerLevel) / pass.xpPerLevel) * 100)) : 0);
  const passDays = $derived(pass ? Math.max(0, Math.ceil((Date.parse(pass.state === 'soon' ? pass.season.start : pass.season.end) - Date.now()) / 864e5)) : 0);
  void call('friends_list').then((f) => (friend = f.find((x) => x.presence === 'playing' && x.joinable) ?? null)).catch(() => {});
  // Задание для полосы «Сейчас»: награда ждёт — первым, иначе самое близкое к концу (общее состояние с панелью)
  void quests.load();
  const quest = $derived(quests.sorted.find((x) => !x.claimed) ?? null);
  const friendPack = $derived(friend ? app.library.find((i) => i.packId === friend!.packId) ?? null : null);
  void call('catalog_recommend', { limit: 6 }).then((r) => (rec = r.find((p) => fitFor(p, app.system) === 'good') ?? r[0] ?? null)).catch(() => {});

  ui.hints = [['Enter', 'Играть']];
  onDestroy(() => (ui.hints = []));

  function select(slug: string) {
    if (app.selected === slug) return;
    app.selected = slug;
    sfx('select');
    ui.cue('turn');
  }
  // Вердикт выбранной сборки: «Не запустится» — вместо «Играть» ведём к причине
  $effect(() => {
    const c = cur;
    if (c && c.state !== 'installing') void app.verify(c.slug);
  });
  const verdict = $derived(cur ? app.verdicts[cur.slug] : undefined);
  function play(force = false) {
    if (!cur || portal) return;
    if (verdict?.level === 'fatal' && !force) return go({ name: 'instance', slug: cur.slug, tab: 'content' });
    if (cur.state === 'error') return go({ name: 'instance', slug: cur.slug, tab: 'service' });
    if (cur.state === 'installing') return toasts.show({ title: 'Сборка ещё ставится', text: 'Прогресс — на карточке и в центре управления (Tab).', icon: 'download' });
    if (app.needAccount()) return;
    const slug = cur.slug;
    const w = world === NEW ? null : world;
    const fresh = world === NEW;
    // Портал открывается под персонажем, он прыгает вперёд и проваливается; когда скрылся — экран запуска.
    // 28.11: при «уменьшении движения» в Windows портал раньше сводился к вспышке на 0,4 с, а персонаж просто исчезал —
    // владелец: «спокойнее, а не выключено». Теперь — спокойная версия; совсем коротко — только по выбору в лаунчере.
    const mode = launchPortal(perf.motion, perf.rich, prefs.v.motion);
    portal = mode;
    if (mode !== 'short') ui.cue('dive', mode === 'calm' ? 'calm' : undefined);
    setTimeout(() => app.launch(slug, w, force, fresh), mode === 'short' ? 380 : 2050);
  }
  const fix = () => cur && (ui.fix = { slug: cur.slug });
  // 04.12 (правило владельца): к другу в мир — только по приглашению: просим его позвать
  const join = (f: Friend) => void friendsHub.askInvite(f);

  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' && (document.activeElement === document.body || document.activeElement?.closest('.hero'))) {
      if ((document.activeElement as HTMLElement)?.tagName === 'BUTTON') return;
      e.preventDefault();
      play();
    }
  }

  const px = $derived(Math.max(8, Math.min(16, (window.innerHeight * 0.55) / 32)));
  let tiles: HTMLElement[] = $state([]);
  /** Лист «Сменить фон» */
  let bgOpen = $state(false);
  /** Лист «Обложка сборки» для выбранной сборки */
  let coverOpen = $state(false);
  const rr = $derived(rec ? recReason(rec, { liked: prefs.v.likedGenres, fit: fitFor(rec, app.system) }) : null);
</script>

<svelte:window onkeydown={key} onresize={() => (tiles = tiles)} />

<div class="home">
  <section class="left">
    {#if season.winter}<WinterBanner />{/if}
    {#if cur}
      <div class="hero">
        <div class="lbl eyebrow">
          {#if cur.state === 'running'}<span class="dot ok"></span>Сейчас в игре{:else if cur.lastPlayed}Продолжить · {relTime(cur.lastPlayed)}{:else}Готова к первому запуску{/if}
        </div>
        {#key cur.slug}
          <h1 class="title disp">{cur.name}</h1>
          <p class="phrase">{cur.phrase}</p>
        {/key}
        <div class="meta mono">
          <span>{cur.loader} {cur.version}</span>
          {#if cur.modCount}<span>{cur.modCount} {plural(cur.modCount, ['мод', 'мода', 'модов'])}</span>{/if}
          <span title="Время в игре">{playTime(cur.playMinutes)}</span>
        </div>
        {#if verdict?.level === 'warning' && app.crashed[cur.slug]}
          <div class="soft">
            <span class="sc"><i></i>Может не запуститься</span>
            <span class="muted">{verdict.issues[0]?.title ?? 'Есть сомнительные моды'}</span>
            <button class="lnk fx tight" onclick={fix}><Icon name="wand" size={14} />Исправить с VORDA AI</button>
          </div>
        {/if}
        <div class="acts">
          {#if cur.state === 'error'}
            <button class="btn big danger fx" onclick={() => go({ name: 'instance', slug: cur.slug, tab: 'service' })}><Icon name="wrench" />Починить</button>
          {:else if cur.state === 'installing'}
            <button class="btn big fx" disabled><span class="spin"></span>Ставим… {Math.round((cur.progress ?? 0) * 100)}%</button>
          {:else if verdict?.level === 'fatal'}
            <div class="blocked">
              <div class="brow">
                <button class="btn big primary fx" onclick={fix}><Icon name="wand" />Исправить с VORDA AI</button>
                <button class="btn big danger fx" onclick={() => play()} title={verdict.issues[0]?.detail}><Icon name="alert" />Не запустится</button>
              </div>
              <span class="why">{verdict.issues[0]?.title ?? 'Набор модов не сходится'} · <button class="quiet fx tight" onclick={() => play(true)}>Запустить всё равно</button></span>
            </div>
          {:else}
            <button class="btn big primary fx playbtn" onclick={() => play()} onpointerenter={() => (windup = true)} onpointerleave={() => (windup = false)} onfocus={() => (windup = true)} onblur={() => (windup = false)}>
              <Icon name="play" />{cur.lastPlayed ? 'Продолжить' : 'Играть'}
            </button>
            <LinkSwitch slug={cur.slug} />
          {/if}
          {#if cur.worlds.length}
            <div class="drop">
              <button bind:this={worldBtn} class="btn big glass fx" aria-haspopup="listbox" aria-expanded={worldOpen} onclick={() => ((worldOpen = !worldOpen), sfx(worldOpen ? 'open' : 'close'))}>
                <Icon name="worlds" size={18} /><span class="wn">{worldName}</span><Icon name="down" size={16} />
              </button>
              {#if worldOpen}
                <div class="menu panel" role="listbox" aria-label="Мир для входа" use:layer={{ close: () => (worldOpen = false), opener: worldBtn }}>
                  {#each cur.worlds as w (w.id)}
                    <button class="mi fx tight" role="option" aria-selected={w.id === world} onclick={() => ((world = w.id), (worldOpen = false), sfx('select'))}>
                      <span>{w.name}</span><span class="muted">{w.mode} · {relTime(w.lastPlayed)}</span>
                    </button>
                  {/each}
                  <button class="mi fx tight" role="option" aria-selected={world === NEW} onclick={() => ((world = NEW), (worldOpen = false))}><span>Новый мир</span></button>
                </div>
              {/if}
            </div>
          {/if}
          <div class="drop">
            <button bind:this={moreBtn} class="btn big glass fx sq" aria-label="Ещё действия" title="Ещё" aria-haspopup="menu" aria-expanded={moreOpen} onclick={() => ((moreOpen = !moreOpen), sfx(moreOpen ? 'open' : 'close'))}><Icon name="more" /></button>
            {#if moreOpen}
              <div class="menu panel" role="menu" use:layer={{ close: () => (moreOpen = false), opener: moreBtn }}>
                <button class="mi fx tight" role="menuitem" onclick={() => go({ name: 'instance', slug: cur.slug })}><Icon name="library" size={16} />Открыть в библиотеке</button>
                <button class="mi fx tight" role="menuitem" onclick={() => ((moreOpen = false), (ui.optimize = cur.slug))}><Icon name="gauge" size={16} />Оптимизировать</button>
                <button class="mi fx tight" role="menuitem" onclick={() => ((moreOpen = false), (ui.sharePack = cur.slug))}><Icon name="share" size={16} />Поделиться с другом</button>
                <button class="mi fx tight" role="menuitem" onclick={() => ((moreOpen = false), (coverOpen = true))}><Icon name="image" size={16} />Сменить обложку</button>
                <button class="mi fx tight" role="menuitem" onclick={() => go({ name: 'instance', slug: cur.slug, tab: 'settings' })}><Icon name="sliders" size={16} />Настройки сборки</button>
                <button class="mi fx tight" role="menuitem" onclick={() => ((moreOpen = false), call('instance_open_folder', { slug: cur.slug, folder: 'root' }))}><Icon name="folder" size={16} />Открыть папку</button>
                <button class="mi fx tight" role="menuitem" onclick={() => ((moreOpen = false), ui.ai(`Помоги со сборкой «${cur.name}»`))}><Icon name="ai" size={16} />Спросить VORDA AI</button>
              </div>
            {/if}
          </div>
        </div>
      </div>

      <div class="row">
        <div class="lbl">Мои сборки <span class="muted">· {list.length}</span></div>
        <Ribbon label="Мои сборки">
        {#snippet children(track)}
        <div class="car" role="listbox" aria-label="Мои сборки" aria-orientation="horizontal" use:track>
          {#each list as i, k (i.slug)}
            {@const sel = i.slug === cur.slug}
            {@const chip = cardStatus({ status: i.state, verdict: app.verdicts[i.slug]?.level ?? i.verify?.level ?? null, progress: i.progress, error: i.error, crashed: !!app.crashed[i.slug] })}
            <button
              bind:this={tiles[k]}
              class="tile fx"
              class:sel
              role="option"
              aria-selected={sel}
              aria-label="{i.name}{i.state === 'update' ? ', есть обновление' : ''}{i.state === 'error' ? ', ошибка' : ''}"
              onclick={() => select(i.slug)}
              ondblclick={() => (select(i.slug), play())}
              onfocus={(e) => e.currentTarget.matches(":focus-visible") && select(i.slug)}
              onpointerenter={(e) => cardFx.enter(e.currentTarget as HTMLElement, i.effect)}
              onpointerleave={(e) => cardFx.leave(e.currentTarget as HTMLElement)}
            >
              {#if i.cover}<img src={i.cover} srcset={coverSrcset(i.cover) ?? undefined} sizes="auto" alt="" loading="lazy" decoding="async" width="320" height="180" />{:else}<span class="gen"><GenCover name={i.name} loader={i.loader} modCount={i.modCount} compact /></span>{/if}
              <span class="shade"></span>
              {#if chip && chip.kind !== 'ok' && chip.kind !== 'busy'}<span class="st {chip.kind}"><i></i>{chip.label}</span>{/if}
              <span class="tt">
                <span class="tn disp">{i.name}</span>
                <span class="ts mono">{i.state === 'installing' ? `Ставим… ${Math.round((i.progress ?? 0) * 100)}%` : playTime(i.playMinutes)}</span>
              </span>
              {#if i.state === 'installing'}<span class="bar tb"><i style:transform="scaleX({i.progress ?? 0})"></i></span>{/if}
            </button>
          {/each}
          <button class="tile add fx" onclick={() => go({ name: 'packs' })}>
            <Icon name="plus" size={26} /><span>Найти сборку</span>
          </button>
        </div>
        {/snippet}
        </Ribbon>
      </div>
    {:else}
      <div class="hero">
        <div class="lbl eyebrow">Добро пожаловать в VORDA</div>
        <h1 class="title disp">Начнём с первой сборки</h1>
        <div class="acts">
          <button class="btn big primary fx" onclick={() => go({ name: 'packs' })}><Icon name="packs" />Открыть каталог</button>
          <button class="btn big fx" onclick={() => builder.openStudio()}><Icon name="pickaxe" />Собрать свою</button>
        </div>
      </div>
      <div class="row"><Empty icon="library" title="Библиотека пока пустая" action={{ label: 'Подобрать с VORDA AI', icon: 'ai', run: () => go({ name: 'packs' }) }} /></div>
    {/if}

    <!-- «Музей друзей» (lib/museum) — сюрприз к 01.12: только в сборке с VITE_VORDA_MUSEUM=1, иначе вырезается из бандла. -->
    {#if import.meta.env.VITE_VORDA_MUSEUM === '1'}
      {#await import('$lib/museum/FriendsMuseum.svelte') then m}<m.default />{/await}
    {/if}

    {#if friend || quest || rec || chatConcept.mode === '3'}
      <div class="now" aria-label="Сейчас">
        <!-- концепция 3 (пожелание из TG): чаты с друзьями прямо на главной -->
        {#if chatConcept.mode === '3'}<ChatCard />{/if}
        {#if friend}
          <!-- друг в игре: обложка его сборки фоном, аватар с «живым» кольцом, вход одной кнопкой -->
          <div class="nc fr">
            <span class="bg" aria-hidden="true"><Cover src={friendPack?.cover} name={friend.activity ?? friend.nick} loader="Forge" /></span>
            <span class="why"><i class="live"></i>Друг сейчас в игре</span>
            <div class="nr">
              <span class="avl"><Avatar id={friend.avatar} user={friend.id} size={40} /></span>
              <div class="nt"><b>{friend.nick}</b><span>{friend.activity}</span></div>
            </div>
            <button class="cta fx tight" disabled={friendsHub.askedRecently(friend.id)} onclick={() => join(friend!)} title="Зайти можно только по приглашению — друг получит запрос"><Icon name="send" size={15} />{friendsHub.askedRecently(friend.id) ? 'Попросили' : 'Попросить приглашение'}</button>
          </div>
        {/if}
        {#if quest}
          {@const s = questState(quest)}
          {@const g = questGo(quest.title)}
          <!-- задание: награда ждёт — «Забрать» прямо здесь, иначе прогресс и что сделать -->
          <div class="nc qs" class:ready={s === 'ready'}>
            <span class="why"><Icon name="quest" size={12} />{s === 'ready' ? 'Награда ждёт!' : 'Задание недели'}</span>
            <button class="nr qbody fx tight" onclick={() => ui.open('quests')} title="Все задания недели">
              <span class="ni"><Icon name={s === 'ready' ? 'gift' : g.icon} size={19} /></span>
              <span class="nt">
                <b>{quest.title}</b>
                {#if s !== 'ready'}<span class="qbar"><i style:width="{Math.min(100, (quest.progress / quest.goal) * 100)}%"></i></span>{/if}
              </span>
            </button>
            <div class="qfoot">
              <span class="rw"><VordMark size={16} /><b class="mono">+{quest.reward}</b>{#if s !== 'ready'}<span class="pn mono">{quest.progress}/{quest.goal}</span>{/if}</span>
              {#if s === 'ready'}
                <button class="cta gold fx tight" disabled={quests.busy === quest.id} onclick={() => quests.claim(quest!)}><Icon name="gift" size={15} />Забрать</button>
              {:else}
                <button class="lnk fx tight" onclick={() => ui.open('quests')}>Все задания<Icon name="next" size={13} /></button>
              {/if}
            </div>
          </div>
        {/if}
        {#if passOn && pass}
          <!-- Battle Pass: уровень, полоска до следующего, ближайшая награда; «Забрать N», когда есть что -->
          <button class="nc bp fx" class:ready={pass.ready > 0} onclick={() => ui.open('pass')} title="Battle Pass «{pass.season.title}»">
            <span class="why"><Icon name="snow" size={12} />Battle Pass «{pass.season.title}»{#if pass.state === 'soon'} · через {passDays} {passDays === 1 ? 'день' : passDays < 5 ? 'дня' : 'дней'}{:else if pass.state === 'live'} · ещё {passDays} дн.{/if}</span>
            <span class="bpRow">
              <span class="bpLv mono"><b>{pass.level}</b><small>/{pass.levels}</small></span>
              <span class="bpMid">
                <span class="bpBar"><i style:width="{pass.state === 'soon' ? 0 : passPct}%"></i></span>
                <span class="bpNext">{#if pass.ready > 0}Можно забрать: {pass.ready}{:else if pass.level >= pass.levels}Путь пройден!{:else if passNext}Дальше: {passNext.free.title}{/if}</span>
              </span>
            </span>
            <span class="more">{pass.ready > 0 ? 'Забрать награды' : pass.state === 'soon' ? 'Посмотреть награды' : 'Открыть пропуск'}<Icon name="next" size={13} /></span>
          </button>
        {:else if rec && rr}
          <!-- совет: обложка сборки на всю карточку, почему советуем и потянет ли ПК -->
          <button class="nc rc fx" onclick={() => go({ name: 'pack', id: rec!.id })}>
            <span class="bg" aria-hidden="true"><Cover src={rec.cover} id={rec.id} name={rec.name} loader={rec.loader} /></span>
            <span class="why"><Icon name="sparkles" size={12} />{rr.why}</span>
            <span class="nt"><b class="rn">{rec.name}</b><span class="fit">{rr.fit}</span></span>
            <span class="more">Подробнее<Icon name="next" size={13} /></span>
          </button>
        {/if}
      </div>
    {/if}

  </section>

  <section class="stage" aria-label="Персонаж">
    <div class="who" class:gone={portal === 'short'} data-calm={portal === 'calm' ? '' : undefined} style:transform={perf.rich && perf.motion ? `translate3d(${(-pointer.mx * 26).toFixed(1)}px,${(-pointer.my * 10).toFixed(1)}px,0)` : 'none'}>
      {#if portal}<span class="pz" style:bottom="{-Math.round(px * 32 * 0.62 * 0.28)}px"><Portal width={Math.round(px * 32)} reduced={portal === 'short'} calm={portal === 'calm'} ondone={() => (portal = null)} /></span>{/if}
      {#if wear}
        <button class="wearbtn" title="Нажми — покажет эмоцию" aria-label="Твой персонаж в образе из Мастерской: нажми, чтобы он показал эмоцию" onclick={() => { idleAt = Date.now(); void wearEmote(); }}>
          <GlMannequin skin={wear.skin} slim={wear.slim} {px} yaw={wearYaw} items={wear.items} models={wear.models} cape={wear.cape} capeItem={wear.capeItem} skinplus={wear.skinplus ? { ...wear.skinplus, moving: !!wearMove } : null} move={wearMove ?? (sitting ? { id: 'sit', sub: '' } : null)} clip={wearClip} still={!perf.rich} fx={perf.rich} label="Твой персонаж в образе из Мастерской" />
        </button>
      {:else}
        <Character skin={look.skin} cape={look.cape} {px} yaw={-28} still={!perf.rich} track={perf.rich && perf.motion && !sitting} cue={ui.charCue} {windup} {sitting} title="Нажми — покажет эмоцию" label="Твой персонаж: нажми, чтобы он показал эмоцию" onclick={charEmote} />
      {/if}
    </div>
    <!-- панель у ног персонажа: две иконки, подпись выезжает при наведении/фокусе -->
    <div class="dock" role="toolbar" aria-label="Персонаж и фон" style:right="max(12px, calc(50% - {Math.round(px * 8 + 14 + 88)}px))">
      <button class="dk fx tight" onclick={() => go({ name: 'workshop' })} aria-label="Мастерская"><Icon name="shirt" size={17} /><span class="dl">Мастерская</span></button>
      <i class="dsep" aria-hidden="true"></i>
      <button class="dk fx tight" onclick={() => ((bgOpen = true), sfx('open'))} aria-label="Сменить фон" aria-haspopup="dialog"><Icon name="image" size={17} /><span class="dl">Сменить фон</span></button>
    </div>
  </section>
  {#if coverOpen && cur}
    {#await Promise.all([import('$lib/builder/CoverPicker.svelte'), import('$lib/logic/localCovers')]) then [M, lc]}
      <M.default value={lc.getLocalCover(cur.slug)} resetLabel="Вернуть как было" onpick={(c) => (lc.setLocalCover(cur.slug, c), void app.refreshLibrary())} onclose={() => ((coverOpen = false), sfx('close'))} />
    {/await}
  {/if}
  {#if bgOpen}
    {#await import('$lib/backgrounds/BgSheet.svelte') then M}<M.default onclose={() => ((bgOpen = false), sfx('close'))} />{/await}
  {/if}
</div>

<style>
  /* панель-«пилюля» у ног персонажа: мягкое стекло, тонкая обводка в цвет темы */
  /* держится правым краем: подпись раскрывает пилюлю влево, за край колонки ничего не уходит */
  .dock {
    position: absolute;
    bottom: 22px;
    width: max-content;
    white-space: nowrap;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px;
    border-radius: 99px;
    pointer-events: auto;
    background: rgba(12, 13, 18, 0.42);
    border: 1px solid color-mix(in srgb, var(--ac) 28%, rgba(255, 255, 255, 0.1));
    box-shadow:
      0 10px 30px -12px rgba(0, 0, 0, 0.6),
      inset 0 1px 0 rgba(255, 255, 255, 0.06);
    backdrop-filter: blur(14px) saturate(140%);
    animation: dockIn 0.5s 0.35s var(--ease-in) both;
  }
  @keyframes dockIn {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .dk {
    display: inline-flex;
    align-items: center;
    height: 36px;
    min-width: 36px;
    padding: 0 9px;
    border: 0;
    border-radius: 99px;
    background: none;
    color: var(--ink-2);
    cursor: pointer;
    transition:
      background var(--t-micro) var(--ease),
      color var(--t-micro) var(--ease);
  }
  .dk:hover,
  .dk:focus-visible {
    color: var(--ink);
    background: color-mix(in srgb, var(--ac) 18%, rgba(255, 255, 255, 0.04));
  }
  .dk:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 1px;
  }
  /* подпись: скрыта, выезжает при наведении */
  .dl {
    max-width: 0;
    overflow: hidden;
    white-space: nowrap;
    font-size: 12.5px;
    font-weight: 600;
    opacity: 0;
    transition:
      max-width 0.28s var(--ease),
      opacity 0.2s var(--ease),
      margin 0.28s var(--ease);
  }
  .dk:hover .dl,
  .dk:focus-visible .dl {
    max-width: 160px;
    opacity: 1;
    margin-left: 7px;
  }
  .dsep {
    width: 1px;
    height: 18px;
    background: rgba(255, 255, 255, 0.12);
  }
  .home {
    position: relative;
    height: 100%;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr) 32%;
  }
  .left {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: 0 0 52px 48px;
    gap: 14px;
  }
  /* 28.11 (размер интерфейса 125–150 %): герой не сжимается меньше своего содержимого — раньше на невысоком окне
     полоса «Сейчас» вставала в столбик, герой сжимался до 40 px, и название с «Продолжить» уезжали под шапку */
  .hero {
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: 12px;
    padding-bottom: 6px;
  }
  .eyebrow {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title {
    font-size: clamp(34px, 4.2vw, 56px);
    font-weight: 700;
    line-height: 1.04;
    letter-spacing: -0.03em;
    text-shadow: 0 6px 40px rgba(0, 0, 0, 0.45);
    animation: up 0.6s var(--ease-in) both;
  }
  .phrase {
    max-width: 560px;
    font-size: 16px;
    color: var(--ink-2);
    text-shadow: 0 1px 12px rgba(0, 0, 0, 0.6);
    animation: up 0.6s 0.06s var(--ease-in) both;
  }
  .meta {
    display: flex;
    gap: 18px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .acts {
    display: flex;
    gap: 10px;
    margin-top: 6px;
  }
  .playbtn {
    min-width: 200px;
    box-shadow: 0 0 0 0 transparent;
    transition:
      box-shadow var(--t-el),
      transform var(--t-micro) var(--ease);
  }
  .playbtn:hover,
  .playbtn:focus-visible {
    box-shadow: 0 0 36px color-mix(in srgb, var(--ac) 55%, transparent);
  }
  .blocked {
    display: grid;
    gap: 4px;
    justify-items: start;
  }
  .brow {
    display: flex;
    gap: 10px;
  }
  .blocked .why {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .soft {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 13px;
  }
  .sc {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 26px;
    padding: 0 10px;
    border-radius: 13px;
    background: var(--warn-soft);
    color: var(--warn);
    font-weight: 800;
    font-size: 12.5px;
  }
  .sc i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
  }
  .lnk {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: 6px;
    color: var(--ac);
    font-weight: 800;
  }
  .lnk:hover {
    background: var(--ac-soft);
  }
  .quiet {
    padding: 2px 6px;
    border-radius: 6px;
    font-size: 12px;
    color: var(--ink-3);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .quiet:hover {
    color: #fff;
  }
  .sq {
    width: 54px;
    padding: 0;
  }
  .wn {
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .drop {
    position: relative;
  }
  .menu {
    position: absolute;
    left: 0;
    bottom: calc(100% + 8px);
    z-index: 5;
    min-width: 260px;
    padding: 6px;
    display: grid;
    gap: 2px;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.6);
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .mi {
    display: flex;
    align-items: center;
    gap: 10px;
    justify-content: space-between;
    padding: 10px 12px;
    border-radius: var(--r1);
    font-weight: 700;
  }
  .mi:hover {
    background: var(--fill);
  }
  [role='menu'] .mi {
    justify-content: flex-start;
  }
  .mi .muted {
    font-size: 12px;
    font-weight: 500;
  }
  .row {
    display: grid;
    gap: 8px;
  }
  .car {
    display: flex;
    gap: 12px;
    padding: 10px 24px 10px 4px;
    margin-left: -4px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .car::-webkit-scrollbar {
    display: none;
  }
  .tile {
    position: relative;
    flex: none;
    width: 190px;
    height: 124px;
    border-radius: var(--r2);
    overflow: visible;
    transition: transform 180ms var(--ease);
  }
  .tile img,
  .tile .gen,
  .tile .shade {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: var(--r2);
  }
  .tile .gen {
    overflow: hidden;
  }
  .tile .gen > :global(*) {
    width: 100%;
    height: 100%;
  }
  .st {
    position: absolute;
    top: 8px;
    left: 8px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 22px;
    padding: 0 8px;
    border-radius: 11px;
    font-size: 11px;
    font-weight: 800;
    background: rgba(8, 9, 12, 0.82);
  }
  .st i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
  }
  .st.bad {
    color: var(--bad);
  }
  .st.warn {
    color: var(--warn);
  }
  .st.info {
    color: var(--ac);
  }
  /* 28.11: подпись читается на любой обложке. Своя обложка бывает светлым скриншотом с текстом — на прежнем
     затемнении (с середины и до 75 %) название сливалось с буквами картинки. Теперь низ плитки почти глухой. */
  .tile .shade {
    background: linear-gradient(180deg, rgba(6, 7, 10, 0) 16%, rgba(6, 7, 10, 0.74) 48%, rgba(6, 7, 10, 0.95) 76%);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.1);
  }
  .tile:hover {
    transform: translateY(-6px);
  }
  .tile.sel {
    width: 300px;
    transform: translateY(-6px);
    animation: grow var(--t-panel) var(--ease-in);
  }
  .tile.sel .shade {
    box-shadow:
      inset 0 0 0 2px var(--ac),
      0 16px 40px rgba(0, 0, 0, 0.5);
  }
  .tt {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 10px;
    display: grid;
    gap: 2px;
    text-align: left;
  }
  .tn {
    font-size: 14px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tn,
  .ts {
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.7),
      0 0 14px rgba(0, 0, 0, 0.5);
  }
  .sel .tn {
    font-size: 17px;
  }
  .ts {
    font-size: 11px;
    color: var(--ink-2);
  }
  .tb {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 4px;
  }
  .add {
    display: grid;
    place-items: center;
    align-content: center;
    gap: 6px;
    width: 124px;
    border: 1px dashed var(--line-2);
    background: rgba(255, 255, 255, 0.03);
    color: var(--ink-3);
    font-weight: 700;
    font-size: 13px;
  }
  .add:hover {
    color: #fff;
    background: var(--fill);
  }
  .now {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
    padding-right: 24px;
  }
  .nc {
    position: relative;
    display: grid;
    align-content: space-between;
    gap: 10px;
    min-width: 0;
    min-height: 118px;
    padding: 12px 14px;
    border-radius: 18px;
    background: rgba(12, 14, 20, 0.78);
    border: 1px solid rgba(255, 255, 255, 0.08);
    text-align: left;
    overflow: hidden;
    transition:
      transform var(--t-micro) var(--ease),
      border-color var(--t-el),
      box-shadow var(--t-el);
  }
  .nc:hover {
    transform: translateY(-2px);
    border-color: rgba(255, 255, 255, 0.16);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.35);
  }
  /* фон — обложка, затемнённая слева, чтобы текст читался */
  .bg {
    position: absolute;
    inset: 0;
    z-index: 0;
    opacity: 0.55;
    pointer-events: none;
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
    background: linear-gradient(100deg, rgba(10, 12, 18, 0.96) 35%, rgba(10, 12, 18, 0.55) 75%, rgba(10, 12, 18, 0.35));
  }
  .nc > :not(.bg) {
    position: relative;
    z-index: 1;
  }
  .why {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--ink-3);
  }
  .live {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 0 0 rgba(107, 224, 196, 0.6);
    animation: live 1.6s ease-out infinite;
  }
  .nr {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .avl {
    border-radius: 12px;
    box-shadow: 0 0 0 2px var(--ok), 0 0 16px rgba(107, 224, 196, 0.45);
  }
  .nt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 4px;
  }
  .nt b {
    font-size: 14.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nt > span {
    font-size: 12.5px;
    color: var(--ink-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cta {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 32px;
    padding: 0 14px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    font-size: 13.5px;
    font-weight: 800;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.16);
    backdrop-filter: blur(6px);
    transition: transform var(--t-micro) var(--ease);
  }
  .cta:hover {
    transform: translateY(-1px);
  }
  .cta.gold {
    background: linear-gradient(100deg, #ffcf6b, #2ed3a7);
    color: #0b1310;
    box-shadow: 0 6px 18px rgba(46, 211, 167, 0.35);
  }
  /* задание */
  .qs {
    background:
      radial-gradient(120% 140% at 100% 0%, rgba(46, 211, 167, 0.12), transparent 60%),
      rgba(12, 14, 20, 0.82);
  }
  .qs.ready {
    background:
      linear-gradient(#141a19, #141a19) padding-box,
      linear-gradient(120deg, #ffcf6b, #2ed3a7) border-box;
    border: 1.5px solid transparent;
    box-shadow: 0 10px 30px rgba(46, 211, 167, 0.2);
  }
  .qbody {
    text-align: left;
    border-radius: 10px;
  }
  .ni {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .ready .ni {
    background: linear-gradient(135deg, #ffcf6b, #f2a36c);
    color: #1b1206;
    animation: wig 2.4s ease-in-out infinite;
  }
  .qbar {
    display: block;
    height: 7px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .qbar i {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: linear-gradient(90deg, #44b8f0, #2ed3a7 60%, #8be86c);
    box-shadow: 0 0 10px rgba(46, 211, 167, 0.5);
  }
  .qfoot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .rw {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .rw b {
    font-size: 15px;
    font-weight: 800;
    color: #6be8bd;
  }
  .pn {
    margin-left: 4px;
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .lnk {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .lnk:hover {
    color: #fff;
  }
  /* совет */
  .bp { background: linear-gradient(135deg, rgba(120, 190, 255, 0.16), rgba(12, 14, 20, 0.86) 60%); border-color: rgba(150, 205, 255, 0.28); }
  .bp.ready { border-color: rgba(255, 196, 77, 0.55); box-shadow: 0 0 0 1px rgba(255, 196, 77, 0.25), 0 12px 30px -14px rgba(255, 196, 77, 0.6); }
  .bpRow { position: relative; z-index: 1; display: flex; align-items: center; gap: 12px; }
  .bpLv { display: flex; align-items: baseline; gap: 1px; }
  .bpLv b { font-size: 30px; line-height: 1; color: #cfe8ff; }
  .bpLv small { font-size: 13px; color: var(--ink-3, #8a90a0); }
  .bpMid { display: grid; gap: 6px; min-width: 0; flex: 1; }
  .bpBar { height: 8px; border-radius: 99px; background: rgba(255, 255, 255, 0.08); overflow: hidden; }
  .bpBar i { display: block; height: 100%; border-radius: inherit; background: linear-gradient(90deg, #7cc4ff, #c9b4ff); box-shadow: 0 0 10px rgba(124, 196, 255, 0.7); transition: width 0.8s var(--ease); }
  .bp.ready .bpBar i { background: linear-gradient(90deg, #ffc44d, #ffe08a); }
  .bpNext { font-size: 12.5px; color: var(--ink-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bp.ready .bpNext { color: #ffd27a; font-weight: 600; }
  .rc .bg {
    opacity: 0.85;
  }
  .rn {
    font-size: 16px !important;
  }
  .fit {
    color: #6be8bd !important;
    font-weight: 700;
  }
  .more {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .rc:hover .more {
    color: #fff;
  }
  @keyframes live {
    70% {
      box-shadow: 0 0 0 7px rgba(107, 224, 196, 0);
    }
    100% {
      box-shadow: 0 0 0 0 rgba(107, 224, 196, 0);
    }
  }
  @keyframes wig {
    0%,
    86%,
    100% {
      transform: none;
    }
    90% {
      transform: rotate(-10deg) scale(1.08);
    }
    95% {
      transform: rotate(8deg) scale(1.08);
    }
  }
  .stage {
    position: relative;
    pointer-events: none;
  }
  /* Слой параллакса 2 — двигается вместе с холмами сцены */
  .who {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 64px;
    display: flex;
    justify-content: center;
    pointer-events: none;
    transition: transform 1.2s var(--ease);
  }
  .who > :global(*) {
    pointer-events: auto;
  }
  /* короткая версия запуска: персонаж просто растворяется над порталом */
  .wearbtn {
    display: block;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
    border-radius: 12px;
  }
  .wearbtn:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 6px;
  }
  .who.gone :global(.char),
  .who.gone .wearbtn {
    opacity: 0;
    transition: opacity 0.3s;
  }
  .pz {
    position: absolute;
    left: 50%;
    width: 0;
    height: 0;
    pointer-events: none !important;
  }
  .pz :global(canvas) {
    bottom: 0;
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid var(--fill-3);
    border-top-color: #fff;
    animation: spin 0.8s linear infinite;
  }
  @keyframes grow {
    from {
      opacity: 0.6;
    }
    to {
      opacity: 1;
    }
  }
  @media (max-height: 820px) {
    .tile {
      height: 108px;
    }
    .title {
      font-size: 40px;
    }
  }
  /* невысокое окно (или крупный интерфейс): колонка прокручивается, ничего не прячется под шапку */
  @media (max-height: 760px) {
    .left {
      overflow-y: auto;
      overflow-x: hidden;
      scrollbar-width: none;
      padding-top: 8px;
    }
    .title {
      font-size: 34px;
    }
  }
</style>
