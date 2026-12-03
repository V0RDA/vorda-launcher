<script lang="ts">
  // OptiFine в поиске модов (владелец 03.12: «чтобы прям здесь можно было найти OptiFine и добавить»). Его нет ни на
  // Modrinth, ни на CurseForge — поиск находил только моды «про OptiFine». Эта карточка встаёт первой на запрос
  // «optifine»/«оптифайн». У готовой сборки (slug) «Добавить» включает OptiFine сразу (optifine_set — то же, что
  // карточка в настройках сборки); в конструкторе — отмечает его, и он включится сразу после создания сборки.
  import Icon from '../icons/Icon.svelte';
  import { call, type OptiFineInfo, type OptiFineVersion } from '../bridge';
  import type { ContentTarget } from '../bridge/content';
  import { toasts } from '../state/toasts.svelte';

  let {
    target = null,
    slug = null,
    picked = false,
    onpick,
  }: {
    target?: ContentTarget | null;
    slug?: string | null;
    /** конструктор: OptiFine уже отмечен */
    picked?: boolean;
    /** конструктор: отметить/снять (без slug) */
    onpick?: (on: boolean) => void;
  } = $props();

  type Mode = OptiFineInfo['mode'];
  /** Как OptiFine встанет на этот загрузчик — те же правила, что в ядре (optifine.rs) */
  function modeOf(t: ContentTarget | null): Mode | null {
    if (!t) return null;
    const l = t.loader;
    if (l === 'forge') return 'mod';
    if (l === 'vanilla' || l === 'minecraft' || !l) return 'standalone';
    if (l === 'fabric') {
      const m = /^1\.(\d+)(?:\.(\d+))?/.exec(t.minecraft);
      const minor = m ? Number(m[1]) : 99, patch = m?.[2] ? Number(m[2]) : 0;
      return minor >= 14 && (minor < 20 || (minor === 20 && patch <= 4)) ? 'optifabric' : 'unsupported';
    }
    return 'unsupported';
  }

  let info = $state<OptiFineInfo | null>(null);
  let versions = $state<OptiFineVersion[] | null>(null);
  let busy = $state(false);
  let err = $state<string | null>(null);
  $effect(() => {
    const s = slug, mc = target?.minecraft;
    info = null;
    versions = null;
    err = null;
    if (s) void call('optifine_info', { slug: s }).then((x) => (info = x)).catch((e) => (err = (e as Error).message));
    else if (mc) void call('optifine_versions', { minecraft: mc }).then((v) => (versions = v)).catch(() => (versions = []));
  });

  const mode = $derived<Mode | null>(info?.mode ?? modeOf(target));
  const best = $derived(info ? (info.installed ?? info.available) : (versions?.find((v) => !v.preview) ?? versions?.[0] ?? null));
  const on = $derived(info ? info.enabled : picked);
  const loading = $derived(slug ? !info && !err : !!target?.minecraft && versions === null);
  /** почему добавить нельзя ('' — можно) */
  const why = $derived.by(() => {
    if (err) return err;
    if (mode === 'unsupported') return info?.reason || (target?.loader === 'fabric' ? 'Для Fabric этой версии OptiFabric нет — возьми Sodium + Iris: быстрее и с шейдерами.' : 'NeoForge и Quilt OptiFine не поддерживают — возьми Embeddium/Sodium + Iris.');
    if (!loading && !best) return `Для Minecraft ${target?.minecraft ?? ''} OptiFine нет.`;
    if (info && !info.enabled && info.reason && !info.conflicts.length) return info.reason;
    return '';
  });
  const conflicts = $derived(info && !info.enabled ? info.conflicts : []);
  const line = $derived(
    mode === 'standalone'
      ? 'Minecraft + OptiFine: больше FPS, зум, шейдеры, настройки графики.'
      : mode === 'optifabric'
        ? 'Через OptiFabric (добавим сами). Не уживается с Sodium и Iris.'
        : 'Больше FPS, зум, шейдеры и тонкие настройки графики.',
  );

  async function add(disableConflicts = false) {
    if (!slug) {
      onpick?.(!picked);
      return;
    }
    busy = true;
    try {
      const r = await call('optifine_set', { slug, on: !info?.enabled, disableConflicts });
      info = r;
      dispatchEvent(new CustomEvent('vorda:optifine', { detail: slug }));
      if (r.enabled) toasts.ok('OptiFine в сборке', r.mode === 'standalone' ? 'Соберётся при следующем запуске. Шейдеры — в настройках графики игры.' : 'Шейдеры — в настройках графики игры.');
      else if (!r.reason) toasts.ok('OptiFine убран', r.disabled.length ? '' : 'Сборка как была.');
    } catch (e) {
      toasts.error('OptiFine не включился', (e as Error).message);
    } finally {
      busy = false;
    }
  }
