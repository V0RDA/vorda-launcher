<script lang="ts">
  // Строка OptiFine во вкладке «Содержимое» (03.12, владелец: «добавил шейдеры + OptiFine — его нет ни тут, ни в
  // папке»). У «Minecraft + OptiFine» его и не должно быть в mods — лаунчер встраивает его в игру при запуске; на Forge
  // и Fabric он лежит в mods. Строка говорит, как он стоит, — или почему его нет, когда шейдерам он нужен, с кнопкой.
  import Icon from '../icons/Icon.svelte';
  import { call, type OptiFineInfo } from '../bridge';
  import { toasts } from '../state/toasts.svelte';

  let {
    slug,
    /** шейдеры в сборке есть, а Iris/Oculus нет — им нужен OptiFine */
    needed = false,
    /** меняется, когда содержимое сборки перечитали */
    tick = 0,
  }: { slug: string; needed?: boolean; tick?: number } = $props();

  let st = $state<OptiFineInfo | null>(null);
  let busy = $state(false);
  // включили/выключили в каталоге или в настройках сборки — перечитать
  let bump = $state(0);
  $effect(() => {
    const on = (e: Event) => { if ((e as CustomEvent).detail === slug) bump++; };
    addEventListener('vorda:optifine', on);
    return () => removeEventListener('vorda:optifine', on);
  });
  $effect(() => {
    void tick, bump;
    const s = slug;
    void call('optifine_info', { slug: s }).then((x) => (st = x)).catch(() => (st = null));
  });

  const show = $derived(!!st && (st.enabled || (needed && st.mode !== 'unsupported')));
  const text = $derived.by(() => {
    if (!st) return '';
    const v = st.installed?.title ?? st.available?.title ?? '';
    if (st.enabled && st.mode === 'standalone') return `OptiFine ${v} встроен в игру — в папке mods его нет, так и задумано. Шейдеры — в настройках графики игры.`;
    if (st.enabled && st.offInContent) return `OptiFine ${v} включён в настройках, но его файл выключен в списке модов — шейдеры работать не будут.`;
    if (st.enabled) return `OptiFine ${v} в сборке${st.mode === 'optifabric' ? ' (через OptiFabric)' : ''}. Шейдеры — в настройках графики игры.`;
    return `Шейдерам нужен OptiFine — он не включён${st.reason ? `: ${st.reason}` : '.'}`;
  });

  async function enable(disableConflicts = false) {
    busy = true;
    try {
      const r = await call('optifine_set', { slug, on: true, disableConflicts });
      st = r;
      if (r.enabled) toasts.ok('OptiFine включён', 'Шейдеры заработают при следующем запуске.');
    } catch (e) {
      toasts.error('OptiFine не включился', (e as Error).message);
    } finally {
      busy = false;
    }
  }
</script>

{#if show && st}
  <div class="of" class:warn={!st.enabled || st.offInContent} role="status">
    <span class="ic" aria-hidden="true">OF</span>
    <span class="tx">{text}</span>
    {#if !st.enabled}
      {#if st.conflicts.length}
        <button class="btn sm fx tight" disabled={busy} onclick={() => enable(true)}>{busy ? 'Скачиваем…' : `Выключить ${st.conflicts.map((c) => c.name).join(', ')} и включить`}</button>
      {:else}
        <button class="btn sm primary fx tight" disabled={busy || !st.available} onclick={() => enable()}><Icon name="plus" size={14} />{busy ? 'Скачиваем…' : 'Включить OptiFine'}</button>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .of {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    margin-bottom: 12px;
    border-radius: var(--r2);
    background: var(--glass-solid);
    border: 1px solid color-mix(in srgb, #ffc650 30%, var(--line));
    font-size: 13px;
  }
  .of.warn {
    border-color: color-mix(in srgb, var(--warn) 55%, var(--line));
  }
  .ic {
    flex: none;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    background: linear-gradient(145deg, #3a2a10, #1b1308);
    color: #ffc650;
    font: 900 12px/1 var(--font-mono, monospace);
  }
  .tx {
    flex: 1;
    min-width: 0;
    color: var(--ink-2);
  }
</style>
