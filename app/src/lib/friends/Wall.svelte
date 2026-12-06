<script lang="ts">
  // Стена профиля (06.12): друзья пишут на профиле. Писать могут только взаимные друзья (сайт проверяет сам), до 300
  // символов, без ссылок, лимиты — на сайте; мат приходит уже звёздочками. Удалить — автор или хозяин стены,
  // «Пожаловаться» — модераторам (жалоба несёт сам комментарий).
  import Icon from '../icons/Icon.svelte';
  import { call, type WallComment } from '../bridge';
  import { relTime } from '../logic/text';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { nick, self = false }: { nick: string; self?: boolean } = $props();
  const MAX = 300;
  let items = $state<WallComment[]>([]);
  let total = $state(0);
  let more = $state(false);
  let canWrite = $state(false);
  let why = $state<string | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let text = $state('');
  let sending = $state(false);
  let sure = $state<string | null>(null);
  let reporting = $state<string | null>(null);

  async function load(before: string | null = null) {
    loading = true;
    try {
      const p = await call('wall_list', { nick, before });
      items = before ? [...items, ...p.items.filter((x) => !items.some((y) => y.id === x.id))] : p.items;
      total = p.total;
      more = p.more;
      canWrite = p.canWrite;
      why = p.why;
      error = null;
    } catch (e) {
      error = (e as Error).message || 'Стена не загрузилась.';
    } finally {
      loading = false;
    }
  }
  $effect(() => {
    void nick;
    void load();
  });
  async function send(e: Event) {
    e.preventDefault();
    const t = text.trim();
    if (!t || sending) return;
    sending = true;
    const r = await call('wall_post', { nick, text: t });
    sending = false;
    if (!r.ok) return void toasts.error('Не отправилось', r.message);
    items = [r.comment, ...items];
    total++;
    text = '';
    sfx('ready');
  }
  async function del(c: WallComment) {
    if (sure !== c.id) return void (sure = c.id);
    sure = null;
    try {
      await call('wall_delete', { nick, id: c.id });
      items = items.filter((x) => x.id !== c.id);
      total = Math.max(0, total - 1);
    } catch (e) {
      toasts.error('Не получилось удалить', (e as Error).message);
    }
  }
  async function report(c: WallComment, reason: 'insult' | 'spam' | 'other') {
    reporting = null;
    try {
      await call('wall_report', { commentId: c.id, reason });
      toasts.ok('Жалоба отправлена', 'Модераторы посмотрят комментарий. Автор не узнает, кто пожаловался.');
    } catch (e) {
      toasts.error('Жалоба не отправилась', (e as Error).message);
    }
  }
  const WHY: Record<string, string> = { friends: 'Писать здесь могут только друзья.', off: 'Игрок закрыл комментарии.', blocked: 'Писать этому игроку нельзя.', login: 'Войди в аккаунт VORDA, чтобы писать.' };
</script>