</script>

<article class="card" class:added={on}>
  <div class="open">
    <span class="ico" aria-hidden="true"><span class="of">OF</span></span>
    <span class="txt">
      <b class="t">OptiFine</b>
      <span class="by">sp614x · optifine.net</span>
      <span class="sum">{line}</span>
    </span>
  </div>
  <div class="meta">
    <span title="Версия OptiFine"><Icon name="sparkles" size={13} />{loading ? 'ищем версию…' : best ? `${best.title}${best.preview ? ' (предварительная)' : ''}` : '—'}</span>
    {#if best?.forge && mode === 'mod'}<span class="mono" title="Нужная версия Forge">{best.forge}+</span>{/if}
  </div>
  <div class="foot">
    <div class="tags">
      {#if why}<span class="tag bad">Не подходит</span>{:else if !loading}<span class="tag ok">Подходит</span>{/if}
      <span class="tag">{mode === 'standalone' ? 'Без модов' : mode === 'optifabric' ? 'Fabric' : 'Forge'}</span>
    </div>
    <button class="btn sm act {on ? 'ghost' : ''} fx tight" disabled={busy || loading || (!!why && !on) || (!slug && !onpick)} title={why || (!slug && !onpick ? 'Включается в настройках сборки' : undefined)} onclick={() => add()}>
      <Icon name={on ? 'check' : 'plus'} size={15} />{busy ? 'Скачиваем…' : on ? (slug ? 'Убрать' : 'В списке') : 'Добавить'}
    </button>
  </div>
  {#if conflicts.length}
    <p class="why warn">С OptiFine не уживаются: <b>{conflicts.map((c) => c.name).join(', ')}</b>.
      <button class="lnk" disabled={busy} onclick={() => add(true)}>Выключить их и добавить</button></p>
  {:else if why}
    <p class="why">{why}</p>
  {:else}
    <p class="note">Скачивается с optifine.net на твоём ПК — мы файл не раздаём.</p>
  {/if}
</article>

<style>
  .card {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--glass-solid);
    border: 1px solid color-mix(in srgb, var(--ac) 35%, var(--line));
    contain: content;
  }
  .card.added {
    border-color: var(--ac-line);
  }
  .open {
    display: flex;
    gap: 12px;
    min-width: 0;
  }
  .ico {
    flex: none;
    width: 64px;
    height: 64px;
    border-radius: var(--r1);
    display: grid;
    place-items: center;
    background: linear-gradient(145deg, #3a2a10, #1b1308);
    box-shadow: inset 0 0 0 2px rgba(255, 196, 80, 0.35);
  }
  .of {
    font: 900 24px/1 var(--font-mono, monospace);
    letter-spacing: 1px;
    color: #ffc650;
    text-shadow: 2px 2px 0 #7a4a00;
  }
  .txt {
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .t {
    font-size: 15px;
    font-weight: 800;
  }
  .by {
    font-size: 12px;
    color: var(--ink-3);
  }
  .sum {
    font-size: 13px;
    color: var(--ink-2);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .meta span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .tags {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .why,
  .note {
    margin: 0;
    font-size: 12px;
    color: var(--ink-3);
  }
  .why {
    color: var(--warn);
  }
  .why.warn b {
    color: var(--ink);
  }
  .lnk {
    color: var(--ac);
    font-weight: 700;
    text-decoration: underline;
    margin-left: 4px;
  }
</style>
