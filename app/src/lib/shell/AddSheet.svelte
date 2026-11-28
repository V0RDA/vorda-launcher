<script lang="ts">
  // «Добавить сборку»: сервер по IP, переезд из другого лаунчера, файл .mrpack/.zip.
  // «Собрать свою» и «Чистый Minecraft» — экран конструктора во вкладке «Сборки» (OWNER-22-11, L7).
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { ui } from '../state/ui.svelte';
  import { builder } from '../builder/builderState.svelte';
  import { go } from '../state/router.svelte';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, type Loader, type Verdict } from '../bridge';
  import LoaderVersionPicker from '../components/LoaderVersionPicker.svelte';
  import { VERDICT_LABEL } from '../logic/verdict';
  import { sfx } from '../sound/audio';

  type Mode = 'menu' | 'server' | 'file';
  let mode = $state<Mode>('menu');
  let version = $state('1.21.1');
  let loader = $state<Loader>('Vanilla');
  let address = $state('');
  let busy = $state(false);

  // Версии Minecraft и загрузчика (разбор обращений: игроки просили точную версию NeoForge)
  let versions = $state<string[]>(['1.21.1', '1.20.1']);
  // Версия загрузчика — из списка ядра (рекомендуемая по умолчанию); без сети ядро возьмёт рекомендуемую само
  let loaderVersion = $state<string | null>(null);
  let lvStatus = $state<'loading' | 'ready' | 'failed' | 'none'>('loading');
  void call('minecraft_versions').then((v) => v.length && (versions = v)).catch(() => {});
  const canCreate = $derived(loader === 'Vanilla' || (lvStatus === 'ready' && !!loaderVersion) || lvStatus === 'failed');
  // Ошибка создания показывается здесь же, с исправлением, — сборка не создаётся молча
  let createErr = $state<string | null>(null);
  let verdict = $state<{ slug: string; v: Verdict } | null>(null);

  const OPTS: { id: Mode | 'migrate'; icon: IconName; title: string; text: string }[] = [
    { id: 'server', icon: 'server', title: 'Сервер по IP', text: 'Сборка под адрес сервера: версию и загрузчик сервера укажешь сам' },
    { id: 'migrate', icon: 'swap', title: 'Переезд из другого лаунчера', text: 'Prism, ElyPrism, TLauncher, официальный, CurseForge, Modrinth App и другие — моды, миры, настройки' },
    { id: 'file', icon: 'upload', title: 'Файл .mrpack или .zip', text: 'Или просто перетащи файл в окно «Библиотеки»' },
  ];

  function pick(id: (typeof OPTS)[number]['id']) {
    sfx('select');
    if (id === 'migrate') {
      // Отдельный экран «Переезд» (lib/migrate): карточки лаунчеров, выбор сборок, живой прогресс
      ui.open('migrate');
    } else {
      mode = id;
    }
  }

  /** Создать и сразу проверить: если ядро говорит «не запустится» — показать причину, а не закрыть молча */
  async function finish(make: () => Promise<{ slug: string; name: string }>, title: (n: string) => string) {
    busy = true;
    createErr = null;
    verdict = null;
    try {
      const i = (await make()) as { slug: string; name: string; warning?: string | null };
      await app.refreshLibrary();
      if (i.warning) toasts.show({ title: 'Сборка создана, версию загрузчика не проверили', text: i.warning, icon: 'info' });
      const v = await call('instance_verify', { slug: i.slug }).catch(() => null);
      if (v && v.level === 'fatal') {
        verdict = { slug: i.slug, v };
        sfx('error');
        return;
      }
      done(title(i.name), i.slug);
    } catch (e) {
      createErr = (e as Error).message;
      sfx('error');
    } finally {
      busy = false;
    }
  }
  function server(e: Event) {
    e.preventDefault();
    if (!/^[\w.-]+(:\d{2,5})?$/.test(address.trim())) return toasts.error('Адрес не похож на сервер', 'Нужно что-то вроде mc.example.ru или 1.2.3.4:25565.');
    return finish(() => call('instance_add_server', { address: address.trim(), version, loader, loaderVersion }), () => `Сервер ${address.trim()} добавлен`);
  }
  function done(title: string, slug: string) {
    sfx('ready');
    ui.close();
    toasts.ok(title, 'Она уже в библиотеке.', { label: 'Открыть', run: () => go({ name: 'instance', slug }) });
  }
  function file(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    void call('instance_import', { path: (f as File & { path?: string }).path ?? f.name }).then(async (i) => {
      await app.refreshLibrary();
      done(`«${i.name}» добавлена`, i.slug);
    });
  }
</script>

