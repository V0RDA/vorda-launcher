<!-- Скриншоты сборок → Музей: выбрать кадр (F2 в игре), обрезать (пропорция, масштаб, перетащить рамку), назвать,
     выбрать «кому» и выложить. Обрезка и JPEG — здесь, в canvas: на сайт уходит до 1920 px по длинной стороне
     и постер 480 px; сайт ещё раз пересобирает JPEG без метаданных. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { hall, cropFrame, fitSize, type Contest, type Shot } from './hall';
  import type { Visibility } from './api';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { onclose, ondone, contest = null }: { onclose: () => void; ondone: () => void; contest?: Contest | null } = $props();

  let shots = $state<Shot[] | null>(null);
  let error = $state('');
  let shown = $state(30);
  let urls = $state<Record<string, string>>({});
  let pick = $state<Shot | null>(null);
  let img = $state<HTMLImageElement | null>(null);
  let ratio = $state<number | null>(16 / 9);
  let zoom = $state(1);
  let cx = $state(0.5);
  let cy = $state(0.5);
  let title = $state('');
  let visibility = $state<Visibility>('all');
  let toContest = $state(true);
  let busy = $state(false);

  void hall.shots().then(
    (s) => (shots = s),
    (e) => (error = e instanceof Error ? e.message : String(e)),
  );
  onDestroy(() => Object.values(urls).forEach((u) => URL.revokeObjectURL(u)));

  // Превью грузим лениво: только видимые плитки (PNG по 2–5 МБ — все сразу не тянем).
  function lazy(node: HTMLElement, id: string) {
    const io = new IntersectionObserver((es) => {
      if (es.some((e) => e.isIntersecting) && !urls[id]) {
        io.disconnect();
        void hall.shotBlob(id).then((b) => (urls = { ...urls, [id]: URL.createObjectURL(b) })).catch(() => undefined);
      }
    }, { rootMargin: '200px' });
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }

  async function choose(s: Shot) {
    pick = s;
    zoom = 1;
    cx = cy = 0.5;
    title = '';
    const url = urls[s.id] ?? URL.createObjectURL(await hall.shotBlob(s.id));
    urls = { ...urls, [s.id]: url };
    const el = new Image();
    el.src = url;
    await el.decode().catch(() => undefined);
    img = el;
  }

  /** Рамка в пикселях картинки: пропорция → наибольшая рамка, масштаб её уменьшает, центр — куда перетащили. */
  const frame = $derived.by(() => {
    if (!img) return null;
    const W = img.naturalWidth,
      H = img.naturalHeight;
    const base = cropFrame(W, H, ratio);
    const w = Math.max(64, Math.round(base.w / zoom)),
      h = Math.max(64, Math.round(base.h / zoom));
    const x = Math.min(W - w, Math.max(0, Math.round(cx * W - w / 2)));
    const y = Math.min(H - h, Math.max(0, Math.round(cy * H - h / 2)));
    return { x, y, w, h, W, H };
  });

  let drag: { x: number; y: number; cx: number; cy: number; rw: number; rh: number } | null = null;
  function down(e: PointerEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    drag = { x: e.clientX, y: e.clientY, cx, cy, rw: r.width, rh: r.height };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    cx = Math.min(1, Math.max(0, drag.cx + (e.clientX - drag.x) / drag.rw));
    cy = Math.min(1, Math.max(0, drag.cy + (e.clientY - drag.y) / drag.rh));
  }
  const up = () => (drag = null);

  async function jpeg(maxSide: number, limit: number): Promise<string> {
    const f = frame!;
    const size = fitSize(f.w, f.h, maxSide);
    const canvas = document.createElement('canvas');
    canvas.width = size.w;
    canvas.height = size.h;
    const g = canvas.getContext('2d')!;
    g.imageSmoothingQuality = 'high';
    g.drawImage(img!, f.x, f.y, f.w, f.h, 0, 0, size.w, size.h);
    for (const q of [0.92, 0.86, 0.8, 0.72, 0.62]) {
      const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, 'image/jpeg', q));
      if (blob && blob.size <= limit) {
        const data = await new Promise<string>((r) => {
          const fr = new FileReader();
          fr.onload = () => r(String(fr.result).split(',')[1] ?? '');
          fr.readAsDataURL(blob);
        });
        return data;
      }
    }
    throw new Error('Кадр не сжимается до нужного размера — обрежь его поменьше.');
  }

  async function publish() {
    if (!pick || !frame || busy) return;
    busy = true;
    try {
      const data = await jpeg(1920, 1_500_000);
      const poster = await jpeg(480, 240_000);
      const r = await hall.uploadShot({ data, poster, title: title.trim() || 'Кадр из игры', visibility, pack: pick.packName });
      let extra = '';
      if (contest && toContest && visibility === 'all') {
        await hall.enter(contest.id, 'shot', r.id).then(() => (extra = ` И участвует в конкурсе «${contest.title}».`)).catch((e) => (extra = ` В конкурс не попал: ${e instanceof Error ? e.message : e}`));
      }
      sfx('ready');
      toasts.ok(
        r.duplicate ? 'Этот кадр уже в Музее' : 'Кадр в Музее',
        (visibility === 'all' ? (r.review === 'approved' ? 'Его видят все.' : 'Команда проверит его — пока видят только друзья.') : 'Его видят твои друзья.') + extra,
      );
      ondone();
      pick = null;
      img = null;
    } catch (e) {
      toasts.error('Не получилось выложить', e instanceof Error ? e.message : String(e));
    } finally {
      busy = false;
    }
  }

  const RATIOS: [string, number | null][] = [['Как есть', null], ['16:9', 16 / 9], ['4:3', 4 / 3], ['1:1', 1], ['9:16', 9 / 16]];
  const day = (ms: number) => new Date(ms).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
  const canContest = $derived(!!contest && contest.phase === 'open' && (contest.kinds === 'shot' || contest.kinds === 'any'));
