<script lang="ts">
  // Лист постройки: 3D-просмотр и действия. С сайта — лайк, «Зайти» в мир автора через VORDA Link, жалоба;
  // своя — видимость, название, удаление. Снимок из игры — переименовать, выложить в музей, удалить.
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import Viewer from './Viewer.svelte';
  import { museum, REPORT_REASONS, type Card, type LocalBuild, type Look, type ReportReason, type Visibility } from './api';
  import { lookFor, openBuild, forget } from './thumbs';
  import { app } from '../state/app.svelte';
  import { friendsHub } from '../friends/hub.svelte';
  import { toasts } from '../state/toasts.svelte';
  import type { Build } from './vmus';

  type Source = { kind: 'site'; id: string } | { kind: 'local'; item: LocalBuild };
  let { source, onclose, onchange }: { source: Source; onclose: () => void; onchange?: () => void } = $props();

  let build = $state<Build | null>(null);
  let look = $state<Look | null>(null);
  let card = $state<Card | null>(null);
  let data = '';
  let error = $state('');
  let busy = $state(false);
  let title = $state('');
  let visibility = $state<Visibility>('friends');
  let reporting = $state(false);
  let reason = $state<ReportReason>('nsfw');
  let note = $state('');
  let confirmDelete = $state(false);
  // «Поставить себе»: схема .schem в выбранную сборку (src-tauri/src/museum_schem.rs)
  let placing = $state(false);
  let placeSlug = $state('');

  $effect(() => {
    const s = source;
    void (async () => {
      try {
        if (s.kind === 'site') {
          const r = await openBuild(s.id);
          build = r.build;
          look = r.look;
          card = r.card;
          title = r.card.title;
          visibility = r.card.visibility;
          if (!r.card.mine)
            void museum.view(s.id).then((v) => {
              if (card) card = { ...card, views: v.views };
            }).catch(() => {});
        } else {
          const r = await museum.localOpen(s.item.id);
          build = r.build;
          data = r.data;
          title = s.item.title;
          look = await lookFor(r.build, s.item.pack);
        }
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  const size = $derived(build ? `${build.sx}×${build.sy}×${build.sz}` : '');
  const plural = (n: number, f: [string, string, string]) => f[n % 10 === 1 && n % 100 !== 11 ? 0 : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 10 || n % 100 >= 20) ? 1 : 2];
  const sourceText = $derived(
    !look ? '' : look.source ? `Текстуры — из Minecraft ${look.source} на этом ПК${look.missing ? ` · ${look.missing} ${plural(look.missing, ['блок', 'блока', 'блоков'])} без текстур — нейтральным цветом` : ''}` : 'Файлов Minecraft на этом ПК не нашли — блоки показаны нейтральными цветами. Установи любую сборку, и постройка станет «настоящей».',
  );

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
      if (!card) return;
      const r = await museum.like(card.id, !card.liked);
      card = { ...card, likes: r.likes, liked: r.liked };
      onchange?.();
    });

  // 04.12 (правило владельца): к другу в мир — только по приглашению: просим автора позвать
  const visit = () => {
    if (card) void friendsHub.askInvite({ id: card.author.id, nick: card.author.nickname, avatar: 'traveler' });
  };

  const sendReport = () =>
    act(async () => {
      if (!card) return;
      await museum.report(card.id, reason, note.trim());
      reporting = false;
      toasts.ok('Жалоба отправлена', 'Команда VORDA посмотрит постройку. Спасибо, что помогаешь.');
    });

  const saveMine = () =>
    act(async () => {
      if (!card) return;
      const patch: { title?: string; visibility?: Visibility } = {};
      if (title.trim() && title.trim() !== card.title) patch.title = title.trim();
      if (visibility !== card.visibility) patch.visibility = visibility;
      if (!Object.keys(patch).length) return;
      await museum.update(card.id, patch);
      card = { ...card, ...patch };
      forget(card.id);
      toasts.ok('Сохранено');
      onchange?.();
    });

  const renameLocal = () =>
    act(async () => {
      if (source.kind !== 'local' || !title.trim()) return;
      await museum.localRename(source.item.id, title.trim());
      toasts.ok('Название сохранено');
      onchange?.();
    });

  const upload = () =>
    act(async () => {
      if (source.kind !== 'local') return;
      if (!data) throw new Error('Снимок ещё не загрузился.');
      const packName = app.library.find((i) => i.slug === source.item.pack)?.name ?? null;
      const r = await museum.upload(data, title.trim() || source.item.title, visibility, packName);
      toasts.ok(
        r.duplicate ? 'Эта постройка уже в музее' : 'Постройка в музее',
        visibility === 'all' ? (r.review === 'approved' ? 'Её видят все игроки VORDA.' : 'Команда проверит её — пока видят только друзья. Обычно в течение дня.') : 'Её видят твои друзья.',
      );
      onchange?.();
      onclose();
    });

  const place = () =>
    act(async () => {
      const slug = placeSlug || app.library[0]?.slug;
      if (!slug) throw new Error('Сначала установи сборку — схема кладётся в её папку.');
      const raw = source.kind === 'local' ? data : card ? await museum.raw(card.id) : '';
      if (!raw) throw new Error('Постройка ещё не загрузилась.');
      const files = await museum.exportSchem(slug, raw, card?.id ?? (source.kind === 'local' ? source.item.id : 'build'));
      const name = files[0]?.split(/[\\/]/).pop()?.replace(/\.schem$/, '') ?? '';
      placing = false;
      toasts.ok('Схема в сборке', `WorldEdit: //schem load ${name}, затем //paste. Litematica: меню схем → «${name}».`);
    });

  const remove = () =>
    act(async () => {
      if (source.kind === 'local') await museum.localDelete(source.item.id);
      else if (card) {
        await museum.remove(card.id);
        forget(card.id);
      }
      toasts.ok(source.kind === 'local' ? 'Снимок удалён' : 'Постройка убрана из музея');
      onchange?.();
      onclose();
    });
</script>

{#snippet placer()}
  <div class="report panel">
    {#if app.library.length}
      <label class="lbl" for="mb-pack">В какую сборку положить схему</label>
      <select id="mb-pack" class="input" bind:value={placeSlug}>
        {#each app.library as i (i.slug)}<option value={i.slug}>{i.name}</option>{/each}
      </select>
      <p class="muted small">Файл .schem попадёт в папку schematics сборки (и в config/worldedit, если там есть WorldEdit). В игре: <b>//schem load</b> и <b>//paste</b> (WorldEdit) или меню схем Litematica. Только блоки — без сундуков и табличек.</p>
      <div class="row">
        <button class="btn sm ghost" onclick={() => (placing = false)}>Отмена</button>
        <button class="btn sm primary fx" onclick={place} disabled={busy}><Icon name="download" size={14} />Положить схему</button>
      </div>
    {:else}
      <p class="muted small">Установи сборку из каталога — схема кладётся в её папку.</p>
    {/if}
  </div>
{/snippet}

<Sheet title={card?.title || title || 'Постройка'} width={780} {onclose}>
  {#snippet head()}
    <div class="hd">
      <h2 class="disp">{card?.title || title || 'Постройка'}</h2>
      {#if card && !card.mine}<span class="muted">от <b>{card.author.nickname}</b></span>{/if}
    </div>
  {/snippet}
  {#if error}
    <p class="err"><Icon name="alert" size={18} />{error}</p>
  {:else if build && look}
    <Viewer {build} {look} height={420} />
    <div class="facts mono">
      <span><Icon name="cube" size={14} />{size}</span>
      <span>{build.blocks.toLocaleString('ru-RU')} {plural(build.blocks, ['блок', 'блока', 'блоков'])}</span>
      <span>Minecraft {build.mc}</span>
      {#if card}<span><Icon name="heart" size={14} />{card.likes}</span><span><Icon name="eye" size={14} />{card.views}</span>{/if}
    </div>
    <p class="src muted">{sourceText}</p>

    {#if card && !card.mine}
      <div class="acts">
        {#if card.hosting}
          <button class="btn primary fx" onclick={visit} title="Зайти можно только по приглашению — автор получит запрос"><Icon name="send" />Попросить приглашение</button>
        {:else}
          <button class="btn glass" disabled title="Автор не открыл мир">
            <Icon name="lock" />Мир автора закрыт
          </button>
        {/if}
        <button class="btn glass fx" onclick={() => (placing = !placing)} aria-expanded={placing} title="Схема для WorldEdit и Litematica в папку сборки">
          <Icon name="download" />Поставить себе
        </button>
        <button class="btn fx" class:liked={card.liked} onclick={like} disabled={busy} aria-pressed={card.liked}>
          <Icon name="heart" />{card.liked ? 'Нравится' : 'Лайк'} · {card.likes}
        </button>
        <button class="btn ghost sm fx" onclick={() => (reporting = !reporting)}><Icon name="flag" size={16} />Пожаловаться</button>
      </div>
      {#if placing}{@render placer()}{/if}
      {#if reporting}
        <div class="report panel">
          <label class="lbl" for="mr-reason">Что не так</label>
          <select id="mr-reason" class="input" bind:value={reason}>
            {#each REPORT_REASONS as [id, label] (id)}<option value={id}>{label}</option>{/each}
          </select>
          <textarea class="input" rows="2" maxlength="500" placeholder="Комментарий (необязательно)" bind:value={note}></textarea>
          <div class="row">
            <button class="btn sm ghost" onclick={() => (reporting = false)}>Отмена</button>
            <button class="btn sm primary" onclick={sendReport} disabled={busy || (reason === 'other' && note.trim().length < 5)}>Отправить</button>
          </div>
        </div>
      {/if}
    {:else}
      <div class="own panel">
        {#if card?.status === 'hidden'}<p class="warn"><Icon name="alert" size={16} />Постройка скрыта до проверки: на неё пожаловались. Команда VORDA скоро посмотрит.</p>
        {:else if card?.visibility === 'all' && card.review !== 'approved'}<p class="warn"><Icon name="clock" size={16} />{card.review === 'rejected' ? 'Не прошла проверку для общего Музея — видят только друзья.' : 'На проверке у команды — пока видят только друзья.'}</p>{/if}
        <label class="lbl" for="mb-title">Название</label>
        <input id="mb-title" class="input" maxlength="48" bind:value={title} />
        <span class="lbl">Кто увидит</span>
        <div class="seg" role="radiogroup" aria-label="Кто увидит">
          <button role="radio" aria-checked={visibility === 'friends'} class:on={visibility === 'friends'} onclick={() => (visibility = 'friends')}><Icon name="friends" size={16} />Только друзья</button>
          <button role="radio" aria-checked={visibility === 'all'} class:on={visibility === 'all'} onclick={() => (visibility = 'all')}><Icon name="globe" size={16} />Все игроки</button>
        </div>
        <div class="row">
          {#if confirmDelete}
            <span class="muted">{source.kind === 'local' ? 'Удалить снимок с этого ПК?' : 'Убрать постройку из музея?'}</span>
            <button class="btn sm ghost" onclick={() => (confirmDelete = false)}>Нет</button>
            <button class="btn sm danger" onclick={remove} disabled={busy}>Да, удалить</button>
          {:else}
            <button class="btn sm ghost fx" onclick={() => (confirmDelete = true)}><Icon name="trash" size={16} />Удалить</button>
            <span class="grow"></span>
            {#if source.kind === 'local'}
              <button class="btn sm glass fx" onclick={renameLocal} disabled={busy}>Сохранить название</button>
              <button class="btn primary fx" onclick={upload} disabled={busy}><Icon name="upload" />Выложить в музей</button>
            {:else}
              <button class="btn primary fx" onclick={saveMine} disabled={busy}>Сохранить</button>
            {/if}
          {/if}
        </div>
        {#if source.kind === 'local'}<p class="muted small">На сайт уходят только блоки и их состояния: без содержимого сундуков, текста табличек и координат мира. «Весь Музей» — после проверки командой (первые 3 работы).</p>{/if}
        <button class="btn sm glass fx place" onclick={() => (placing = !placing)}><Icon name="download" size={16} />Поставить себе</button>
        {#if placing}{@render placer()}{/if}
      </div>
    {/if}
  {:else}
    <div class="wait"><Icon name="loader" size={22} />Открываем постройку…</div>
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
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    margin-top: 12px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .facts span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .src {
    font-size: 12px;
    margin: 6px 0 12px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .liked {
    background: color-mix(in srgb, #e5484d 22%, transparent);
    color: #ffc2c4;
  }
  .report,
  .own {
    display: grid;
    gap: 8px;
    padding: 14px;
    margin-top: 12px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .grow {
    flex: 1;
  }
  .seg {
    display: inline-flex;
    gap: 4px;
    padding: 4px;
    border-radius: 12px;
    background: var(--fill);
    width: fit-content;
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    padding: 0 12px;
    border-radius: 9px;
    color: var(--ink-2);
    font-weight: 600;
    font-size: 13px;
  }
  .seg button.on {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .err,
  .warn {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--warn);
  }
  .err {
    color: var(--bad);
  }
  .wait {
    display: flex;
    gap: 10px;
    align-items: center;
    justify-content: center;
    height: 300px;
    color: var(--ink-3);
  }
  .small {
    font-size: 12px;
  }
</style>
