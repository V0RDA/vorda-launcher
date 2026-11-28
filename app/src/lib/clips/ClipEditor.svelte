<script lang="ts">
  // Монтаж ролика 9:16: подпись, бит, длина, размытие ников, ссылка-приглашение → «Собрать ролик» → «Поделиться».
  import Sheet from '../components/Sheet.svelte';
  import Switch from '../components/Switch.svelte';
  import Icon from '../icons/Icon.svelte';
  import { toasts } from '../state/toasts.svelte';
  import type { BeatStyle, ClipsApi, ClipsSettings, MomentItem } from '../bridge/clips';
  import { KIND, STYLES, bytes, cleanCaption, footerText, validInvite, when } from './logic';

  let { item, api, settings, onclose, onchange }: { item: MomentItem; api: ClipsApi; settings: ClipsSettings; onclose: () => void; onchange: (i: MomentItem) => void } = $props();

  // Начальные значения из настроек и карточки — дальше игрок правит их сам.
  // svelte-ignore state_referenced_locally
  let caption = $state(item.rendered?.caption ?? item.caption);
  // svelte-ignore state_referenced_locally
  let style = $state<BeatStyle>(settings.style);
  // svelte-ignore state_referenced_locally
  let length = $state(settings.length);
  // svelte-ignore state_referenced_locally
  let blur = $state(settings.blurNames);
  // svelte-ignore state_referenced_locally
  let invite = $state(settings.invite);
  // svelte-ignore state_referenced_locally
  let fullHd = $state(settings.fullHd);
  let code = $state<string | null>(null);
  let busy = $state(false);
  let progress = $state(0);
  let poster = $state<string | null>(null);
  let video = $state<string | null>(null);

  const kind = $derived(KIND[item.type]);
  const ready = $derived(!!item.rendered);

  $effect(() => {
    let url: string | null = null;
    api.media(item.id, 'thumb').then((u) => (poster = url = u)).catch(() => (poster = null));
    return () => url && URL.revokeObjectURL(url);
  });

  $effect(() => {
    if (!item.rendered) return;
    let url: string | null = null;
    // Перечитываем ролик после каждой сборки (at меняется).
    void item.rendered.at;
    api.media(item.id, 'video').then((u) => (video = url = u)).catch(() => (video = null));
    return () => {
      if (url) URL.revokeObjectURL(url);
      video = null;
    };
  });

  $effect(() => {
    if (invite && code === null) api.latestInvite().then((c) => (code = c ?? ''));
  });

  $effect(() => {
    let off: (() => void) | undefined;
    api.onProgress((p) => {
      if (p.id === item.id) progress = p.progress;
    }).then((f) => (off = f));
    return () => off?.();
  });

  async function build() {
    busy = true;
    progress = 0;
    try {
      const next = await api.render(item.id, {
        caption: cleanCaption(caption) || undefined,
        style,
        length,
        blurNames: blur,
        fullHd,
        inviteCode: invite && validInvite(code) ? code : null,
      });
      onchange(next);
      toasts.ok('Ролик готов', `${next.rendered?.seconds.toFixed(0)} с · ${bytes(next.rendered?.bytes ?? 0)} — можно делиться`);
    } catch (e) {
      const m = (e as Error).message;
      if (m !== 'Отменено.') toasts.error('Ролик не собрался', m);
    } finally {
      busy = false;
    }
  }

  async function act(what: 'save' | 'reveal' | 'copy') {
    try {
      if (what === 'save') {
        const path = await api.exportClip(item.id);
        toasts.ok('Ролик сохранён', path, { label: 'Показать', run: () => void api.reveal(item.id) });
      } else if (what === 'reveal') {
        await api.reveal(item.id);
      } else {
        await api.copy(item.id);
        toasts.ok('Ролик скопирован', 'Вставь его в TikTok, VK или Telegram — Ctrl+V');
      }
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    }
  }
</script>