</script>

<Sheet title={pick ? 'Обрезать и выложить' : 'Скриншоты из игры'} width={980} {onclose}>
  {#if error}
    <p class="err"><Icon name="alert" size={18} />{error}</p>
  {:else if pick && img && frame}
    <div class="ed">
      <div class="stage" role="application" aria-label="Перетащи рамку, чтобы выбрать кадр" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
        <img src={img.src} alt="" draggable="false" />
        <div class="mask" style="left:{(frame.x / frame.W) * 100}%;top:{(frame.y / frame.H) * 100}%;width:{(frame.w / frame.W) * 100}%;height:{(frame.h / frame.H) * 100}%"></div>
      </div>
      <aside class="side">
        <span class="lbl">Пропорция</span>
        <div class="chips">
          {#each RATIOS as [label, r] (label)}<button class="chip" class:on={ratio === r} onclick={() => ((ratio = r), (zoom = 1))}>{label}</button>{/each}
        </div>
        <label class="lbl" for="se-zoom">Приблизить <span class="mono">{zoom.toFixed(1).replace('.', ',')}×</span></label>
        <input id="se-zoom" type="range" min="1" max="3" step="0.1" bind:value={zoom} />
        <p class="hint">Перетащи рамку мышкой. На выходе — {fitSize(frame.w, frame.h, 1920).w}×{fitSize(frame.w, frame.h, 1920).h}.</p>
        <label class="lbl" for="se-title">Название</label>
        <input id="se-title" class="input" maxlength="48" placeholder="Например: Рассвет над базой" bind:value={title} />
        <span class="lbl">Кто увидит</span>
        <div class="seg" role="radiogroup" aria-label="Кто увидит">
          <button role="radio" aria-checked={visibility === 'friends'} class:on={visibility === 'friends'} onclick={() => (visibility = 'friends')}><Icon name="friends" size={15} />Друзья</button>
          <button role="radio" aria-checked={visibility === 'all'} class:on={visibility === 'all'} onclick={() => (visibility = 'all')}><Icon name="globe" size={15} />Весь Музей</button>
        </div>
        {#if canContest && visibility === 'all'}
          <label class="ck"><input type="checkbox" bind:checked={toContest} />На конкурс «{contest?.title}»</label>
        {/if}
        <p class="hint">Проверь, что в кадре нет чужих личных данных (чат, ники, адреса). Метаданные файла сайт удаляет сам.</p>
        <div class="row">
          <button class="btn ghost fx" onclick={() => ((pick = null), (img = null))}><Icon name="back" />Другой кадр</button>
          <button class="btn primary fx" onclick={publish} disabled={busy}><Icon name={busy ? 'loader' : 'upload'} />{busy ? 'Выкладываем…' : 'Выложить'}</button>
        </div>
      </aside>
    </div>
  {:else if shots === null}
    <div class="wait"><Icon name="loader" size={22} />Ищем скриншоты в сборках…</div>
  {:else if !shots.length}
    <div class="empty">
      <Icon name="camera" size={34} />
      <b>Скриншотов пока нет</b>
      <p class="muted">В игре нажми <kbd>F2</kbd> — кадр сохранится в папку сборки и появится здесь. Режим без интерфейса — <kbd>F1</kbd>, затем <kbd>F2</kbd>.</p>
    </div>
  {:else}
    <div class="grid">
      {#each shots.slice(0, shown) as s (s.id)}
        <button class="tile fx" use:lazy={s.id} onclick={() => choose(s)} aria-label="Кадр {s.packName} от {day(s.takenAt)}">
          {#if urls[s.id]}<img src={urls[s.id]} alt="" />{:else}<span class="ph"><Icon name="image" size={22} /></span>{/if}
          <span class="cap"><b>{s.packName}</b><span>{day(s.takenAt)} · {s.width}×{s.height}</span></span>
        </button>
      {/each}
    </div>
    {#if shots.length > shown}<button class="btn glass fx more" onclick={() => (shown += 30)}>Показать ещё ({shots.length - shown})</button>{/if}
  {/if}
</Sheet>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 12px;
  }
  .tile {
    position: relative;
    display: grid;
    aspect-ratio: 16 / 10;
    padding: 0;
    border-radius: var(--r2);
    overflow: hidden;
    border: 1px solid var(--line);
    background: var(--bg-3);
    cursor: pointer;
  }
  .tile img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ph {
    display: grid;
    place-items: center;
    color: var(--ink-4);
  }
  .cap {
    position: absolute;
    inset: auto 0 0 0;
    display: grid;
    padding: 18px 10px 8px;
    text-align: left;
    font-size: 12px;
    color: #fff;
    background: linear-gradient(180deg, transparent, rgba(0, 0, 0, 0.75));
  }
  .cap b {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .more {
    margin: 14px auto 0;
    display: flex;
  }
  .ed {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 260px;
    gap: 18px;
  }
  .stage {
    position: relative;
    align-self: start;
    border-radius: var(--r2);
    overflow: hidden;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .stage:active {
    cursor: grabbing;
  }
  .stage img {
    width: 100%;
    display: block;
  }
  .mask {
    position: absolute;
    border: 2px solid #fff;
    box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.55);
    border-radius: 4px;
    pointer-events: none;
  }
  .side {
    display: grid;
    align-content: start;
    gap: 8px;
    min-width: 0;
  }
  .side :global(.input),
  .side input[type='range'] {
    width: 100%;
    box-sizing: border-box;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    padding: 5px 10px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }
  .chip.on {
    border-color: var(--ac);
    background: var(--ac-soft);
    color: var(--ac);
  }
  .seg {
    display: flex;
    gap: 6px;
  }
  .seg button {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 8px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  .seg button.on {
    border-color: var(--ac);
    background: var(--ac-soft);
  }
  .ck {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
  }
  .hint {
    margin: 0;
    color: var(--ink-3);
    font-size: 12px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 8px;
    margin-top: 6px;
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 40px 20px;
    text-align: center;
    color: var(--ink-3);
  }
  .empty b {
    color: var(--ink);
    font-size: 16px;
  }
  kbd {
    padding: 1px 6px;
    border-radius: 6px;
    border: 1px solid var(--line-2);
    background: var(--fill-2);
    font-family: var(--f-mono, monospace);
    font-size: 12px;
  }
  .err,
  .wait {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 24px;
  }
  .err {
    color: var(--bad);
  }
</style>
