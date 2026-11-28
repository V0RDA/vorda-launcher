<script lang="ts">
  // Файлы сервера 24/7: папки, просмотр, правка и загрузка файлов настроек (.properties, .json, .toml, .yml…),
  // скачивание на ПК. Агент на ВМ выполняет задания сайта, поэтому каждое действие — запрос и короткое ожидание.
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Dialog from '../workshop/Dialog.svelte';
  import { call, EDITABLE, FILE_MAX, type FileEntry, type HostJob, type HostServer, type HostingCommands } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { crumbs, joinPath, sizeText, waitJob } from './logic';

  let { s, onwake }: { s: HostServer; onwake: () => void } = $props();
  let dir = $state('');
  let entries = $state<FileEntry[] | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let open = $state<{ path: string; text: string; orig: string; binary: boolean; size: number; truncated: boolean } | null>(null);
  let saving = $state(false);
  let leaving = $state(false);
  let replace = $state<{ path: string; content: string } | null>(null);
  let picker: HTMLInputElement | undefined = $state();
  const awake = $derived((s.state === 'running' || s.state === 'starting') && s.agentOnline);
  const editable = $derived(!!open && !open.binary && !open.truncated && EDITABLE.test(open.path));
  const dirty = $derived(!!open && open.text !== open.orig);

  async function job(args: HostingCommands['hosting_files'][0]): Promise<HostJob | string> {
    const r = await call('hosting_files', args).catch((e) => ({ ok: false as const, message: String(e?.message ?? e) }));
    if (!r.ok) return r.message;
    const done = await waitJob(() => call('hosting_job', { id: s.id, job: r.value.id }));
    if (!done) return 'Сервер не ответил — проверь, что он в сети, и попробуй ещё раз.';
    return done.state === 'done' ? done : (done.error ?? 'Не получилось.');
  }

  async function ls(path: string) {
    loading = true;
    error = null;
    const r = await job({ id: s.id, op: 'ls', path });
    loading = false;
    if (typeof r === 'string') return void (error = r);
    dir = path;
    entries = (r.result?.entries ?? []).slice().sort((a, b) => Number(b.dir) - Number(a.dir) || a.name.localeCompare(b.name));
  }
  $effect(() => {
    if (awake && entries === null && !loading) untrack(() => void ls(''));
  });

  async function read(name: string) {
    const path = joinPath(dir, name);
    loading = true;
    const r = await job({ id: s.id, op: 'read', path });
    loading = false;
    if (typeof r === 'string') return toasts.error('Файл не открылся', r);
    const x = r.result ?? {};
    open = { path, text: x.content ?? '', orig: x.content ?? '', binary: !!x.binary, size: x.size ?? 0, truncated: !!x.truncated };
  }
  async function save() {
    if (!open) return;
    if (open.text.length > FILE_MAX) return toasts.error('Файл слишком большой', 'Файл настроек — до 64 КБ текста.');
    saving = true;
    const r = await job({ id: s.id, op: 'write', path: open.path, content: open.text });
    saving = false;
    if (typeof r === 'string') return toasts.error('Не сохранилось', r);
    open.orig = open.text;
    sfx('ready');
    toasts.ok('Сохранено на сервере', 'Многие настройки применяются после перезапуска: «Усыпить» → «Разбудить».');
    void ls(dir);
  }
  function download() {
    if (!open || open.binary) return;
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([open.text], { type: 'text/plain;charset=utf-8' }));
    a.download = open.path.split('/').pop() ?? 'file.txt';
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
    toasts.ok('Файл скачан', `${a.download} — в папке «Загрузки».`);
  }
  async function upload(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = '';
    if (!f) return;
    if (!EDITABLE.test(f.name)) return toasts.error('Такой файл не загрузить', 'Загружать можно только файлы настроек: .properties, .json, .toml, .yml, .txt, .cfg.');
    if (f.size > FILE_MAX) return toasts.error('Файл слишком большой', 'Файл настроек — до 64 КБ.');
    const path = joinPath(dir, f.name);
    const content = await f.text();
    if (entries?.some((x) => x.name === f.name && !x.dir)) return void (replace = { path, content });
    await put(path, content);
  }
  async function put(path: string, content: string) {
    replace = null;
    loading = true;
    const r = await job({ id: s.id, op: 'write', path, content });
    loading = false;
    if (typeof r === 'string') return toasts.error('Файл не загрузился', r);
    toasts.ok('Файл загружен', `${path} — применится после перезапуска сервера.`);
    void ls(dir);
  }
</script>

