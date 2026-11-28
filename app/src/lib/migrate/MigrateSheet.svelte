<script lang="ts">
  // «Переезд из других лаунчеров»: найденные лаунчеры карточками, выбор сборок галочками, что переносить,
  // «Указать папку вручную», живой прогресс (скорость, время, файлы), итог с проверкой совместимости.
  // Ядро: app/src-tauri/src/migrate (docs/handoff/migrate.md).
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { ui } from '../state/ui.svelte';
  import { go } from '../state/router.svelte';
  import { call } from '../bridge';
  import { sfx } from '../sound/audio';
  import { migrate } from './migrate.svelte';
  import { brandMark, bytes, eta, fraction, packBytes, packLine, speed, summary } from './logic';
  import { VERDICT_LABEL } from '../logic/verdict';
  import { plural } from '../logic/text';

  const m = migrate;
  // Каждое открытие — свежий поиск (часть могла уже переехать); идущий перенос не мешает
  if (!m.scanning && !m.running) void m.rescan();

  let folder = $state('');
  let folderBusy = $state(false);
  let folderErr = $state<string | null>(null);
  let versions = $state<string[]>([]);
  void call('minecraft_versions')
    .then((v) => (versions = v))
    .catch(() => {});

  const launchers = $derived(m.launchers);
  const total = $derived(summary(launchers, m.selected, m.parts));
  const blocked = $derived(launchers.flatMap((l) => l.packs).filter((p) => m.selected[p.id] && !p.minecraft && !m.versions[p.id]).length);
  const s = $derived(m.status);
  const showProgress = $derived(!!s && (s.running || s.results.length > 0 || !!s.error));

  function toggle(id: string) {
    m.selected = { ...m.selected, [id]: !m.selected[id] };
    sfx(m.selected[id] ? 'on' : 'off');
  }
  function toggleAll(ids: string[]) {
    const all = ids.every((id) => m.selected[id]);
    m.selected = { ...m.selected, ...Object.fromEntries(ids.map((id) => [id, !all])) };
    sfx(all ? 'off' : 'on');
  }
  async function addFolder(e?: Event) {
    e?.preventDefault();
    folderBusy = true;
    folderErr = null;
    try {
      const n = await (folder.trim() ? m.addFolder(folder.trim()) : m.pickFolder());
      if (n !== null) {
        folder = '';
        sfx('ready');
      }
    } catch (err) {
      folderErr = (err as Error).message;
      sfx('error');
    } finally {
      folderBusy = false;
    }
  }
  function start() {
    sfx('select');
    void m.start();
  }
  function open(slug: string) {
    ui.close();
    go({ name: 'instance', slug });
  }
</script>

