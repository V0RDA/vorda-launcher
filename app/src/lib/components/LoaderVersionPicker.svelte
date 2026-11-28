<script lang="ts">
  // Версия загрузчика: список от ядра (рекомендуемая / последняя / бета), по умолчанию — рекомендуемая,
  // бета за переключателем, поиск по номеру. Без сети — понятный текст и только рекомендуемая.
  import Icon from '../icons/Icon.svelte';
  import { call, type Loader, type LoaderVersion } from '../bridge';
  import { betaCount, defaultVersion, versionLabel, visibleVersions } from '../logic/loaderVersions';

  let {
    minecraft,
    loader,
    value = $bindable(null),
    current = null,
    disabled = false,
    status = $bindable('loading'),
    onchange,
  }: {
    minecraft: string;
    loader: Exclude<Loader, 'Vanilla'>;
    value: string | null;
    /** Текущая версия сборки — показываем в списке, даже если её там нет */
    current?: string | null;
    disabled?: boolean;
    status?: 'loading' | 'ready' | 'failed' | 'none';
    onchange?: (v: string) => void;
  } = $props();

  let list = $state<LoaderVersion[] | null>(null);
  let failed = $state<string | null>(null);
  let beta = $state(false);
  let query = $state('');

  $effect(() => {
    const mc = minecraft;
    const l = loader;
    list = null;
    failed = null;
    status = 'loading';
    void call('loader_version_list', { minecraft: mc, loader: l })
      .then((r) => {
        if (mc !== minecraft || l !== loader) return;
        // Текущая версия сборки могла пропасть из списка ядра — добавим, чтобы её было видно
        if (current && !r.some((v) => v.id === current)) r = [...r, { id: current, recommended: false, latest: false, stable: !/beta|alpha|rc/i.test(current) }];
        list = r;
        status = r.length ? 'ready' : 'none';
        if (!value || !r.some((v) => v.id === value)) value = current ?? defaultVersion(r);
      })
      .catch((e) => {
        failed = (e as Error).message;
        list = [];
        value = null;
        status = 'failed';
      });
  });

  const shown = $derived(list ? visibleVersions(list, { beta, query }, value) : []);
  const betas = $derived(list ? betaCount(list) : 0);
  const rec = $derived(list ? defaultVersion(list) : null);
</script>

<div class="lvp">
  {#if list === null}
    <p class="muted small"><span class="spin"></span>Узнаём версии {loader} для Minecraft {minecraft}…</p>
  {:else if failed}
    <p class="warn small" role="alert"><Icon name="alert" size={14} />Не удалось получить список версий {loader} — нет связи с сервером. Возьмём рекомендуемую, сменить можно позже в настройках сборки.</p>
  {:else if list.length === 0}
    <p class="warn small" role="alert"><Icon name="alert" size={14} />Для Minecraft {minecraft} нет {loader}. Выбери другую версию игры или другой загрузчик.</p>
  {:else}
    {#if list.length > 6}
      <label class="q"><Icon name="search" size={15} /><input bind:value={query} placeholder="Найти версию" aria-label="Поиск версии {loader}" {disabled} /></label>
    {/if}
    <select class="input mono" bind:value aria-label="Версия {loader}" {disabled} onchange={() => value && onchange?.(value)}>
      {#each shown as v (v.id)}<option value={v.id}>{versionLabel(v)}</option>{/each}
    </select>
    {#if shown.length === 0}<p class="muted small">Ничего не нашлось по «{query}».</p>{/if}
    {#if betas}
      <label class="beta"><input type="checkbox" bind:checked={beta} {disabled} />Показать бета-версии ({betas})</label>
    {/if}
    {#if value && value !== rec}<p class="muted small">Рекомендуемая — {rec}</p>{/if}
  {/if}
</div>

<style>
  .lvp {
    display: grid;
    gap: 8px;
  }
  select.input {
    background-color: rgba(20, 21, 28, 0.9);
  }
  .q {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 10px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--ink-3);
  }
  .q input {
    flex: 1;
    border: 0;
    background: none;
    height: 100%;
    min-width: 0;
  }
  .beta {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 12.5px;
    color: var(--ink-3);
    cursor: pointer;
  }
  .beta input {
    accent-color: var(--ac);
  }
  .small {
    font-size: 12.5px;
  }
  .warn {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    color: var(--warn);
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
