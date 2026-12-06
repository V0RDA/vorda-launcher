<script lang="ts">
  // «Ателье игроков» (Мастерская → Ателье, концепт docs/concepts-04-12/launcher.html): игрок рисует плащ 10×16 или
  // граффити 16×16 — плащ сразу на манекене Мастерской слева; отправляет на проверку с названием и своей ценой (границы — из правил сайта);
  // в ленте — работы игроков: клик примеряет на себя, «Купить» — то же окно оплаты с бонусными, что у всех покупок.
  // Автор получает долю с каждой продажи (сайт: site/lib/atelier.mjs). Логика холста — grid.ts (тесты рядом).
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import VordMark from '../components/VordMark.svelte';
  import PayConfirm from '../pay/PayConfirm.svelte';
  import { call, type AtelierKind, type AtelierMine, type AtelierRules, type AtelierSort, type AtelierWork, ATELIER_DEFAULTS } from '../bridge';
  import { wallet } from '../state/wallet.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { plural } from '../logic/text';
  import { blank, CLEAR, draftKey, fill, History, line, paint, PALETTE, pictureProblem, readDraft, royalty, SIZE, toHex, toNum } from './grid';
  import { capeUrl, pictureUrl } from './render';

  let {
    onpreview,
    onturn,
    onwear,
    onowned,
    onshort,
  }: {
    /** текстура плаща для манекена слева (null — вернуть надетое) */
    onpreview: (tex: string | null) => void;
    /** повернуть манекен (градусы), чтобы плащ был виден */
    onturn: (yaw: number) => void;
    /** надеть купленную работу ('atelier-<id>') */
    onwear: (item: string) => void;
    /** купили или одобрили — обновить гардероб Мастерской */
    onowned: () => void;
    onshort: (need: number) => void;
  } = $props();

  type View = 'draw' | 'feed' | 'mine';
  type Tool = 'brush' | 'fill' | 'pick' | 'erase';
  let view = $state<View>('draw');
  let rules = $state<AtelierRules>(ATELIER_DEFAULTS);
  let kind = $state<AtelierKind>('cape');
  const size = $derived(SIZE[kind]);
  const word = (n: number) => plural(n, ['ворд', 'ворда', 'вордов']);

  /* ---------- Холст ---------- */
  function draftOf(k: AtelierKind) {
    try {
      return readDraft(localStorage.getItem(draftKey(k)), k);
    } catch {
      return null;
    }
  }
  const d0 = draftOf('cape');
  let px = $state<number[]>(d0?.px ?? blank('cape'));
  let name = $state(d0?.name ?? '');
  let price = $state(d0?.price || 60);
  let tool = $state<Tool>('brush');
  let color = $state(toNum('#ffd36b'));
  let recent = $state<number[]>([]);
  let mirror = $state(false);
  let hover = $state(-1);
  const hist = new History();
  let histTick = $state(0); // canUndo/canRedo — не реактивны сами
  const canUndo = $derived((void histTick, hist.canUndo));
  const canRedo = $derived((void histTick, hist.canRedo));

  let canvas = $state<HTMLCanvasElement>();
  const CELL = $derived(kind === 'cape' ? 22 : 18);
  $effect(() => {
    const c = canvas;
    if (!c) return;
    const { w, h } = size, s = CELL, x = c.getContext('2d');
    if (!x) return;
    c.width = w * s;
    c.height = h * s;
    for (let i = 0; i < w * h; i++) {
      const p = px[i], cx = (i % w) * s, cy = Math.floor(i / w) * s;
      if (p < 0) {
        // прозрачная клетка граффити — шахматка
        x.fillStyle = '#1d212a';
        x.fillRect(cx, cy, s, s);
        x.fillStyle = '#2a2f3a';
        x.fillRect(cx, cy, s / 2, s / 2);
        x.fillRect(cx + s / 2, cy + s / 2, s / 2, s / 2);
      } else {
        x.fillStyle = toHex(p);
        x.fillRect(cx, cy, s, s);
      }
    }
    x.strokeStyle = 'rgba(0,0,0,.28)';
    x.lineWidth = 1;
    x.beginPath();
    for (let gx = 1; gx < w; gx++) (x.moveTo(gx * s + 0.5, 0), x.lineTo(gx * s + 0.5, h * s));
    for (let gy = 1; gy < h; gy++) (x.moveTo(0, gy * s + 0.5), x.lineTo(w * s, gy * s + 0.5));
    x.stroke();
    if (mirror) {
      x.strokeStyle = 'rgba(255,255,255,.35)';
      x.setLineDash([4, 4]);
      x.beginPath();
      x.moveTo((w * s) / 2, 0);
      x.lineTo((w * s) / 2, h * s);
      x.stroke();
      x.setLineDash([]);
    }
    if (hover >= 0) {
      x.strokeStyle = 'rgba(255,255,255,.85)';
      x.lineWidth = 2;
      for (const i of mirror && tool !== 'fill' && tool !== 'pick' ? [hover, Math.floor(hover / w) * w + (w - 1 - (hover % w))] : [hover]) x.strokeRect((i % w) * s + 1, Math.floor(i / w) * s + 1, s - 2, s - 2);
    }
  });

  // Живая примерка: плащ — на манекене Мастерской (не чаще кадра), черновик — в localStorage (не чаще раза в 400 мс)
  let trying = $state<AtelierWork | null>(null);
  let raf = 0;
  $effect(() => {
    const snap = px.slice(), k = kind, t = trying;
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => onpreview(t ? (t.kind === 'cape' ? capeUrl(t.pixels) : null) : k === 'cape' ? capeUrl(snap) : null));
  });
  let saveT = 0;
  $effect(() => {
    const d = { kind, px: px.slice(), name, price };
    clearTimeout(saveT);
    saveT = window.setTimeout(() => {
      try {
        localStorage.setItem(draftKey(d.kind), JSON.stringify(d));
      } catch {
        /* нет хранилища */
      }
    }, 400);
  });
  onMount(() => {
    onturn(180);
    void call('atelier_rules').then((r) => (rules = r)).catch(() => undefined);
    return () => {
      cancelAnimationFrame(raf);
      onpreview(null);
    };
  });

  function setKind(k: AtelierKind) {
    if (k === kind) return;
    kind = k;
    const d = draftOf(k);
    px = d?.px ?? blank(k);
    if (d?.name) name = d.name;
    hist.clear();
    histTick++;
    if (tool === 'erase' && !SIZE[k].alpha) tool = 'brush';
    trying = null;
    if (k === 'cape') onturn(180);
    sfx('select');
  }

  let last = -1;
  let down = false;
  function cellAt(e: PointerEvent): number {
    const c = canvas!;
    const r = c.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * size.w), y = Math.floor(((e.clientY - r.top) / r.height) * size.h);
    return x < 0 || y < 0 || x >= size.w || y >= size.h ? -1 : y * size.w + x;
  }
  const ink = () => (tool === 'erase' ? (size.alpha ? CLEAR : toNum('#24182c')) : color);
  function stroke(from: number, to: number) {
    let next = px;
    for (const i of from < 0 ? [to] : line(from, to, size.w)) next = paint(next, size.w, i, ink(), mirror);
    if (next !== px) px = next;
  }
  function pdown(e: PointerEvent) {
    if (e.button !== 0) return;
    const i = cellAt(e);
    if (i < 0) return;
    trying = null;
    if (tool === 'pick') {
      if (px[i] >= 0) useColor(px[i]);
      tool = 'brush';
      return;
    }
    hist.push(px);
    histTick++;
    if (tool === 'fill') {
      const next = fill(px, size.w, i, color);
      if (next !== px) px = next;
      remember(color);
      return;
    }
    down = true;
    last = i;
    canvas!.setPointerCapture(e.pointerId);
    stroke(-1, i);
    if (tool === 'brush') remember(color);
  }
  function pmove(e: PointerEvent) {
    const i = cellAt(e);
    hover = i;
    if (!down || i < 0 || i === last) return;
    stroke(last, i);
    last = i;
  }
  function pup() {
    down = false;
    last = -1;
  }
  function undo() {
    const p = hist.undo(px);
    if (p) (px = p), histTick++;
  }
  function redo() {
    const p = hist.redo(px);
    if (p) (px = p), histTick++;
  }
  function clearAll() {
    hist.push(px);
    histTick++;
    px = blank(kind);
  }
  function useColor(c: number) {
    color = c;
    if (tool === 'erase' || tool === 'pick') tool = 'brush';
  }
  function remember(c: number) {
    if (PALETTE.includes(toHex(c))) return;
    recent = [c, ...recent.filter((x) => x !== c)].slice(0, 7);
  }
  function key(e: KeyboardEvent) {
    if (view !== 'draw' || (e.target as HTMLElement)?.closest?.('input, textarea, select')) return;
    const k = e.key.toLowerCase();
    if ((e.ctrlKey || e.metaKey) && k === 'z') (e.preventDefault(), e.shiftKey ? redo() : undo());
    else if ((e.ctrlKey || e.metaKey) && k === 'y') (e.preventDefault(), redo());
    else if (e.ctrlKey || e.metaKey || e.altKey) return;
    else if (k === 'b') tool = 'brush';
    else if (k === 'f' || k === 'g') tool = 'fill';
    else if (k === 'i') tool = 'pick';
    else if (k === 'e' && size.alpha) tool = 'erase';
    else if (k === 'm') mirror = !mirror;
  }

  /* ---------- Отправка ---------- */
  let mine = $state<AtelierMine | null>(null);
  let sending = $state(false);
  const problem = $derived(pictureProblem(px));
  const nameOk = $derived(name.trim().length >= rules.limits.nameMin);
  const blocked = $derived(mine ? (mine.left.pending <= 0 ? `На проверке уже ${rules.limits.pending} работы — дождись ответа.` : mine.left.today <= 0 ? 'Сегодня отправок больше нет — возвращайся завтра.' : null) : null);
  // цену автор назначает сам: целое число вордов в границах сайта (сайт проверяет ещё раз); 40 / 60 / 90 — подсказки
  const priceOk = $derived(Number.isInteger(price) && price >= rules.price.min && price <= rules.price.max);
  async function loadMine() {
    mine = await call('atelier_mine').catch(() => mine);
  }
  void loadMine();
  async function submit() {
    if (sending || problem || !nameOk || !priceOk || blocked) return;
    sending = true;
    try {
      mine = await call('atelier_submit', { kind, name: name.trim(), price, pixels: px.slice() });
      toasts.ok('Работа на проверке', 'Обычно до 24 часов. Ответ — в «Мои работы»; после одобрения она появится в ленте.');
      sfx('ready');
      hist.clear();
      histTick++;
      px = blank(kind);
      name = '';
      view = 'mine';
    } catch (e) {
      toasts.error('Не отправилось', e instanceof Error ? e.message : String(e));
    } finally {
      sending = false;
    }
  }
  /** Отклонённую свою работу — обратно в редактор, исправить и отправить снова. */
  function fixWork(w: AtelierMine['items'][number]) {
    if (w.kind !== kind) setKind(w.kind);
    hist.push(px);
    histTick++;
    px = w.pixels.slice();
    name = w.name;
    price = w.price;
    view = 'draw';
  }
  async function withdraw(id: string, approved: boolean) {
    if (!confirm(approved ? 'Снять работу с продажи? У тех, кто купил, она останется.' : 'Отозвать работу с проверки?')) return;
    mine = await call('atelier_withdraw', { id }).catch((e) => (toasts.error('Не получилось', e instanceof Error ? e.message : String(e)), mine));
  }

  /* ---------- Лента ---------- */
  let sort = $state<AtelierSort>('week');
  let only = $state<AtelierKind | ''>('');
  let feed = $state<AtelierWork[] | null>(null);
  let next = $state<number | null>(null);
  let feedErr = $state('');
  let feedReq = 0;
  async function loadFeed(more = false) {
    const id = ++feedReq;
    feedErr = '';
    try {
      const r = await call('atelier_feed', { sort, kind: only, offset: more ? (next ?? 0) : 0 });
      if (id !== feedReq) return;
      feed = more && feed ? [...feed, ...r.items] : r.items;
      next = r.next;
    } catch (e) {
      if (id === feedReq) feedErr = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    void sort, only;
    if (view === 'feed') void loadFeed();
  });
  function tryOn(w: AtelierWork) {
    trying = trying?.id === w.id ? null : w;
    if (trying?.kind === 'cape') onturn(180);
    sfx('select');
  }
  async function like(w: AtelierWork) {
    const on = !w.liked;
    w.liked = on;
    w.likes += on ? 1 : -1;
    const r = await call('atelier_like', { id: w.id, on }).catch(() => null);
    if (r) (w.liked = r.liked), (w.likes = r.likes);
  }
  let buying = $state<AtelierWork | null>(null);
  async function pay(bonus: number) {
    const w = buying!;
    const r = await call('atelier_buy', { id: w.id, bonus });
    if (!r.ok) {
      if (r.code === 'short') {
        buying = null;
        onshort(w.price);
      }
      toasts.error('Покупка не прошла', r.message);
      return;
    }
    w.owned = true;
    if (!r.duplicate) w.sales++;
    buying = null;
    wallet.setBalance(r.balance);
    void wallet.refresh(); // разбивка обычные/бонусные
    onowned();
    sfx('ready');
    toasts.ok(`«${w.name}» теперь твой`, w.kind === 'cape' ? 'Надень его — увидят все с модом VORDA Nexus.' : 'Работа твоя навсегда. На стене в игре граффити из Ателье появятся с обновлением VORDA Nexus.', w.kind === 'cape' ? { label: 'Надеть', run: () => onwear('atelier-' + w.id) } : undefined);
  }

  const statusTag: Record<string, [string, string]> = {
    pending: ['warn', 'На проверке · до 24 ч'],
    approved: ['ok', 'В продаже'],
    rejected: ['bad', 'Отклонена'],
    withdrawn: ['', 'Снята с продажи'],
    removed: ['bad', 'Снята командой'],
  };
  const thumb = (pixels: number[], k: AtelierKind) => pictureUrl(pixels, SIZE[k].w, SIZE[k].h);
