<!-- ИИ-строитель по описанию (для всех: 5 сцен в сутки, с VORDA+ — 10): описание → очередь и круги → превью → «Поставить в мир» (тот же pick, что файл).
     Нет сервера или старое ядро — честная строка «пока только у команды VORDA», заготовки и файл в карточке остаются. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { wallet } from '$lib/state/wallet.svelte';
  import { builder, BuilderError, limitsText, plusHint, qualityText, reasonText, resetText, running, sceneFile, stageText, type BuilderStatus, type Scene } from './builder';
  import { api } from './api';
  import { buildPalette, type Palette } from './palette';

  let { mc, slug, pack, loader, disabled, onfile }: { mc: string; slug: string; pack: string; loader: string; disabled: boolean; onfile: (f: File) => Promise<void> } = $props();

  // Палитра сборки (ИИ-строитель v2): блоки модов, чтобы сцена строилась и из них. Собираем один раз на сборку —
  // по виду блоков из игры и модов на этом ПК; не вышло (игра не скачана, модов нет) — строим из ванили.
  const palettes = new Map<string, Promise<Palette | null>>();
  function paletteOf(): Promise<Palette | null> {
    let p = palettes.get(slug);
    if (!p) {
      p = api
        .blocks(slug)
        .then((b) => buildPalette(b, pack, loader, (ids) => api.look(slug, ids)))
        .catch(() => null);
      palettes.set(slug, p);
    }
    return p;
  }

  let st = $state<BuilderStatus | 'login' | null | undefined>(undefined);
  let scene = $state<Scene | null>(null);
  let recent = $state<Scene[]>([]);
  let prompt = $state('');
  let err = $state('');
  let sending = $state(false);
  let placing = $state(false);
  let showPlus = $state(false);
  let previewRetry = false;
  let reqId = '';
  let timer: ReturnType<typeof setTimeout> | undefined;
  let alive = true;
  onDestroy(() => {
    alive = false;
    clearTimeout(timer);
  });

  const EXAMPLES = ['Маяк на скале у холодного моря, шторм', 'Заброшенная шахта в осеннем лесу', 'Деревня на сваях над болотом, вечер'];
  const PlusSheet = () => import('$lib/shell/PlusSheet.svelte');

  const s = $derived(st && typeof st === 'object' ? st : null);
  const len = $derived(prompt.trim().length);
  const okLen = $derived(!!s && len >= s.prompt.min && len <= s.prompt.max);

  async function refresh() {
    const r = await builder.status();
    if (!alive) return;
    st = r;
    if (r && typeof r === 'object') {
      if (r.active && !scene) {
        scene = r.active;
        poll();
      }
      builder
        .list()
        .then((items) => alive && (recent = items.filter((x) => x.status === 'done').slice(0, 5)))
        .catch(() => {});
    }
  }
  void refresh();

  function poll() {
    clearTimeout(timer);
    if (!running(scene)) return;
    timer = setTimeout(async () => {
      try {
        const next = await builder.get(scene!.id);
        if (!alive) return;
        scene = next;
        if (!running(next)) void refresh();
      } catch {
        // нет связи — пробуем на следующем шаге
      }
      if (alive) poll();
    }, 3000);
  }

  async function start() {
    if (!okLen || sending) return;
    reqId ||= crypto.randomUUID();
    sending = true;
    err = '';
    try {
      const palette = await paletteOf();
      try {
        scene = await builder.start(prompt.trim(), mc, reqId, palette);
      } catch (e) {
        // сайт не принял палитру (старый формат, лишний блок) — та же сцена из ванили, лимит не списан
        if (!(e instanceof BuilderError && (e.code === 'palette_invalid' || e.status === 413)) || !palette) throw e;
        scene = await builder.start(prompt.trim(), mc, reqId, null);
      }
      reqId = '';
      poll();
      void refresh();
    } catch (e) {
      if (!(e instanceof BuilderError)) {
        // нет связи: тот же requestId при повторе не спишет лимит второй раз
        err = 'Нет связи со строителем. Нажми ещё раз.';
        return;
      }
      reqId = '';
      if (e.code === 'already_running' && e.scene) {
        scene = e.scene;
        poll();
      } else if (e.code === 'plus_required') {
        void refresh();
      } else {
        err = e.message + (e.resetsAt && !/\d/.test(e.message) ? ` ${e.code === 'account_new' ? 'Откроется' : 'Следующая'} — ${resetText(e.resetsAt)}.` : '');
        if (e.status === 403 || e.status === 429 || e.status === 503) void refresh();
      }
    } finally {
      sending = false;
    }
  }

  async function cancel() {
    if (!scene) return;
    try {
      const c = await builder.cancel(scene.id);
      toasts.ok('Сцена отменена', c.refunded ? 'Она ещё стояла в очереди — лимит вернулся.' : 'Строитель уже работал, лимит не возвращается.');
      prompt = scene.prompt;
      scene = null;
      void refresh();
    } catch (e) {
      err = (e as Error).message;
    }
  }

  async function place(sc: Scene) {
    placing = true;
    err = '';
    try {
      await onfile(await sceneFile(await builder.file(sc.id)));
    } catch (e) {
      err = (e as Error).message;
    } finally {
      placing = false;
    }
  }

  // Подписанная ссылка на превью живёт ~1 ч: истекла — берём сцену заново (придут новые ссылки)
  async function previewFailed() {
    if (!scene || previewRetry) return;
    previewRetry = true;
    try {
      scene = await builder.get(scene.id);
    } catch {
      // покажем без картинки
    }
  }

  function again(keep: boolean) {
    if (keep && scene) prompt = scene.prompt;
    scene = null;
    err = '';
    previewRetry = false;
  }
  const size = (v: [number, number, number]) => `${v[0]} × ${v[1]} × ${v[2]}`;
