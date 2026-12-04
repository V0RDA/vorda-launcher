<script lang="ts">
  // «Проверка VORDA» (selftest.rs, docs/ПРОВЕРКА-VORDA.md): одна кнопка — лаунчер сам ставит тестовые сборки, запускает
  // каждую до мира, мерит FPS, проверяет шейдеры, Nexus, косметику, голос и собирает отчёт для команды.
  // Ядро ведёт проверку само; окно только показывает ход (опрос раз в секунду) и проверяет микрофон.
  // Закрыть окно можно в любой момент — проверка идёт дальше, открыть снова — «Настройки → Обновления».
  import Icon from '$lib/icons/Icon.svelte';
  import { layer } from '$lib/actions/layer';
  import { call, SELFTEST_PACKS, type SelftestRun, type SelftestStatus, type SelftestVoice } from '$lib/bridge';
  import { toasts } from '$lib/state/toasts.svelte';
  import { sfx } from '$lib/sound/audio';
  import { selftestUi, duration, tally, rms } from './state.svelte';

  let run = $state<SelftestRun | null>(null);
  let loaded = $state(false);
  let busy = $state(false);
  let fps = $state(true);
  let friend = $state(false);
  let guest = $state(selftestUi.guest);
  let packs = $state<string[]>(SELFTEST_PACKS.map((p) => p.id));
  let note = $state('');
  let open = $state<Record<string, boolean>>({});
  let voiceSentFor = '';

  const STATUS: Record<SelftestStatus, string> = { ok: 'Работает', warn: 'Замечание', fail: 'Не работает', skip: 'Пропущено', running: 'Идёт', pending: 'Ждёт' };
  const counts = $derived(run ? tally(run.steps) : { ok: 0, warn: 0, fail: 0 });
  const live = $derived(run?.state === 'running');
  const minutes = $derived.by(() => {
    const n = packs.length;
    const per = fps ? 6 : 4;
    return `${Math.max(5, n * per)}–${Math.max(8, n * (per + 3))}`;
  });

  async function poll() {
    try {
      run = await call('selftest_status');
    } catch {
      /* ядро занято — спросим через секунду */
    }
    loaded = true;
    if (run?.waiting === 'voice' && voiceSentFor !== run.id) {
      voiceSentFor = run.id;
      void micTest().then((result) => call('selftest_voice', { result }).catch(() => {}));
    }
  }

  $effect(() => {
    void poll();
    const t = setInterval(poll, 1000);
    return () => clearInterval(t);
  });

  async function micTest(): Promise<SelftestVoice> {
    const rtc = await (async () => {
      try {
        const pc = new RTCPeerConnection();
        pc.createDataChannel('vorda');
        const offer = await pc.createOffer();
        pc.close();
        return !!offer.sdp;
      } catch {
        return false;
      }
    })();
    let devices = 0;
    try {
      devices = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'audioinput').length;
    } catch {
      /* без списка устройств */
    }
    if (!navigator.mediaDevices?.getUserMedia) return { mic: 'error', level: 0, rtc, devices, error: 'Окно лаунчера не даёт доступ к устройствам' };
    let stream: MediaStream;
    try {
      stream = await Promise.race([
        navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } }),
        new Promise<never>((_, no) => setTimeout(() => no(Object.assign(new Error('Микрофон не ответил за 8 секунд'), { name: 'TimeoutError' })), 8000)),
      ]);
    } catch (e) {
      const name = (e as DOMException).name;
      const mic = name === 'NotAllowedError' || name === 'SecurityError' ? 'denied' : name === 'NotFoundError' ? 'none' : 'error';
      return { mic, level: 0, rtc, devices, error: (e as Error).message || name };
    }
    const ctx = new AudioContext();
    const analyser = ctx.createAnalyser();
    analyser.fftSize = 2048;
    ctx.createMediaStreamSource(stream).connect(analyser);
    const buf = new Float32Array(analyser.fftSize);
    let peak = 0;
    const end = performance.now() + 2500;
    while (performance.now() < end) {
      analyser.getFloatTimeDomainData(buf);
      peak = Math.max(peak, rms(buf));
      await new Promise((r) => setTimeout(r, 100));
    }
    stream.getTracks().forEach((t) => t.stop());
    void ctx.close();
    return { mic: peak > 0.0005 ? 'ok' : 'silent', level: Math.min(1, peak * 4), rtc, devices: Math.max(devices, 1) };
  }

  async function start() {
    if (!packs.length && !guest) return;
    busy = true;
    try {
      run = await call('selftest_start', { options: { fps, friend, guest, packs } });
      open = {};
      sfx('select');
    } catch (e) {
      toasts.show({ title: 'Проверка не началась', text: (e as Error).message, icon: 'alert' });
    } finally {
      busy = false;
    }
  }

  async function act(name: 'selftest_cancel' | 'selftest_skip' | 'selftest_open_report') {
    try {
      await call(name);
    } catch (e) {
      toasts.show({ title: 'Не получилось', text: (e as Error).message, icon: 'alert' });
    }
  }

  async function answer(joined: boolean) {
    await call('selftest_guest', { joined, note: note.trim() || undefined }).catch(() => {});
    note = '';
  }

  async function send() {
    busy = true;
    try {
      const id = await call('selftest_send');
      toasts.show({ title: 'Отчёт у команды', text: `Номер обращения: ${id}. Архив на рабочем столе тоже можно переслать.`, icon: 'check' });
      void poll();
    } catch (e) {
      toasts.show({ title: 'Отчёт не ушёл', text: (e as Error).message, icon: 'alert' });
    } finally {
      busy = false;
    }
  }

  async function again() {
    await call('selftest_clear').catch(() => false);
    run = null;
  }

  function toggle(id: string) {
    packs = packs.includes(id) ? packs.filter((p) => p !== id) : SELFTEST_PACKS.map((p) => p.id).filter((p) => p === id || packs.includes(p));
  }

  function close() {
    selftestUi.close();
    sfx('close');
  }

  const fileName = (path: string | null) => path?.split(/[\\/]/).pop() ?? '';
