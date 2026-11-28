<script lang="ts">
  // «Сменить фон»: сцена сборок (по умолчанию), готовые живые фоны VORDA, свой файл с кадрированием, затемнение.
  import Sheet from '../components/Sheet.svelte';
  import Slider from '../components/Slider.svelte';
  import Switch from '../components/Switch.svelte';
  import Icon from '../icons/Icon.svelte';
  import { app } from '../state/app.svelte';
  import { sfx } from '../sound/audio';
  import { HOME_SCENES, PHOTO_LIST } from './scenes';
  import { sceneStill } from './still';
  import { homeBg, loadCustom, checkFile, sizeHint, downscale, clampCrop, LIMITS, MAX_VIDEO_SEC, type CustomBg, type Crop, type Dim } from './homeBg.svelte';

  let { onclose }: { onclose: () => void } = $props();

  const c = $derived(homeBg.choice);
  const MB = 1024 * 1024;
  let thumbs = $state<Record<string, string>>({});
  for (const s of HOME_SCENES) void sceneStill(s.id, 320, 180).then((u) => (thumbs = { ...thumbs, [s.id]: u }));

  // свой фон: превью сохранённого
  let saved = $state<CustomBg | null>(null);
  let savedUrl = $state<string | null>(null);
  $effect(() => {
    void homeBg.rev;
    let made: string | null = null;
    let alive = true;
    void loadCustom().then((f) => {
      if (!alive) return;
      saved = f ?? null;
      homeBg.hasCustom = !!f;
      if (f) savedUrl = made = URL.createObjectURL(f.blob);
    });
    return () => {
      alive = false;
      if (made) URL.revokeObjectURL(made);
      savedUrl = null;
    };
  });

  function pick(kind: 'packs' | 'scene' | 'photo' | 'custom', id?: string) {
    const live = c.live ? { live: true } : {};
    homeBg.set(kind === 'scene' || kind === 'photo' ? { kind, id, dim: c.dim, ...live } : { kind, dim: c.dim, ...live });
    sfx('select');
  }
  const on = (kind: string, id?: string) => c.kind === kind && (id === undefined || c.id === id);

  /* ---------- загрузка ---------- */
  let input = $state<HTMLInputElement | null>(null);
  let error = $state<string | null>(null);
  let hint = $state<string | null>(null);
  let busy = $state(false);
  /** Новый файл до «Готово» */
  let draft = $state<CustomBg | null>(null);
  let draftUrl = $state<string | null>(null);

  function videoMeta(url: string): Promise<{ w: number; h: number; d: number }> {
    return new Promise((res, rej) => {
      const v = document.createElement('video');
      v.preload = 'metadata';
      v.muted = true;
      v.onloadedmetadata = () => res({ w: v.videoWidth, h: v.videoHeight, d: v.duration });
      v.onerror = () => rej(new Error('video'));
      v.src = url;
    });
  }

  async function onFile(f: File | undefined) {
    error = hint = null;
    if (!f) return;
    const ok = checkFile(f.type, f.name, f.size);
    if (!ok.ok) return void (error = ok.error);
    busy = true;
    try {
      let blob: Blob = f;
      let w = 0;
      let h = 0;
      if (ok.kind === 'video') {
        const u = URL.createObjectURL(f);
        try {
          const m = await videoMeta(u);
          if (!m.w || !m.h) throw new Error('size');
          if (m.d > MAX_VIDEO_SEC + 0.5) return void (error = `Видео длиннее ${MAX_VIDEO_SEC} секунд — обрежь его или возьми кусок покороче.`);
          w = m.w;
          h = m.h;
        } finally {
          URL.revokeObjectURL(u);
        }
      } else {
        const bmp = await createImageBitmap(f);
        w = bmp.width;
        h = bmp.height;
        // огромную картинку уменьшаем до 4K: меньше памяти и быстрее открытие лаунчера
        const k = ok.kind === 'image' ? downscale(w, h) : 1;
        if (k < 1) {
          const cv = document.createElement('canvas');
          cv.width = Math.round(w * k);
          cv.height = Math.round(h * k);
          const x = cv.getContext('2d')!;
          x.imageSmoothingQuality = 'high';
          x.drawImage(bmp, 0, 0, cv.width, cv.height);
          const b = await new Promise<Blob | null>((r) => cv.toBlob(r, 'image/webp', 0.92));
          cv.width = 0;
          if (b) {
            blob = b;
            w = Math.round(w * k);
            h = Math.round(h * k);
          }
        }
        bmp.close();
      }
      hint = sizeHint(w, h);
      draft = { blob, kind: ok.kind, name: f.name, w, h, crop: { x: 0.5, y: 0.5, z: 1 }, at: Date.now() };
      if (draftUrl) URL.revokeObjectURL(draftUrl);
      draftUrl = URL.createObjectURL(blob);
    } catch {
      error = 'Не получилось открыть файл. Попробуй другой.';
    } finally {
      busy = false;
      if (input) input.value = '';
    }
  }

  function editSaved() {
    if (!saved || !savedUrl) return;
    draft = { ...saved };
    draftUrl = URL.createObjectURL(saved.blob);
  }
  function cancelDraft() {
    if (draftUrl) URL.revokeObjectURL(draftUrl);
    draft = null;
    draftUrl = null;
  }
  async function applyDraft() {
    if (!draft) return;
    busy = true;
    try {
      await homeBg.setCustom({ ...draft, crop: clampCrop(draft.crop) });
      sfx('select');
      cancelDraft();
    } catch {
      error = 'Не хватило места, чтобы сохранить фон. Возьми файл поменьше.';
    } finally {
      busy = false;
    }
  }
  async function removeSaved() {
    await homeBg.removeCustom();
    saved = null;
  }

  /* ---------- кадр: тянуть мышью, приближать ползунком или колесом ---------- */
  const aspect = typeof window !== 'undefined' ? window.innerWidth / Math.max(1, window.innerHeight) : 16 / 9;
  let drag: { x: number; y: number; c: Crop; w: number; h: number } | null = null;
  function down(e: PointerEvent) {
    if (!draft) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    drag = { x: e.clientX, y: e.clientY, c: { ...draft.crop }, w: r.width, h: r.height };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag || !draft) return;
    const k = 1.4 / drag.c.z;
    draft.crop = clampCrop({ ...drag.c, x: drag.c.x - ((e.clientX - drag.x) / drag.w) * k, y: drag.c.y - ((e.clientY - drag.y) / drag.h) * k });
  }
  function wheel(e: WheelEvent) {
    if (!draft) return;
    e.preventDefault();
    draft.crop = clampCrop({ ...draft.crop, z: draft.crop.z - Math.sign(e.deltaY) * 0.1 });
  }
  function cropKey(e: KeyboardEvent) {
    if (!draft) return;
    const d: Record<string, [number, number]> = { ArrowLeft: [-0.03, 0], ArrowRight: [0.03, 0], ArrowUp: [0, -0.03], ArrowDown: [0, 0.03] };
    const v = d[e.key];
    if (!v) return;
    e.preventDefault();
    draft.crop = clampCrop({ ...draft.crop, x: draft.crop.x + v[0], y: draft.crop.y + v[1] });
  }
  const st = (cr: Crop) => `object-position:${(cr.x * 100).toFixed(1)}% ${(cr.y * 100).toFixed(1)}%;transform-origin:${(cr.x * 100).toFixed(1)}% ${(cr.y * 100).toFixed(1)}%;transform:scale(${cr.z})`;
  const DIMS: [Dim, string][] = [[0, 'Слабое'], [1, 'Среднее'], [2, 'Сильное']];

  $effect(() => () => {
    if (draftUrl) URL.revokeObjectURL(draftUrl);
  });
