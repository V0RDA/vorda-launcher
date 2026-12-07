<!-- Мир на Витрину Музея (docs/features/cloud-worlds.md §4, концепт 4/5): замороженная копия мира (отдельное место,
     VORDA+ не нужна) + 3D-превью области вокруг спавна + обложка 1200×630 — снимок того ракурса, который выбрал игрок.
     Работа уходит на проверку командой, как кадры и клипы; «всем» она видна после одобрения. -->
<script lang="ts">
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { museumBackend as B, type Visibility } from '../museum/api';
  import { fromBase64 } from '../museum/vmus';
  import { toBase64 } from '../museum/demo';
  import { decodeVmuw } from '../museum/world';
  import { attach } from '../museum/viewer-web';
  import { hall, reviewText } from '../museum/hall';
  import { cloudApi, bytes } from './cloud.svelte';

  let { slug, folder, packName, mc, onclose }: { slug: string; folder: string; packName: string; mc: string; onclose: () => void } = $props();

  let canvas = $state<HTMLCanvasElement>();
  let view: Awaited<ReturnType<typeof attach>> = null;
  let vmuw: Uint8Array | null = null;
  let title = $state('');
  let seeded = false;
  $effect.pre(() => {
    if (seeded) return;
    seeded = true;
    title = folder.slice(0, 48);
  });
  let visibility = $state<Visibility>('all');
  let step = $state<'preview' | 'ready' | 'copy' | 'send' | 'done'>('preview');
  let error = $state('');
  let info = $state('');

  $effect(() => {
    const c = canvas;
    if (!c) return;
    let gone = false;
    void (async () => {
      try {
        vmuw = fromBase64(await (await B()).call<string>('museum_world_preview', { slug, world: folder }));
        const w = await decodeVmuw(vmuw);
        if (gone) return;
        view = await attach(c, w, { keep: true, hour: 17 });
        if (!view) throw new Error('Видеокарта не дала WebGL — превью не снять.');
        info = `${w.ax}×${w.az} блоков вокруг спавна · ${w.tiles.length} плиток · превью ${bytes(vmuw.length)}`;
        step = 'ready';
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
    return () => {
      gone = true;
      view?.dispose();
      view = null;
    };
  });

  /** Обложка: текущий ракурс → 1200×630 JPEG (это и og:image страницы playvorda.ru/m/<id>). */
  function poster(): string {
    if (!view || !canvas) throw new Error('Превью не готово.');
    view.renderer.draw();
    const out = document.createElement('canvas');
    out.width = 1200;
    out.height = 630;
    const g = out.getContext('2d')!;
    g.fillStyle = '#0a0f1c';
    g.fillRect(0, 0, 1200, 630);
    const k = Math.max(1200 / canvas.width, 630 / canvas.height);
    const w = canvas.width * k,
      h = canvas.height * k;
    g.drawImage(canvas, (1200 - w) / 2, (630 - h) / 2, w, h);
    return out.toDataURL('image/jpeg', 0.86).split(',')[1];
  }

  async function send() {
    error = '';
    try {
      const jpeg = poster();
      step = 'copy';
      const r = await cloudApi.sync(slug, folder, { kind: 'showcase' });
      if (r.result !== 'uploaded' && r.result !== 'upToDate') throw new Error('message' in r ? r.message : 'Копию мира для Витрины не получилось сохранить.');
      step = 'send';
      const p = await hall.uploadWorld({ data: toBase64(vmuw!), poster: jpeg, title: title.trim() || folder, visibility, version: r.version.id, pack: packName || null, mc });
      step = 'done';
      toasts.ok('Мир на Витрине', reviewText({ visibility, review: p.review }) ?? 'Его уже видят в Музее.');
      onclose();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      step = view ? 'ready' : 'preview';
    }
  }
  const BUSY = { copy: 'Сохраняем копию мира…', send: 'Отправляем на Витрину…' } as Record<string, string>;
</script>

<Sheet title="Мир «{folder}» — на Витрину" width={860} {onclose}>
  <div class="stage">
    <canvas bind:this={canvas} aria-label="Превью мира: поверни, как он будет на обложке"></canvas>
    {#if step === 'preview' && !error}<span class="over"><Icon name="loader" size={18} />Строим 3D-превью области вокруг спавна…</span>{/if}
  </div>
  <p class="muted">{info || ' '}{#if step === 'ready'} · Поверни мир, как он будет на обложке{/if}</p>
  <div class="form">
    <label class="lbl" for="sp-title">Название</label>
    <input id="sp-title" class="input" maxlength="48" bind:value={title} />
    <span class="lbl">Кто увидит</span>
    <div class="seg" role="radiogroup" aria-label="Кто увидит">
      <button role="radio" aria-checked={visibility === 'friends'} class:on={visibility === 'friends'} onclick={() => (visibility = 'friends')}><Icon name="friends" size={16} />Только друзья</button>
      <button role="radio" aria-checked={visibility === 'all'} class:on={visibility === 'all'} onclick={() => (visibility = 'all')}><Icon name="globe" size={16} />Весь Музей и сайт</button>
    </div>
    <p class="note">Копия мира замораживается: дальнейшая игра её не меняет. Скачавшие получат мир вместе со сборкой{packName ? ` «${packName}»` : ''}. Место для Витрины отдельное, VORDA+ не нужна.</p>
    {#if error}<p class="err" role="alert"><Icon name="alert" size={16} />{error}</p>{/if}
    <div class="row">
      <button class="btn ghost" onclick={onclose}>Отмена</button>
      <button class="btn primary fx" disabled={step !== 'ready'} onclick={send}>{BUSY[step] ?? 'Выложить'}</button>
    </div>
  </div>
</Sheet>

<style>
  .stage {
    position: relative;
    aspect-ratio: 1200 / 630;
    border-radius: var(--r2);
    overflow: hidden;
    background: #07080c;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    cursor: grab;
  }
  .over {
    position: absolute;
    inset: 0;
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: center;
    color: var(--ink-2);
  }
  .form {
    display: grid;
    gap: 8px;
  }
  .seg,
  .row {
    display: flex;
    gap: 8px;
  }
  .row {
    justify-content: flex-end;
  }
  .seg button {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 9px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    cursor: pointer;
  }
  .seg button.on {
    border-color: var(--ac);
    background: var(--ac-soft);
  }
  .muted,
  .note {
    color: var(--ink-3);
    font-size: 12.5px;
    margin: 6px 0;
  }
  .err {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--bad);
  }
</style>
