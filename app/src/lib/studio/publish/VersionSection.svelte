<script lang="ts">
  // Версия и изменения: что поменялось с прошлой версии (по описи модов и конфигов), номер, список изменений, откат.
  import { untrack } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api } from './api';
  import { duoSaved } from '../duo/hook';
  import type { Overview } from './types';
  import { dateRu, filesByCategory, validVersion } from './logic';

  // guest — Студия вдвоём: номер и «что нового» правит, фиксирует версию и откатывает только хозяин
  let { slug, o, guest = false, onchange }: { slug: string; o: Overview; guest?: boolean; onchange: () => void } = $props();

  const h = $derived(o.hint);
  let version = $state(untrack(() => o.state.versionDraft || (o.hint.suggest === 'patch' ? o.hint.patch : o.hint.suggest === 'minor' ? o.hint.minor : o.hint.major)));
  let changelog = $state(untrack(() => o.state.changelogDraft || o.changelogSuggestion));
  let busy = $state(false);
  let confirm = $state<string | null>(null);
  const ch = $derived(o.changes);
  // Файлы — по-русски по категориям: «Настройки модов: изменено 2, добавлено 1», пути мелким серым
  const cats = $derived(filesByCategory(ch));
  const count = (fs: { sign: string }[], sign: string, word: string) => {
    const n = fs.filter((f) => f.sign === sign).length;
    return n ? `${word} ${n}` : '';
  };
  const catLine = (fs: { sign: string }[]) => [count(fs, '~', 'изменено'), count(fs, '+', 'добавлено'), count(fs, '−', 'убрано')].filter(Boolean).join(', ');
  let openCat = $state<string | null>(null);
  // список версий: последние 5 на виду, остальные — по кнопке
  let allReleases = $state(false);
  const releases = $derived([...o.state.releases].reverse());
  const unchanged = $derived(!!o.lastRelease && o.lastRelease.fingerprint === o.fingerprint);

  async function draft() {
    try {
      await api.save(slug, { versionDraft: version.trim(), changelogDraft: changelog });
      duoSaved(slug, 'publish');
    } catch (e) {
      toasts.error('Не сохранилось', (e as Error).message);
    }
  }

  async function release() {
    if (!validVersion(version)) {
      toasts.error('Номер версии', 'Цифры через точку, например 1.3.0');
      return;
    }
    busy = true;
    try {
      const r = await api.release(slug, version.trim(), changelog);
      toasts.ok(`Версия ${r.version} зафиксирована`, r.snapshotId ? 'Снимок в Машине времени — к ней можно откатиться' : 'Снимок не сделан: откатиться к ней будет нельзя');
      onchange();
    } catch (e) {
      toasts.error('Версия не зафиксирована', (e as Error).message);
    } finally {
      busy = false;
    }
  }

  async function rollback(v: string) {
    if (confirm !== v) {
      confirm = v;
      return;
    }
    confirm = null;
    busy = true;
    try {
      await api.rollback(slug, v);
      toasts.ok(`Сборка возвращена к ${v}`, 'То, что было до отката, — в Машине времени («Перед восстановлением»)');
      onchange();
    } catch (e) {
      toasts.error('Откат не удался', (e as Error).message);
    } finally {
      busy = false;
    }
  }
</script>

