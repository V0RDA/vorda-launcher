<!-- Кадр, клип или мир Витрины из Музея: картинка, видео или мир в 3D, лайк, автор, жалоба; своё — название, кто видит, удалить.
     Мир ещё и скачивается в один клик вместе со сборкой (worldInstall.ts). -->
<script lang="ts">
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { REPORT_REASONS, type ReportReason, type Visibility } from './api';
  import { hall, reviewText, type Work } from './hall';
  import { toasts } from '../state/toasts.svelte';
  import WorldView from './WorldView.svelte';
  import { installWorld, type InstallStage } from './worldInstall';

  let { id, onclose, onauthor, onchange }: { id: string; onclose: () => void; onauthor?: (id: string) => void; onchange?: () => void } = $props();

  let w = $state<Work | null>(null);
  let error = $state('');
  let busy = $state(false);
  let title = $state('');
  let visibility = $state<Visibility>('friends');
  let reporting = $state(false);
  let reason = $state<ReportReason>('nsfw');
  let note = $state('');
  let confirmDelete = $state(false);

  $effect(() => {
    const target = id;
    void (async () => {
      try {
        const r = await hall.media(target);
        w = r;
        title = r.title;
        visibility = r.visibility;
        if (!r.mine) void hall.mediaView(target).then((v) => w && (w = { ...w, views: v.views })).catch(() => {});
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  async function act(run: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await run();
    } catch (e) {
      toasts.error('Не получилось', e instanceof Error ? e.message : String(e));
    } finally {
      busy = false;
    }
  }
  const like = () =>
    act(async () => {
      if (!w) return;
      const r = await hall.mediaLike(w.id, !w.liked);
      w = { ...w, likes: r.likes, liked: r.liked };
      onchange?.();
    });
  const send = () =>
    act(async () => {
      if (!w) return;
      await hall.mediaReport(w.id, reason, note.trim());
      reporting = false;
      toasts.ok('Жалоба отправлена', 'Команда VORDA посмотрит. Спасибо, что помогаешь.');
    });
  const save = () =>
    act(async () => {
      if (!w) return;
      const patch: { title?: string; visibility?: Visibility } = {};
      if (title.trim() && title.trim() !== w.title) patch.title = title.trim();
      if (visibility !== w.visibility) patch.visibility = visibility;
      if (!Object.keys(patch).length) return;
      const r = await hall.mediaUpdate(w.id, patch);
      w = { ...w, ...patch, review: r.review };
      toasts.ok('Сохранено', reviewText(w) ?? undefined);
      onchange?.();
    });
  const remove = () =>
    act(async () => {
      if (!w) return;
      await hall.mediaRemove(w.id);
      toasts.ok('Убрано из Музея');
      onchange?.();
      onclose();
    });
  const TYPE = { build: 'Постройка', shot: 'Кадр', clip: 'Клип', world: 'Мир' } as const;
  let stage = $state<InstallStage | null>(null);
  const download = () =>
    act(async () => {
      if (!w) return;
      const done = await installWorld(w, (s) => (stage = s));
      toasts.ok('Мир скачан', `«${done.folder}» — в сборке. Открой её и жми «Играть».`);
      w = { ...w, world: w.world ? { ...w.world, downloads: w.world.downloads + 1 } : w.world };
    }).finally(() => (stage = null));
  const mb = (n: number) => (n >= 1e9 ? (n / 1e9).toFixed(1).replace('.', ',') + ' ГБ' : Math.max(1, Math.round(n / 1e6)) + ' МБ');
</script>

<Sheet title={w?.title || 'Музей'} width={900} {onclose}>
  {#snippet head()}
    <div class="hd">
      <h2 class="disp">{w?.title || 'Музей'}</h2>
      {#if w}
        <span class="muted">{TYPE[w.type]}{#if w.pack} · из «{w.pack}»{/if} · от
          <button class="au" onclick={() => w && onauthor?.(w.author.id)} disabled={!onauthor}>{w.author.nickname}</button></span>
      {/if}
    </div>
  {/snippet}
  {#if error}
    <p class="err"><Icon name="alert" size={18} />{error}</p>
  {:else if w}
    <div class="stage">
      {#if w.type === 'world'}
        <WorldView id={w.id} poster={w.poster} />
      {:else if w.type === 'clip' && w.url}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src={w.url} poster={w.poster ?? undefined} controls playsinline preload="metadata"></video>
      {:else if w.url}
        <img src={w.url} alt={w.title} />
      {:else}
        <p class="muted">Файл сейчас недоступен{w.status === 'hidden' ? ': работа скрыта до проверки' : ''}.</p>
      {/if}
    </div>
    <div class="facts mono">
      {#if w.type === 'world' && w.world}
        <span><Icon name="globe" size={14} />{w.world.area.size[0]}×{w.world.area.size[2]} вокруг спавна</span>
        <span>мир {mb(w.world.bytes)}</span>
        {#if w.world.pack?.name}<span>сборка «{w.world.pack.name}»</span>{/if}
        <span><Icon name="download" size={14} />{w.world.downloads}</span>
      {:else}
        <span><Icon name="image" size={14} />{w.size.join('×')}</span>
      {/if}
      {#if w.mc}<span>Minecraft {w.mc}</span>{/if}
      <span><Icon name="heart" size={14} />{w.likes}</span><span><Icon name="eye" size={14} />{w.views}</span>
      <span>{new Date(w.createdAt).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' })}</span>
    </div>

    {#if !w.mine}
      <div class="acts">
        {#if w.type === 'world'}
          <button class="btn primary fx" onclick={download} disabled={busy}><Icon name="download" />{stage?.stage === 'pack' ? `Ставим сборку «${stage.name}»…` : stage?.stage === 'world' ? 'Качаем мир…' : 'Скачать мир'}</button>
        {/if}
        <button class="btn fx" class:primary={!w.liked && w.type !== 'world'} class:liked={w.liked} onclick={like} disabled={busy} aria-pressed={w.liked}><Icon name="heart" />{w.liked ? 'Нравится' : 'Лайк'} · {w.likes}</button>
        {#if onauthor}<button class="btn glass fx" onclick={() => w && onauthor?.(w.author.id)}><Icon name="user" />Все работы {w.author.nickname}</button>{/if}
        <span class="grow"></span>
        <button class="btn ghost sm fx" onclick={() => (reporting = !reporting)}><Icon name="flag" size={16} />Пожаловаться</button>
      </div>
      {#if reporting}
        <div class="report panel">
          <label class="lbl" for="mm-reason">Что не так</label>
          <select id="mm-reason" class="input" bind:value={reason}>
            {#each REPORT_REASONS as [rid, label] (rid)}<option value={rid}>{label}</option>{/each}
          </select>
          <textarea class="input" rows="2" maxlength="500" placeholder="Комментарий (необязательно)" bind:value={note}></textarea>
          <div class="row">
            <button class="btn sm ghost" onclick={() => (reporting = false)}>Отмена</button>
            <button class="btn sm primary" onclick={send} disabled={busy || (reason === 'other' && note.trim().length < 5)}>Отправить</button>
          </div>
        </div>
      {/if}
    {:else}
      <div class="own panel">
        {#if reviewText(w)}<p class="warn"><Icon name="clock" size={16} />{reviewText(w)}</p>{/if}
        <label class="lbl" for="mm-title">Название</label>
        <input id="mm-title" class="input" maxlength="48" bind:value={title} />
        <span class="lbl">Кто увидит</span>
        <div class="seg" role="radiogroup" aria-label="Кто увидит">
          <button role="radio" aria-checked={visibility === 'friends'} class:on={visibility === 'friends'} onclick={() => (visibility = 'friends')}><Icon name="friends" size={16} />Только друзья</button>
          <button role="radio" aria-checked={visibility === 'all'} class:on={visibility === 'all'} onclick={() => (visibility = 'all')}><Icon name="globe" size={16} />Весь Музей</button>
        </div>
        <div class="row">
          {#if confirmDelete}
            <span class="muted">Убрать из Музея? Лайки пропадут.</span>
            <button class="btn sm ghost" onclick={() => (confirmDelete = false)}>Нет</button>
            <button class="btn sm danger" onclick={remove} disabled={busy}>Да, убрать</button>
          {:else}
            <button class="btn sm ghost fx" onclick={() => (confirmDelete = true)}><Icon name="trash" size={16} />Убрать</button>
            <span class="grow"></span>
            <button class="btn primary fx" onclick={save} disabled={busy}>Сохранить</button>
          {/if}
        </div>
      </div>
    {/if}
  {:else}
    <div class="wait"><Icon name="loader" size={22} />Открываем…</div>
  {/if}
</Sheet>

<style>
  .hd {
    display: grid;
    gap: 2px;
  }
  .hd .muted {
    font-size: 13px;
  }
  .au {
    padding: 0;
    border: 0;
    background: none;
    color: var(--ac);
    font: inherit;
    cursor: pointer;
  }
  .stage {
    display: grid;
    place-items: center;
    border-radius: var(--r2);
    overflow: hidden;
    background: #07080c;
    min-height: 240px;
  }
  .stage img,
  .stage video {
    max-width: 100%;
    max-height: 62vh;
    display: block;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    margin: 12px 0;
    color: var(--ink-3);
    font-size: 12.5px;
  }
  .facts span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .acts,
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .liked {
    color: var(--ac);
  }
  .report,
  .own {
    display: grid;
    gap: 8px;
    margin-top: 12px;
    padding: 14px;
  }
  .seg {
    display: flex;
    gap: 8px;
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
  .warn {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 0;
    color: var(--warn);
    font-size: 13px;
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
