<script lang="ts">
  // L15. Бэкапы сервера 24/7. Делает их программа VORDA на сервере (агент): каждые 3 часа, пока сервер работает,
  // и перед заменой мира («Мир с ПК»); автоматических хранится 10 последних. Список — папка backups/ на сервере.
  // «Сохранить мир сейчас» — save-all: мир записывается на диск (это не бэкап). Восстановить бэкап из лаунчера
  // пока нельзя: на сайте нет такой команды — честно говорим, как это сделать.
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, type HostJob, type HostServer } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { ui } from '../state/ui.svelte';
  import { sfx } from '../sound/audio';
  import { backupInfo, waitJob } from './logic';

  let { s, onwake, onworld }: { s: HostServer; onwake: () => void; onworld: () => void } = $props();
  const awake = $derived((s.state === 'running' || s.state === 'starting') && s.agentOnline);
  let list = $state<{ name: string; at: Date | null; auto: boolean; label: string }[] | null>(null);
  let error = $state<string | null>(null);
  let busy = $state<'load' | 'save' | null>(null);

  async function job(r: { ok: true; value: HostJob } | { ok: false; message: string }): Promise<HostJob | string> {
    if (!r.ok) return r.message;
    const done = await waitJob(() => call('hosting_job', { id: s.id, job: r.value.id }));
    if (!done) return 'Сервер не ответил — проверь, что он в сети.';
    return done.state === 'done' ? done : (done.error ?? 'Не получилось.');
  }
  const fail = (e: unknown) => ({ ok: false as const, message: String((e as Error)?.message ?? e) });

  async function load() {
    busy = 'load';
    error = null;
    const r = await job(await call('hosting_files', { id: s.id, op: 'ls', path: 'backups' }).catch(fail));
    busy = null;
    if (typeof r === 'string') {
      // папки ещё нет — бэкапов не было
      if (/не найден|no such|not found/i.test(r)) list = [];
      else error = r;
      return;
    }
    list = (r.result?.entries ?? [])
      .filter((e) => e.dir)
      .map((e) => ({ name: e.name, ...backupInfo(e.name) }))
      .sort((a, b) => (b.at?.getTime() ?? 0) - (a.at?.getTime() ?? 0));
  }
  $effect(() => {
    if (awake) untrack(() => void load());
  });

  async function saveNow() {
    busy = 'save';
    const r = await job(await call('hosting_command', { id: s.id, command: 'save-all' }).catch(fail));
    busy = null;
    if (typeof r === 'string') return toasts.error('Мир не сохранился', r);
    sfx('ready');
    toasts.ok('Мир сохранён', 'Всё построенное записано на диск сервера.');
  }
  function restore(label: string) {
    ui.ai(`Нужно восстановить бэкап сервера 24/7 «${s.name}» от ${label}. Как это сделать?`);
  }
</script>

<div class="hb">
  <section class="panel card how">
    <span class="ic" aria-hidden="true"><Icon name="history" size={22} /></span>
    <div>
      <b>Бэкапы делаются сами</b>
      <p class="muted">Каждые 3 часа, пока сервер работает, и перед тем как заменить мир. Хранятся 10 последних автоматических.</p>
    </div>
    <button class="btn sm fx" disabled={s.state !== 'running' || !!busy} onclick={saveNow} title={s.state === 'running' ? 'Записать мир на диск прямо сейчас' : 'Работает, пока сервер в сети'}>
      <Icon name="download" size={16} />{busy === 'save' ? 'Сохраняем…' : 'Сохранить мир сейчас'}
    </button>
  </section>

  {#if !awake}
    <div class="panel note">
      <Icon name="sleep" size={20} />
      <div>
        <b>Список бэкапов — пока сервер включён</b>
        <p class="muted">{#if s.archived}Сервер спит долго, его машина освобождена: мир сохранён в хранилище VORDA, а старые бэкапы с машины — нет.{:else}Бэкапы лежат на диске сервера и никуда не пропадают, пока он спит.{#if s.world} Если сон затянется, машина освободится: сохранится сам мир, бэкапы — нет.{/if}{/if}</p>
      </div>
      {#if s.state === 'sleeping'}<button class="btn sm primary fx" onclick={onwake}><Icon name="play" size={16} />Разбудить</button>{/if}
    </div>
  {:else}
    <section class="panel card">
      <header>
        <h2 class="lbl">На сервере · {list?.length ?? '…'}</h2>
        <button class="ibtn fx" title="Обновить" aria-label="Обновить" disabled={!!busy} onclick={load}><Icon name="refresh" size={16} /></button>
      </header>
      {#if error}
        <p class="muted small">{error} <button class="btn sm ghost fx" onclick={load}>Повторить</button></p>
      {:else if list === null}
        <p class="muted small">Спрашиваем сервер…</p>
      {:else if !list.length}
        <p class="muted small">Бэкапов пока нет — первый появится через 3 часа игры.</p>
      {:else}
        <ol class="tl">
          {#each list as b, i (b.name)}
            <li style:animation-delay="{Math.min(i, 8) * 40}ms">
              <span class="pt" class:auto={b.auto} aria-hidden="true"></span>
              <span class="bt"><b>{b.label}</b><span class="muted small">{b.at ? (b.auto ? 'автоматически' : 'перед заменой мира или вручную') : 'папка бэкапа'}{i === 0 ? ' · самый свежий' : ''}</span></span>
              <button class="btn sm ghost fx" onclick={() => restore(b.label)}>Восстановить…</button>
            </li>
          {/each}
        </ol>
      {/if}
      <p class="muted small">Восстановить бэкап из лаунчера пока нельзя — помогут в поддержке: кнопка «Восстановить…» откроет VORDA AI с готовым вопросом, оттуда — обращение. Свой мир с ПК можно поставить сразу: <button class="link" onclick={onworld}>«Мир с ПК»</button>.</p>
    </section>
  {/if}
</div>

<style>
  .hb {
    display: grid;
    gap: 14px;
    align-content: start;
  }
  .card {
    display: grid;
    gap: 10px;
    padding: 16px;
  }
  .card header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .how,
  .note {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px;
  }
  .how > div,
  .note > div {
    flex: 1;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .small {
    font-size: 12.5px;
  }
  .tl {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .tl li {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 6px 8px 4px;
    border-radius: 10px;
    animation: pop var(--t-el) var(--ease) both;
  }
  .tl li:hover {
    background: var(--fill);
  }
  /* линия времени */
  .tl li::before {
    content: '';
    position: absolute;
    left: 10px;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--line);
  }
  .tl li:first-child::before {
    top: 50%;
  }
  .tl li:last-child::before {
    bottom: 50%;
  }
  .pt {
    position: relative;
    z-index: 1;
    flex: none;
    width: 14px;
    height: 14px;
    margin-left: 4px;
    border-radius: 4px;
    background: var(--ac);
    box-shadow: 0 0 0 3px var(--bg-2);
  }
  .pt.auto {
    background: var(--bg-3);
    border: 2px solid var(--ac);
  }
  .bt {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .link {
    color: var(--ac);
    text-decoration: underline;
  }
</style>
