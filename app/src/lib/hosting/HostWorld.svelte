<script lang="ts">
  // Перенос своего мира с ПК на сервер 24/7: мир из сборки (ядро упаковывает его в .zip) или готовый .zip.
  // Части по 256 КБ уходят на сайт, агент на ВМ забирает мир и подменяет им мир сервера (прежний — в бэкап).
  // Сервер спит — мир заменится при следующем пробуждении (сайт держит его сутки).
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, WORLD_MAX, type HostServer, type WorldUpload } from '../bridge';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { packedSource, sendWorld, sizeText, zipSource, type UploadApi, type WorldSource } from './logic';

  let { s }: { s: HostServer } = $props();
  const packs = $derived(app.library.filter((i) => i.worlds.length > 0));
  // svelte-ignore state_referenced_locally
  let slug = $state(app.library.find((i) => i.worlds.length && i.version === s.minecraft)?.slug ?? app.library.find((i) => i.worlds.length)?.slug ?? '');
  const inst = $derived(packs.find((p) => p.slug === slug) ?? null);
  let world = $state('');
  $effect(() => {
    const w = inst?.worlds ?? [];
    if (!w.some((x) => x.id === untrack(() => world))) world = w[0]?.id ?? '';
  });
  const mismatch = $derived(!!inst && !!s.minecraft && inst.version !== s.minecraft);

  let phase = $state<'idle' | 'packing' | 'sending' | 'applying'>('idle');
  let sent = $state(0);
  let total = $state(0);
  let ctl: AbortController | null = null;
  let last = $state<WorldUpload | null>(null);
  let picker: HTMLInputElement | undefined = $state();

  async function loadLast() {
    last = await call('hosting_world_last', { id: s.id }).catch(() => null);
    if (last?.state === 'ready') phase = 'applying';
    else if (phase === 'applying') {
      phase = 'idle';
      if (last?.state === 'done') {
        sfx('ready');
        toasts.ok('Мир на сервере', `«${last.name}» перенесён. Прежний мир сервера сохранён в бэкап.`);
      }
    }
  }
  $effect(() => {
    void loadLast();
    const t = setInterval(() => phase === 'applying' && document.visibilityState === 'visible' && void loadLast(), 3000);
    return () => clearInterval(t);
  });

  const api: UploadApi = {
    begin: (a) => call('hosting_world_begin', { id: s.id, ...a }),
    part: (a) => call('hosting_world_part', { id: s.id, ...a }),
    finish: (a) => call('hosting_world_done', { id: s.id, ...a }),
    cancel: (a) => call('hosting_world_cancel', { id: s.id, ...a }),
  };

  async function send(src: WorldSource) {
    if (src.size > WORLD_MAX) {
      src.done?.();
      return toasts.error('Мир слишком большой', `Сейчас переносится мир до ${WORLD_MAX / 1024 / 1024} МБ в архиве. Этот — ${sizeText(src.size)}.`);
    }
    phase = 'sending';
    sent = 0;
    total = src.chunks;
    ctl = new AbortController();
    const r = await sendWorld(src, api, (a, b) => ((sent = a), (total = b)), ctl.signal);
    ctl = null;
    if (!r.ok) {
      phase = 'idle';
      if (!r.canceled) toasts.error('Мир не перенёсся', r.message);
      return;
    }
    last = r.upload;
    phase = 'applying';
    toasts.ok('Мир загружен', s.state === 'running' || s.state === 'starting' ? 'Сервер подменяет мир — это минута.' : 'Мир заменится, когда сервер проснётся.');
  }
  async function fromPack() {
    if (!inst || !world) return;
    const w = inst.worlds.find((x) => x.id === world);
    phase = 'packing';
    const p = await call('hosting_world_pack', { slug: inst.slug, world, name: w?.name ?? world }).catch((e) => String(e?.message ?? e));
    if (typeof p === 'string') {
      phase = 'idle';
      return toasts.error('Мир не упаковался', p);
    }
    await send(packedSource(p, (n) => call('hosting_world_chunk', { token: p.token, n }), () => void call('hosting_world_drop', { token: p.token })));
  }
  async function fromZip(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = '';
    if (!f) return;
    if (f.size > WORLD_MAX) return toasts.error('Мир слишком большой', `Сейчас переносится архив до ${WORLD_MAX / 1024 / 1024} МБ.`);
    phase = 'packing';
    const src = await zipSource(f);
    if (typeof src === 'string') {
      phase = 'idle';
      return toasts.error('Этот файл не подходит', src);
    }
    await send(src);
  }
  const pct = $derived(total ? Math.round((sent / total) * 100) : 0);