<section class="wall" aria-labelledby="wall-h">
  <h3 id="wall-h">Стена<small class="mono">{total}</small><span class="a">{self ? 'пишут только друзья' : ''}</span></h3>
  {#if canWrite}
    <form class="compose" onsubmit={send}>
      <textarea bind:value={text} maxlength={MAX} placeholder={self ? 'Напиши что-нибудь на своей стене' : `Напиши ${nick} на стене`} aria-label="Комментарий" onkeydown={(e) => e.key === 'Enter' && (e.ctrlKey || e.metaKey) && send(e)}></textarea>
      <div class="row"><span>Видят друзья{self ? '' : ` ${nick}`} · мат скрывается звёздочками</span><span class="grow"></span><span class="mono" class:warn={text.length > MAX - 20}>{text.length}/{MAX}</span><button class="btn xs primary fx tight" disabled={!text.trim() || sending}>Отправить</button></div>
    </form>
  {:else if !loading && why}
    <p class="no">{WHY[why] ?? 'Писать здесь сейчас нельзя.'}</p>
  {/if}
  <div class="list scroll">
    {#each items as c (c.id)}
      <article class="cm">
        <img class="ava" src={c.avatar} alt="" width="32" height="32" loading="lazy" />
        <div class="m">
          <b>{c.author}</b><time datetime={new Date(c.at).toISOString()}>{relTime(c.at)}</time>
          <p>{c.text}</p>
          <div class="ca">
            {#if c.canDelete}<button onclick={() => del(c)} onblur={() => sure === c.id && (sure = null)}>{sure === c.id ? 'Точно удалить?' : 'Удалить'}</button>{/if}
            {#if !c.mine}
              {#if reporting === c.id}
                <span class="rr">За что:</span><button onclick={() => report(c, 'insult')}>оскорбление</button><button onclick={() => report(c, 'spam')}>спам</button><button onclick={() => report(c, 'other')}>другое</button><button onclick={() => (reporting = null)} aria-label="Отмена"><Icon name="x" size={12} /></button>
              {:else}
                <button onclick={() => (reporting = c.id)}>Пожаловаться</button>
              {/if}
            {/if}
          </div>
        </div>
      </article>
    {:else}
      {#if loading}
        <p class="no">Загружаем…</p>
      {:else if error}
        <p class="no">{error} <button class="lnk" onclick={() => load()}>Ещё раз</button></p>
      {:else}
        <p class="no">{self ? 'На стене пока пусто — друзья смогут написать тебе здесь.' : 'Пока никто не писал. Будь первым.'}</p>
      {/if}
    {/each}
    {#if more}<button class="btn xs ghost fx tight more" disabled={loading} onclick={() => load(new Date(items[items.length - 1].at).toISOString())}>Показать ещё</button>{/if}
  </div>
</section>

<style>
  .wall {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 14px 16px;
    border-radius: 16px;
    background: var(--bg-2);
    border: 1px solid var(--line);
  }
  h3 {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 750;
  }
  h3 small {
    color: var(--ink-4);
    font-size: 12px;
  }
  h3 .a {
    margin-left: auto;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-4);
  }
  .compose {
    display: grid;
    gap: 8px;
    margin-bottom: 10px;
  }
  textarea {
    height: 66px;
    resize: none;
    padding: 10px 12px;
    border-radius: 12px;
    border: 1px solid var(--line-2);
    background: var(--fill);
    color: var(--ink);
    font: inherit;
    font-size: 13.5px;
    outline: none;
    transition: border-color 0.2s;
  }
  textarea:focus {
    border-color: var(--ac-line);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--ink-4);
  }
  .row .warn {
    color: var(--warn);
  }
  .grow {
    flex: 1;
  }
  .list {
    min-height: 0;
    overflow-y: auto;
  }
  .cm {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    gap: 10px;
    padding: 10px 2px;
    border-top: 1px solid var(--line);
  }
  .ava {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    image-rendering: pixelated;
    background: var(--fill);
  }
  .m {
    min-width: 0;
    font-size: 13px;
    line-height: 1.45;
  }
  .m b {
    font-weight: 750;
    margin-right: 6px;
  }
  time {
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .m p {
    margin: 2px 0 0;
    color: var(--ink-2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .ca {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px;
    margin-top: 4px;
    opacity: 0;
    transition: opacity 0.2s;
  }
  .cm:hover .ca,
  .cm:focus-within .ca {
    opacity: 1;
  }
  .ca button {
    height: 22px;
    padding: 0 6px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink-4);
    font: inherit;
    font-size: 11.5px;
    cursor: pointer;
  }
  .ca button:hover {
    background: var(--fill);
    color: var(--ink);
  }
  .rr {
    font-size: 11.5px;
    color: var(--ink-3);
    margin-right: 2px;
  }
  .no {
    padding: 14px 4px;
    font-size: 13px;
    color: var(--ink-3);
  }
  .lnk {
    border: 0;
    background: none;
    color: var(--ac);
    font: inherit;
    cursor: pointer;
  }
  .more {
    width: 100%;
    margin-top: 6px;
  }
  .btn.xs {
    height: 30px;
    padding: 0 11px;
    font-size: 12.5px;
    font-weight: 700;
    border-radius: 9px;
  }
</style>
