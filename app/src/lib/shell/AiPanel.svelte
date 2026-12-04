<script lang="ts">
  // VORDA AI и поддержка (ТЗ §4.7): боковая панель. Ответ блоками по схеме ui v1 сайта (ai/BLOCKS.md):
  // итог, текст (печатается потоком), шаги, карточки модов/сборок/миров, кнопки команд белого списка
  // (с подтверждением и откатом), варианты — карточками («ask») или чипами («next»). Проверка — logic/aiBlocks.ts,
  // кривой блок показывается своим alt, ответ без ui — текстом. В историю для ассистента кладём ui.plain.
  // Вкладки «Краш» и «Обращение».
  import Sheet from '../components/Sheet.svelte';
  import Logo from '../components/Logo.svelte';
  import Tabs from '../components/Tabs.svelte';
  import Icon from '../icons/Icon.svelte';
  import { ICONS, type IconName } from '../icons/icons';
  import Empty from '../components/Empty.svelte';
  import GenCover from '../components/GenCover.svelte';
  import PackPicker from '../components/PackPicker.svelte';
  import CrashCard from './CrashCard.svelte';
  import { ui } from '../state/ui.svelte';
  import { app } from '../state/app.svelte';
  import { inFileManager, platformOf } from '../logic/platform';
  import { perf } from '../state/perf.svelte';
  import { go, parseRoute } from '../state/router.svelte';
  import { call, type AiAction, type AiHints, type CrashReport, type Friend } from '../bridge';
  import { builder } from '../builder/builderState.svelte';
  import { describePlan, inline, paragraphs, parseUi, planAction, typedChars, type ActionPlan, type ChoiceOption, type UiBlock } from '../logic/aiBlocks';
  import { sfx } from '../sound/audio';

  type Tab = 'chat' | 'crash' | 'ticket';
  interface Msg {
    id: number;
    who: 'me' | 'ai';
    text: string;
    actions?: ActionState[];
    /** Блоки ответа (ui v1); null — ответ без блоков, показываем text */
    blocks?: UiBlock[] | null;
    /** Для истории диалога: ui.plain или text */
    plain: string;
    /** Сколько знаков первого текста уже «напечатано» */
    shown: number;
    done: boolean;
    /** Выбранный вариант (id) — варианты после нажатия гаснут */
    picked: string | null;
    error?: boolean;
  }
  /** Кнопка команды из блока actions */
  interface BtnState {
    state: 'idle' | 'confirm' | 'busy' | 'done' | 'undone' | 'error';
    result?: string;
    undo?: string | null;
  }
  interface ActionState {
    a: AiAction;
    state: 'idle' | 'confirm' | 'busy' | 'done' | 'undone' | 'error';
    result?: string;
    undo?: string | null;
  }

  const seed = ui.aiSeed;
  let tab = $state<Tab>(seed === '#crash' ? 'crash' : 'chat');
  const HELLO = 'Привет! Я VORDA AI. Разбираю, почему игра **тормозит**, **вылетает** или **не запускается**, и подбираю сборки. Каждое действие сначала покажу — его можно отменить.';
  let msgs = $state<Msg[]>([{ id: 0, who: 'ai', text: HELLO, plain: HELLO, shown: HELLO.length, done: true, picked: null }]);
  let btns = $state<Record<string, BtnState>>({});
  let inputEl = $state<HTMLInputElement>();
  let input = $state('');
  let thinking = $state(false);
  let slug = $state<string | null>(app.current?.slug ?? null);
  const ctxPack = $derived(app.library.find((i) => i.slug === slug) ?? null);
  const pickItems = $derived(app.sortedLibrary.filter((i) => i.state !== 'installing').map((i) => ({ slug: i.slug, name: i.name, cover: i.cover, loader: i.loader, version: i.version })));
  let mid = 1;
  let listEl = $state<HTMLDivElement>();

  // Подбор «во что поиграть» (OWNER 04.12): сайт выбирает сборки под ПК, установленные и то, во что играют друзья.
  // Друзей — без ников: только сколько в сети и в какие сборки играют.
  let friends = $state.raw<Friend[]>([]);
  if (app.account) void call('friends_list').then((f) => (friends = f)).catch(() => {});
  function hints(): AiHints {
    const s = app.system;
    const gpus = s?.gpus ?? [];
    const online = friends.filter((f) => f.presence !== 'offline');
    const packs = new Map<string, { id: string; name: string; count: number }>();
    for (const f of online) {
      if (!f.packId) continue;
      const p = packs.get(f.packId) ?? { id: f.packId, name: (f.activity ?? '').replace(/^Играет в\s+/i, '').slice(0, 80) || f.packId, count: 0 };
      p.count++;
      packs.set(f.packId, p);
    }
    return {
      pc: s ? { ramMb: s.ramMb, threads: s.cpuThreads, gpu: s.gpuName, weak: !!s.weak, integrated: gpus.length > 0 && !gpus.some((g) => g.discrete) } : undefined,
      library: app.library.slice(0, 40).map((i) => ({ name: i.name, packId: i.packId ?? null, minecraft: i.version ?? null, loader: i.loader ?? null })),
      friends: app.account ? { online: online.length, packs: [...packs.values()].slice(0, 10) } : undefined,
    };
  }

  const SUGG = ['Почему лагает сборка?', 'Игра вылетает при запуске', 'Сколько памяти поставить?', 'Во что поиграть с другом?'];
  /** Первый текстовый блок — его «печатаем»; блоки до него видны сразу, после — когда текст допечатан */
  const firstText = (m: Msg) => (m.blocks ? m.blocks.findIndex((b) => b.type === 'text') : -1);
  const typedText = (m: Msg) => (m.blocks ? ((m.blocks[firstText(m)] as { text?: string } | undefined)?.text ?? '') : m.text);
  // Чипы — варианты «next» последнего ответа; пока разговора нет — стартовые вопросы
  const chips = $derived.by<ChoiceOption[]>(() => {
    if (thinking) return [];
    const last = [...msgs].reverse().find((m) => m.who === 'ai');
    if (!last?.done || last.picked) return [];
    const next = last.blocks?.find((b): b is Extract<UiBlock, { type: 'choices' }> => b.type === 'choices' && b.kind === 'next');
    if (next) return next.options;
    return msgs.length === 1 ? SUGG.map((s, k) => ({ id: 's' + k, title: s, reply: s })) : [];
  });

  /** Печать потоком: текст ответа появляется постепенно, блоки — после текста */
  function typeOut(m: Msg) {
    const total = typedText(m).length;
    if (!perf.motion || !total) {
      m.shown = total;
      m.done = true;
      return;
    }
    // Таймер, а не rAF: в свёрнутом окне rAF стоит, и ответ не допечатался бы никогда
    const t0 = performance.now();
    const iv = setInterval(() => {
      m.shown = typedChars(total, performance.now() - t0);
      scroll(false);
      if (m.shown >= total || document.hidden) {
        clearInterval(iv);
        m.shown = total;
        m.done = true;
        scroll();
      }
    }, 33);
  }

  async function ask(text: string) {
    const t = text.trim();
    if (!t || thinking) return;
    // История — до 10 сообщений: игрок — его текст, ассистент — ui.plain (модель видит, какие варианты давала)
    const history = msgs
      .slice(1)
      .filter((m) => !m.error)
      .map((m) => ({ role: m.who === 'me' ? ('user' as const) : ('assistant' as const), text: m.plain }))
      .slice(-10);
    msgs.push({ id: mid++, who: 'me', text: t, plain: t, shown: t.length, done: true, picked: null });
    input = '';
    thinking = true;
    scroll();
    try {
      const r = await call('ai_ask', { message: t, slug, history, hints: hints() });
      const ui = parseUi(r.ui);
      const m: Msg = { id: mid++, who: 'ai', text: r.text, plain: ui?.plain || r.text, actions: r.actions.map((a) => ({ a, state: 'idle' })), blocks: ui?.blocks ?? null, shown: 0, done: false, picked: null };
      msgs.push(m);
      sfx('notify');
      typeOut(msgs[msgs.length - 1]);
    } catch {
      const e = 'Не могу достучаться до сервера VORDA. Проверь интернет — или напиши во вкладку «Обращение», ответим на почту.';
      msgs.push({ id: mid++, who: 'ai', text: e, plain: e, shown: e.length, done: true, picked: null, error: true });
    } finally {
      thinking = false;
      scroll();
    }
  }
  function scroll(smooth = true) {
    requestAnimationFrame(() => listEl?.scrollTo({ top: listEl.scrollHeight, behavior: smooth && perf.motion ? 'smooth' : 'auto' }));
  }
  if (seed && seed !== '#crash') void ask(seed);

  /** Нажатие варианта: его reply уходит следующим вопросом; варианты гаснут; «Другое» — сразу поле ввода */
  function choose(m: Msg, o: ChoiceOption) {
    if (m.picked || thinking) return;
    m.picked = o.id;
    sfx('select');
    if (o.id === 'other') {
      inputEl?.focus();
      return;
    }
    void ask(o.reply);
  }

  /* ---------- кнопки команд (блок actions) ---------- */
  const NEEDS_PACK = new Set<ActionPlan extends infer P ? (P extends { do: infer D } ? D : never) : never>(['fix', 'optimize', 'set_memory', 'repair', 'folder', 'core']);
  const ICON_OF: Record<string, IconName> = { fix: 'wand', optimize: 'gauge', set_memory: 'memory', repair: 'wrench', folder: 'folder', route: 'settings', tab: 'ticket', url: 'external', core: 'puzzle', install: 'download', studio: 'wand' };
  /** Иконка кнопки: переходы к друзьям и сборке — свои */
  const iconOf = (pl: NonNullable<ActionPlan>): IconName => (pl.do === 'route' && pl.route === 'friends' ? 'friends' : pl.do === 'route' && pl.route.startsWith('pack:') ? 'packs' : ICON_OF[pl.do]);
  /** Название сборки по id — из карточек ответов (сервер взял его из каталога); иначе сам id */
  function packName(id: string): string {
    for (const m of msgs) for (const b of m.blocks ?? []) if (b.type === 'card' && b.kind === 'modpack' && b.slug === id) return b.name;
    return id;
  }
  /** Уже стоит в «Библиотеке» — вместо «Установить» открываем её */
  const installedOf = (id: string) => app.library.find((i) => i.packId === id) ?? null;
  /** Сразу (переходы, папки) или после подтверждения (меняют сборку) */
  const instant = (pl: NonNullable<ActionPlan>) => pl.do === 'fix' || pl.do === 'optimize' || pl.do === 'route' || pl.do === 'tab' || pl.do === 'url' || pl.do === 'folder' || pl.do === 'studio' || (pl.do === 'install' && !!installedOf(pl.pack));
  async function press(key: string, pl: NonNullable<ActionPlan>) {
    const st = (btns[key] ??= { state: 'idle' });
    if (NEEDS_PACK.has(pl.do) && !slug) {
      st.state = 'error';
      st.result = 'Выбери сборку в строке «Про сборку» сверху — кнопка про неё.';
      return;
    }
    if (!instant(pl) && st.state !== 'confirm') {
      st.state = 'confirm';
      sfx('open');
      return;
    }
    sfx('select');
    switch (pl.do) {
      case 'fix':
        ui.close();
        ui.fix = { slug: slug! };
        return;
      case 'optimize':
        ui.close();
        ui.optimize = slug!;
        return;
      case 'route':
        ui.close();
        go(parseRoute(pl.route));
        return;
      case 'tab':
        if (pl.summary) body = pl.summary;
        if (pl.topic) subject = pl.topic;
        tab = pl.tab;
        return;
      case 'url':
        void call('open_url', { url: pl.url });
        return;
      case 'studio':
        ui.close();
        builder.openStudio();
        return;
      case 'install': {
        // Уже стоит — открыть; иначе ставим тем же путём, что кнопка «Установить» в каталоге (прогресс — на карточке)
        const have = installedOf(pl.pack);
        if (have) {
          ui.close();
          go({ name: 'instance', slug: have.slug });
          return;
        }
        const name = packName(pl.pack);
        st.state = 'done';
        st.result = `Ставлю «${name}» — прогресс в «Библиотеке» и в центре управления (Tab).`;
        void app.install(pl.pack, name);
        sfx('ready');
        return;
      }
      case 'folder':
        await call('instance_open_folder', { slug: slug!, folder: pl.folder });
        st.state = 'done';
        st.result = `Папка открыта ${inFileManager(platformOf(app.system))}.`;
        return;
    }
    // Меняют сборку: через ядро, с откатом
    const action: AiAction =
      pl.do === 'set_memory'
        ? { id: key, kind: 'set_memory', title: describePlan(pl).title, detail: '', undoable: true, payload: { slug, mb: pl.mb, fix: { type: 'set-memory', mb: pl.mb } } }
        : pl.do === 'repair'
          ? { id: key, kind: 'repair', title: describePlan(pl).title, detail: '', undoable: false, payload: { slug, fix: { type: 'repair' } } }
          : { id: key, kind: 'disable_mod', title: describePlan(pl).title, detail: '', undoable: true, payload: { slug, fix: pl.fix, mod: String(pl.fix.file ?? '').replace(/\.jar$/, '') } };
    st.state = 'busy';
    try {
      const r = await call('ai_apply', { action });
      st.state = r.ok ? 'done' : 'error';
      st.result = r.message;
      st.undo = r.undoToken;
      sfx(r.ok ? 'ready' : 'error');
      if (r.ok) void app.refreshLibrary();
    } catch (e) {
      st.state = 'error';
      st.result = (e as Error).message;
    }
  }
  async function unpress(key: string) {
    const st = btns[key];
    if (!st?.undo) return;
    const r = await call('ai_undo', { token: st.undo });
    st.state = 'undone';
    st.result = r.message;
    st.undo = null;
    sfx('back');
    void app.refreshLibrary();
  }
  const CARD_ICON: Record<string, IconName> = { mod: 'puzzle', plugin: 'server', shader: 'sun', resourcepack: 'image', modpack: 'packs', instance: 'library', world: 'worlds' };
  function openCard(c: Extract<UiBlock, { type: 'card' }>) {
    if (c.kind === 'instance') {
      const i = app.library.find((x) => x.name.toLowerCase() === c.name.toLowerCase());
      if (i) {
        ui.close();
        go({ name: 'instance', slug: i.slug });
      }
    } else if (c.kind === 'modpack' && c.slug) {
      ui.close();
      go({ name: 'pack', id: c.slug });
    } else if (c.kind === 'world') {
      ui.close();
      go({ name: 'worlds' });
    } else if (c.slug) void call('open_url', { url: `https://modrinth.com/${c.kind === 'resourcepack' ? 'resourcepack' : c.kind}/${c.slug}` });
  }

  const icon = (n: string | undefined): IconName => (n && n in ICONS ? (n as IconName) : 'sparkles');
  const STATUS_ICON = { ok: 'check', warn: 'alert', bad: 'bug', info: 'info' } as const;

  async function apply(s: ActionState) {
    if (s.a.kind === 'open_page') {
      ui.close();
      go(parseRoute(String(s.a.payload.route ?? 'home')));
      return;
    }
    if (s.a.kind === 'open_folder') {
      await call('instance_open_folder', { slug: String(s.a.payload.slug), folder: 'logs' });
      s.state = 'done';
      s.result = `Папка открыта ${inFileManager(platformOf(app.system))}.`;
      return;
    }
    s.state = 'busy';
    try {
      const r = await call('ai_apply', { action: $state.snapshot(s.a) as AiAction });
      s.state = r.ok ? 'done' : 'error';
      s.result = r.message;
      s.undo = r.undoToken;
      sfx(r.ok ? 'ready' : 'error');
      if (r.ok) void app.refreshLibrary();
    } catch (e) {
      s.state = 'error';
      s.result = (e as Error).message;
    }
  }
  async function undo(s: ActionState) {
    if (!s.undo) return;
    const r = await call('ai_undo', { token: s.undo });
    s.state = 'undone';
    s.result = r.message;
    s.undo = null;
    sfx('back');
    void app.refreshLibrary();
  }

  // Краш
  let crash = $state<CrashReport | null | undefined>(undefined);
  $effect(() => {
    if (tab === 'crash' && crash === undefined) void call('crash_last').then((c) => (crash = c));
  });

  // Обращение
  // Сборка подставляется сама: из последнего краша или выбранная на главной — без вопроса «какая сборка?»
  let ticketSlug = $state<string | null>(app.crash?.slug ?? app.current?.slug ?? null);
  const ticketPack = $derived(app.library.find((i) => i.slug === ticketSlug) ?? null);
  let subject = $state(app.crash ? `${app.crash.packName}: ${app.crash.title}` : '');
  let body = $state('');
  let logs = $state(true);
  let sent = $state<string | null>(null);
  // Вопросы, на которые VORDA AI отвечает сразу (по разбору обращений: скины, «собери», FAQ)
  const quick = $derived(/скин|собер|собрать|как сделать|посоветуй|во что поиграть|сколько памят|vorda\+|linux|mac|телефон/i.test(subject + ' ' + body));
  function toAi() {
    const q = [subject, body].map((x) => x.trim()).filter(Boolean).join('. ');
    tab = 'chat';
    if (q.length > 3) void ask(q);
  }
  async function ticket(e: Event) {
    e.preventDefault();
    const r = await call('support_ticket', { subject, text: body, attachLogs: logs, slug: ticketSlug });
    sent = r.id;
    sfx('ready');
  }
