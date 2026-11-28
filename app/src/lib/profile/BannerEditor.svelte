<script lang="ts">
  // Свой баннер профиля 4:1: файл проверяется по байтам и размеру до декодирования (как аватар, avatar.ts),
  // кадр двигается мышью, стрелками и колесом, масштаб — ползунком. Картинка перерисовывается на canvas
  // (метаданные не уходят) и грузится PNG 1024×256 (или меньше, если тяжёлая) — сайт: site/lib/banners.mjs.
  import Dialog from '../workshop/Dialog.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { LIMITS, checkFile, dataUrlBytes } from './avatar';
  import { BANNER, BANNER_ZOOM, clampRect, cropBanner, minScaleRect, zoomRect, type RectView } from './banner';

  let { current = null, onclose, ondone }: { current?: string | null; onclose: () => void; ondone: (url: string | null) => void } = $props();

  const BW = 640;
  const BH = BW / BANNER.ratio;
  let bmp = $state<ImageBitmap | null>(null);
  let view = $state<RectView>({ scale: 1, x: 0, y: 0 });
  let error = $state<string | null>(null);
  let busy = $state(false);
  let over = $state(false);
  let input = $state<HTMLInputElement>();
  let stage = $state<HTMLCanvasElement>();

  const W = $derived(bmp?.width ?? 1);
  const H = $derived(bmp?.height ?? 1);
  const min = $derived(minScaleRect(W, H, BW, BH));
  const zoom = $derived(view.scale / min);

  async function take(file: File | undefined | null) {
    error = null;
    if (!file) return;
    if (file.size > LIMITS.maxFile) return void (error = 'Файл больше 10 МБ. Выбери картинку поменьше.');
    const c = checkFile(file.size, new Uint8Array(await file.slice(0, 65536).arrayBuffer()));
    if (!c.ok) return void (error = c.message);
    const url = URL.createObjectURL(file);
    try {
      const img = new Image();
      img.decoding = 'async';
      img.src = url;
      await img.decode();
      if (img.naturalWidth > LIMITS.maxSide || img.naturalHeight > LIMITS.maxSide) throw new Error('size');
      bmp?.close();
      bmp = await createImageBitmap(img);
      view = clampRect({ scale: 0, x: 0, y: 0 }, bmp.width, bmp.height, BW, BH);
      sfx('select');
    } catch {
      error = 'Не получилось открыть картинку. Попробуй другую.';
    } finally {
      URL.revokeObjectURL(url);
    }
  }

  /** Кадр баннера на холст w×(w/4). */
  function paint(cv: HTMLCanvasElement, w: number) {
    if (!bmp) return;
    const h = Math.round(w / BANNER.ratio);
    cv.width = w;
    cv.height = h;
    const x = cv.getContext('2d')!;
    x.imageSmoothingQuality = 'high';
    const r = cropBanner(view, W, H, BW, BH);
    x.drawImage(bmp, r.sx, r.sy, r.sw, r.sh, 0, 0, w, h);
  }

  $effect(() => {
    if (!bmp || !stage) return;
    void view;
    // Окно: вся картинка тусклая вокруг, кадр — яркий
    const PAD = 24;
    const x = stage.getContext('2d')!;
    stage.width = BW + PAD * 2;
    stage.height = BH + PAD * 2;
    x.clearRect(0, 0, stage.width, stage.height);
    const dw = W * view.scale, dh = H * view.scale;
    const ox = PAD + BW / 2 + view.x - dw / 2, oy = PAD + BH / 2 + view.y - dh / 2;
    x.globalAlpha = 0.3;
    x.drawImage(bmp, ox, oy, dw, dh);
    x.globalAlpha = 1;
    x.save();
    x.beginPath();
    x.rect(PAD, PAD, BW, BH);
    x.clip();
    x.drawImage(bmp, ox, oy, dw, dh);
    x.restore();
    x.strokeStyle = 'rgba(255,255,255,0.85)';
    x.lineWidth = 2;
    x.strokeRect(PAD, PAD, BW, BH);
  });

  let drag: { x: number; y: number } | null = null;
  function down(e: PointerEvent) {
    if (!bmp) return;
    drag = { x: e.clientX, y: e.clientY };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag || !stage) return;
    const k = stage.width / stage.getBoundingClientRect().width; // холст может быть уже на экране
    view = clampRect({ ...view, x: view.x + (e.clientX - drag.x) * k, y: view.y + (e.clientY - drag.y) * k }, W, H, BW, BH);
    drag = { x: e.clientX, y: e.clientY };
  }
  function wheel(e: WheelEvent) {
    if (!bmp || !stage) return;
    e.preventDefault();
    const r = stage.getBoundingClientRect(), k = stage.width / r.width;
    view = zoomRect(view, e.deltaY < 0 ? 1.1 : 1 / 1.1, (e.clientX - r.left - r.width / 2) * k, (e.clientY - r.top - r.height / 2) * k, W, H, BW, BH);
  }
  function key(e: KeyboardEvent) {
    const s = 16;
    const d: Record<string, [number, number]> = { ArrowLeft: [-s, 0], ArrowRight: [s, 0], ArrowUp: [0, -s], ArrowDown: [0, s] };
    if (d[e.key]) view = clampRect({ ...view, x: view.x + d[e.key][0], y: view.y + d[e.key][1] }, W, H, BW, BH);
    else if (e.key === '+' || e.key === '=') view = zoomRect(view, 1.1, 0, 0, W, H, BW, BH);
    else if (e.key === '-') view = zoomRect(view, 1 / 1.1, 0, 0, W, H, BW, BH);
    else return;
    e.preventDefault();
  }

  async function upload() {
    if (!bmp) return;
    busy = true;
    error = null;
    try {
      const cv = document.createElement('canvas');
      let url = '';
      for (const w of BANNER.widths) {
        paint(cv, w);
        url = cv.toDataURL('image/png');
        if (dataUrlBytes(url) <= BANNER.maxOutBytes) break;
      }
      if (dataUrlBytes(url) > BANNER.maxOutBytes) throw new Error('Картинка слишком пёстрая даже после сжатия. Попробуй другую.');
      const r = await call('profile_banner_upload', { image: url });
      if (!r.ok) throw new Error(r.message);
      sfx('ready');
      toasts.ok('Баннер обновлён');
      ondone(r.url);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  async function remove() {
    busy = true;
    await call('profile_banner_remove').catch(() => undefined);
    busy = false;
    sfx('select');
    ondone(null);
  }
  $effect(() => () => bmp?.close());
</script>

<Dialog title="Баннер" width={740} {onclose} {busy}>
  <div class="ed">
    {#if !bmp}
      <button
        class="drop fx"
        class:over
        data-autofocus
        onclick={() => input?.click()}
        ondragover={(e) => (e.preventDefault(), (over = true))}
        ondragleave={() => (over = false)}
        ondrop={(e) => (e.preventDefault(), (over = false), take(e.dataTransfer?.files[0]))}
      >
        <span class="ic"><Icon name="image" size={30} /></span>
        <b>Выбери или перетащи картинку</b>
        <span class="muted">PNG, JPEG, WebP или GIF · до 10 МБ · до 4096 px</span>
      </button>
    {:else}
      <canvas
        class="crop"
        bind:this={stage}
        tabindex="0"
        role="slider"
        aria-label="Кадр баннера: тяни мышью или стрелками, колесо и + − — масштаб"
        aria-valuenow={Math.round(zoom * 100)}
        aria-valuemin={100}
        aria-valuemax={BANNER_ZOOM * 100}
        onpointerdown={down}
        onpointermove={move}
        onpointerup={() => (drag = null)}
        onwheel={wheel}
        onkeydown={key}
      ></canvas>
      <div class="row">
        <label class="zoom">
          <Icon name="zoomOut" size={16} />
          <input type="range" min="1" max={BANNER_ZOOM} step="0.01" value={zoom} aria-label="Масштаб" oninput={(e) => (view = clampRect({ ...view, scale: min * Number((e.currentTarget as HTMLInputElement).value) }, W, H, BW, BH))} />
          <Icon name="zoomIn" size={16} />
        </label>
        <button class="btn sm ghost fx" onclick={() => input?.click()}><Icon name="image" size={14} />Другая картинка</button>
      </div>
    {/if}
    <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden bind:this={input} onchange={(e) => { const f = e.currentTarget.files?.[0]; e.currentTarget.value = ''; void take(f); }} />
    {#if error}<p class="err" role="alert"><Icon name="alert" size={16} />{error}</p>{/if}
    <div class="acts">
      {#if current}<button class="btn ghost fx rm" onclick={remove} disabled={busy}><Icon name="trash" size={16} />Убрать баннер</button>{/if}
      <button class="btn ghost fx" onclick={onclose} disabled={busy}>Отмена</button>
      <button class="btn primary fx" onclick={upload} disabled={!bmp || busy}>
        {#if busy}<span class="spin"><Icon name="loader" size={16} /></span>Загружаем…{:else}<Icon name="check" size={16} />Поставить баннер{/if}
      </button>
    </div>
  </div>
</Dialog>

<style>
  .ed {
    display: grid;
    gap: 14px;
  }
  .drop {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 44px 20px;
    border-radius: var(--r3);
    border: 2px dashed var(--line-2);
    background: var(--fill);
    text-align: center;
  }
  .drop.over {
    border-color: var(--ac);
    background: var(--ac-soft);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: 20px;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .crop {
    width: 100%;
    aspect-ratio: 688 / 208;
    border-radius: var(--r3);
    background:
      repeating-conic-gradient(rgba(255, 255, 255, 0.05) 0 25%, transparent 0 50%) 0 0 / 20px 20px,
      #0b0c11;
    cursor: grab;
    touch-action: none;
  }
  .crop:active {
    cursor: grabbing;
  }
  .crop:focus-visible {
    outline: 2px solid var(--ac);
  }
  .row,
  .acts {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .zoom {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-3);
  }
  .zoom input {
    flex: 1;
    accent-color: var(--ac);
  }
  .acts {
    justify-content: flex-end;
  }
  .rm {
    margin-right: auto;
    color: #ffb3b3;
  }
  .err {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--bad-soft);
    color: #ffb3b3;
    font-size: 13px;
  }
  .spin {
    display: inline-grid;
    animation: spin 1s linear infinite;
  }
</style>
