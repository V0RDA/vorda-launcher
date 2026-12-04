<script lang="ts">
  // «VORDA Съёмка» (filming.rs, docs/video/СЪЁМКА-ПАМЯТКА.md): файл VORDA-Съёмка.cmd → vorda://filming → это окно сразу
  // начинает установку сборки и мира-сцены для ролика «Зовёшь друга»; дальше — «Играть в мире-сцене».
  // Второй ПК (VORDA-Съёмка-друг.cmd) ставит ту же сборку с лёгкими шейдерами и ждёт приглашения.
  // Окно можно закрыть — установка идёт дальше; ссылку можно открыть снова, повтор безопасен.
  import Icon from '$lib/icons/Icon.svelte';
  import { layer } from '$lib/actions/layer';
  import { call, FILMING_SLUG, FILMING_WORLD, type FilmingStatus } from '$lib/bridge';
  import { app } from '$lib/state/app.svelte';
  import { go } from '$lib/state/router.svelte';
  import { sfx } from '$lib/sound/audio';
  import { filmingUi, progress, shaderName } from './state.svelte';

  let st = $state<FilmingStatus | null>(null);
  let error = $state<string | null>(null);
  let refreshed = false;
  /** Образ ролика надет на аккаунт (есть что вернуть); note — что сказать после «Нарядить» */
  let dressed = $state(false);
  let note = $state<string | null>(null);
  let busy = $state(false);
  void call('filming_dressed').then((d) => (dressed = d)).catch(() => undefined);

  const friend = $derived(st?.friend ?? filmingUi.friend);
  const count = $derived(st ? progress(st.parts) : { done: 0, total: 0 });

  async function begin() {
    error = null;
    try {
      st = await call('filming_start', { friend: filmingUi.friend });
    } catch (e) {
      error = (e as Error).message;
    }
  }

  $effect(() => {
    void begin();
    const t = setInterval(async () => {
      if (st && st.state !== 'running') return;
      try {
        const next = await call('filming_status');
        if (next) st = next;
      } catch {
        /* ядро занято — спросим ещё раз */
      }
    }, 700);
    return () => clearInterval(t);
  });

  // готово — сборка появилась в Библиотеке
  $effect(() => {
    if (st?.state === 'done' && !refreshed) {
      refreshed = true;
      sfx('ready');
      void app.refreshLibrary();
    }
  });

  function close() {
    filmingUi.close();
    sfx('close');
  }
  async function cancel() {
    await call('filming_cancel').catch(() => false);
  }
  async function retry() {
    refreshed = false;
    await begin();
  }
  // «Играть»: сначала образ героя на свой аккаунт — как «Надеть» в Мастерской (что не куплено, не наденется), потом игра.
  // Не вышло (нет сети) — играем всё равно: в мире-сцене Nexus и так покажет образы ролей на этом ПК.
  async function play() {
    busy = true;
    try {
      await call('filming_dress', { on: true });
      dressed = true;
    } catch {
      /* без интернета образ не сверить — в мире-сцене образы ролей всё равно видны */
    }
    busy = false;
    filmingUi.close();
    await app.launch(FILMING_SLUG, FILMING_WORLD);
  }
  async function undress() {
    busy = true;
    note = null;
    try {
      const r = await call('filming_dress', { on: false });
      dressed = r.dressed;
      note = 'Твой прежний образ вернулся во все сборки с VORDA Nexus.';
    } catch (e) {
      note = (e as Error).message;
    }
    busy = false;
  }
  function friends() {
    filmingUi.close();
    go({ name: 'friends' });
  }
</script>