<Sheet title="Монтаж ролика" width={560} {onclose}>
  <div class="ed">
    <div class="stage" aria-label="Предпросмотр ролика 9:16">
      {#if video}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src={video} poster={poster ?? undefined} controls loop playsinline></video>
      {:else}
        <div class="mock" style:background-image={poster ? `url(${poster})` : undefined}>
          <span class="cap">{cleanCaption(caption) || item.caption}</span>
          <span class="mark"><b>VORDA</b><small>{footerText(invite ? code : null)}</small></span>
          {#if busy}<span class="prog" role="progressbar" aria-valuenow={Math.round(progress * 100)} aria-valuemin="0" aria-valuemax="100"><i style:transform="scaleX({progress})"></i></span>{/if}
        </div>
      {/if}
    </div>

    <div class="side">
      <div class="meta">
        <span class="badge t-{kind.tone}"><Icon name={kind.icon} size={14} />{kind.label}</span>
        <span class="muted small">{when(item.at)} · {item.pack} · MC {item.minecraft}</span>
      </div>

      <label class="field">
        <span class="lbl">Подпись</span>
        <input type="text" maxlength="60" bind:value={caption} placeholder={item.caption} disabled={busy} />
      </label>

      <div class="field">
        <span class="lbl">Бит VORDA</span>
        <span class="seg" role="radiogroup" aria-label="Бит">
          {#each STYLES as s (s.id)}
            <button role="radio" aria-checked={style === s.id} class:on={style === s.id} title={s.hint} disabled={busy} onclick={() => (style = s.id)}>{s.label}</button>
          {/each}
        </span>
      </div>

      <label class="field">
        <span class="lbl">Длина · {length} с</span>
        <input type="range" min="6" max="24" step="1" bind:value={length} disabled={busy} />
      </label>

      <Switch bind:checked={blur} label="Размывать ники других игроков" disabled={busy} />
      <Switch bind:checked={invite} label="Ссылка-приглашение на ролике" hint={invite ? (validInvite(code) ? footerText(code) : 'Нет живой ссылки — создай её: Друзья → «Позвать по ссылке»') : 'Внизу будет просто playvorda.ru'} disabled={busy} />
      <Switch bind:checked={fullHd} label="1080 × 1920" hint={fullHd ? 'Лучшее качество для TikTok и VK' : '720 × 1280 — меньше файл'} disabled={busy} />

      {#if busy}
        <button class="btn fx" onclick={() => api.cancel(item.id)}><Icon name="x" size={16} />Отменить · {Math.round(progress * 100)}%</button>
      {:else}
        <button class="btn primary fx" onclick={build} disabled={!item.hasRaw}><Icon name="wand" size={18} />{ready ? 'Собрать заново' : 'Собрать ролик'}</button>
        {#if !item.hasRaw}<span class="muted small">Запись этого момента удалена — собрать не из чего.</span>{/if}
      {/if}

      {#if ready && !busy}
        <div class="share" role="group" aria-label="Поделиться">
          <button class="btn sm fx" onclick={() => act('save')}><Icon name="download" size={16} />Сохранить</button>
          <button class="btn sm fx" onclick={() => act('reveal')}><Icon name="folder" size={16} />Открыть папку</button>
          <button class="btn sm fx" onclick={() => act('copy')}><Icon name="copy" size={16} />Скопировать</button>
        </div>
      {/if}

      <p class="muted small privacy"><Icon name="shield" size={14} />Ролик собирается на твоём ПК. В сеть ничего не уходит, пока ты сам его не отправишь.</p>
    </div>
  </div>
</Sheet>

<style>
  .ed {
    display: grid;
    grid-template-columns: 200px 1fr;
    gap: 18px;
    align-items: start;
  }
  .stage {
    position: sticky;
    top: 0;
    aspect-ratio: 9 / 16;
    border-radius: var(--r2);
    overflow: hidden;
    background: var(--bg-3);
  }
  video,
  .mock {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .mock {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    align-items: center;
    padding: 22px 10px 18px;
    background-size: cover;
    background-position: center;
    text-align: center;
  }
  .cap {
    font-family: var(--f-disp);
    font-weight: 800;
    font-size: 15px;
    line-height: 1.25;
    color: #fff;
    text-shadow: 0 2px 6px rgb(0 0 0 / 0.7);
  }
  .mark {
    display: grid;
    gap: 2px;
    color: #fff;
    text-shadow: 0 1px 4px rgb(0 0 0 / 0.6);
  }
  .mark b {
    font-family: var(--f-disp);
    font-size: 14px;
    letter-spacing: 0.12em;
  }
  .mark small {
    font-size: 9px;
    opacity: 0.85;
  }
  .prog {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 6px;
    height: 4px;
    border-radius: 2px;
    background: rgb(255 255 255 / 0.2);
    overflow: hidden;
  }
  .prog i {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
    transition: transform 0.2s linear;
  }
  .side {
    display: grid;
    gap: 14px;
  }
  .meta {
    display: grid;
    gap: 6px;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    width: max-content;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 750;
    background: var(--fill);
  }
  .t-warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .t-danger {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .t-ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .t-accent {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .field {
    display: grid;
    gap: 8px;
  }
  input[type='text'] {
    height: 40px;
    padding: 0 12px;
    border-radius: var(--r1);
    background: var(--fill);
    color: var(--ink);
    border: 1px solid var(--line);
  }
  input[type='range'] {
    accent-color: var(--ac);
  }
  .seg {
    display: inline-flex;
    width: max-content;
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
  .share {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .small {
    font-size: 12px;
  }
  .privacy {
    display: flex;
    gap: 6px;
    align-items: flex-start;
  }
  @media (max-width: 720px) {
    .ed {
      grid-template-columns: 1fr;
    }
    .stage {
      position: static;
      max-width: 220px;
      margin: 0 auto;
    }
  }
</style>