<Sheet title="Переезд из других лаунчеров" onclose={() => ui.close()} width={720}>
  {#if showProgress && s}
    {@const f = fraction(s)}
    <section class="run" aria-live="polite">
      {#if s.running}
        <div class="now">
          <span class="spin" aria-hidden="true"></span>
          <div>
            <b>{s.stage === 'prepare' ? 'Готовим к запуску' : 'Переносим'} «{s.current}»</b>
            <span class="muted">
              {s.stage === 'prepare' ? 'Minecraft, загрузчик и Java — чтобы «Играть» запустилось сразу' : `Сборка ${Math.min(s.packsDone + 1, s.packsTotal)} из ${s.packsTotal}`}
            </span>
          </div>
        </div>
      {:else}
        <div class="now">
          <Icon name={s.error ? 'alert' : s.canceled ? 'pause' : 'check'} size={22} />
          <div>
            <b>{s.error ? 'Перенос остановился' : s.canceled ? 'Перенос остановлен' : 'Готово'}</b>
            <span class="muted">{s.error ?? (s.canceled ? 'Скопированное сохранено — продолжишь, когда удобно.' : 'Файлы в старом лаунчере не тронуты.')}</span>
          </div>
        </div>
      {/if}
      <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(f * 100)}><i style:transform="scaleX({f})"></i></div>
      <div class="nums mono">
        {#if s.stage === 'prepare' && s.prepare}
          <span>{bytes(s.prepare[0])} из {bytes(s.prepare[1])}</span>
        {:else}
          <span>{bytes(s.bytesDone)} из {bytes(s.bytesTotal)}</span>
          <span>{s.filesDone.toLocaleString('ru-RU')} из {s.filesTotal.toLocaleString('ru-RU')} файлов</span>
          {#if s.running && s.speed}<span>{speed(s.speed)}</span>{/if}
          {#if s.running && s.etaSec !== null}<span>{eta(s.etaSec)}</span>{/if}
        {/if}
      </div>
      {#if s.linkedBytes > 0}
        <p class="hint"><Icon name="bolt" size={14} />{bytes(s.linkedBytes)} модов и паков — мгновенно, без лишнего места: тот же диск</p>
      {/if}

      {#if s.results.length}
        <ul class="res">
          {#each s.results as r (r.id + (r.slug ?? ''))}
            {@const v = r.slug ? m.verdicts[r.slug] : undefined}
            <li class:bad={!r.ok && !r.skipped}>
              <Icon name={r.ok ? (r.skipped ? 'next' : 'check') : r.pending ? 'pause' : 'alert'} size={18} />
              <div class="rt">
                <b>{r.name}</b>
                {#if r.message}<span>{r.message}</span>{/if}
                {#if v && v.level !== 'ok' && v.issues[0]}
                  <span class="warnline">{VERDICT_LABEL[v.level]}: {v.issues[0].title}</span>
                {/if}
                {#each r.warnings.slice(0, 2) as w (w)}<span class="note">{w}</span>{/each}
              </div>
              {#if r.ok && !r.skipped && r.slug}
                <button class="btn sm fx tight" onclick={() => open(r.slug!)}>Открыть</button>
              {:else if r.pending && r.slug && !s.running}
                <button class="btn sm primary fx tight" onclick={() => m.resume(r.slug!)}>Продолжить</button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}

      <div class="row">
        {#if s.running}
          <button class="btn fx" onclick={() => m.cancel()}><Icon name="stop" size={16} />Остановить</button>
          <span class="muted small">Скопированное сохранится — продолжишь позже с того же места.</span>
        {:else}
          <button class="btn primary fx" onclick={() => m.reset()}>К списку сборок</button>
        {/if}
      </div>
    </section>
  {:else}
    <p class="lead">
      Моды, конфиги, миры, ресурспаки, шейдеры, скриншоты, серверы и настройки управления — всё переедет. В старом лаунчере ничего не изменится
      и не удалится.
    </p>

    {#if m.scan?.pending.length}
      <section class="pend">
        {#each m.scan.pending as p (p.slug)}
          <div class="pitem">
            <Icon name="pause" size={18} />
            <div class="rt">
              <b>Не закончен перенос «{p.name}»</b>
              <span class="muted">{p.launcher}{p.sourceExists ? '' : ' · исходной папки больше нет'}</span>
            </div>
            {#if p.sourceExists}<button class="btn sm primary fx tight" disabled={m.starting} onclick={() => m.resume(p.slug)}>Продолжить</button>{/if}
            <button class="btn sm ghost fx tight" onclick={() => m.discard(p.slug)} title="Удалит только недокопированную копию в VORDA">Удалить копию</button>
          </div>
        {/each}
      </section>
    {/if}

    <fieldset class="parts">
      <legend>Что перенести</legend>
      <span class="chip on static"><Icon name="check" size={14} />Моды, конфиги и настройки</span>
      <button class="chip fx tight" class:on={m.parts.worlds} aria-pressed={m.parts.worlds} onclick={() => (m.parts.worlds = !m.parts.worlds)}>{#if m.parts.worlds}<Icon name="check" size={14} />{/if}Миры и карты</button>
      <button class="chip fx tight" class:on={m.parts.packs} aria-pressed={m.parts.packs} onclick={() => (m.parts.packs = !m.parts.packs)}>{#if m.parts.packs}<Icon name="check" size={14} />{/if}Ресурспаки и шейдеры</button>
      <button class="chip fx tight" class:on={m.parts.screenshots} aria-pressed={m.parts.screenshots} onclick={() => (m.parts.screenshots = !m.parts.screenshots)}>{#if m.parts.screenshots}<Icon name="check" size={14} />{/if}Скриншоты и записи</button>
    </fieldset>

    {#if m.scanning && !launchers.length}
      <p class="muted center"><span class="spin"></span>Ищем Prism, Modrinth, CurseForge, TLauncher и другие лаунчеры…</p>
    {:else if !launchers.length}
      <div class="empty">
        <Icon name="search" size={28} />
        <b>Других лаунчеров не нашли</b>
        <span class="muted">{m.error ?? 'Если сборки лежат в другом месте — укажи папку ниже: формат определим сами.'}</span>
      </div>
    {/if}

    {#each launchers as l (l.id)}
      {@const mark = brandMark(l.brand, l.title)}
      {@const ids = l.packs.map((p) => p.id)}
      <section class="launcher">
        <header class="lh">
          <span class="mark" style:--h={mark.hue} aria-hidden="true">{mark.text}</span>
          <div class="lt">
            <b>{l.title}</b>
            <span class="mono path" title={l.root}>{l.root}</span>
          </div>
          <span class="tag">{l.packs.length} {plural(l.packs.length, ['сборка', 'сборки', 'сборок'])}</span>
          {#if l.packs.length > 1}
            <button class="btn sm ghost fx tight" onclick={() => toggleAll(ids)}>{ids.every((id) => m.selected[id]) ? 'Снять все' : 'Выбрать все'}</button>
          {/if}
        </header>
        <ul class="packs">
          {#each l.packs as p (p.id)}
            <li class="pack" class:on={m.selected[p.id]}>
              <label class="pick">
                <input type="checkbox" checked={!!m.selected[p.id]} onchange={() => toggle(p.id)} />
                {#if p.icon}
                  <img src={p.icon} alt="" width="40" height="40" />
                {:else}
                  <span class="pi" aria-hidden="true"><Icon name={p.loader === 'vanilla' ? 'cube' : p.loader} size={20} /></span>
                {/if}
                <span class="pt">
                  <b>{p.name}</b>
                  <span class="meta">{#each packLine(p) as t (t)}<span>{t}</span>{/each}</span>
                </span>
                <span class="size mono">{bytes(packBytes(p, m.parts))}</span>
              </label>
              {#if m.selected[p.id]}
                {#if p.migrated}
                  <div class="opt">
                    <span class="tag ok">Уже в VORDA</span>
                    <select class="input sm" value={m.conflicts[p.id] ?? 'skip'} onchange={(e) => (m.conflicts = { ...m.conflicts, [p.id]: (e.currentTarget as HTMLSelectElement).value as 'rename' | 'skip' })} aria-label="Если сборка уже перенесена">
                      <option value="skip">Пропустить</option>
                      <option value="rename">Перенести ещё раз отдельной сборкой</option>
                    </select>
                  </div>
                {:else if p.nameTaken}
                  <div class="opt">
                    <span class="tag warn">Имя занято</span>
                    <select class="input sm" value={m.conflicts[p.id] ?? 'rename'} onchange={(e) => (m.conflicts = { ...m.conflicts, [p.id]: (e.currentTarget as HTMLSelectElement).value as 'rename' | 'skip' })} aria-label="В Библиотеке есть сборка с таким названием">
                      <option value="rename">Назвать «{p.name} ({l.title})»</option>
                      <option value="skip">Не переносить</option>
                    </select>
                  </div>
                {/if}
                {#if !p.minecraft}
                  <div class="opt">
                    <span class="tag warn">Нужна версия</span>
                    <select class="input sm" value={m.versions[p.id] ?? ''} onchange={(e) => (m.versions = { ...m.versions, [p.id]: (e.currentTarget as HTMLSelectElement).value })} aria-label="Версия Minecraft этой сборки">
                      <option value="" disabled>Версия Minecraft…</option>
                      {#each versions as v (v)}<option>{v}</option>{/each}
                    </select>
                  </div>
                {/if}
                {#each p.notes as n (n)}<p class="note"><Icon name="info" size={14} />{n}</p>{/each}
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/each}

    <form class="manual" onsubmit={addFolder}>
      <span class="ml">Сборки в другом месте? Портативный MultiMC, папка на другом диске, просто .minecraft:</span>
      <div class="mrow">
        <input class="input mono" bind:value={folder} placeholder="D:\Игры\MultiMC или папка сборки" aria-label="Путь к папке лаунчера или сборки" />
        <button class="btn fx" type="submit" disabled={folderBusy}>{#if folderBusy}<span class="spin"></span>{:else}<Icon name="folder" size={16} />{/if}{folder.trim() ? 'Проверить' : 'Выбрать папку'}</button>
      </div>
      {#if folderErr}<p class="err" role="alert">{folderErr}</p>{/if}
    </form>

    <footer class="foot">
      <div class="ft">
        <b>{total.count ? `Выбрано: ${total.count} · ${bytes(total.bytes)}` : 'Ничего не выбрано'}</b>
        <span class="muted small">{blocked ? 'Выбери версию Minecraft для сборок, где она не определилась' : 'Моды и паки на том же диске переносятся мгновенно'}</span>
      </div>
      <button class="btn ghost fx tight" disabled={m.scanning} onclick={() => m.rescan()} title="Искать снова"><Icon name="refresh" size={16} /></button>
      <button class="btn primary big fx" disabled={!total.count || !!blocked || m.starting || m.running} onclick={start}><Icon name="swap" size={18} />{m.starting ? 'Начинаем…' : 'Перенести'}</button>
    </footer>
    {#if m.error && launchers.length}<p class="err" role="alert">{m.error}</p>{/if}
  {/if}
</Sheet>

<style>
  .lead {
    margin: 0 0 14px;
    color: var(--ink-2);
    font-size: 14px;
    line-height: 1.45;
  }
  .small {
    font-size: 12px;
  }
  .center {
    text-align: center;
    padding: 24px 0;
  }
  .parts {
    border: 0;
    margin: 0 0 14px;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .parts legend {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
    margin-bottom: 6px;
    padding: 0;
  }
  .chip.static {
    cursor: default;
    opacity: 0.85;
  }
  .launcher {
    margin-bottom: 12px;
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.03);
    overflow: hidden;
  }
  .lh {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--line);
  }
  .mark {
    display: grid;
    place-items: center;
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: var(--r1);
    font-weight: 800;
    font-size: 13px;
    color: hsl(var(--h) 80% 82%);
    background: hsl(var(--h) 45% 22%);
    border: 1px solid hsl(var(--h) 50% 35%);
  }
  .lt {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .path {
    font-size: 11px;
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .packs {
    list-style: none;
    margin: 0;
    padding: 4px;
  }
  .pack {
    border-radius: var(--r1);
    padding: 2px 6px 6px;
    transition: background var(--t-micro) var(--ease);
  }
  .pack.on {
    background: var(--ac-soft);
  }
  .pick {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0 2px;
    cursor: pointer;
  }
  .pick input {
    width: 18px;
    height: 18px;
    accent-color: var(--ac);
    flex: none;
  }
  .pick img,
  .pi {
    width: 40px;
    height: 40px;
    border-radius: 8px;
    flex: none;
    object-fit: cover;
  }
  .pi {
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.06);
    color: var(--ink-2);
  }
  .pt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .pt b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .size {
    font-size: 12px;
    color: var(--ink-2);
    flex: none;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 0 0 28px;
  }
  .input.sm {
    padding: 4px 8px;
    font-size: 13px;
    background-color: rgba(20, 21, 28, 0.9);
    max-width: 360px;
  }
  .note {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin: 6px 0 0 28px;
    font-size: 12px;
    color: var(--warn);
  }
  .manual {
    display: grid;
    gap: 8px;
    margin: 16px 0;
    padding: 12px;
    border-radius: var(--r2);
    border: 1px dashed var(--line-2);
  }
  .ml {
    font-size: 13px;
    color: var(--ink-2);
  }
  .mrow {
    display: flex;
    gap: 8px;
  }
  .mrow .input {
    flex: 1;
    min-width: 0;
  }
  .foot {
    position: sticky;
    bottom: -1px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 0 4px;
    background: linear-gradient(transparent, var(--glass-solid) 30%);
  }
  .ft {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .err {
    margin: 6px 0 0;
    color: #ffb3b3;
    font-size: 13px;
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 28px 12px;
    text-align: center;
    color: var(--ink-3);
  }
  .empty b {
    color: var(--ink);
  }
  .pend {
    display: grid;
    gap: 6px;
    margin-bottom: 14px;
  }
  .pitem,
  .res li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--warn-soft);
    border: 1px solid rgba(255, 200, 80, 0.25);
  }
  .rt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    font-size: 13px;
  }
  .rt span {
    color: var(--ink-2);
  }
  .rt .note {
    margin: 0;
    color: var(--warn);
  }
  .warnline {
    color: var(--warn) !important;
  }
  .run {
    display: grid;
    gap: 12px;
  }
  .now {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .now > div {
    display: grid;
    gap: 2px;
  }
  .bar {
    height: 8px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
    transition: transform 0.4s linear;
  }
  .nums {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .hint {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    font-size: 12px;
    color: var(--ok);
  }
  .res {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .res li {
    background: rgba(255, 255, 255, 0.04);
    border-color: var(--line);
  }
  .res li.bad {
    background: var(--warn-soft);
    border-color: rgba(255, 200, 80, 0.25);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .spin {
    display: inline-block;
    width: 16px;
    height: 16px;
    flex: none;
    margin-right: 6px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
    vertical-align: -3px;
  }
  @media (prefers-reduced-motion: reduce) {
    .bar i {
      transition: none;
    }
  }
</style>
