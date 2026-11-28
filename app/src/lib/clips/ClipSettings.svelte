<script lang="ts">
  // Настройки Киноленты: запись в игре, какие события ловить, качество, приватность, место.
  import Sheet from '../components/Sheet.svelte';
  import Switch from '../components/Switch.svelte';
  import { toasts } from '../state/toasts.svelte';
  import type { ClipsApi, ClipsEvents, ClipsSettings, ClipsStatus } from '../bridge/clips';
  import { usage } from './logic';

  let { api, settings, status, onclose, onchange }: { api: ClipsApi; settings: ClipsSettings; status: ClipsStatus | null; onclose: () => void; onchange: (s: ClipsSettings) => void } = $props();

  const EVENTS: [keyof ClipsEvents, string, string][] = [
    ['boss', 'Боссы', 'Варден, Иссушитель, Эндер-дракон, древний страж'],
    ['rareKill', 'Редкие мобы', 'Разоритель, вызыватель, брут пиглинов, вихрь'],
    ['death', 'Эпичные смерти', 'Падение с 20+ блоков, лава, бой с боссом'],
    ['find', 'Первые находки', 'Алмазы и древние обломки — один раз на мир'],
    ['advancement', 'Испытания', 'Редкие достижения с рамкой «испытание»'],
    ['record', 'Рекорды', 'Мини-игры и испытания VORDA'],
  ];
  const LIMITS = [512, 1024, 2048, 5120, 10240];

  async function patch(p: Parameters<ClipsApi['settings']>[0]) {
    try {
      onchange(await api.settings(p));
    } catch (e) {
      toasts.error('Настройка не сохранилась', (e as Error).message);
    }
  }
  const use = $derived(status ? usage(status.usedBytes, status.limitBytes) : null);
</script>

<Sheet title="Кинолента" {onclose}>
  <div class="st">
    <Switch checked={settings.enabled} label="Записывать моменты в игре" hint="Последние 30 секунд мира" onchange={(v) => patch({ enabled: v })} />
    <p class="muted small">Нужен VORDA Nexus в сборке. «Сохранить момент» в игре — клавиша F8. Изменения — со следующего запуска игры.</p>

    <h3 class="lbl">Что ловить автоматически</h3>
    {#each EVENTS as [key, label, hint] (key)}
      <Switch checked={settings.events[key]} {label} {hint} disabled={!settings.enabled} onchange={(v) => patch({ events: { [key]: v } })} />
    {/each}

    <h3 class="lbl">Приватность</h3>
    <Switch checked={settings.blurNames} label="Размывать ники других игроков" hint="Чат, табло и HUD в запись не попадают вообще" onchange={(v) => patch({ blurNames: v })} />
    <Switch checked={settings.invite} label="Ссылка-приглашение на роликах" hint="Иначе внизу ролика просто playvorda.ru" onchange={(v) => patch({ invite: v })} />

    <h3 class="lbl">Качество записи</h3>
    <span class="seg" role="radiogroup" aria-label="Качество записи">
      {#each [['auto', 'Авто'], ['720', '720p'], ['1080', '1080p']] as [id, label] (id)}
        <button role="radio" aria-checked={settings.quality === id} class:on={settings.quality === id} onclick={() => patch({ quality: id as ClipsSettings['quality'] })}>{label}</button>
      {/each}
    </span>

    <h3 class="lbl">Место на диске</h3>
    <span class="seg" role="radiogroup" aria-label="Лимит места">
      {#each LIMITS as mb (mb)}
        <button role="radio" aria-checked={settings.limitMb === mb} class:on={settings.limitMb === mb} onclick={() => patch({ limitMb: mb })}>{mb < 1024 ? `${mb} МБ` : `${mb / 1024} ГБ`}</button>
      {/each}
    </span>
    {#if use}
      <div class="bar" role="meter" aria-valuenow={Math.round(use.share * 100)} aria-valuemin="0" aria-valuemax="100" aria-label="Занято места"><i style:transform="scaleX({use.share})"></i></div>
      <p class="muted small">{use.text}. Когда места не хватает, старые моменты удаляются сами — кроме избранных. Всё хранится только на этом ПК.</p>
    {/if}

    {#if status}
      <p class="muted small tech">{status.ready ? `Кодировщик: ${status.encoder} · ${status.ffmpegVersion ?? 'ffmpeg'}` : status.reason}</p>
    {/if}
  </div>
</Sheet>

<style>
  .st {
    display: grid;
    gap: 12px;
  }
  .lbl {
    margin-top: 8px;
  }
  .small {
    font-size: 12px;
  }
  .seg {
    display: inline-flex;
    flex-wrap: wrap;
    width: max-content;
    max-width: 100%;
    padding: 2px;
    border-radius: 10px;
    background: var(--fill);
  }
  .seg button {
    padding: 6px 12px;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .seg button.on {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--fill);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
  }
  .tech {
    font-family: var(--f-mono);
    font-size: 11px;
    word-break: break-word;
  }
</style>