</script>

{#if st === undefined}
  <p class="muted tiny">Проверяю строителя…</p>
{:else if st === null}
  <p class="muted tiny">Сцену по твоему описанию строитель пока делает только у команды VORDA — в лаунчер он придёт позже. А пока возьми готовую сцену ниже.</p>
{:else if st === 'login'}
  <p class="muted tiny">Войди в аккаунт VORDA — тогда здесь можно описать свою сцену словами.</p>
{:else if s && s.reason === 'plus_required'}
  <!-- старый сервер: строитель только с подпиской -->
  <div class="plus">
    <span><b>Своя сцена по описанию — с VORDA+</b><small class="muted">Опиши место словами, строитель соберёт постройку и рельеф, покажет превью — и ты поставишь её в мир.</small></span>
    <button class="btn primary sm" onclick={() => (showPlus = true)}>Оформить VORDA+</button>
  </div>
{:else if s && scene && running(scene)}
  <div class="run" aria-live="polite">
    <div class="row"><b>{scene.title ?? 'Строю сцену'}</b><span class="muted small mono">{scene.progress}%</span></div>
    <div class="bar"><i style:width="{scene.progress}%"></i></div>
    <span class="small">{stageText(scene)}</span>
    <span class="muted tiny">«{scene.prompt}»{#if scene.score !== null} · оценка последнего круга {scene.score.toLocaleString('ru-RU')} из 10{/if}</span>
    <div class="row">
      <span class="muted tiny">Можно закрыть панель — сцена достроится, а результат будет ждать здесь.</span>
      <button class="btn ghost sm" onclick={cancel}>Отменить</button>
    </div>
  </div>
{:else if s && scene && scene.status === 'done'}
  <div class="done">
    {#if scene.preview}<img src={scene.preview.url} alt="Превью сцены «{scene.title ?? ''}»" onerror={previewFailed} />{/if}
    <div class="row"><b>{scene.title ?? 'Сцена готова'}</b>{#if scene.file}<span class="muted small mono">{size(scene.file.size)}</span>{/if}</div>
    {#if qualityText(scene.file?.quality)}<span class="muted tiny">{qualityText(scene.file?.quality)}</span>{/if}
    {#if scene.file?.needsMods.length}<span class="muted tiny">Блоки модов: {scene.file.needsMods.join(', ')} — без них игра поставит воздух. Студия подскажет после выбора.</span>{/if}
    <div class="row">
      <button class="btn primary sm" disabled={disabled || placing} onclick={() => place(scene!)}><Icon name="map" size={14} />{placing ? 'Скачиваю…' : 'Поставить в мир'}</button>
      <button class="btn ghost sm" onclick={() => again(false)}>Новая сцена</button>
    </div>
  </div>
{:else if s && scene && scene.status === 'failed'}
  <div class="fail" role="alert">
    <b>Сцена не получилась</b>
    <span class="small">{scene.error?.text ?? 'Строитель не смог собрать сцену.'}{scene.refunded ? ' В лимит она не засчитана.' : ''}</span>
    <button class="btn sm" onclick={() => again(true)}>Попробовать снова</button>
  </div>
{:else if s}
  <div class="form">
    <label class="small" for="sw-builder-prompt">Опиши сцену словами</label>
    <textarea id="sw-builder-prompt" rows="3" maxlength={s.prompt.max} placeholder="Например: одинокая мельница среди высокой пшеницы, ночь, туман" bind:value={prompt} disabled={!s.allowed || sending}></textarea>
    <div class="chips">
      {#each EXAMPLES as ex (ex)}<button class="chip" disabled={!s.allowed} onclick={() => (prompt = ex)}>{ex}</button>{/each}
    </div>
    {#if !s.allowed}
      <span class="small warn">{reasonText(s)}</span>
    {/if}
    <div class="row">
      <button class="btn primary sm" disabled={disabled || !s.allowed || !okLen || sending} onclick={start}><Icon name="wand" size={14} />{sending ? 'Отправляю…' : 'Построить сцену'}</button>
      <span class="muted tiny mono">{len}/{s.prompt.max}</span>
    </div>
    <span class="muted tiny">{limitsText(s)}. Сцена строится несколько минут{s.service.queue ? `, в очереди ${s.service.queue}` : ''}.</span>
    {#if plusHint(s)}<span class="muted tiny">{plusHint(s)}.</span>{/if}
  </div>
{/if}
{#if err}<span class="small warn" role="alert">{err}</span>{/if}
{#if s && recent.length && !(scene && scene.status === 'done')}
  <div class="recent">
    <span class="muted tiny">Мои сцены за неделю</span>
    {#each recent as r (r.id)}
      <button class="li" onclick={() => ((scene = r), (previewRetry = false))}><span class="tx">{r.title ?? r.prompt}</span><small class="mono">{new Date(r.createdAt).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' })}</small></button>
    {/each}
  </div>
{/if}
{#if showPlus}
  {#await PlusSheet() then M}
    <M.default
      onclose={() => ((showPlus = false), void refresh())}
      ontopup={(months: number, rub: number) => ((showPlus = false), void wallet.topup(rub, { plusMonths: months }))}
      onshort={(n: number) => (toasts.error('Не хватает вордов', `Пополни баланс на ${n} — и оформи VORDA+.`), (showPlus = false))}
    />
  {/await}
{/if}

<style>
  .small {
    font-size: 12.5px;
  }
  .tiny {
    font-size: 11.5px;
    line-height: 1.35;
  }
  .warn {
    color: var(--warn, #f5c46b);
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
  }
  .form,
  .run,
  .done,
  .fail,
  .recent {
    display: grid;
    gap: 6px;
  }
  textarea {
    width: 100%;
    resize: vertical;
    min-height: 64px;
    padding: 8px 10px;
    border-radius: 9px;
    border: 1px solid var(--line-2);
    background: var(--fill);
    color: var(--ink);
    font: inherit;
    font-size: 13px;
  }
  .chips {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .chip {
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 11.5px;
    background: var(--fill);
    color: var(--ink-3);
  }
  .chip:hover:not(:disabled) {
    background: var(--fill-2);
    color: var(--ink);
  }
  .bar {
    height: 6px;
    border-radius: 99px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--accent, #f0a35e);
    transition: width 0.6s ease;
  }
  .done img {
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: 10px;
    border: 1px solid var(--line);
  }
  .plus {
    display: flex;
    gap: 10px;
    align-items: center;
    justify-content: space-between;
    padding: 10px;
    border-radius: 10px;
    background: var(--fill);
  }
  .plus span {
    display: grid;
    gap: 3px;
    font-size: 13px;
  }
  .plus small {
    font-size: 11.5px;
  }
  .li {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 6px 9px;
    border-radius: 9px;
    text-align: left;
    font-size: 12.5px;
    background: var(--fill);
  }
  .li:hover {
    background: var(--fill-2);
  }
  .li .tx {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .li small {
    color: var(--ink-4);
  }
</style>
