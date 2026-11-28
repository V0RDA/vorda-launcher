<script lang="ts">
  // Добавить мод в сборку через ядро: поиск → «Поставить» вместе с обязательными зависимостями.
  // Если мод не подходит (чужой загрузчик, нет зависимости) — ничего не ставится, причина видна сразу.
  // Свои .jar/.zip — тоже через ядро, с той же проверкой.
  import Sheet from './Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, type ContentKind, type ModHit, type ModInstallResult } from '../bridge';
  import { compact } from '../logic/text';
  import { sfx } from '../sound/audio';

  let { slug, packName, loader, onclose, onchanged }: { slug: string; packName: string; loader: string; onclose: () => void; onchanged: () => void } = $props();

  let q = $state('');
  let hits = $state<ModHit[] | null>(null);
  let busy = $state<string | null>(null);
  let result = $state<{ name: string; r: ModInstallResult } | null>(null);
  let fileMsg = $state<{ ok: boolean; text: string } | null>(null);
  let t: ReturnType<typeof setTimeout>;

  $effect(() => {
    const query = q;
    clearTimeout(t);
    t = setTimeout(async () => {
      hits = null;
      hits = await call('mod_search', { slug, query }).catch(() => []);
    }, query ? 250 : 0);
    return () => clearTimeout(t);
  });

  async function install(h: ModHit) {
    busy = h.name;
    result = null;
    try {
      const r = await call('instance_install_mod', { slug, source: h.source });
      result = { name: h.name, r };
      sfx(r.ok ? 'ready' : 'error');
      if (r.ok && r.added.length) onchanged();
    } catch (e) {
      result = { name: h.name, r: { ok: false, added: [], skipped: [], missing: [], wrongLoader: [], conflicts: [], message: (e as Error).message } };
    } finally {
      busy = null;
    }
  }

  async function files(e: Event) {
    const list = [...((e.currentTarget as HTMLInputElement).files ?? [])];
    if (!list.length) return;
    const kind: ContentKind = list.every((f) => f.name.endsWith('.zip')) ? 'resourcepack' : 'mod';
    const r = await call('instance_add_files', { slug, kind, paths: list.map((f) => (f as File & { path?: string }).path ?? f.name) });
    fileMsg = { ok: r.ok, text: r.message };
    sfx(r.ok ? 'ready' : 'error');
    if (r.ok) onchanged();
  }
</script>

<Sheet title="Добавить мод" {onclose} width={500}>
  <div class="am">
    <p class="muted">В «{packName}» ({loader})</p>
    <label class="search"><Icon name="search" size={17} /><input bind:value={q} placeholder="Название мода" aria-label="Поиск мода" data-autofocus /></label>

    {#if result}
      <div class="res {result.r.ok ? 'ok' : 'bad'}" role={result.r.ok ? 'status' : 'alert'}>
        <Icon name={result.r.ok ? 'check' : 'alert'} size={18} />
        <div>
          <b>{result.r.ok ? (result.r.added.length ? `${result.name} поставлен` : result.r.message) : `${result.name} не поставлен`}</b>
          {#if !(result.r.ok && result.r.message === result.name + ' поставлен')}<span>{result.r.message}</span>{/if}
          {#if result.r.missing.length}<span>Не нашлось: {result.r.missing.join(', ')}</span>{/if}
          {#if result.r.conflicts.length}<span>Конфликтует с: {result.r.conflicts.join(', ')}</span>{/if}
          {#each result.r.issues ?? [] as is (is.id)}<span>• {is.title}{is.detail ? ` — ${is.detail}` : ''}</span>{/each}
        </div>
      </div>
    {/if}

    <div class="hits">
      {#if hits === null}
        <p class="muted"><span class="spin"></span>Ищем…</p>
      {:else if hits.length === 0}
        <p class="muted">Ничего не нашлось</p>
      {:else}
        {#each hits as h (h.name)}
          <div class="hit">
            {#if h.icon}<img src={h.icon} alt="" width="40" height="40" loading="lazy" />{:else}<span class="ph"><Icon name="puzzle" size={18} /></span>{/if}
            <span class="ht"><b>{h.name}</b><span>{h.summary}{h.downloads ? ` · ${compact(h.downloads)} загрузок` : ''}</span></span>
            <button class="btn sm fx tight" disabled={busy !== null} onclick={() => install(h)}>{busy === h.name ? 'Ставим…' : 'Поставить'}</button>
          </div>
        {/each}
      {/if}
    </div>

    <label class="drop fx">
      <Icon name="upload" size={20} />
      <span><b>Свой файл .jar или .zip</b><span>Проверим, что он под {loader}, иначе не добавим</span></span>
      <input type="file" accept=".jar,.zip" multiple class="sr" onchange={files} />
    </label>
    {#if fileMsg}<p class="fm {fileMsg.ok ? 'ok' : 'bad'}" role={fileMsg.ok ? 'status' : 'alert'}><Icon name={fileMsg.ok ? 'check' : 'alert'} size={14} />{fileMsg.text}</p>{/if}
  </div>
</Sheet>

<style>
  .am {
    display: grid;
    gap: 12px;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 42px;
    padding: 0 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--ink-3);
  }
  .search input {
    flex: 1;
    border: 0;
    background: none;
    height: 100%;
  }
  .hits {
    display: grid;
    gap: 6px;
  }
  .hit {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
  }
  .hit img,
  .ph {
    width: 40px;
    height: 40px;
    border-radius: var(--r1);
    flex: none;
    display: grid;
    place-items: center;
    background: var(--bg-3);
    color: var(--ac);
  }
  .ht {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .ht span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .res {
    display: flex;
    gap: 10px;
    padding: 12px;
    border-radius: var(--r1);
    animation: pop var(--t-el) both;
  }
  .res > div {
    display: grid;
    gap: 3px;
  }
  .res span {
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .res.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .res.bad {
    background: var(--bad-soft);
    color: #ff9b9b;
    border: 1px solid rgba(255, 107, 107, 0.3);
  }
  .res b {
    color: #fff;
  }
  .drop {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: var(--r2);
    border: 1px dashed var(--line-2);
    color: var(--ac);
    cursor: pointer;
  }
  .drop > span {
    display: grid;
  }
  .drop b {
    color: #fff;
  }
  .drop span span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .fm {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 13px;
  }
  .fm.ok {
    color: var(--ok);
  }
  .fm.bad {
    color: #ff9b9b;
  }
  .spin {
    display: inline-block;
    width: 12px;
    height: 12px;
    margin-right: 6px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
    vertical-align: -1px;
  }
</style>