<div class="hf">
  {#if !awake}
    <div class="panel note">
      <Icon name="sleep" size={20} />
      <div>
        <b>Файлы открываются, пока сервер включён</b>
        <p class="muted">Файлы лежат на диске сервера, а читает их программа VORDA на нём. {s.state === 'sleeping' ? 'Разбуди сервер — это пара минут.' : 'Подожди, пока сервер запустится.'}</p>
      </div>
      {#if s.state === 'sleeping'}<button class="btn sm primary fx" onclick={onwake}><Icon name="play" size={16} />Разбудить</button>{/if}
    </div>
  {:else}
    <div class="bar2">
      <nav class="path" aria-label="Папка">
        <button class="chip fx" class:on={!dir} onclick={() => ls('')}><Icon name="server" size={14} />сервер</button>
        {#each crumbs(dir) as c, i (i)}
          <span class="muted">/</span>
          <button class="chip fx" onclick={() => ls(crumbs(dir).slice(0, i + 1).join('/'))}>{c}</button>
        {/each}
      </nav>
      <button class="btn sm fx" onclick={() => picker?.click()} disabled={loading}><Icon name="upload" size={16} />Загрузить настройки</button>
      <button class="ibtn fx" aria-label="Обновить" title="Обновить" onclick={() => ls(dir)} disabled={loading}><Icon name="refresh" size={16} /></button>
      <input type="file" hidden bind:this={picker} onchange={upload} accept=".properties,.json,.json5,.toml,.yml,.yaml,.txt,.cfg,.conf,.ini,.mcmeta,.snbt" />
    </div>
    <div class="list panel" aria-busy={loading}>
      {#if error}
        <p class="muted pad">{error} <button class="btn sm ghost fx" onclick={() => ls(dir)}>Повторить</button></p>
      {:else if entries === null}
        <p class="muted pad">Спрашиваем сервер…</p>
      {:else if !entries.length}
        <p class="muted pad">Папка пустая.</p>
      {:else}
        {#each entries as e (e.name)}
          <button class="row fx" onclick={() => (e.dir ? ls(joinPath(dir, e.name)) : read(e.name))} disabled={loading}>
            <Icon name={e.dir ? 'folder' : EDITABLE.test(e.name) ? 'sliders' : 'cube'} size={16} />
            <span class="nm">{e.name}</span>
            {#if !e.dir}<span class="muted sz">{sizeText(e.size)}</span>{/if}
            {#if !e.dir && EDITABLE.test(e.name)}<span class="tag">настройки</span>{/if}
          </button>
        {/each}
      {/if}
    </div>
    <p class="muted small">Менять можно файлы настроек. Моды, ядро и мир — через пересборку и «Мир с ПК», чтобы ничего не сломать.</p>
  {/if}
</div>

{#if open}
  <Dialog title={open.path} width={760} busy={saving} onclose={() => (dirty && !leaving ? (leaving = true) : ((open = null), (leaving = false)))}>
    {#if leaving}<p class="warn small">Есть несохранённые правки. Нажми ✕ ещё раз, чтобы закрыть без сохранения.</p>{/if}
    {#if open.binary}
      <p class="muted">Это не текстовый файл ({sizeText(open.size)}). Его нельзя открыть в лаунчере.</p>
    {:else}
      {#if open.truncated}<p class="muted small">Файл большой — показано начало. Править такой файл в лаунчере нельзя.</p>{/if}
      <textarea class="ed mono" bind:value={open.text} readonly={!editable} spellcheck="false" aria-label="Содержимое файла"></textarea>
      <div class="dl">
        <button class="btn sm fx" onclick={download}><Icon name="download" size={16} />Скачать на ПК</button>
        <span class="sp"></span>
        {#if editable}
          <button class="btn sm ghost fx" disabled={!dirty || saving} onclick={() => open && (open.text = open.orig)}>Отменить правки</button>
          <button class="btn sm primary fx" disabled={!dirty || saving} onclick={save}><Icon name="check" size={16} />{saving ? 'Сохраняем…' : 'Сохранить на сервере'}</button>
        {:else}<span class="muted small">Только просмотр</span>{/if}
      </div>
    {/if}
  </Dialog>
{/if}

{#if replace}
  <Dialog title="Заменить файл?" onclose={() => (replace = null)}>
    <p class="muted">На сервере уже есть <b>{replace.path}</b>. Заменить его файлом с ПК?</p>
    <div class="dl top">
      <span class="sp"></span>
      <button class="btn sm ghost fx" onclick={() => (replace = null)}>Отмена</button>
      <button class="btn sm primary fx" onclick={() => replace && put(replace.path, replace.content)}>Заменить</button>
    </div>
  </Dialog>
{/if}

<style>
  .top {
    margin-top: 14px;
  }
  .warn {
    color: var(--warn);
    margin-top: 8px;
  }
  .hf {
    display: grid;
    gap: 10px;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px;
  }
  .note > div {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .note p {
    font-size: 13px;
  }
  .bar2 {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .path {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .list {
    display: grid;
    max-height: min(52vh, 460px);
    overflow-y: auto;
    padding: 6px;
  }
  .pad {
    padding: 12px;
    font-size: 13px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 10px;
    border-radius: var(--r1);
    text-align: left;
    color: var(--ink-2);
  }
  .row:hover {
    background: var(--fill);
    color: var(--ink);
  }
  .nm {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13.5px;
  }
  .sz {
    font-size: 12px;
  }
  .small {
    font-size: 12.5px;
  }
  .ed {
    width: 100%;
    height: min(56vh, 480px);
    margin: 12px 0;
    padding: 12px;
    resize: vertical;
    border-radius: var(--r1);
    background: rgba(6, 7, 10, 0.92);
    border: 1px solid var(--line);
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--ink);
  }
  .ed:focus {
    border-color: var(--ac-line);
  }
  .dl {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .sp {
    flex: 1;
  }
</style>