</script>

<Sheet title={draft ? 'Кадр для фона' : 'Фон главного экрана'} width={560} onclose={draft ? cancelDraft : onclose}>
  {#if draft && draftUrl}
    <p class="lead">Тяни картинку, чтобы выбрать, что будет видно. Колесо или ползунок — приблизить. Рамка — как твоё окно.</p>
    <div class="frame" style:aspect-ratio={aspect} role="slider" tabindex="0" aria-label="Положение кадра: тяни мышью или стрелками" aria-valuenow={Math.round(draft.crop.x * 100)} aria-valuemin={0} aria-valuemax={100} onpointerdown={down} onpointermove={move} onpointerup={() => (drag = null)} onwheel={wheel} onkeydown={cropKey}>
      {#if draft.kind === 'video'}
        <video class="m" src={draftUrl} style={st(draft.crop)} muted loop autoplay playsinline></video>
      {:else}
        <img class="m" src={draftUrl} alt="" style={st(draft.crop)} draggable="false" />
      {/if}
      <span class="safe" aria-hidden="true"><i>Заголовок и кнопки</i></span>
    </div>
    <Slider label="Приближение" min={1} max={3} step={0.05} value={draft.crop.z} format={(v) => `×${v.toFixed(2)}`} oninput={(v) => draft && (draft.crop = clampCrop({ ...draft.crop, z: v }))} />
    <p class="meta mono">{draft.name} · {draft.w}×{draft.h} · {(draft.blob.size / MB).toFixed(1).replace('.', ',')} МБ</p>
    {#if hint}<p class="warn"><Icon name="alert" size={14} />{hint}</p>{/if}
    {#if error}<p class="err"><Icon name="alert" size={14} />{error}</p>{/if}
    <div class="row">
      <button class="btn primary fx" disabled={busy} onclick={applyDraft}><Icon name="check" size={16} />Готово</button>
      <button class="btn glass fx" onclick={cancelDraft}>Отмена</button>
    </div>
  {:else}
    <p class="lead">Что будет за персонажем на главном экране. Меняется сразу — смотри слева.</p>

    <div class="grid">
      <button class="tile fx" class:on={on('packs')} aria-pressed={on('packs')} onclick={() => pick('packs')}>
        <span class="pv">
          {#if app.current?.cover}<img src={app.current.cover} alt="" loading="lazy" />{:else}<span class="ph"><Icon name="packs" size={26} /></span>{/if}
        </span>
        <span class="nm"><b>Сборки</b><small>Обложка выбранной сборки</small></span>
      </button>
      {#each HOME_SCENES as s (s.id)}
        <button class="tile fx" class:on={on('scene', s.id)} aria-pressed={on('scene', s.id)} onclick={() => pick('scene', s.id)}>
          <span class="pv">{#if thumbs[s.id]}<img src={thumbs[s.id]} alt="" />{:else}<span class="ph load"></span>{/if}</span>
          <span class="nm"><b>{s.name}</b><small>Живой фон</small></span>
        </button>
      {/each}
      {#each PHOTO_LIST as p (p.id)}
        <button class="tile fx" class:on={on('photo', p.id)} aria-pressed={on('photo', p.id)} onclick={() => pick('photo', p.id)}>
          <span class="pv"><img src={p.poster ?? p.src} alt="" loading="lazy" /></span>
          <span class="nm"><b>{p.name}</b><small>{p.kind === 'video' ? 'Видео' : 'Картинка'}</small></span>
        </button>
      {/each}
    </div>

    <h3 class="h">Свой фон</h3>
    {#if saved && savedUrl}
      <div class="own" class:on={on('custom')}>
        <button class="pv fx" onclick={() => pick('custom')} aria-label="Поставить свой фон" aria-pressed={on('custom')}>
          {#if saved.kind === 'video'}<video src={savedUrl} style={st(saved.crop)} muted playsinline preload="metadata"></video>{:else}<img src={savedUrl} alt="" style={st(saved.crop)} />{/if}
        </button>
        <div class="oc">
          <b class="on1">{saved.name}</b>
          <small class="muted mono">{saved.w}×{saved.h} · {(saved.blob.size / MB).toFixed(1).replace('.', ',')} МБ</small>
          <div class="row">
            {#if !on('custom')}<button class="btn sm primary fx" onclick={() => pick('custom')}><Icon name="check" size={14} />Поставить</button>{/if}
            <button class="btn sm glass fx" onclick={editSaved}><Icon name="crop" size={14} />Кадр</button>
            <button class="btn sm glass fx" onclick={() => input?.click()}><Icon name="upload" size={14} />Другой</button>
            <button class="btn sm glass fx" onclick={removeSaved}><Icon name="trash" size={14} />Убрать</button>
          </div>
        </div>
      </div>
    {:else}
      <button class="drop fx" disabled={busy} onclick={() => input?.click()}>
        <Icon name="upload" size={22} />
        <span><b>{busy ? 'Открываем…' : 'Загрузить картинку, GIF или видео'}</b><small>Лучше 1920×1080 или больше. Кадр выберешь сам.</small></span>
      </button>
    {/if}
    <input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp,image/avif,image/bmp,image/gif,video/mp4,video/webm" hidden onchange={(e) => onFile((e.currentTarget as HTMLInputElement).files?.[0])} />
    {#if error}<p class="err"><Icon name="alert" size={14} />{error}</p>{/if}
    <p class="fine">Картинки до {LIMITS.image / MB} МБ, GIF до {LIMITS.gif / MB} МБ, видео MP4/WebM до {LIMITS.video / MB} МБ и {MAX_VIDEO_SEC} секунд, без звука. Файл хранится только на этом компьютере.</p>

    <h3 class="h">Затемнение под текст</h3>
    <div class="seg" role="radiogroup" aria-label="Затемнение под текст">
      {#each DIMS as [d, label] (d)}
        <button role="radio" aria-checked={c.dim === d} class:on={c.dim === d} class="fx tight" onclick={() => homeBg.set({ ...c, dim: d })}>{label}</button>
      {/each}
    </div>

    <h3 class="h">Для мощных ПК</h3>
    <Switch
      checked={!!c.live}
      label="Живой 3D-фон"
      hint="Сцена считается видеокартой в реальном времени: облака плывут, вода блестит. По умолчанию выключено — показывается готовый кадр, он не нагружает компьютер."
      onchange={(v) => homeBg.set({ ...c, live: v || undefined })}
    />
  {/if}
</Sheet>

<style>
  .lead {
    color: var(--ink-2);
    font-size: 13px;
    margin: 0 0 14px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }
  .tile {
    display: grid;
    gap: 6px;
    padding: 6px;
    border-radius: 14px;
    border: 1px solid var(--line-2);
    background: rgba(255, 255, 255, 0.03);
    text-align: left;
    cursor: pointer;
    color: inherit;
  }
  .tile:hover {
    border-color: var(--line-3, rgba(255, 255, 255, 0.22));
  }
  .tile.on {
    border-color: var(--ac);
    box-shadow: 0 0 0 1px var(--ac) inset;
  }
  .pv {
    position: relative;
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: 10px;
    overflow: hidden;
    background: #0b0c10;
  }
  .pv img,
  .pv video {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .ph {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--ink-3);
  }
  .ph.load {
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.03), rgba(255, 255, 255, 0.07), rgba(255, 255, 255, 0.03));
    background-size: 200% 100%;
    animation: shimmer 1.4s linear infinite;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  .nm {
    display: grid;
    padding: 0 4px 2px;
  }
  .nm b {
    font-size: 13px;
  }
  .nm small,
  .fine,
  .oc small {
    color: var(--ink-3);
    font-size: 11.5px;
  }
  .h {
    margin: 20px 0 10px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .drop {
    width: 100%;
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 16px;
    border-radius: 14px;
    border: 1px dashed var(--line-2);
    background: rgba(255, 255, 255, 0.02);
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .drop span {
    display: grid;
  }
  .drop small {
    color: var(--ink-3);
  }
  .own {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    padding: 6px;
    border-radius: 14px;
    border: 1px solid var(--line-2);
  }
  .own.on {
    border-color: var(--ac);
  }
  .own .pv {
    padding: 0;
    border: 0;
    cursor: pointer;
  }
  .oc {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .on1 {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }
  .fine {
    margin: 8px 0 0;
  }
  .err,
  .warn {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
    margin: 8px 0 0;
  }
  .err {
    color: var(--danger, #ff6a6a);
  }
  .warn {
    color: var(--warn, #f0c060);
  }
  .seg {
    display: inline-flex;
    padding: 3px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line-2);
  }
  .seg button {
    padding: 6px 14px;
    border-radius: 99px;
    border: 0;
    background: none;
    color: var(--ink-2);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .seg button.on {
    background: var(--ac);
    color: var(--on-ac, #111);
  }
  .frame {
    position: relative;
    width: 100%;
    border-radius: 12px;
    overflow: hidden;
    background: #000;
    cursor: grab;
    touch-action: none;
    border: 1px solid var(--line-2);
    margin-bottom: 12px;
  }
  .frame:active {
    cursor: grabbing;
  }
  .frame:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 2px;
  }
  .m {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
    user-select: none;
  }
  /* где будет текст главной: слева снизу */
  .safe {
    position: absolute;
    left: 4%;
    bottom: 8%;
    width: 46%;
    height: 34%;
    border: 1px dashed rgba(255, 255, 255, 0.45);
    border-radius: 8px;
    background: linear-gradient(90deg, rgba(0, 0, 0, 0.35), transparent);
    pointer-events: none;
  }
  .safe i {
    position: absolute;
    left: 8px;
    top: 6px;
    font-style: normal;
    font-size: 10.5px;
    color: rgba(255, 255, 255, 0.75);
  }
  .meta {
    font-size: 11.5px;
    color: var(--ink-3);
    margin: 8px 0 0;
  }
</style>
