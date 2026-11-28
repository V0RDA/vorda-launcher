<script lang="ts">
  // Свой аватар: выбрать файл (или перетащить), проверить по байтам и размеру ДО декодирования,
  // обрезать кругом — тянуть мышью, колесо и ползунок для масштаба, поворот — и загрузить PNG 256×256 на сайт.
  // Картинка перерисовывается на canvas: метаданные (EXIF с геометкой и т. п.) не уходят. SVG не принимаем.
  import Dialog from '../workshop/Dialog.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { LIMITS, checkFile, clampView, dataUrlBytes, minScale, MAX_ZOOM, zoomAt, type View } from './avatar';

  let { onclose, ondone }: { onclose: () => void; ondone: (url: string) => void } = $props();

  const BOX = 280;
  let bmp = $state<ImageBitmap | null>(null);
  let rot = $state(0); // 0, 90, 180, 270
  let view = $state<View>({ scale: 1, x: 0, y: 0 });
  let error = $state<string | null>(null);
  let busy = $state(false);
  let over = $state(false);
  let input = $state<HTMLInputElement>();
  let stage = $state<HTMLCanvasElement>();
  let big = $state<HTMLCanvasElement>();
  let small = $state<HTMLCanvasElement>();

  const W = $derived(bmp ? (rot % 180 ? bmp.height : bmp.width) : 1);
  const H = $derived(bmp ? (rot % 180 ? bmp.width : bmp.height) : 1);
  const min = $derived(minScale(W, H, BOX));
  const zoom = $derived(view.scale / min);

  async function take(file: File | undefined | null) {
    error = null;
    if (!file) return;
    if (file.size > LIMITS.maxFile) return void (error = 'Файл больше 10 МБ. Выбери картинку поменьше.');
    const head = new Uint8Array(await file.slice(0, 65536).arrayBuffer());
    const c = checkFile(file.size, head);
    if (!c.ok) return void (error = c.message);
    // Декодируем только проверенное: тип по сигнатуре, размер ≤ 4096×4096 по заголовку
    const url = URL.createObjectURL(file);
    try {
      const img = new Image();
      img.decoding = 'async';
      img.src = url;
      await img.decode();
      if (img.naturalWidth > LIMITS.maxSide || img.naturalHeight > LIMITS.maxSide) throw new Error('size');
      bmp?.close();
      bmp = await createImageBitmap(img);
      rot = 0;
      view = clampView({ scale: 0, x: 0, y: 0 }, bmp.width, bmp.height, BOX);
      sfx('select');
    } catch {
      error = 'Не получилось открыть картинку. Попробуй другую.';
    } finally {
      URL.revokeObjectURL(url);
    }
  }

  /** Нарисовать вырезанный квадрат на холст size×size (с учётом поворота). */
  function paint(cv: HTMLCanvasElement, size: number, v: View, mask: boolean) {
    if (!bmp) return;
    const x = cv.getContext('2d')!;
    cv.width = size;
    cv.height = size;
    x.imageSmoothingQuality = 'high';
    x.clearRect(0, 0, size, size);
    if (mask) {
      x.save();
      x.beginPath();
      x.arc(size / 2, size / 2, size / 2, 0, Math.PI * 2);
      x.clip();
    }
    const k = size / BOX;
    x.translate(size / 2 + v.x * k, size / 2 + v.y * k);
    x.rotate((rot * Math.PI) / 180);
    const s = v.scale * k;
    x.drawImage(bmp, (-bmp.width * s) / 2, (-bmp.height * s) / 2, bmp.width * s, bmp.height * s);
    if (mask) x.restore();
  }

  $effect(() => {
    if (!bmp || !stage) return;
    void view, rot;
    // Окно: вся картинка тусклая, круг — яркий
    const x = stage.getContext('2d')!;
    const R = BOX + 80;
    stage.width = R;
    stage.height = R;
    x.clearRect(0, 0, R, R);
    x.save();
    x.translate(40, 40);
    x.globalAlpha = 0.35;
    x.translate(BOX / 2 + view.x, BOX / 2 + view.y);
    x.rotate((rot * Math.PI) / 180);
    x.drawImage(bmp, (-bmp.width * view.scale) / 2, (-bmp.height * view.scale) / 2, bmp.width * view.scale, bmp.height * view.scale);
    x.restore();
    x.save();
    x.beginPath();
    x.arc(R / 2, R / 2, BOX / 2, 0, Math.PI * 2);
    x.clip();
    x.translate(40 + BOX / 2 + view.x, 40 + BOX / 2 + view.y);
    x.rotate((rot * Math.PI) / 180);
    x.drawImage(bmp, (-bmp.width * view.scale) / 2, (-bmp.height * view.scale) / 2, bmp.width * view.scale, bmp.height * view.scale);
    x.restore();
    x.strokeStyle = 'rgba(255,255,255,0.85)';
    x.lineWidth = 2;
    x.beginPath();
    x.arc(R / 2, R / 2, BOX / 2, 0, Math.PI * 2);
    x.stroke();
    if (big) paint(big, 96, view, true);
    if (small) paint(small, 40, view, true);
  });

  let drag: { x: number; y: number } | null = null;
  function down(e: PointerEvent) {
    if (!bmp) return;
    drag = { x: e.clientX, y: e.clientY };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    view = clampView({ ...view, x: view.x + e.clientX - drag.x, y: view.y + e.clientY - drag.y }, W, H, BOX);
    drag = { x: e.clientX, y: e.clientY };
  }
  function wheel(e: WheelEvent) {
    if (!bmp) return;
    e.preventDefault();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    view = zoomAt(view, e.deltaY < 0 ? 1.1 : 1 / 1.1, e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2, W, H, BOX);
  }
  function key(e: KeyboardEvent) {
    const step = 12;
    const d: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    if (d[e.key]) view = clampView({ ...view, x: view.x + d[e.key][0], y: view.y + d[e.key][1] }, W, H, BOX);
    else if (e.key === '+' || e.key === '=') view = zoomAt(view, 1.1, 0, 0, W, H, BOX);
    else if (e.key === '-') view = zoomAt(view, 1 / 1.1, 0, 0, W, H, BOX);
    else return;
    e.preventDefault();
  }
  function rotate() {
    rot = (rot + 90) % 360;
    view = clampView({ scale: 0, x: 0, y: 0 }, H, W, BOX); // стороны поменялись местами
  }

  async function upload() {
    if (!bmp) return;
    busy = true;
    error = null;
    try {
      const cv = document.createElement('canvas');
      let url = '';
      // 256 px; если фото «тяжёлое» для PNG — 224, 192, 160 (сайт принимает до 300 КБ)
      for (const size of [LIMITS.out, 224, 192, 160]) {
        paint(cv, size, view, false);
        url = cv.toDataURL('image/png');
        if (dataUrlBytes(url) <= LIMITS.maxOutBytes) break;
      }
      if (dataUrlBytes(url) > LIMITS.maxOutBytes) throw new Error('Картинка слишком пёстрая даже после сжатия. Попробуй другую.');
      const r = await call('profile_avatar_upload', { image: url });
      if (!r.ok) throw new Error(r.message);
      sfx('ready');
      toasts.ok('Аватар обновлён');
      ondone(r.url);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  $effect(() => () => bmp?.close());
</script>

<Dialog title="Свой аватар" width={700} {onclose} {busy}>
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
        <span class="ic"><Icon name="upload" size={30} /></span>
        <b>Выбери или перетащи картинку</b>
        <span class="muted">PNG, JPEG, WebP или GIF · до 10 МБ · от 128 до 4096 px</span>
      </button>
    {:else}
      <div class="work">
        <canvas
          class="crop"
          bind:this={stage}
          tabindex="0"
          role="slider"
          aria-label="Положение картинки: тяни мышью или стрелками, колесо и + − — масштаб"
          aria-valuenow={Math.round(zoom * 100)}
          aria-valuemin={100}
          aria-valuemax={MAX_ZOOM * 100}
          onpointerdown={down}
          onpointermove={move}
          onpointerup={() => (drag = null)}
          onwheel={wheel}
          onkeydown={key}
        ></canvas>
        <div class="side">
          <div class="lbl">Как увидят</div>
          <div class="prev">
            <canvas bind:this={big} class="c96" aria-label="Превью 96 px"></canvas>
            <canvas bind:this={small} class="c40" aria-label="Превью 40 px"></canvas>
          </div>
          <label class="zoom">
            <Icon name="zoomOut" size={16} />
            <input type="range" min="1" max={MAX_ZOOM} step="0.01" value={zoom} aria-label="Масштаб" oninput={(e) => (view = clampView({ ...view, scale: min * Number((e.currentTarget as HTMLInputElement).value) }, W, H, BOX))} />
            <Icon name="zoomIn" size={16} />
          </label>
          <div class="row">
            <button class="btn sm fx" onclick={rotate}><Icon name="refresh" size={14} />Повернуть</button>
            <button class="btn sm ghost fx" onclick={() => (view = clampView({ scale: 0, x: 0, y: 0 }, W, H, BOX))}>Сбросить</button>
          </div>
          <button class="btn sm ghost fx" onclick={() => input?.click()}><Icon name="image" size={14} />Другая картинка</button>
        </div>
      </div>
    {/if}
    <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden bind:this={input} onchange={(e) => { const f = e.currentTarget.files?.[0]; e.currentTarget.value = ''; void take(f); }} />
    {#if error}<p class="err" role="alert"><Icon name="alert" size={16} />{error}</p>{/if}
    <div class="acts">
      <button class="btn ghost fx" onclick={onclose} disabled={busy}>Отмена</button>
      <button class="btn primary fx" onclick={upload} disabled={!bmp || busy}>
        {#if busy}<span class="spin"><Icon name="loader" size={16} /></span>Загружаем…{:else}<Icon name="check" size={16} />Поставить аватар{/if}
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
    padding: 48px 20px;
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
  .work {
    display: flex;
    gap: 18px;
    align-items: center;
  }
  .crop {
    width: 360px;
    height: 360px;
    border-radius: var(--r3);
    background:
      repeating-conic-gradient(rgba(255, 255, 255, 0.05) 0 25%, transparent 0 50%) 0 0 / 20px 20px,
      #0b0c11;
    cursor: grab;
    touch-action: none;
    flex: none;
  }
  .crop:active {
    cursor: grabbing;
  }
  .crop:focus-visible {
    outline: 2px solid var(--ac);
  }
  .side {
    flex: 1;
    display: grid;
    gap: 12px;
    align-content: center;
  }
  .prev {
    display: flex;
    align-items: flex-end;
    gap: 14px;
  }
  .c96 {
    width: 96px;
    height: 96px;
    border-radius: 50%;
    box-shadow: 0 0 0 3px var(--ac-line);
  }
  .c40 {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    box-shadow: 0 0 0 2px var(--line-2);
  }
  .zoom {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-3);
  }
  .zoom input {
    flex: 1;
    accent-color: var(--ac);
  }
  .row,
  .acts {
    display: flex;
    gap: 8px;
  }
  .acts {
    justify-content: flex-end;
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