</script>

<div class="veil" onpointerdown={close} aria-hidden="true"></div>
<div class="st panel" role="dialog" aria-modal="true" aria-labelledby="st-t" use:layer={{ close, modal: true }}>
  <div class="hd">
    <span class="ic"><Icon name="gauge" size={22} /></span>
    <div class="ht">
      <div class="lbl">Для тестеров</div>
      <h2 id="st-t" class="disp">Проверка VORDA</h2>
    </div>
    <button class="ibtn fx" onclick={close} aria-label="Закрыть"><Icon name="x" size={18} /></button>
  </div>

  {#if !loaded}
    <p class="muted">Загружаем…</p>
  {:else if !run}
    <p class="lead">
      Лаунчер сам поставит тестовые сборки, по очереди запустит каждую до мира, замерит FPS, проверит шейдеры, VORDA Nexus,
      косметику и голос — и соберёт один отчёт для команды. Твои сборки и миры не трогаются: всё во временных папках, которые
      потом удаляются.
    </p>
    <div class="group" role="group" aria-label="Сборки для проверки">
      {#each SELFTEST_PACKS as p (p.id)}
        <label class="opt">
          <input type="checkbox" checked={packs.includes(p.id)} onchange={() => toggle(p.id)} />
          <span><b>{p.title}</b><small>{p.what}</small></span>
        </label>
      {/each}
    </div>
    <div class="group" role="group" aria-label="Что ещё проверить">
      <label class="opt">
        <input type="checkbox" bind:checked={fps} />
        <span><b>Замерять FPS</b><small>VORDA Nexus мерит 2 минуты в мире каждой сборки с модом</small></span>
      </label>
      <label class="opt">
        <input type="checkbox" bind:checked={friend} disabled={!packs.includes('fabric-iris')} />
        <span><b>Друг зайдёт со второго ПК</b><small>В сборке Fabric мир откроется друзьям и подождёт друга до 5 минут — позови его через Alt+V в игре</small></span>
      </label>
      <label class="opt">
        <input type="checkbox" bind:checked={guest} />
        <span><b>Этот компьютер — гость</b><small>В конце: прими приглашение владельца, зайди к нему в мир и отметь, получилось ли</small></span>
      </label>
    </div>
    <p class="muted small">
      Займёт примерно {minutes} минут, в первый раз дольше — скачается до 2 ГБ. Игра будет открываться сама; мышь и клавиатуру
      можно не трогать. Прервать — кнопкой здесь.
    </p>
    <div class="acts">
      <button class="btn primary big fx" onclick={start} disabled={busy || (!packs.length && !guest)}><Icon name="play" size={18} />Начать проверку</button>
    </div>
  {:else}
    {#if !live}
      <div class="sum {counts.fail ? 'fail' : counts.warn ? 'warn' : 'ok'}" role="status">
        <b>{run.state === 'canceled' ? 'Проверка прервана' : counts.fail ? 'Есть поломки' : counts.warn ? 'Всё запускается, есть замечания' : 'Всё работает'}</b>
        <span>Работает: {counts.ok} · замечаний: {counts.warn} · не работает: {counts.fail}</span>
      </div>
    {/if}

    <ol class="steps">
      {#each run.steps as s (s.id)}
        {@const now = s.status === 'running'}
        <li class="step {s.status}" class:now>
          <button class="row fx" onclick={() => (open[s.id] = !open[s.id])} disabled={!s.checks.length} aria-expanded={!!open[s.id]}>
            <span class="dot" aria-hidden="true"></span>
            <span class="name">
              <b>{s.title}</b>
              {#if now && s.now}<small class="live">{s.now}</small>{:else if s.fps}<small>{Math.round(s.fps.avgFps)} FPS · 1 % — {Math.round(s.fps.low1)}</small>{:else if s.checks.length}<small>{s.checks.filter((c) => c.status === 'ok').length} из {s.checks.filter((c) => c.status !== 'skip').length} работает{s.hasScreenshot ? ' · есть снимок' : ''}</small>{/if}
            </span>
            {#if s.startedAt && s.endedAt}<span class="time">{duration(s.endedAt - s.startedAt)}</span>{/if}
            <span class="tag">{STATUS[s.status]}</span>
          </button>
          {#if now && s.total}
            <div class="bar" role="progressbar" aria-valuemin={0} aria-valuemax={s.total} aria-valuenow={s.done ?? 0}><i style:width="{Math.min(100, ((s.done ?? 0) / s.total) * 100)}%"></i></div>
          {/if}
          {#if open[s.id] || (!live && s.checks.some((c) => c.status === 'fail' || c.status === 'warn'))}
            <ul class="checks">
              {#each s.checks as c (c.id)}
                <li class={c.status}><span class="cd" aria-hidden="true"></span><b>{c.title}</b><span>{c.detail}</span></li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ol>

    {#if run.waiting === 'friend'}
      <div class="ask">
        <p>Игра в мире и ждёт друга. В игре нажми <b>Alt+V → «Позвать»</b> или в лаунчере «Друзья» → «Позвать». Друг принимает приглашение как обычно.</p>
        <button class="btn sm fx" onclick={() => act('selftest_skip')}>Не ждать друга</button>
      </div>
    {:else if run.waiting === 'guest'}
      <div class="ask">
        <p>Прими приглашение владельца в «Друзьях» — лаунчер сам зайдёт в его мир. Побудь там минуту, выйди и ответь:</p>
        <input class="field" placeholder="Что пошло не так (необязательно)" bind:value={note} maxlength="300" />
        <div class="acts">
          <button class="btn sm primary fx" onclick={() => answer(true)}><Icon name="check" size={14} />Зашёл, всё работает</button>
          <button class="btn sm fx" onclick={() => answer(false)}>Не получилось</button>
          <button class="btn sm ghost fx" onclick={() => act('selftest_skip')}>Пропустить</button>
        </div>
      </div>
    {:else if run.waiting === 'voice'}
      <p class="muted small">Проверяем микрофон — пара секунд, можно ничего не говорить.</p>
    {/if}

    <div class="acts">
      {#if live}
        <span class="muted small grow">Окно можно закрыть — проверка пойдёт дальше.</span>
        <button class="btn fx" onclick={() => act('selftest_cancel')}><Icon name="stop" size={16} />Прервать</button>
      {:else}
        {#if run.report}<span class="muted small grow">Отчёт: <b>{fileName(run.report)}</b> на рабочем столе</span>{/if}
        {#if run.report}<button class="btn fx" onclick={() => act('selftest_open_report')}><Icon name="folder" size={16} />Показать</button>{/if}
        {#if run.sent}
          <span class="tag ok">Отправлено · {run.sent}</span>
        {:else}
          <button class="btn primary fx" onclick={send} disabled={busy}><Icon name="send" size={16} />Отправить команде</button>
        {/if}
        <button class="btn ghost fx" onclick={again}><Icon name="refresh" size={16} />Заново</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(5, 7, 9, 0.6);
    animation: fadeIn 0.2s both;
  }
  .st {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(760px, calc(100vw - 32px));
    max-height: calc(100vh - 64px);
    overflow: auto;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 16px;
    padding: 22px;
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7);
    animation: fadeIn 0.25s both;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .ht {
    flex: 1;
  }
  .lbl {
    font-size: 12px;
    color: var(--ink-3);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  h2 {
    margin: 0;
    font-size: 22px;
  }
  .lead {
    margin: 0;
    color: var(--ink-2);
    line-height: 1.5;
  }
  .muted {
    color: var(--ink-3);
    margin: 0;
  }
  .small {
    font-size: 13px;
  }
  .group {
    display: grid;
    gap: 6px;
  }
  .opt {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.035);
    cursor: pointer;
  }
  .opt input {
    margin-top: 3px;
    accent-color: var(--ac);
  }
  .opt span {
    display: grid;
    gap: 2px;
  }
  .opt small,
  .name small {
    color: var(--ink-3);
    font-size: 12.5px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    justify-content: flex-end;
  }
  .grow {
    flex: 1;
  }
  .sum {
    display: grid;
    gap: 2px;
    padding: 14px 16px;
    border-radius: var(--r2);
  }
  .sum.ok {
    background: var(--ok-soft);
  }
  .sum.warn {
    background: var(--warn-soft);
  }
  .sum.fail {
    background: var(--bad-soft);
  }
  .sum span {
    color: var(--ink-2);
    font-size: 13px;
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .step {
    --c: var(--ink-4);
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.03);
  }
  .step.ok {
    --c: var(--ok);
  }
  .step.warn {
    --c: var(--warn);
  }
  .step.fail {
    --c: var(--bad);
  }
  .step.running {
    --c: var(--ac);
    background: rgba(255, 255, 255, 0.055);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 10px 12px;
    background: none;
    border: 0;
    color: inherit;
    text-align: left;
    font: inherit;
    cursor: pointer;
  }
  .row:disabled {
    cursor: default;
  }
  .dot {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--c);
  }
  .step.pending .dot,
  .step.skip .dot {
    background: none;
    box-shadow: inset 0 0 0 2px var(--c);
  }
  /* идущий шаг — мягкое «дыхание», без вращений; при «уменьшить движение» — только прозрачность и реже */
  .step.running .dot {
    animation: breathe 1.6s ease-in-out infinite;
  }
  @media (prefers-reduced-motion: reduce) {
    .step.running .dot {
      animation-duration: 3s;
    }
  }
  @keyframes breathe {
    50% {
      opacity: 0.35;
    }
  }
  .name {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .live {
    color: var(--ink-2) !important;
  }
  .time {
    color: var(--ink-3);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .tag {
    flex: none;
    padding: 2px 9px;
    border-radius: 99px;
    font-size: 12px;
    font-weight: 600;
    color: var(--c);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--c) 45%, transparent);
  }
  .tag.ok {
    --c: var(--ok);
  }
  .bar {
    height: 3px;
    margin: 0 12px 10px 34px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transition: width 0.6s ease;
  }
  .checks {
    list-style: none;
    margin: 0;
    padding: 0 12px 12px 34px;
    display: grid;
    gap: 5px;
    font-size: 13px;
  }
  .checks li {
    --c: var(--ink-4);
    display: grid;
    grid-template-columns: 8px minmax(120px, 34%) 1fr;
    gap: 10px;
    align-items: baseline;
  }
  .checks li.ok {
    --c: var(--ok);
  }
  .checks li.warn {
    --c: var(--warn);
  }
  .checks li.fail {
    --c: var(--bad);
  }
  .cd {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--c);
    transform: translateY(-1px);
  }
  .checks span:last-child {
    color: var(--ink-2);
  }
  .ask {
    display: grid;
    gap: 10px;
    padding: 14px 16px;
    border-radius: var(--r2);
    background: var(--ac-soft);
  }
  .ask p {
    margin: 0;
  }
  .ask > .btn {
    justify-self: start;
  }
  .ask .acts {
    justify-content: flex-start;
  }
  .field {
    width: 100%;
    padding: 9px 12px;
    border-radius: var(--r1);
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.25);
    color: inherit;
    font: inherit;
  }
</style>