</script>

<svelte:window onkeydown={key} />

<div class="at">
  <div class="views" role="tablist" aria-label="Ателье">
    {#each [['draw', 'Рисовать', 'palette'], ['feed', 'Работы игроков', 'star'], ['mine', 'Мои работы', 'layers']] as [id, label, icon] (id)}
      <button role="tab" class="vt" class:on={view === id} aria-selected={view === id} onclick={() => ((view = id as View), id === 'mine' && loadMine())}>
        <Icon name={icon as 'palette'} size={16} />{label}
        {#if id === 'mine' && mine?.items.some((w) => w.status === 'pending')}<i class="dot" aria-label="есть на проверке"></i>{/if}
      </button>
    {/each}
    <span class="beta">бета</span>
  </div>

  {#if trying}
    <div class="trybar">
      <img class="pix" alt="" src={thumb(trying.pixels, trying.kind)} style:width="{trying.kind === 'cape' ? 15 : 24}px" style:height="24px" />
      <span>Примеряешь «<b>{trying.name}</b>» · {trying.author.nickname}</span>
      <span class="grow"></span>
      {#if !trying.owned}<button class="btn sm primary" onclick={() => (buying = trying)}><VordMark size={14} />{trying.price}</button>{/if}
      <button class="btn sm" onclick={() => (trying = null)}>Вернуть свой рисунок</button>
    </div>
  {/if}

  {#if view === 'draw'}
    <section class="ed">
      <div class="row">
        <div class="seg" role="radiogroup" aria-label="Что рисуем">
          <button role="radio" aria-checked={kind === 'cape'} class:on={kind === 'cape'} onclick={() => setKind('cape')}>Плащ 10×16</button>
          <button role="radio" aria-checked={kind === 'graffiti'} class:on={kind === 'graffiti'} onclick={() => setKind('graffiti')}>Граффити 16×16</button>
        </div>
        <span class="grow"></span>
        <span class="muted small">{kind === 'cape' ? 'Плащ сразу на тебе — слева. Тяни, чтобы повернуть.' : 'Прозрачное — останется только рисунок. Так оно ляжет на стену.'}</span>
      </div>

      <div class="work">
        <div class="tools-col">
          <div class="tools" role="toolbar" aria-label="Инструменты">
            <button class="tb" class:on={tool === 'brush'} title="Кисть (B)" aria-label="Кисть" onclick={() => (tool = 'brush')}>
              <svg viewBox="0 0 24 24"><path d="M15 3l6 6-9 9H8v-4z" /><path d="M4 21h5" /></svg>
            </button>
            <button class="tb" class:on={tool === 'fill'} title="Заливка (F)" aria-label="Заливка" onclick={() => (tool = 'fill')}>
              <svg viewBox="0 0 24 24"><path d="M4 12l7-7 7 7-7 7z" /><path d="M4 12h14" /><path d="M20 15v4" /></svg>
            </button>
            <button class="tb" class:on={tool === 'pick'} title="Пипетка (I)" aria-label="Пипетка" onclick={() => (tool = 'pick')}>
              <svg viewBox="0 0 24 24"><path d="M14 4l6 6" /><path d="M17 7L6 18v3h3l11-11" /></svg>
            </button>
            {#if size.alpha}
              <button class="tb" class:on={tool === 'erase'} title="Ластик (E)" aria-label="Ластик" onclick={() => (tool = 'erase')}>
                <svg viewBox="0 0 24 24"><path d="M3 16l9-9 6 6-7 7H7z" /><path d="M13 20h8" /></svg>
              </button>
            {/if}
            <span class="sep"></span>
            <button class="tb" class:on={mirror} aria-pressed={mirror} title="Зеркально (M)" aria-label="Зеркально" onclick={() => (mirror = !mirror)}>
              <svg viewBox="0 0 24 24"><path d="M12 3v18" /><path d="M9 7l-5 5 5 5z" /><path d="M15 7l5 5-5 5z" /></svg>
            </button>
            <button class="tb" title="Отменить (Ctrl+Z)" aria-label="Отменить" disabled={!canUndo} onclick={undo}><Icon name="undo" size={18} /></button>
            <button class="tb flip" title="Вернуть (Ctrl+Y)" aria-label="Вернуть" disabled={!canRedo} onclick={redo}><Icon name="undo" size={18} /></button>
            <button class="tb" title="Очистить" aria-label="Очистить холст" onclick={clearAll}><Icon name="trash" size={18} /></button>
          </div>
          <canvas
            bind:this={canvas}
            class="paint"
            class:pick={tool === 'pick'}
            style:width="{size.w * CELL}px"
            style:height="{size.h * CELL}px"
            data-no-drag
            aria-label="Холст {size.w}×{size.h}: рисуй мышью"
            onpointerdown={pdown}
            onpointermove={pmove}
            onpointerup={pup}
            onpointercancel={pup}
            onpointerleave={() => (hover = -1)}
          ></canvas>
        </div>
        <div class="side">
          <div class="pal" role="radiogroup" aria-label="Цвет">
            {#each PALETTE as c (c)}
              <button role="radio" aria-checked={color === toNum(c) && tool !== 'erase'} aria-label="Цвет {c}" class:on={color === toNum(c) && tool !== 'erase'} style:--c={c} onclick={() => useColor(toNum(c))}></button>
            {/each}
            <label class="own" title="Свой цвет" style:--c={toHex(color)}>
              <input type="color" value={toHex(color)} oninput={(e) => useColor(toNum((e.currentTarget as HTMLInputElement).value))} aria-label="Свой цвет" />
              <Icon name="plus" size={14} />
            </label>
          </div>
          {#if recent.length}
            <div class="recent"><span class="muted small">Недавние</span>{#each recent as c (c)}<button aria-label="Цвет {toHex(c)}" class:on={color === c} style:--c={toHex(c)} onclick={() => useColor(c)}></button>{/each}</div>
          {/if}
          {#if kind === 'graffiti'}
            <div class="wall" aria-label="Как граффити будет на стене">
              <img class="pix" alt="" src={pictureUrl(trying?.kind === 'graffiti' ? trying.pixels : px, 16, 16)} />
            </div>
          {/if}
          <p class="muted small keys">B — кисть · F — заливка · I — пипетка · M — зеркало · Ctrl+Z — отменить</p>
        </div>
      </div>

      <div class="send">
        <label class="field grow">
          <span class="lbl">Название</span>
          <input class="input" bind:value={name} maxlength={rules.limits.nameMax} placeholder="Например, «Рассвет над Краем»" />
        </label>
        <div class="field">
          <span class="lbl">Цена, ворды</span>
          <div class="pricebox">
            <input class="input price" type="number" inputmode="numeric" min={rules.price.min} max={rules.price.max} step="1" bind:value={price} aria-invalid={!priceOk} aria-label="Цена в вордах, от {rules.price.min} до {rules.price.max}" />
            <div class="seg" title="Частые цены">
              {#each rules.prices as p (p)}<button class:on={price === p} aria-pressed={price === p} onclick={() => (price = p)}>{p}</button>{/each}
            </div>
          </div>
        </div>
        <div class="field earn">
          <span class="lbl">Тебе с продажи</span>
          <span class="sum"><VordMark size={18} /><b>{priceOk ? royalty(price, rules.share) : '—'}</b><span class="muted">· {rules.share}%</span></span>
        </div>
      </div>
      <div class="row go">
        <button class="btn primary" disabled={sending || !!problem || !nameOk || !priceOk || !!blocked} onclick={submit}>
          <Icon name="shield" size={17} />{sending ? 'Отправляем…' : 'Отправить на проверку'}
        </button>
        <span class="muted small tip">
          {#if problem}{problem}
          {:else if !nameOk}Придумай название — от {rules.limits.nameMin} символов.
          {:else if !priceOk}Цена — целое число вордов от {rules.price.min} до {rules.price.max}.
          {:else if blocked}{blocked}
          {:else}Проверка — до 24 часов. Нельзя: чужие работы, логотипы брендов, мат, 18+.{#if mine} Сегодня можно ещё {mine.left.today}.{/if}{/if}
        </span>
      </div>
    </section>
  {:else if view === 'feed'}
    <section class="feed">
      <div class="row">
        <div class="seg">
          <button class:on={sort === 'week'} onclick={() => (sort = 'week')}>Лучшее недели</button>
          <button class:on={sort === 'new'} onclick={() => (sort = 'new')}>Новое</button>
        </div>
        <div class="seg">
          <button class:on={only === ''} onclick={() => (only = '')}>Всё</button>
          <button class:on={only === 'cape'} onclick={() => (only = 'cape')}>Плащи</button>
          <button class:on={only === 'graffiti'} onclick={() => (only = 'graffiti')}>Граффити</button>
        </div>
        <span class="grow"></span>
        <span class="muted small">Нажми на работу — примеришь слева</span>
      </div>
      {#if feedErr}
        <p class="muted empty">{feedErr} <button class="btn sm" onclick={() => loadFeed()}>Ещё раз</button></p>
      {:else if !feed}
        <div class="mgrid">{#each Array(8) as _, k (k)}<div class="skel"></div>{/each}</div>
      {:else if !feed.length}
        <p class="muted empty">Здесь пока пусто. Нарисуй свою — первые работы увидят все.</p>
      {:else}
        <div class="mgrid">
          {#each feed as w, i (w.id)}
            <div class="mcard" class:on={trying?.id === w.id}>
              <button class="art" onclick={() => tryOn(w)} aria-label="Примерить «{w.name}»">
                <img alt="" class="pix" class:g={w.kind === 'graffiti'} src={thumb(w.pixels, w.kind)} />
                {#if sort === 'week' && i < 2 && w.week > 0}<span class="tag top"><Icon name="star" size={11} />топ</span>{/if}
                {#if w.kind === 'graffiti'}<span class="tag kind">граффити</span>{/if}
              </button>
              <div class="meta">
                <b title={w.name}>{w.name}</b>
                <span class="by">{w.author.nickname} · {w.sales} {plural(w.sales, ['продажа', 'продажи', 'продаж'])}</span>
                <div class="ft">
                  <button class="like" class:on={w.liked} aria-pressed={w.liked} aria-label="Нравится" onclick={() => like(w)}><Icon name="heart" size={14} /><span>{w.likes}</span></button>
                  <span class="grow"></span>
                  {#if w.mine}<span class="tag">твоя</span>
                  {:else if w.owned}{#if w.kind === 'cape'}<button class="btn xs" onclick={() => onwear('atelier-' + w.id)}>Надеть</button>{:else}<span class="tag ok">есть</span>{/if}
                  {:else}<button class="btn xs primary" onclick={() => (buying = w)}><VordMark size={13} />{w.price}</button>{/if}
                </div>
              </div>
            </div>
          {/each}
        </div>
        {#if next !== null}<button class="btn sm more" onclick={() => loadFeed(true)}>Показать ещё</button>{/if}
      {/if}
    </section>
  {:else}
    <section class="mine">
      <div class="row">
        <h3>Мой прилавок</h3>
        <span class="grow"></span>
        {#if mine}<span class="muted small">заработано за неделю: <b class="ink"><VordMark size={13} /> {mine.earnedWeek}</b></span>{/if}
      </div>
      {#if !mine}
        {#each Array(3) as _, k (k)}<div class="skel line"></div>{/each}
      {:else if !mine.items.length}
        <p class="muted empty">Ты ещё ничего не отправлял. Нарисуй плащ — с каждой продажи тебе {royalty(60, rules.share)} {word(royalty(60, rules.share))} из 60.</p>
      {:else}
        {#each mine.items as w (w.id)}
          {@const st = statusTag[w.status]}
          <div class="mrow">
            <img alt="" class="pix" src={thumb(w.pixels, w.kind)} style:width="{w.kind === 'cape' ? 20 : 32}px" style:height="32px" />
            <div class="grow col">
              <span><b>{w.name}</b> <span class="muted small">· {w.kind === 'cape' ? 'плащ' : 'граффити'} · {w.price} {word(w.price)}</span></span>
              {#if w.status === 'rejected' && w.reason}<span class="reason">{w.reason}</span>{/if}
              {#if w.status === 'approved' || w.status === 'withdrawn'}<span class="muted small">{w.sales} {plural(w.sales, ['продажа', 'продажи', 'продаж'])} · заработано {w.earned} · ♥ {w.likes}</span>{/if}
            </div>
            <span class="tag {st[0]}">{st[1]}</span>
            {#if w.status === 'pending'}<button class="btn xs" onclick={() => withdraw(w.id, false)}>Отозвать</button>
            {:else if w.status === 'approved'}<button class="btn xs" onclick={() => withdraw(w.id, true)}>Снять</button>
            {:else if w.status === 'rejected' && w.reason !== 'Отозвана автором'}<button class="btn xs" onclick={() => fixWork(w)}>Исправить</button>{/if}
          </div>
        {/each}
      {/if}
      <p class="muted small">Одобренная работа сразу твоя: её можно надеть в «Плащи» или «Моё». Доля с продаж — {rules.share}% цены — приходит вордами на баланс VORDA, теми же, какими платил покупатель: обычными или бонусными. Если работа снята за нарушение, ворды не возвращаются.</p>
    </section>
  {/if}
</div>

{#if buying}
  {@const w = buying}
  <PayConfirm title="Работа из Ателье" name={w.name} sub="Автор — {w.author.nickname}, ему {rules.share}% цены. Если работу снимут за нарушение, ворды не возвращаются." icon="cape" cost={w.price} payLabel="Купить" onpay={pay} onclose={() => (buying = null)}>
    <img alt="" class="pix paythumb" class:g={w.kind === 'graffiti'} src={thumb(w.pixels, w.kind)} />
  </PayConfirm>
{/if}

<style>
  .at {
    grid-column: 1 / -1;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .grow {
    flex: 1;
  }
  .small {
    font-size: 12.5px;
  }
  .pix {
    image-rendering: pixelated;
  }
  .btn.xs {
    height: 28px;
    padding: 0 10px;
    gap: 4px;
    border-radius: 8px;
    font-size: 12.5px;
  }
  .views {
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .vt {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 36px;
    padding: 0 14px;
    border-radius: 10px;
    color: var(--ink-3);
    font-weight: 600;
  }
  .vt:hover {
    background: var(--fill);
    color: var(--ink);
  }
  .vt.on {
    background: var(--fill-2);
    color: var(--ink);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 2px;
    background: var(--warn);
  }
  .beta {
    margin-left: 6px;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--ac-soft);
    color: var(--ac);
    font-size: 12px;
    font-weight: 700;
  }
  .seg {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    border-radius: 10px;
    background: var(--fill);
  }
  .seg button {
    height: 32px;
    padding: 0 12px;
    border-radius: 8px;
    color: var(--ink-3);
    font-weight: 600;
    font-size: 13.5px;
  }
  .seg button.on {
    background: var(--fill-3);
    color: var(--ink);
  }
  .trybar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  /* --- редактор --- */
  .work {
    display: flex;
    gap: 20px;
    flex-wrap: wrap;
  }
  .tools-col {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .tools {
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 12px;
    background: var(--fill);
    width: max-content;
  }
  .tb {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--ink-2);
  }
  .tb svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: miter;
  }
  .tb:hover:not(:disabled) {
    background: var(--fill-2);
    color: var(--ink);
  }
  .tb.on {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .tb:disabled {
    opacity: 0.35;
  }
  .tb.flip :global(svg) {
    transform: scaleX(-1);
  }
  .sep {
    width: 1px;
    margin: 4px 2px;
    background: var(--line-2);
  }
  .paint {
    display: block;
    border-radius: 8px;
    cursor: crosshair;
    touch-action: none;
    image-rendering: pixelated;
    box-shadow: 0 0 0 1px var(--line-2), 0 12px 30px rgba(0, 0, 0, 0.45);
  }
  .paint.pick {
    cursor: copy;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 200px;
  }
  .pal {
    display: grid;
    grid-template-columns: repeat(5, 30px);
    gap: 7px;
  }
  .pal button,
  .own,
  .recent button {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: var(--c);
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.3);
  }
  .pal button.on,
  .recent button.on {
    box-shadow: 0 0 0 2px var(--bg), 0 0 0 4px #fff;
  }
  .own {
    position: relative;
    display: grid;
    place-items: center;
    color: #fff;
    cursor: pointer;
    background: conic-gradient(from 0deg, #ff6b3d, #ffd36b, #6be0c4, #5bc6fa, #b79cff, #ff6b3d);
  }
  .own input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }
  .recent {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .recent button {
    width: 22px;
    height: 22px;
    border-radius: 6px;
  }
  .wall {
    width: 176px;
    height: 132px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background:
      linear-gradient(rgba(0, 0, 0, 0.35), rgba(0, 0, 0, 0.1)),
      repeating-linear-gradient(0deg, #5a4a44 0 2px, transparent 2px 22px),
      repeating-linear-gradient(90deg, #5a4a44 0 2px, transparent 2px 44px),
      #7a6458;
  }
  .wall img {
    width: 96px;
    height: 96px;
  }
  .keys {
    max-width: 230px;
    line-height: 1.5;
  }
  .send {
    display: flex;
    gap: 12px;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .lbl {
    font-size: 12px;
    color: var(--ink-3);
    font-weight: 600;
  }
  .field .input {
    height: 40px;
    min-width: 220px;
  }
  .pricebox {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .field .input.price {
    min-width: 0;
    width: 88px;
  }
  .input.price[aria-invalid='true'] {
    box-shadow: inset 0 0 0 1px var(--bad);
  }
  .earn .sum {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 40px;
  }
  .earn b {
    font-size: 17px;
  }
  .go .tip {
    max-width: 380px;
  }
  /* --- лента --- */
  .mgrid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 12px;
  }
  .mcard {
    border-radius: 14px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    overflow: clip; /* clip, не hidden: фокус на кнопке не прокручивает карточку вбок */
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .mcard.on {
    border-color: var(--ac-line);
    box-shadow: 0 0 0 1px var(--ac-line);
  }
  .art {
    position: relative;
    height: 112px;
    display: grid;
    place-items: center;
    background: radial-gradient(70% 70% at 50% 40%, rgba(255, 255, 255, 0.06), transparent), #0c0e14;
  }
  .art img {
    width: 48px;
    height: 77px;
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.6);
    transition: transform 0.3s var(--ease, ease);
  }
  .art img.g {
    width: 72px;
    height: 72px;
    box-shadow: none;
  }
  .mcard:hover .art img {
    transform: translateY(-4px) rotate(-3deg);
  }
  @media (prefers-reduced-motion: reduce) {
    .art img {
      transition: none;
    }
    .mcard:hover .art img {
      transform: none;
    }
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--fill-2);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }
  .tag.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .tag.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .tag.bad {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .art .top {
    position: absolute;
    left: 8px;
    top: 8px;
    background: var(--warn-soft);
    color: var(--warn);
  }
  .art .kind {
    position: absolute;
    right: 8px;
    top: 8px;
  }
  .meta {
    padding: 9px 11px 11px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .meta b {
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .by {
    font-size: 12.5px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ft {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    min-width: 0;
  }
  .ft .btn,
  .ft .like,
  .ft .tag {
    flex-shrink: 0;
  }
  .like {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--ink-3);
  }
  .like.on {
    color: var(--bad);
  }
  .skel {
    height: 190px;
    border-radius: 14px;
    background: var(--fill);
  }
  .skel.line {
    height: 52px;
    margin-bottom: 6px;
  }
  .more {
    align-self: center;
  }
  .empty {
    padding: 24px 0;
  }
  /* --- мои работы --- */
  .mine {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .mine h3 {
    margin: 0;
    font-size: 16px;
  }
  .ink {
    color: var(--ink);
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .mrow {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--fill);
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .reason {
    font-size: 12.5px;
    color: var(--bad);
  }
  .paythumb {
    width: 40px;
    height: 64px;
    margin: 4px auto;
    display: block;
  }
  .paythumb.g {
    width: 64px;
  }
</style>