</script>

<div class="hw">
  <div class="panel card">
    <h2 class="lbl">Мир из сборки на этом ПК</h2>
    {#if !packs.length}
      <p class="muted">В установленных сборках нет миров. Создай мир в игре — или выбери готовый .zip ниже.</p>
    {:else}
      <div class="pick">
        <label>
          <span class="muted small">Сборка</span>
          <select class="input" bind:value={slug} disabled={phase !== 'idle'}>
            {#each packs as p (p.slug)}<option value={p.slug}>{p.name} · {p.version}</option>{/each}
          </select>
        </label>
        <label>
          <span class="muted small">Мир</span>
          <select class="input" bind:value={world} disabled={phase !== 'idle'}>
            {#each inst?.worlds ?? [] as w (w.id)}<option value={w.id}>{w.name}</option>{/each}
          </select>
        </label>
      </div>
      {#if mismatch}<p class="warn small"><Icon name="alert" size={14} />Сборка на Minecraft {inst?.version}, а сервер — на {s.minecraft}. Мир со старшей версии на младшей может не открыться.</p>{/if}
      <button class="btn primary fx" disabled={phase !== 'idle' || !world} onclick={fromPack}><Icon name="upload" size={18} />Перенести на сервер</button>
    {/if}
  </div>

  <div class="panel card">
    <h2 class="lbl">Архив с другого хостинга</h2>
    <p class="muted small">.zip с папкой мира (внутри — level.dat), до {WORLD_MAX / 1024 / 1024} МБ.</p>
    <button class="btn fx" disabled={phase !== 'idle'} onclick={() => picker?.click()}><Icon name="folder" size={18} />Выбрать .zip</button>
    <input type="file" hidden accept=".zip,application/zip" bind:this={picker} onchange={fromZip} />
  </div>

  {#if phase !== 'idle' || last}
    <div class="panel card st" aria-live="polite">
      {#if phase === 'packing'}
        <b>Упаковываем мир…</b>
        <span class="bar"><i style:transform="scaleX(0.08)"></i></span>
      {:else if phase === 'sending'}
        <b>Отправляем: {pct}%</b>
        <span class="bar"><i style:transform="scaleX({sent / Math.max(1, total)})"></i></span>
        <div class="row">
          <span class="muted small">Часть {sent} из {total}. Не закрывай лаунчер, пока идёт отправка.</span>
          <button class="btn sm ghost fx" onclick={() => ctl?.abort()}>Отменить</button>
        </div>
      {:else if phase === 'applying'}
        <b>{s.state === 'sleeping' ? 'Мир ждёт пробуждения сервера' : 'Сервер подменяет мир…'}</b>
        <span class="muted small">«{last?.name}» · {sizeText(last?.size ?? 0)}. Прежний мир сервера уйдёт в бэкап на сервере.</span>
      {:else if last}
        <b>Последний перенос: «{last.name}»</b>
        <span class="muted small">
          {last.state === 'done' ? 'Готово — мир на сервере.' : last.state === 'failed' ? 'Не получилось — попробуй ещё раз.' : last.state === 'open' ? 'Отправка прервалась — начни заново.' : 'Устарел — начни заново.'}
          {sizeText(last.size)}
        </span>
      {/if}
    </div>
  {/if}

  <p class="muted small note">Мир на сервере заменится целиком. Прежний мир сервер сохраняет в бэкап. Перед переносом выйди из этого мира в игре.</p>
</div>

<style>
  .hw {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    align-items: start;
  }
  @media (max-width: 900px) {
    .hw {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .card {
    display: grid;
    gap: 10px;
    padding: 16px;
  }
  .card > .btn {
    justify-self: start;
  }
  .pick {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  label {
    display: grid;
    gap: 4px;
  }
  select.input {
    height: 40px;
    color: var(--ink);
  }
  select option {
    background: var(--bg-3);
  }
  .st,
  .note {
    grid-column: 1 / -1;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .small {
    font-size: 12.5px;
  }
  .warn {
    display: flex;
    gap: 6px;
    color: var(--warn);
  }
</style>