<div class="veil" onpointerdown={close} aria-hidden="true"></div>
<div class="fm panel" role="dialog" aria-modal="true" aria-labelledby="fm-t" use:layer={{ close, modal: true }}>
  <div class="hd">
    <span class="ic"><Icon name="camera" size={22} /></span>
    <div class="ht">
      <div class="lbl">{friend ? 'Второй ПК · друг' : 'Ролик «Зовёшь друга»'}</div>
      <h2 id="fm-t" class="disp">VORDA Съёмка</h2>
    </div>
    <button class="ibtn fx" onclick={close} aria-label="Закрыть"><Icon name="x" size={18} /></button>
  </div>

  {#if error && !st}
    <p class="err">{error}</p>
    <div class="acts">
      <button class="btn primary fx" onclick={retry}><Icon name="refresh" size={16} />Повторить</button>
      <button class="btn fx" onclick={close}>Закрыть</button>
    </div>
  {:else if !st}
    <p class="muted">Готовим установку…</p>
  {:else}
    <p class="lead">
      {#if friend}
        Ставим ту же сборку, что у друга: Fabric 1.21.1, Sodium, Iris, лёгкие шейдеры MakeUp, VORDA Nexus и Link. Дальше друг позовёт
        тебя в свой мир-сцену.
      {:else}
        Ставим сборку для съёмки: Fabric 1.21.1, Sodium, Iris, шейдеры Complementary, VORDA Nexus, Link и Carpet (боты-актёры) — и
        мир-сцену: дом друга с дверью, поляна с цветами, вид на закат. Сцена построится сама, когда войдёшь в мир.
      {/if}
    </p>

    <ul class="parts" aria-label="Что ставим">
      {#each st.parts as p (p.id)}
        <li class="part {p.status}">
          <span class="dot" aria-hidden="true"></span>
          <span class="name">{p.title}{#if p.detail}<small>{p.detail}</small>{/if}</span>
          {#if p.status === 'ok'}<Icon name="check" size={16} />{/if}
        </li>
      {/each}
    </ul>

    {#if st.state === 'running'}
      <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax={count.total} aria-valuenow={count.done}><i style:width="{count.total ? (count.done / count.total) * 100 : 0}%"></i></div>
      <div class="acts">
        <span class="muted small grow">Можно закрыть окно — установка продолжится.</span>
        <button class="btn fx" onclick={cancel}>Отменить</button>
        <button class="btn fx" onclick={close}>Свернуть</button>
      </div>
    {:else if st.state === 'failed'}
      <p class="err">{st.error ?? 'Установка не удалась.'}</p>
      <div class="acts">
        <button class="btn primary fx" onclick={retry}><Icon name="refresh" size={16} />Повторить</button>
        <button class="btn fx" onclick={close}>Закрыть</button>
      </div>
    {:else if st.state === 'canceled'}
      <p class="muted">Установка отменена. Уже скачанное останется — повтор доставит остальное.</p>
      <div class="acts">
        <button class="btn primary fx" onclick={retry}><Icon name="refresh" size={16} />Продолжить установку</button>
        <button class="btn fx" onclick={close}>Закрыть</button>
      </div>
    {:else if friend}
      <div class="done">
        <b>Готово — сборка «VORDA Съёмка» в Библиотеке.</b>
        <ol>
          <li>Включи запись: <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd> (Xbox Game Bar) или OBS, 60 кадров/с.</li>
          <li>Жди приглашения: друг позовёт тебя из игры — нажми «Присоединиться». Ты появишься в доме за дверью.</li>
          <li>В игре — <kbd>F1</kbd> (без интерфейса). Шейдеры {shaderName(st.shader)} — сменить можно клавишей <kbd>O</kbd>.</li>
        </ol>
      </div>
      <div class="acts">
        <button class="btn primary fx" onclick={friends}><Icon name="friends" size={16} />К друзьям</button>
        <button class="btn fx" onclick={close}>Закрыть</button>
      </div>
    {:else}
      <div class="done">
        <b>Готово — сборка «VORDA Съёмка» в Библиотеке.</b>
        <ol>
          <li>«Играть в мире-сцене» — дом, поляна и метки построятся сами за пару секунд. На тебя наденется образ героя ролика (крылья, корона, аура).</li>
          <li>Включи запись: <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd> (Xbox Game Bar) или OBS, 60 кадров/с.</li>
          <li>Можно одному: <code>/function vorda:take</code> — боты-актёры в образах играют весь ролик, камера сама снимает планы F01–F04 (~10 с). Повтор — та же команда.</li>
          <li>С живым другом: «Открыть мир друзьям» → «Позвать» — он появится в доме за дверью. Все команды — <code>/function vorda:help</code>.</li>
        </ol>
        <span class="muted small">Шейдеры: {shaderName(st.shader)}. Файлы клади в Desktop\VORDA-footage — нарежем сами.</span>
      </div>
      {#if note}<p class="muted small">{note}</p>{/if}
      <div class="acts">
        {#if dressed}<button class="btn fx grow-left" onclick={undress} disabled={busy}>Вернуть мой образ</button>{/if}
        <button class="btn primary fx" onclick={play} disabled={busy || app.game.state !== 'idle'}><Icon name="play" size={16} />Играть в мире-сцене</button>
        <button class="btn fx" onclick={close}>Закрыть</button>
      </div>
    {/if}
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
  .fm {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(620px, calc(100vw - 32px));
    max-height: calc(100vh - 64px);
    overflow: auto;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 14px;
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
  .err {
    margin: 0;
    color: var(--bad);
    line-height: 1.45;
  }
  .parts {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
  }
  .part {
    --c: var(--ink-4);
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.03);
  }
  .part.ok {
    --c: var(--ok);
    color: var(--ink-2);
  }
  .part.ok :global(svg) {
    color: var(--ok);
  }
  .part.fail {
    --c: var(--bad);
  }
  .part.running {
    --c: var(--ac);
    background: rgba(255, 255, 255, 0.055);
  }
  .dot {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--c);
  }
  .part.pending .dot {
    background: none;
    box-shadow: inset 0 0 0 2px var(--c);
  }
  /* идущий шаг — мягкое «дыхание»; при «уменьшить движение» — реже */
  .part.running .dot {
    animation: breathe 1.6s ease-in-out infinite;
  }
  @media (prefers-reduced-motion: reduce) {
    .part.running .dot {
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
  .name small {
    color: var(--ink-3);
    font-size: 12px;
  }
  .bar {
    height: 4px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.07);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transition: width 0.4s ease;
  }
  .done {
    display: grid;
    gap: 8px;
    padding: 14px 16px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
  }
  .done ol {
    margin: 0;
    padding-left: 20px;
    display: grid;
    gap: 6px;
    color: var(--ink-2);
    line-height: 1.45;
  }
  kbd,
  code {
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.08);
    font-size: 12px;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 8px;
    justify-content: flex-end;
  }
  .grow {
    flex: 1;
  }
  .grow-left {
    margin-right: auto;
  }
</style>