</script>

<Sheet title="VORDA AI" onclose={() => ui.close()} width={500}>
  {#snippet head()}
    <span class="orb" aria-hidden="true"><Logo size={24} /></span>
    <span class="hdt">
      <h2 class="disp ttl">VORDA AI</h2>
      <span class="sub"><i class="live"></i>В сети</span>
    </span>
  {/snippet}
  <div class="wrap">
    <Tabs
      label="VORDA AI"
      bind:value={tab}
      tabs={[
        { id: 'chat', label: 'Помощь', icon: 'message' },
        { id: 'crash', label: 'Краш', icon: 'bug' },
        { id: 'ticket', label: 'Обращение', icon: 'ticket' },
      ]}
    />

    {#if tab === 'chat'}
      <div class="ctx" title="Сборка для вопроса">
        <Icon name="library" size={15} />
        <span>Про сборку</span>
        <PackPicker bind:value={slug} items={pickItems} none="Общий вопрос" noneHint="Не про конкретную сборку" label="Сборка для вопроса" />
      </div>

      <div class="msgs scroll" bind:this={listEl} aria-live="polite">
        {#each msgs as m (m.id)}
          {#if m.who === 'me'}
            <div class="m me"><p>{m.text}</p></div>
          {:else}
            <div class="m ai" class:err={m.error}>
              <span class="av" aria-hidden="true"><Logo size={16} /></span>
              <div class="mc">
                {#if !m.blocks}
                  <!-- ответ без блоков (ui нет или v≠1): текстом, как раньше -->
                  {@render rich(m.text.slice(0, m.shown), !m.done)}
                {:else}
                  {#each m.blocks as b, k (k)}
                    {@const ft = firstText(m)}
                    {#if k === ft}
                      {@render rich(typedText(m).slice(0, m.shown), !m.done)}
                    {:else if k < ft || m.done}
                      <div class="blk" style:animation-delay="{Math.max(0, k - ft) * 90}ms">{@render block(m, b, k)}</div>
                    {/if}
                  {/each}
                {/if}
                {#if m.done && m.actions?.length}
                  <div class="blk acts">
                    {#each m.actions as s (s.a.id)}{@render actionCard(s)}{/each}
                  </div>
                {/if}
              </div>
            </div>
          {/if}
        {/each}
        {#if thinking}
          <div class="m ai">
            <span class="av" aria-hidden="true"><Logo size={16} /></span>
            <div class="think" aria-label="VORDA AI думает"><i></i><i></i><i></i><span>Смотрю{ctxPack ? ` «${ctxPack.name}»` : ''}…</span></div>
          </div>
        {/if}
      </div>

      {#if chips.length}
        <div class="chips" role="group" aria-label="Быстрые вопросы">
          {#each chips as c (c.id)}<button class="qc fx tight" onclick={() => {
              const last = [...msgs].reverse().find((x) => x.who === 'ai');
              if (last && last.blocks) last.picked = c.id;
              if (c.id === 'other') inputEl?.focus();
              else void ask(c.reply);
            }}><Icon name="sparkles" size={13} />{c.title}</button>{/each}
        </div>
      {/if}
      <form class="send" onsubmit={(e) => (e.preventDefault(), ask(input))}>
        <input bind:this={inputEl} bind:value={input} placeholder={ctxPack ? `Что случилось с «${ctxPack.name}»?` : 'Опиши, что случилось…'} aria-label="Сообщение для VORDA AI" data-autofocus />
        <button class="go fx tight" disabled={!input.trim() || thinking} aria-label="Отправить" title="Отправить (Enter)"><Icon name="send" size={18} /></button>
      </form>
    {:else if tab === 'crash'}
      {#if crash === undefined}
        <p class="muted">Ищем последний вылет…</p>
      {:else if crash === null}
        <Empty icon="check" title="Вылетов не было" />
      {:else}
        <CrashCard {crash} />
      {/if}
    {:else if sent}
      <Empty icon="check" title="Обращение {sent} отправлено" text="Живой оператор ответит на почту {app.account?.email} обычно в течение часа (10:00–23:00 МСК)." action={{ label: 'Новое обращение', run: () => ((sent = null), (subject = ''), (body = '')) }} />
    {:else}
      <form class="tk" onsubmit={ticket}>
        <div class="hint">
          <Icon name="ai" size={18} />
          <span><b>Спросите VORDA AI — он решит это сразу.</b></span>
          <button type="button" class="btn sm fx tight" onclick={toAi}>Спросить</button>
        </div>
        <div class="fld"><span>Сборка</span>
          <div class="pick"><PackPicker bind:value={ticketSlug} items={pickItems} none="Не про сборку" noneHint="Вопрос про аккаунт, оплату или лаунчер" /></div>
        </div>
        <label class="fld"><span>Тема</span><input class="input" bind:value={subject} placeholder="Кратко" /></label>
        <label class="fld"><span>Что случилось</span><textarea class="input ta" rows="5" bind:value={body} placeholder="Подробности"></textarea></label>
        {#if quick}
          <p class="quick" role="status"><Icon name="bolt" size={14} />Похоже на вопрос, который VORDA AI закроет сразу. <button type="button" class="lnk" onclick={toAi}>Спросить его</button></p>
        {/if}
        <label class="ck"><input type="checkbox" bind:checked={logs} />Приложить {ticketPack ? `журнал «${ticketPack.name}» (${ticketPack.loader} ${ticketPack.version}, модов: ${ticketPack.modCount ?? '?'})` : 'журнал лаунчера'} и характеристики ПК</label>
        <button class="btn primary fx" disabled={subject.length < 3 || body.length < 10}>Отправить оператору</button>
      </form>
    {/if}
  </div>
</Sheet>

{#snippet rich(text: string, typing: boolean)}
  <div class="tx">
    {#each paragraphs(text) as para, k (k)}
      <p class:li={para.kind === 'li'}>{#each inline(para.text) as part, j (j)}{#if part.b}<b>{part.t}</b>{:else if part.code}<code>{part.t}</code>{:else}{part.t}{/if}{/each}</p>
    {/each}
    {#if typing}<i class="caret"></i>{/if}
  </div>
{/snippet}

{#snippet block(m: Msg, b: UiBlock, k: number)}
  {#if b.type === 'text'}
    {@render rich(b.text, false)}
  {:else if b.type === 'alt'}
    <!-- блок не прошёл проверку — его запасной текст -->
    <p class="alt">{b.text}</p>
  {:else if b.type === 'status'}
    <div class="status {b.level}">
      <span class="si"><Icon name={STATUS_ICON[b.level]} size={16} /></span>
      <span><b>{b.title}</b>{#if b.text}<span>{b.text}</span>{/if}</span>
    </div>
  {:else if b.type === 'steps'}
    <div class="steps">
      {#if b.title}<span class="lbl">{b.title}</span>{/if}
      {#each b.items as it, j (j)}
        <div class="sp {it.state}">
          <span class="sd">{#if it.state === 'done'}<Icon name="check" size={12} />{:else if it.state === 'current'}<i class="spin"></i>{:else if it.state === 'failed'}<Icon name="x" size={12} />{:else}<i class="o"></i>{/if}</span>
          {it.text}
        </div>
      {/each}
    </div>
  {:else if b.type === 'card'}
    {#if b.kind === 'modpack' && b.slug}
      {@const key = m.id + ':' + k + ':pack'}
      {@const pl = { do: 'install' as const, pack: b.slug }}
      {@const st = btns[key]}
      {@const have = installedOf(b.slug)}
      <div class="packrow">
        <button class="card fx" onclick={() => openCard(b)}>
          <span class="pc"><GenCover name={b.name} loader="Forge" compact /></span>
          <span class="pt"><b>{b.name}</b>{#if b.why}<span>{b.why}</span>{/if}</span>
        </button>
        {#if st?.state === 'confirm'}
          <span class="pk cf">
            <button class="btn sm primary fx tight" onclick={() => press(key, pl)}>Да</button>
            <button class="btn sm fx tight" onclick={() => (st.state = 'idle')}>Нет</button>
          </span>
        {:else if st?.state === 'done'}
          <span class="pk ok" title={st.result}><Icon name="check" size={14} />Ставлю</span>
        {:else}
          <button class="pk btn sm fx tight" class:primary={!have} title={have ? 'Уже в «Библиотеке»' : 'Скачать и поставить сборку'} onclick={() => press(key, pl)}>
            <Icon name={have ? 'play' : 'download'} size={14} />{have ? 'Открыть' : 'Установить'}
          </button>
        {/if}
      </div>
      {#if st?.state === 'confirm'}<span class="pkq">Установить «{b.name}»? Скачаются Minecraft и моды — это может занять несколько минут.</span>{/if}
    {:else}
    <button class="card fx" onclick={() => openCard(b)} disabled={b.kind === 'world' ? false : b.kind === 'instance' ? !app.library.some((x) => x.name.toLowerCase() === b.name.toLowerCase()) : !b.slug}>
      {#if b.kind === 'modpack' || b.kind === 'instance'}
        <span class="pc"><GenCover name={b.name} loader="Forge" compact /></span>
      {:else}
        <span class="ci"><Icon name={CARD_ICON[b.kind]} size={18} /></span>
      {/if}
      <span class="pt"><b>{b.name}</b>{#if b.why}<span>{b.why}</span>{/if}</span>
      <span class="kd mono">{({ mod: 'мод', plugin: 'плагин', shader: 'шейдер', resourcepack: 'ресурсы', modpack: 'сборка', instance: 'твоя сборка', world: 'мир' })[b.kind]}</span>
    </button>
    {/if}
  {:else if b.type === 'actions'}
    <div class="links">
      {#each b.items as a, j (j)}
        {@const pl = planAction(a)}
        {@const key = m.id + ':' + k + ':' + j}
        {@const st = btns[key]}
        {@const d0 = pl ? describePlan(pl) : null}
        {@const d = d0 && pl?.do === 'install' ? { ...d0, title: installedOf(pl.pack) ? `Открыть «${packName(pl.pack)}»` : `Установить «${packName(pl.pack)}»`, changes: !installedOf(pl.pack) } : d0}
        {#if pl && d}
          {#if !st || st.state === 'idle'}
            <button class="ln fx" class:primary={j === 0} onclick={() => press(key, pl)}>
              <Icon name={iconOf(pl)} size={16} />
              <!-- подпись и риск — из своего словаря по реальному действию, не из текста AI (аудит AI: 2) -->
              <span><b>{d.title}</b>{#if d.changes}<span>{pl.do === 'install' ? 'Скачает сборку — спросим подтверждение' : 'Меняет сборку — спросим подтверждение'}</span>{/if}</span>
              <Icon name="next" size={14} />
            </button>
          {:else}
            <div class="ac st-{st.state}">
              <div class="at"><Icon name={iconOf(pl)} size={18} /><b>{d.title}</b></div>
              {#if st.state === 'confirm'}
                <div class="cf">
                  <span class="cft">{d.text}.{#if d.warn}<em class="warnl"><Icon name="alert" size={13} />{d.warn}</em>{/if} {a.undo ? 'Можно будет отменить.' : ''}</span>
                  <button class="btn sm primary fx tight" onclick={() => press(key, pl)}>Да</button>
                  <button class="btn sm fx tight" onclick={() => (st.state = 'idle')}>Нет</button>
                </div>
              {:else if st.state === 'busy'}
                <span class="muted"><span class="spin"></span>Делаю…</span>
              {:else}
                <div class="res">
                  <span><Icon name={st.state === 'error' ? 'alert' : st.state === 'undone' ? 'history' : 'check'} size={14} />{st.result}</span>
                  {#if st.state === 'done' && st.undo}<button class="btn sm ghost fx tight" onclick={() => unpress(key)}><Icon name="history" size={14} />Отменить</button>{/if}
                  {#if st.state === 'error'}<button class="btn sm ghost fx tight" onclick={() => (st.state = 'idle')}>Понятно</button>{/if}
                </div>
              {/if}
            </div>
          {/if}
        {/if}
      {/each}
    </div>
  {:else if b.type === 'choices' && b.kind === 'ask'}
    <div class="choices">
      {#if b.question}<span class="lbl">{b.question}</span>{/if}
      <div class="opts">
        {#each b.options as o (o.id)}
          {@const sel = m.picked === o.id}
          <button class="opt fx" class:sel class:dim={!!m.picked && !sel} disabled={!!m.picked || thinking} onclick={() => choose(m, o)}>
            <span class="oi"><Icon name={icon(o.icon)} size={18} /></span>
            <span class="ot"><b>{o.title}</b>{#if o.hint}<span>{o.hint}</span>{/if}</span>
            {#if sel}<Icon name="check" size={16} />{/if}
          </button>
        {/each}
      </div>
    </div>
  {/if}
{/snippet}

{#snippet actionCard(s: ActionState)}
  <div class="ac st-{s.state}">
    <div class="at"><Icon name={s.a.kind === 'set_memory' ? 'memory' : s.a.kind === 'repair' ? 'wrench' : s.a.kind === 'disable_mod' ? 'puzzle' : s.a.kind === 'open_folder' ? 'folder' : 'arrow'} size={18} /><b>{s.a.title}</b></div>
    <p>{s.a.detail}</p>
    {#if s.state === 'idle'}
      <button class="btn sm primary fx tight" onclick={() => (s.a.kind === 'open_page' || s.a.kind === 'open_folder' ? apply(s) : ((s.state = 'confirm'), sfx('open')))}>{s.a.kind === 'open_page' ? 'Перейти' : s.a.kind === 'open_folder' ? 'Открыть' : 'Сделать'}</button>
    {:else if s.state === 'confirm'}
      <div class="cf">
        <span>Точно? {s.a.undoable ? 'Можно будет отменить.' : 'Отменить нельзя.'}</span>
        <button class="btn sm primary fx tight" onclick={() => apply(s)}>Да</button>
        <button class="btn sm fx tight" onclick={() => (s.state = 'idle')}>Нет</button>
      </div>
    {:else if s.state === 'busy'}
      <span class="muted"><span class="spin"></span>Делаю…</span>
    {:else}
      <div class="res">
        <span><Icon name={s.state === 'error' ? 'alert' : s.state === 'undone' ? 'history' : 'check'} size={14} />{s.result}</span>
        {#if s.state === 'done' && s.undo}<button class="btn sm ghost fx tight" onclick={() => undo(s)}><Icon name="history" size={14} />Отменить</button>{/if}
      </div>
    {/if}
  </div>
{/snippet}

<style>
  /* ---------- шапка ---------- */
  .orb {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 12px;
    background: radial-gradient(circle at 50% 40%, rgba(91, 198, 250, 0.22), rgba(12, 16, 24, 0.9));
    box-shadow: inset 0 0 0 1px rgba(91, 198, 250, 0.35), 0 6px 20px rgba(91, 198, 250, 0.25);
  }
  .hdt {
    flex: 1;
    display: grid;
    gap: 1px;
  }
  .ttl {
    font-size: 18px;
    font-weight: 700;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .live {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 8px var(--ok);
  }
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    min-height: calc(100vh - 150px);
  }
  .ctx {
    position: relative;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 4px 6px 4px 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .pick {
    padding: 4px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
  }
  .cm {
    padding: 3px 8px;
    border-radius: 6px;
    background: var(--fill);
    font-size: 11px;
    color: var(--ink-2);
  }

  /* ---------- сообщения ---------- */
  .msgs {
    flex: 1;
    min-height: 200px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 4px 2px;
  }
  .m {
    animation: up var(--t-el) var(--ease-in) both;
  }
  .m.me {
    align-self: flex-end;
    max-width: 86%;
  }
  .m.me p {
    padding: 10px 14px;
    border-radius: 16px 16px 4px 16px;
    background: linear-gradient(135deg, var(--ac), color-mix(in srgb, var(--ac) 70%, var(--brand)));
    color: var(--ac-ink);
    font-weight: 600;
    user-select: text;
  }
  .m.ai {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }
  .av {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    margin-top: 2px;
    border-radius: 8px;
    background: rgba(91, 198, 250, 0.12);
    box-shadow: inset 0 0 0 1px rgba(91, 198, 250, 0.3);
    flex: none;
  }
  .mc {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 10px;
  }
  .tx {
    padding: 11px 14px;
    border-radius: 4px 16px 16px 16px;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--line);
    line-height: 1.5;
    user-select: text;
  }
  .tx {
    display: grid;
    gap: 6px;
  }
  .tx p.li {
    position: relative;
    padding-left: 14px;
  }
  .tx p.li::before {
    content: '';
    position: absolute;
    left: 2px;
    top: 0.6em;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ac);
  }
  .err .tx {
    border-color: rgba(255, 107, 107, 0.4);
  }
  .tx code {
    padding: 1px 6px;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.1);
    font: 600 12px var(--f-mono);
  }
  .caret {
    display: inline-block;
    width: 7px;
    height: 15px;
    margin-left: 2px;
    vertical-align: -2px;
    background: var(--ac);
    animation: blink 0.9s steps(2) infinite;
  }
  .blk {
    animation: up 0.35s var(--ease-in) both;
  }
  .think {
    display: flex;
    gap: 5px;
    align-items: center;
    padding: 12px 14px;
    border-radius: 4px 16px 16px 16px;
    background: rgba(255, 255, 255, 0.06);
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .think i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ac);
    animation: pulse 1s infinite;
  }
  .think i:nth-child(2) {
    animation-delay: 0.15s;
  }
  .think i:nth-child(3) {
    animation-delay: 0.3s;
  }
  .think span {
    margin-left: 6px;
  }

  /* статус */
  .status {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 11px 12px;
    border-radius: 12px;
    border: 1px solid;
    font-size: 13px;
  }
  .status > span:last-child {
    display: grid;
    gap: 2px;
  }
  .status > span:last-child span {
    color: var(--ink-2);
    font-size: 12.5px;
  }
  .si {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    flex: none;
  }
  .status.ok {
    border-color: rgba(107, 224, 196, 0.35);
    background: var(--ok-soft);
  }
  .status.ok .si {
    color: var(--ok);
  }
  .status.warn {
    border-color: rgba(255, 211, 107, 0.35);
    background: var(--warn-soft);
  }
  .status.warn .si {
    color: var(--warn);
  }
  .status.bad {
    border-color: rgba(255, 107, 107, 0.4);
    background: var(--bad-soft);
  }
  .status.bad .si {
    color: var(--bad);
  }
  .status.info {
    border-color: var(--ac-line);
    background: var(--ac-soft);
  }
  .status.info .si {
    color: var(--ac);
  }
  .si {
    background: rgba(0, 0, 0, 0.25);
  }

  /* шаги */
  .steps {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px dashed var(--line-2);
  }
  .sp {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .sd {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--fill);
    flex: none;
  }
  .sp.done .sd {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .sp.failed .sd {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .o {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    border: 1.5px solid var(--ink-4);
  }

  /* варианты */
  .choices {
    display: grid;
    gap: 8px;
  }
  .opts {
    display: grid;
    gap: 6px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    text-align: left;
    transition:
      background-color var(--t-el),
      border-color var(--t-el),
      transform var(--t-micro) var(--ease),
      opacity var(--t-el);
  }
  .opt:not(:disabled):hover {
    background: var(--ac-soft);
    border-color: var(--ac-line);
    transform: translateX(3px);
  }
  .opt.sel {
    background: var(--ac-soft);
    border-color: var(--ac);
    color: var(--ac);
  }
  .opt.dim {
    opacity: 0.45;
  }
  .oi {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ac);
    flex: none;
  }
  .ot {
    flex: 1;
    display: grid;
    gap: 1px;
  }
  .ot b {
    color: #fff;
    font-size: 13.5px;
  }
  .ot span {
    font-size: 12px;
    color: var(--ink-3);
  }

  /* кнопки действий */
  .links {
    display: grid;
    gap: 6px;
  }
  .ln {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--fill);
    border: 1px solid var(--line);
    text-align: left;
    color: var(--ac);
    transition:
      background-color var(--t-el),
      transform var(--t-micro) var(--ease);
  }
  .ln span {
    flex: 1;
    display: grid;
    gap: 1px;
  }
  .ln b {
    color: #fff;
    font-size: 13.5px;
  }
  .ln span span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .ln:hover {
    background: var(--fill-2);
    transform: translateX(3px);
  }
  .ln.primary {
    background: linear-gradient(135deg, var(--ac), color-mix(in srgb, var(--ac) 75%, var(--brand)));
    border-color: transparent;
    color: var(--ac-ink);
  }
  .ln.primary b,
  .ln.primary span span {
    color: var(--ac-ink);
  }

  /* карточки: мод, сборка, мир */
  .card {
    display: flex;
    gap: 12px;
    align-items: center;
    width: 100%;
    padding: 6px 10px 6px 6px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    text-align: left;
  }
  .card:not(:disabled):hover {
    border-color: var(--ac-line);
    background: var(--ac-soft);
  }
  .card:disabled {
    cursor: default;
  }
  /* сборка из подбора: карточка + «Установить» справа */
  .packrow {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .packrow .card {
    flex: 1;
    min-width: 0;
  }
  .pk {
    flex: none;
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .pk.ok {
    font-size: 12px;
    color: var(--ok, var(--ac));
  }
  .pkq {
    display: block;
    margin: 4px 2px 0;
    font-size: 12px;
    color: var(--ink-3);
  }
  .pc {
    width: 72px;
    height: 44px;
    border-radius: 8px;
    overflow: hidden;
    flex: none;
  }
  .pc > :global(*) {
    width: 100%;
    height: 100%;
  }
  .ci {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ac);
    flex: none;
  }
  .pt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .pt span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .kd {
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--fill);
    font-size: 10.5px;
    color: var(--ink-3);
    flex: none;
  }
  .alt {
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px dashed var(--line-2);
    font-size: 13px;
    color: var(--ink-2);
  }

  /* чипы и ввод */
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .qc {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 12px;
    border-radius: 15px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ink-2);
    animation: up 0.3s var(--ease-in) both;
  }
  .qc :global(svg) {
    color: var(--ac);
  }
  .qc:hover {
    background: var(--ac-soft);
    border-color: var(--ac-line);
    color: #fff;
  }
  .send {
    display: flex;
    gap: 6px;
    padding: 5px 5px 5px 14px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line-2);
    transition:
      border-color var(--t-el),
      box-shadow var(--t-el);
  }
  .send:focus-within {
    border-color: var(--ac);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ac) 18%, transparent);
  }
  .send input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    color: #fff;
    font-size: 14px;
  }
  .go {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: linear-gradient(135deg, var(--ac), var(--brand));
    color: #0b0c10;
  }
  .go:disabled {
    opacity: 0.35;
  }

  /* действия ядра с подтверждением */
  .acts {
    display: grid;
    gap: 8px;
  }
  .ac {
    display: grid;
    gap: 6px;
    padding: 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--ac-line);
  }
  .ac.st-done {
    border-color: rgba(107, 224, 196, 0.5);
  }
  .ac.st-error {
    border-color: rgba(255, 107, 107, 0.5);
  }
  .ac.st-undone {
    border-color: var(--line);
  }
  .at {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--ac);
  }
  .at b {
    color: #fff;
  }
  .ac p {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .ac .btn {
    justify-self: start;
  }
  .cf,
  .res {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    font-size: 13px;
  }
  .cf span {
    color: var(--warn);
  }
  .cft {
    color: var(--ink-2) !important;
    flex-basis: 100%;
  }
  .warnl {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin-top: 6px;
    font-style: normal;
    font-weight: 700;
    color: var(--warn);
  }
  .res span {
    display: flex;
    gap: 6px;
    align-items: center;
    flex: 1;
  }
  .st-done .res span {
    color: var(--ok);
  }
  .st-error .res span {
    color: #ff9b9b;
  }

  /* обращение */
  .hint {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    color: var(--ac);
    font-size: 13px;
  }
  .hint span {
    flex: 1;
    color: var(--ink-2);
  }
  .hint b {
    color: #fff;
  }
  .quick {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
    color: var(--warn);
  }
  .lnk {
    color: var(--ac);
    font-weight: 700;
  }
  .tk {
    display: grid;
    gap: 12px;
  }
  .fld {
    display: grid;
    gap: 6px;
  }
  .fld > span {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .ta {
    height: auto;
    padding: 10px 14px;
    resize: vertical;
  }
  .ck {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
  }
  .ck input {
    accent-color: var(--ac);
  }
  .spin {
    display: inline-block;
    width: 12px;
    height: 12px;
    margin-right: 6px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
    vertical-align: -1px;
  }
  @keyframes blink {
    50% {
      opacity: 0;
    }
  }
</style>