<div class="stack">
  {#if unchanged}
    <p class="small muted">С версии {o.lastRelease?.version} ничего не менялось — новая версия не нужна.</p>
  {:else}
    <section class="card">
      <div class="hd"><h4>{o.lastRelease ? `${o.lastRelease.version} → черновик` : 'Первая версия'}</h4><span class="grow"></span><span class="tag">собрано само по модам и конфигам</span></div>
      {#if o.lastRelease}
        <div class="pad diff">
          {#each ch.added as m (m.name)}<div class="add">+ {m.name}{m.to ? ` ${m.to}` : ''} <span class="muted">— добавлен</span></div>{/each}
          {#each ch.removed as m (m.name)}<div class="del">− {m.name}{m.from ? ` ${m.from}` : ''} <span class="muted">— убран</span></div>{/each}
          {#each ch.updated as m (m.name)}<div class="upd">↑ {m.name} {m.from ?? ''} → {m.to ?? ''} <span class="muted">— обновлён</span></div>{/each}
          {#each cats as [cat, fs] (cat)}
            <button class="cat" aria-expanded={openCat === cat} onclick={() => (openCat = openCat === cat ? null : cat)}><Icon name={openCat === cat ? 'up' : 'down'} size={13} />{cat}: {catLine(fs)}</button>
            {#if openCat === cat}
              {#each fs.slice(0, 40) as f (f.path)}<div class="path">{f.sign} {f.path}</div>{/each}
              {#if fs.length > 40}<div class="path">и ещё {fs.length - 40}</div>{/if}
            {/if}
          {/each}
          {#if ch.base}<div class="del">! {ch.base}</div>{/if}
        </div>
      {/if}
      <div class="pad stack">
        <div class="row">
          <span class="small muted">Номер:</span>
          <div class="seg" role="group" aria-label="Номер версии">
            <button aria-pressed={version === h.patch} onclick={() => (version = h.patch)}>{h.patch} исправление</button>
            <button aria-pressed={version === h.minor} onclick={() => (version = h.minor)}>{h.minor} новое</button>
            <button aria-pressed={version === h.major} onclick={() => (version = h.major)}>{h.major} миры могут сломаться</button>
          </div>
          <input class="input ver" class:bad={!validVersion(version)} bind:value={version} onchange={draft} maxlength="24" aria-label="Свой номер" />
        </div>
        <p class="small muted"><Icon name="info" size={13} /> {h.why}</p>
        <textarea class="input" bind:value={changelog} onchange={draft} aria-label="Список изменений"></textarea>
        <div class="row">
          {#if !guest}<button class="btn primary" disabled={busy} onclick={release}><Icon name="flag" size={15} />Зафиксировать версию</button>{/if}
          <button class="btn sm ghost" onclick={() => (changelog = o.changelogSuggestion)}>Собрать заново</button>
          <span class="small muted">Сделает снимок сборки в Машине времени — к версии можно будет откатиться.</span>
        </div>
      </div>
    </section>
  {/if}

  {#if o.state.releases.length}
    <section class="card">
      <div class="hd"><h4>Версии</h4><span class="sum">{releases.length}</span></div>
      {#each allReleases ? releases : releases.slice(0, 5) as r (r.version)}
        <div class="line">
          <span class="ico ok"><Icon name="check" size={13} /></span>
          <div><b>{r.version}</b><small>{dateRu(r.at)} · {r.mods} модов{r.fingerprint === o.fingerprint ? ' · это текущая сборка' : ''}</small></div>
          {#if !guest && r.fingerprint !== o.fingerprint && r.snapshotId}
            <button class="btn sm {confirm === r.version ? 'danger' : 'ghost'}" disabled={busy} onclick={() => rollback(r.version)}><Icon name="undo" size={14} />{confirm === r.version ? 'Точно откатить?' : 'Откатить'}</button>
          {:else}<span></span>{/if}
        </div>
      {/each}
      {#if releases.length > 5}
        <div class="pad more"><button class="link" aria-expanded={allReleases} onclick={() => (allReleases = !allReleases)}>{allReleases ? 'Свернуть' : `Показать все ${releases.length}`}</button></div>
      {/if}
      <p class="pad small muted">Откат — через Машину времени: перед ним сохраняется снимок «как сейчас», так что откат тоже отменяется. Снимок весит как сборка без миров.</p>
    </section>
  {/if}
</div>

<style>
  .cat {
    all: unset;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-wrap: anywhere;
    cursor: pointer;
    color: var(--ink-2);
  }
  .cat:hover {
    color: var(--ink);
  }
  .cat:focus-visible {
    outline: 2px solid var(--gold-line);
    border-radius: 4px;
  }
  /* длинный путь файла (config/…/…​.json5) переносится, а не уезжает за край */
  .path {
    padding-left: 19px;
    overflow-wrap: anywhere;
    line-height: 1.5;
    color: var(--ink-4);
    font-family: var(--f-mono);
    font-size: 11px;
  }
  .ver {
    width: 120px;
  }
  .more {
    padding-top: 10px;
    border-top: 1px solid var(--line);
  }
</style>