<Sheet title="Добавить сборку" onclose={() => ui.close()} width={480}>
  {#if mode === 'menu'}
    <div class="opts">
      {#each OPTS as o (o.id)}
        <button class="opt fx" onclick={() => pick(o.id)}>
          <span class="ic"><Icon name={o.icon} size={20} /></span>
          <span class="t"><b>{o.title}</b><span>{o.text}</span></span>
          <Icon name="next" size={16} />
        </button>
      {/each}
    </div>
    <p class="elsewhere">
      Собрать свою или поставить чистый Minecraft —
      <button class="lnk fx tight" onclick={() => (ui.close(), builder.openStudio())}>в конструкторе во вкладке «Сборки»</button>
    </p>
  {:else}
    <button class="back fx tight" onclick={() => (mode = 'menu')}><Icon name="back" size={16} />Все способы</button>
    {#if mode === 'server'}
      <form class="form" onsubmit={server}>
        <label class="fld"><span>Адрес сервера</span><input class="input mono" bind:value={address} placeholder="mc.example.ru:25565" data-autofocus /></label>
        {@render picker()}
        {@render problems()}
        <button class="btn primary big fx" type="submit" disabled={busy || !address || !canCreate}>{busy ? 'Создаём…' : 'Добавить сервер'}</button>
      </form>
    {:else}
      <label class="dropzone fx">
        <Icon name="upload" size={32} />
        <b>Выбери файл .mrpack или .zip</b>
        <span class="muted">или перетащи его в окно «Библиотеки»</span>
        <input type="file" accept=".mrpack,.zip" onchange={file} class="sr" />
      </label>
    {/if}
  {/if}
</Sheet>

{#snippet picker()}
        <label class="fld"><span>Версия Minecraft</span>
          <select class="input" bind:value={version}>{#each versions as v (v)}<option>{v}</option>{/each}</select>
        </label>
        <label class="fld"><span>Загрузчик модов</span>
          <select class="input" bind:value={loader}>{#each ['Vanilla', 'Fabric', 'Forge', 'NeoForge', 'Quilt'] as l (l)}<option value={l}>{l === 'Vanilla' ? 'Без модов' : l}</option>{/each}</select>
        </label>
        {#if loader !== 'Vanilla'}
          <fieldset class="lv">
            <legend>Версия {loader}</legend>
            {#key version + loader}
              <LoaderVersionPicker minecraft={version} loader={loader as Exclude<Loader, 'Vanilla'>} bind:value={loaderVersion} bind:status={lvStatus} onchange={() => (createErr = null)} />
            {/key}
          </fieldset>
        {/if}
{/snippet}

{#snippet problems()}
  {#if createErr}
    <div class="err" role="alert">
      <Icon name="alert" size={18} />
      <div>
        <b>Сборка не создана</b>
        <span>{createErr}</span>
      </div>
    </div>
  {/if}
  {#if verdict}
    <div class="err" role="alert">
      <Icon name="alert" size={18} />
      <div>
        <b>{VERDICT_LABEL.fatal}: {verdict.v.issues[0]?.title}</b>
        <span>{verdict.v.issues[0]?.detail}</span>
        <div class="row2">
          <button type="button" class="btn sm primary fx tight" onclick={() => (ui.close(), go({ name: 'instance', slug: verdict!.slug, tab: 'content' }))}>Исправить в «Содержимом»</button>
          <button type="button" class="btn sm ghost fx tight" onclick={() => done('Сборка создана, но пока не запустится', verdict!.slug)}>Оставить как есть</button>
        </div>
      </div>
    </div>
  {/if}
{/snippet}


<style>
  .elsewhere {
    margin: 14px 2px 0;
    font-size: 13px;
    color: var(--ink-3);
  }
  .lnk {
    display: inline;
    padding: 0 2px;
    border-radius: 4px;
    font-weight: 700;
    color: var(--ac);
  }
  .lnk:hover {
    text-decoration: underline;
  }
  .opts {
    display: grid;
    gap: 8px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    text-align: left;
  }
  .opt:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--r1);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .t {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .t > span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .back {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    padding: 4px 6px;
    margin: 0 0 12px -6px;
    border-radius: 6px;
    color: var(--ink-3);
    font-weight: 700;
  }
  .form {
    display: grid;
    gap: 14px;
  }
  .fld {
    display: grid;
    gap: 6px;
  }
  .fld > span {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  select.input {
    background-color: rgba(20, 21, 28, 0.9);
  }
  .err {
    display: flex;
    gap: 10px;
    padding: 12px;
    border-radius: var(--r1);
    background: var(--bad-soft);
    border: 1px solid rgba(255, 107, 107, 0.3);
    color: #ffb3b3;
  }
  .err > div {
    display: grid;
    gap: 6px;
    justify-items: start;
  }
  .err b {
    color: #fff;
  }
  .err span {
    font-size: 13px;
    color: var(--ink-2);
  }
  .row2 {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .lv {
    border: 0;
    margin: 0;
    padding: 12px;
    display: grid;
    gap: 8px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.04);
  }
  .lv legend {
    float: left;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
    margin-bottom: 4px;
  }
  .dropzone {
    display: grid;
    place-items: center;
    gap: 6px;
    padding: 40px 20px;
    border-radius: var(--r2);
    border: 2px dashed var(--line-2);
    color: var(--ac);
    cursor: pointer;
    text-align: center;
  }
  .dropzone b {
    color: #fff;
  }
</style>
