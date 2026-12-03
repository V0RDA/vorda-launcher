<script lang="ts">
  // OptiFine у сборки (владелец 03.12: «добавить везде»): Forge — мод, Minecraft без модов — «Minecraft + OptiFine»,
  // Fabric 1.14–1.20.4 — через OptiFabric, NeoForge/Quilt — честное «нельзя» с советом. Файл качает лаунчер игрока
  // с optifine.net (мы его не раздаём). Конфликты (Embeddium, Oculus…) не выключаем молча — спрашиваем.
  import Icon from '../icons/Icon.svelte';
  import Switch from './Switch.svelte';
  import { call, type OptiFineInfo } from '../bridge';
  import { toasts } from '../state/toasts.svelte';

  let { slug }: { slug: string } = $props();
  let st = $state<OptiFineInfo | null>(null);
  let busy = $state(false);
  let failed = $state<string | null>(null);
  $effect(() => {
    const s = slug;
    st = null;
    failed = null;
    void call('optifine_info', { slug: s })
      .then((x) => (st = x))
      .catch((e) => (failed = (e as Error).message));
  });

  const title = $derived(st?.mode === 'standalone' ? 'Minecraft + OptiFine' : st?.mode === 'optifabric' ? 'OptiFine через OptiFabric' : 'OptiFine');
  const shown = $derived(st?.installed ?? st?.available ?? null);
  const line = $derived.by(() => {
    if (!st) return '';
    if (st.mode === 'unsupported') return 'Для этого загрузчика OptiFine нет';
    if (st.enabled) return `Включён · ${st.installed?.title ?? ''}${st.offInContent ? ' · выключен во вкладке «Содержимое»' : ''}`;
    if (st.available) return `Можно включить · ${st.available.title}${st.available.preview ? ' (предварительная)' : ''}`;
    return 'Пока недоступен';
  });

  async function set(on: boolean, disableConflicts = false) {
    busy = true;
    try {
      const r = await call('optifine_set', { slug, on, disableConflicts });
      st = r;
      dispatchEvent(new CustomEvent('vorda:optifine', { detail: slug }));
      if (on && r.enabled) toasts.ok('OptiFine включён', r.mode === 'standalone' ? 'Соберётся при следующем запуске — шейдеры в настройках графики.' : 'Он уже в сборке. Шейдеры — в настройках графики игры.');
      else if (!on) toasts.ok('OptiFine выключен', r.disabled.length ? '' : 'Сборка как была.');
    } catch (e) {
      toasts.error('OptiFine не включился', (e as Error).message);
      void call('optifine_info', { slug }).then((x) => (st = x)).catch(() => {});
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel box of" class:on={st?.enabled}>
  <div class="hd">
    <span class="ic"><Icon name="sun" size={18} /></span>
    <div class="ht">
      <h2 class="lbl">OptiFine — графика и шейдеры</h2>
      {#if st}<p>{line}</p>{:else if failed}<p class="muted">{failed}</p>{:else}<p class="muted">Узнаём, какой OptiFine подходит…</p>{/if}
    </div>
  </div>

  {#if st}
    {#if st.mode === 'unsupported'}
      <p class="why">{st.reason}</p>
    {:else}
      <Switch
        checked={st.enabled}
        label={title}
        hint={shown ? `Версия ${shown.title}${shown.forge && st.mode === 'mod' ? ` · нужен ${shown.forge} или новее` : ''} · скачивается с optifine.net` : 'Скачивается с optifine.net'}
        disabled={busy || (!st.enabled && !st.available)}
        onchange={(v) => set(v)}
      />
      {#if busy}<p class="muted small">{st.enabled ? 'Выключаем…' : 'Скачиваем с optifine.net и проверяем сборку…'}</p>{/if}
      {#if st.conflicts.length && !st.enabled}
        <div class="warn" role="alert">
          <Icon name="alert" size={16} />
          <span>С OptiFine не уживаются: <b>{st.conflicts.map((c) => c.name).join(', ')}</b>. Выключим их (вернём, если выключишь OptiFine).</span>
          <button class="btn sm fx tight" disabled={busy || !st.available} onclick={() => set(true, true)}>Выключить их и включить OptiFine</button>
        </div>
      {:else if st.reason}
        <p class="why">{st.reason}</p>
      {/if}
      {#if st.disabled.length}
        <p class="muted small">Выключены ради OptiFine: {st.disabled.join(', ')}.</p>
      {/if}
      {#if st.note}<p class="muted small">{st.note}</p>{/if}
    {/if}
  {/if}
</section>

<style>
  .of {
    display: grid;
    gap: 12px;
    padding: 16px;
    align-content: start;
  }
  .of.on {
    border-color: rgba(120, 200, 255, 0.3);
  }
  .hd {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }
  .ic {
    display: grid;
    place-items: center;
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 11px;
    background: rgba(120, 200, 255, 0.12);
    color: #8fd0ff;
  }
  .ht {
    display: grid;
    gap: 3px;
  }
  .ht p,
  .why {
    font-size: 13px;
    color: var(--ink-2);
    line-height: 1.45;
  }
  .warn {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 13px;
  }
  .warn span {
    flex: 1 1 220px;
  }
</style>
