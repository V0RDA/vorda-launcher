<script lang="ts">
  // Настройки (ТЗ §4.8): Игра · Интерфейс · Звук · Аккаунт · Обновления.
  // Все ползунки — один Slider; значения сохраняются в Rust (save_preferences) и применяются сразу.
  // Волна 3: не узкая колонка, а сетка карточек на всю ширину; у каждой — значок и строка «зачем это».
  import Icon from '$lib/icons/Icon.svelte';
  import type { IconName } from '$lib/icons/icons';
  import Slider from '$lib/components/Slider.svelte';
  import Switch from '$lib/components/Switch.svelte';
  import GameAccounts from '$lib/auth/GameAccounts.svelte';
  // «Смотреть друга» — только со внутренним флагом (lib/watch/flag.ts): без него модулей нет в бандле
  import { loadWatch, loadWatchSettings } from '$lib/watch/flag';
  import type * as WatchMod from '$lib/watch/watch.svelte';
  // Голосовой — тоже за внутренним флагом (lib/voice/flag.ts)
  import { loadVoiceSettings } from '$lib/voice/flag';
  import { prefs } from '$lib/state/prefs.svelte';
  import { perf, GFX_LABEL } from '$lib/state/perf.svelte';
  import { app } from '$lib/state/app.svelte';
  import { router } from '$lib/state/router.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { call, type Accent, type Gfx, type Preferences } from '$lib/bridge';
  import type { SettingsGroup } from '$lib/logic/routes';
  import { gb, plural } from '$lib/logic/text';
  import { memMax, memRedFrom, MEM_MIN, MEM_STEP } from '$lib/logic/memory';
  import { sfx, audio } from '$lib/sound/audio';
  import { win } from '$lib/state/window.svelte';
  import { tour } from '$lib/tour/state.svelte';
  import { selftestUi } from '$lib/selftest/state.svelte';
  import { UI_SCALE_MAX, UI_SCALE_MIN, UI_SCALE_PRESETS, UI_SCALE_STEP, clampUiScale } from '$lib/logic/uiScale';

  // «Проверка VORDA»: пятый щелчок по номеру версии открывает скрытый пункт
  function tapVersion() {
    if (selftestUi.tap()) toasts.show({ title: 'Проверка VORDA', text: 'Пункт открыт — он ниже, под версией.', icon: 'gauge' });
  }

  let W = $state.raw<typeof WatchMod | null>(null);
  void loadWatch?.().then((m) => (W = m));
  const GROUPS: { id: SettingsGroup; label: string; icon: IconName }[] = [
    { id: 'game', label: 'Игра', icon: 'gamepad' },
    { id: 'ui', label: 'Интерфейс', icon: 'palette' },
    { id: 'sound', label: 'Звук', icon: 'volume' },
    { id: 'account', label: 'Аккаунт', icon: 'user' },
    { id: 'updates', label: 'Обновления', icon: 'refresh' },
  ];
  const cur = $derived(GROUPS.find((g) => g.id === group)!);
  // Окно игры (BRIDGE 1.5 gameWindow/gameWidth/gameHeight); у сборки можно переопределить в её настройках
  const GAME_SIZES = [
    [1280, 720],
    [1600, 900],
    [1920, 1080],
  ] as const;
  let group = $state<SettingsGroup>(router.route.name === 'settings' ? (router.route.group ?? 'game') : 'game');
  function pick(g: SettingsGroup) {
    group = g;
    router.replace({ name: 'settings', group: g });
    sfx('select');
  }

  const v = $derived(prefs.v);
  const scale = $derived(clampUiScale(v.uiScale ?? 100));
  const set = <K extends keyof Preferences>(k: K, val: Preferences[K]) => prefs.set(k, val);
  const ram = $derived(app.system?.ramMb ?? 8192);

  // Локальные копии для ползунков: двигаются плавно, в настройки уходят сразу (prefs.set дебаунсит запись)
  let mem = $state(prefs.v.memoryMb);
  let sfxVol = $state(prefs.v.sfxVolume);
  let musVol = $state(prefs.v.musicVolume);
  // Настройки могут догрузиться из ядра уже после открытия страницы — ползунки идут за ними, а не застревают на значениях по умолчанию
  $effect(() => {
    mem = prefs.v.memoryMb;
    sfxVol = prefs.v.sfxVolume;
    musVol = prefs.v.musicVolume;
  });
  // Обновления (updater.rs): ядро проверяет подписанный latest.json и качает установщик в фоне; готово — «Перезапустить»
  let upd = $state<import('$lib/bridge').AppUpdate | null>(null);
  void call('app_check_update').then((r) => (upd = r)).catch(() => {});
  // «Для слабых ПК» — частный случай автонастройки: включается вместе с ней, выключение автонастройки снимает и его
  function setTuning(kind: 'auto' | 'low', on: boolean) {
    if (kind === 'low') {
      set('lowPcGame', on);
      if (on) set('autoTune', true);
    } else {
      set('autoTune', on);
      if (!on) set('lowPcGame', false);
    }
  }

  const ACCENTS: { id: Accent; label: string; color: string }[] = [
    { id: 'copper', label: 'Медь', color: '#F2A36C' },
    { id: 'patina', label: 'Патина', color: '#6BE0C4' },
    { id: 'amethyst', label: 'Аметист', color: '#B79CFF' },
    { id: 'frost', label: 'Иней', color: '#9CD3FF' },
  ];
  const GFX: { id: Gfx; text: string }[] = [
    { id: 'auto', text: 'Сам выбирает по FPS интерфейса' },
    { id: 'beauty', text: 'Живая сцена, частицы, параллакс' },
    { id: 'balance', text: 'Сцена живая, меньше частиц' },
    { id: 'low', text: 'Статичная сцена, без частиц и размытия' },
  ];
  const SEASON_MODES: [NonNullable<Preferences['season']>, string][] = [
    ['auto', 'По датам'],
    ['on', 'Всегда'],
    ['off', 'Выключена'],
  ];
  const SIZES: { id: Preferences['windowSize']; label: string }[] = [
    { id: '1280x720', label: '1280×720' },
    { id: '1366x768', label: '1366×768' },
    { id: '1390x930', label: '1390×930' },
    { id: '1440x900', label: '1440×900' },
    { id: '1920x1080', label: '1920×1080' },
  ];

  // «Где хранить игры»: перенос всей библиотеки на другой диск — ядро копирует и проверяет хэши
  let movePick = $state(false);
  let moving = $state<string | null>(null);
  async function moveStorage(drive: string) {
    moving = drive;
    try {
      const r = await call('storage_move', { drive });
      if (r.ok) {
        prefs.v.storagePath = r.root;
        toasts.ok('Хранилище перенесено', `${r.root} · ${r.message}`);
      } else toasts.error('Не удалось перенести', r.message);
    } catch (e) {
      toasts.error('Не удалось перенести', (e as Error).message);
    } finally {
      moving = null;
      movePick = false;
    }
  }
</script>

{#snippet hd(icon: IconName, title: string)}
  <header class="sh">
    <span class="si"><Icon name={icon} size={18} /></span>
    <span class="stt"><h3>{title}</h3></span>
  </header>
{/snippet}

<div class="st">
  <nav class="groups" aria-label="Группы настроек">
    <h1 class="disp">Настройки</h1>
    {#each GROUPS as g (g.id)}
      <button class="g fx tight" class:on={group === g.id} aria-current={group === g.id ? 'true' : undefined} onclick={() => pick(g.id)}><Icon name={g.icon} size={18} /><span class="gt"><b>{g.label}</b></span></button>
    {/each}
    <span class="saved muted" aria-live="polite">{prefs.saving ? 'Сохраняем…' : 'Всё сохранено'}</span>
  </nav>

  <div class="body scroll">
    {#key group}
      <header class="gh">
        <span class="gi"><Icon name={cur.icon} size={22} /></span>
        <div><h2 class="disp">{cur.label}</h2></div>
      </header>
      <div class="gp">
        {#if group === 'game'}
          <section class="box panel">
            {@render hd('hdd', 'Хранилище')}
            <div class="kv"><Icon name="hdd" /><span class="mono path">{v.storagePath || 'Не выбрано'}</span><button class="btn sm fx" aria-expanded={movePick} onclick={() => (movePick = !movePick)}>Перенести на другой диск</button></div>
            {#if movePick && app.system}
              <div class="drives" role="group" aria-label="Диск для хранилища">
                {#each app.system.disks.filter((x) => !v.storagePath.startsWith(x.path)) as d (d.path)}
                  <button class="chip fx tight" disabled={moving !== null} onclick={() => moveStorage(d.path)}>{moving === d.path ? 'Переносим…' : `${d.path} ${d.label} · свободно ${gb(d.freeMb)}`}</button>
                {:else}
                  <span class="muted small">Другого диска не нашли.</span>
                {/each}
              </div>
              <p class="muted small">Игры на время переноса недоступны.</p>
            {/if}
            {#if app.system}
              {@const d = app.system.disks.find((x) => v.storagePath.startsWith(x.path))}
              {#if d}<p class="muted small">На диске {d.path} свободно {gb(d.freeMb)}.</p>{/if}
            {/if}
          </section>
          <section class="box panel">
            {@render hd('memory', 'Память по умолчанию')}
            <Switch checked={v.memoryAuto} label="Подбирать для каждой сборки" hint="По числу модов и твоим {gb(ram)}" onchange={(x) => set('memoryAuto', x)} />
            <Slider
              label="Если не авто"
              bind:value={mem}
              min={MEM_MIN}
              max={memMax(ram)}
              step={MEM_STEP}
              dangerFrom={memRedFrom(ram)}
              disabled={v.memoryAuto}
              format={(x) => gb(x)}
              marks={[4096, 6144, 8192, 12288, 16384].filter((m) => m <= memMax(ram)).map((m) => ({ value: m, label: `${m / 1024}` }))}
              oninput={(x) => set('memoryMb', x)}
            />
          </section>
          <section class="box panel">
            {@render hd('fullscreen', 'Окно игры')}
            <div class="gwin" role="radiogroup" aria-label="Окно игры">
              <button class="gf fx" role="radio" aria-checked={v.gameFullscreen} class:on={v.gameFullscreen} onclick={() => (set('gameFullscreen', true), sfx('select'))}><b><Icon name="fullscreen" size={16} />На весь экран</b></button>
              <button class="gf fx" role="radio" aria-checked={!v.gameFullscreen} class:on={!v.gameFullscreen} onclick={() => (set('gameFullscreen', false), sfx('select'))}><b><Icon name="windowed" size={16} />В окне</b></button>
            </div>
            {#if !v.gameFullscreen}
              <div class="sizes" role="radiogroup" aria-label="Размер окна игры">
                {#each GAME_SIZES as [w, h] (w)}
                  <button class="chip fx tight" role="radio" aria-checked={v.gameWidth === w && v.gameHeight === h} class:on={v.gameWidth === w && v.gameHeight === h} onclick={() => (set('gameWidth', w), set('gameHeight', h))}>{w}×{h}</button>
                {/each}
              </div>
            {/if}
            <p class="muted small">F11 в игре переключает режим и сам Minecraft.</p>
          </section>
          <section class="box panel">
            {@render hd('bolt', 'FPS-бустер')}
            <Switch checked={!!v.boost} label="Включить во всех сборках" hint="Станет хуже или игра вылетит — выключится сам" onchange={(x) => (set('boost', x), void call('boost_set', { on: x }).catch(() => {}))} />
          </section>
          <section class="box panel">
            {@render hd('play', 'Запуск')}
            <Switch checked={v.autoTune} label="Автонастройка игры" hint="Графика и дальность прорисовки под твой ПК" onchange={(x) => setTuning('auto', x)} />
            <Switch checked={v.lowPcGame} label="Для слабых ПК во всех сборках" hint="Дальность 8, симуляция 6, без теней" onchange={(x) => setTuning('low', x)} />
            <Switch checked={v.closeOnLaunch} label="Сворачивать лаунчер при запуске игры" hint="Лаунчер засыпает и не отнимает FPS" onchange={(x) => set('closeOnLaunch', x)} />
            <!-- L12: на ноутбуке с двумя видеокартами Windows иначе запускает Minecraft на встроенной -->
            <Switch checked={v.discreteGpu !== false} label="Игра на мощной видеокарте" hint={app.system?.gameGpu?.hybrid ? `Java запустится на ${app.system.gameGpu.name}` : 'Если в ПК две видеокарты'} onchange={(x) => set('discreteGpu', x)} />
            <label class="fld"><span>Java</span><input class="input mono" placeholder="Автоматически" value={v.javaPath ?? ''} onchange={(e) => set('javaPath', e.currentTarget.value || null)} /></label>
          </section>
          <!-- Сверка с 1.x (29.11): эти переключатели были в «Настройках → Игра» 1.x; ядро их читает (prefs.rs) -->
          <section class="box panel">
            {@render hd('globe', 'В каждой сборке')}
            <Switch checked={v.vordaMod !== false} label="Мод VORDA Nexus" hint="Образ из Мастерской, друзья и голос в игре — где мод подходит к сборке" onchange={(x) => set('vordaMod', x)} />
            <Switch checked={v.autoRussian !== false} label="Русский язык игры" hint="Ставится сам при установке и запуске" onchange={(x) => set('autoRussian', x)} />
            <Switch checked={!!v.autoOpenWorld} label="Сразу открывать мир друзьям" hint="Через VORDA Link, как только зашёл в мир — без кнопки" onchange={(x) => set('autoOpenWorld', x)} />
          </section>
        {:else if group === 'ui'}
          <section class="box panel">
            {@render hd('palette', 'Акцент')}
            <div class="acc" role="radiogroup" aria-label="Цвет акцента">
              {#each ACCENTS as a (a.id)}
                <button class="sw fx" role="radio" aria-checked={v.accent === a.id} class:on={v.accent === a.id} onclick={() => (set('accent', a.id), sfx('select'))}>
                  <span class="dotc" style:background={a.color}></span>{a.label}
                </button>
              {/each}
            </div>
          </section>
          <section class="box panel">
            {@render hd('sparkles', 'Графика интерфейса')}
            <div class="gfx" role="radiogroup" aria-label="Уровень графики">
              {#each GFX as g (g.id)}
                <button class="gf fx" role="radio" aria-checked={v.gfx === g.id} class:on={v.gfx === g.id} onclick={() => (set('gfx', g.id), sfx('select'))}>
                  <b>{GFX_LABEL[g.id]}{#if g.id === 'auto' && v.gfx === 'auto'}{' → ' + GFX_LABEL[perf.level]}{/if}</b><span>{g.text}</span>
                </button>
              {/each}
            </div>
            {#if perf.fps}<p class="muted small">Замер при старте: {perf.fps} {plural(perf.fps, ['кадр', 'кадра', 'кадров'])} в секунду.</p>{/if}
            <Switch checked={!perf.motion} label="Уменьшить движение" hint="Без параллакса, частиц и плавных переходов{perf.reducedSystem ? ' · в системе включено, здесь можно вернуть анимации' : ''}" onchange={(x) => set('motion', x ? 'reduced' : perf.reducedSystem ? 'full' : 'system')} />
            <Switch checked={v.cardEffects} label="Эффекты карточек" hint="Угли, снег, искры над карточкой под курсором{perf.level === 'low' ? ' · на «Для слабых ПК» всегда выключены' : ''}" onchange={(x) => set('cardEffects', x)} />
            <div class="opt">
              <b class="ot">Зимняя тема</b>
              <span class="od">С 1 декабря по 15 января</span>
              <div class="seg" role="radiogroup" aria-label="Зимняя тема">
                {#each SEASON_MODES as [id, label] (id)}
                  <button class="chip fx tight" role="radio" aria-checked={(v.season ?? 'auto') === id} class:on={(v.season ?? 'auto') === id} onclick={() => (set('season', id), sfx('select'))}>{label}</button>
                {/each}
              </div>
            </div>
          </section>
          <section class="box panel">
            {@render hd('monitor', 'Окно и подсказки')}
            <div class="opt">
              <b class="ot">Размер окна</b>
              <div class="seg" role="radiogroup" aria-label="Размер окна">
                {#each SIZES as s (s.id)}
                  <button class="chip fx tight" role="radio" aria-checked={v.windowSize === s.id} class:on={v.windowSize === s.id} onclick={() => (set('windowSize', s.id), call('set_window_size', { size: s.id }))}>{s.label}</button>
                {/each}
              </div>
            </div>
            <Switch checked={win.full} label="Лаунчер на весь экран" hint="Кнопка в шапке справа или F11" onchange={() => win.toggle()} />
            <!-- 28.11: 90–150 % — владелец плохо видит мелкие буквы. Быстрые варианты + точно по 5 %; Ctrl +/−/0 из любого места -->
            <div class="opt">
              <b class="ot">Размер интерфейса</b>
              <div class="seg" role="radiogroup" aria-label="Размер интерфейса">
                {#each UI_SCALE_PRESETS as z (z)}
                  <button class="chip fx tight" role="radio" aria-checked={scale === z} class:on={scale === z} onclick={() => (set('uiScale', z), sfx('select'))}>{z} %</button>
                {/each}
              </div>
              <!-- точнее — по 5 %; применяется, когда отпустил ползунок: зум на каждом шаге перестраивал бы окно под курсором -->
              <Slider label="Точнее" value={scale} min={UI_SCALE_MIN} max={UI_SCALE_MAX} step={UI_SCALE_STEP} format={(x) => `${x} %`} onchange={(x) => set('uiScale', clampUiScale(x))} />
              <small class="muted">Ctrl и «+» — крупнее, Ctrl и «−» — мельче, Ctrl и 0 — обычный размер. Работает в любом месте лаунчера.</small>
            </div>
            <div class="opt">
              <b class="ot">Обучение</b>
              <button class="btn ghost fx" onclick={() => tour.start(app.account?.id)}><Icon name="flag" size={16} />Показать, где что в лаунчере</button>
            </div>
            <Switch checked={v.keyHints} label="Подсказки клавиш" hint="Esc — назад, Tab — центр управления" onchange={(x) => set('keyHints', x)} />
            <Switch checked={v.clock24} label="24-часовой формат" onchange={(x) => set('clock24', x)} />
            <Switch checked={v.sleepEnabled} label="Засыпать через минуту без действий" hint="Останавливает анимации и звук" onchange={(x) => set('sleepEnabled', x)} />
          </section>
        {:else if group === 'sound'}
          <section class="box panel">
            {@render hd('volume', 'Звуки интерфейса')}
            <Switch checked={v.sfx} label="Звуки" onchange={(x) => set('sfx', x)} />
            <Slider label="Громкость звуков" bind:value={sfxVol} min={0} max={100} step={1} disabled={!v.sfx} format={(x) => `${x} %`} oninput={(x) => set('sfxVolume', x)} onchange={() => audio.play('select')} />
          </section>
          <section class="box panel">
            {@render hd('music', 'Музыка')}
            <Switch checked={v.music} label="Фоновая музыка" hint="Во время игры — на паузе" onchange={(x) => set('music', x)} />
            <Slider label="Громкость музыки" bind:value={musVol} min={0} max={100} step={1} disabled={!v.music} format={(x) => `${x} %`} oninput={(x) => set('musicVolume', x)} />
          </section>
          {#if loadVoiceSettings}
            <section class="box panel">
              {@render hd('phone', 'Голосовой чат')}
              {#await loadVoiceSettings() then M}<M.default />{/await}
            </section>
          {/if}
          <section class="box panel">
            {@render hd('dnd', 'Не беспокоить')}
            <Switch checked={v.dnd} label="Не беспокоить" hint="Без звука и всплывашек" onchange={(x) => set('dnd', x)} />
          </section>
        {:else if group === 'account'}
          <section class="box panel">
            {@render hd('user', 'Аккаунт VORDA')}
            <div class="kv"><Icon name="user" /><span><b>{app.account?.nick}</b> · <span class="muted">{app.account?.email}</span></span>
              <button class="btn sm fx" onclick={() => call('open_url', { url: 'https://playvorda.ru/account' })}><Icon name="external" size={14} />На сайте</button>
              <button class="btn sm danger fx" onclick={() => app.signOut()}><Icon name="logout" size={14} />Выйти</button>
            </div>
            <!-- Linux без GNOME Keyring/KWallet: вход хранится в зашифрованном файле — ядро присылает готовый текст -->
            {#if app.system?.secretWarning}<p class="secret-warn" role="note"><Icon name="alert" size={16} />{app.system.secretWarning}</p>{/if}
          </section>
          <section class="box panel">
            {@render hd('shield', 'Игровые аккаунты')}
            <GameAccounts />
          </section>
          <section class="box panel">
            {@render hd('eye', 'Приватность')}
            <Switch checked={v.shareActivity} label="Показывать друзьям, во что играю" onchange={(x) => set('shareActivity', x)} />
            <!-- Воронка новых игроков (usage.rs): случайный номер установки и шаги, без ника, переписки и IP -->
            <Switch checked={v.usageStats} label="Анонимная статистика" hint="Где новичкам трудно и что ломается — без ника, переписки и IP" onchange={(x) => set('usageStats', x)} />
          </section>
          {#if W?.watch.enabled && loadWatchSettings}
            <section class="box panel">
              {@render hd('eye', 'Трансляция для друзей')}
              {#await loadWatchSettings() then M}<M.default />{/await}
            </section>
          {/if}
        {:else}
          <section class="box panel">
            {@render hd('cube', 'Версия лаунчера')}
            <div class="kv"><Icon name="cube" /><span>VORDA Launcher <button class="vtap mono" onclick={tapVersion} aria-label="Версия лаунчера">{upd?.current ?? '…'}</button></span></div>
            {#if upd && !upd.configured}
              {#if app.system?.platform === 'linux'}
                <!-- Linux: автообновление только для установщика Windows (updater.rs); здесь — пакет с сайта -->
                <div class="kv"><Icon name="download" /><span>На Linux новая версия ставится пакетом — AppImage или .deb с сайта</span><button class="btn sm fx" onclick={() => call('open_url', { url: 'https://playvorda.ru/download' })}>Открыть сайт</button></div>
              {:else}
                <p class="muted small">Проверка обновлений появится позже.</p>
              {/if}
            {:else if upd?.ready}
              <div class="kv"><Icon name="download" /><span>Готова версия <b class="mono">{upd.latest}</b> — встанет при закрытии лаунчера</span><button class="btn sm primary fx" onclick={() => call('app_update_restart')}>Перезапустить</button></div>
            {:else if upd?.state === 'downloading'}
              <p class="muted small">Скачиваем версию {upd.latest} в фоне — играть можно.</p>
            {:else if upd?.state === 'error' || upd?.state === 'unsigned'}
              <!-- Сверка с 1.x (29.11): сбой обновления раньше выглядел как «Установлена последняя версия» -->
              <div class="kv">
                <Icon name="info" />
                <span>{upd.state === 'unsigned' ? 'Обновление не прошло проверку подписи — не ставим' : 'Не получилось проверить или скачать обновление'}{upd.error ? `: ${upd.error}` : ''}</span>
                <button class="btn sm fx" onclick={() => ((upd = { ...upd!, state: 'checking' }), void call('app_check_update').then((r) => (upd = r)).catch(() => {}))}>Проверить снова</button>
                {#if upd.url}<button class="btn sm fx" onclick={() => call('open_url', { url: upd!.url! })}>Скачать с сайта</button>{/if}
              </div>
            {:else if upd?.state === 'checking'}
              <p class="muted small">Проверяем обновления…</p>
            {:else if upd?.latest && upd.latest !== upd.current}
              <div class="kv"><Icon name="download" /><span>Вышла версия <b class="mono">{upd.latest}</b></span>{#if upd.url}<button class="btn sm primary fx" onclick={() => call('open_url', { url: upd!.url! })}>Скачать</button>{/if}</div>
            {:else if upd}
              <p class="muted small">Установлена последняя версия.</p>
            {/if}
          </section>
          {#if selftestUi.unlocked}
            <!-- 04.12: «Проверка VORDA» для тестеров (selftest.rs). Пункт скрыт: ссылка vorda://selftest или 5 щелчков по версии -->
            <section class="box panel">
              {@render hd('gauge', 'Проверка VORDA')}
              <div class="kv"><Icon name="gamepad" /><span>Лаунчер сам запустит тестовые сборки, проверит игру, шейдеры, Nexus и голос и соберёт отчёт для команды</span><button class="btn sm primary fx" onclick={() => selftestUi.show()}>Открыть</button></div>
            </section>
          {/if}
        {/if}
      </div>
    {/key}
  </div>
</div>

{#if selftestUi.open}
  {#await import('$lib/selftest/SelfTest.svelte') then M}<M.default />{/await}
{/if}

<style>
  .vtap {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font-weight: 700;
    cursor: default;
  }
  .secret-warn {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 10px 0 0;
    color: var(--warn, var(--ac));
    font-size: 14px;
  }
  /* L21: строка «подпись слева — выбор справа», как у переключателей. Раньше подпись была с классом .st —
     тем же, что у сетки всей страницы (260px + колонка, отступ 48px): текст сжимался по слову в строку,
     а строка распирала карточку, и кнопки соседних строк вылезали за край и на соседнюю колонку. */
  .opt {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
    padding: 12px 14px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.035);
  }
  /* название и кнопки — в одну строку (не влезают — кнопки переносятся под название), пояснение — на всю ширину ниже */
  .ot {
    flex: 1 1 auto;
    min-width: 0;
  }
  .od {
    order: 3;
    flex: 1 1 100%;
    margin-top: -6px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .seg {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .st {
    height: 100%;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: 260px minmax(0, 1fr);
    gap: 32px;
    padding: 8px 0 0 48px;
  }
  .groups {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  h1 {
    font-size: 26px;
    font-weight: 700;
    margin-bottom: 14px;
  }
  .g {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    text-align: left;
    border-radius: var(--r1);
    font-weight: 700;
    color: var(--ink-3);
  }
  .g:hover {
    background: var(--fill);
    color: #fff;
  }
  .g.on {
    background: var(--fill-2);
    color: #fff;
    box-shadow: inset 3px 0 0 var(--ac);
  }
  .gt {
    display: grid;
    gap: 1px;
    min-width: 0;
  }
  .gh {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .gh h2 {
    font-size: 24px;
    font-weight: 700;
  }
  .gi {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    color: var(--ac);
  }
  .sh {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .si {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: var(--r1);
    background: var(--fill);
    color: var(--ac);
    flex: none;
  }
  .stt {
    display: grid;
    gap: 1px;
  }
  .stt h3 {
    font-size: 15px;
    font-weight: 800;
  }
  .gwin {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .gf b {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .saved {
    margin-top: 12px;
    font-size: 12px;
    padding-left: 12px;
  }
  .body {
    min-height: 0;
    padding: 8px 32px 48px 0;
    /* полоса ползунка двигается transform'ом на всю свою ширину — без этого во «Звуке» появлялась
       горизонтальная прокрутка на громкости 100 % */
    overflow-x: hidden;
  }
  /* карточки на всю ширину колонками (без дыр между карточками разной высоты): 1–3 колонки по ширине окна */
  .gp {
    column-width: 440px;
    column-gap: 16px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .box {
    display: grid;
    /* ни одна строка не растягивает карточку шире колонки: длинное переносится внутри */
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    padding: 18px 20px;
    margin-bottom: 16px;
    break-inside: avoid;
  }
  .kv {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  .kv > span {
    flex: 1;
    min-width: 0;
  }
  .path {
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 12px;
  }
  .fld {
    display: grid;
    gap: 6px;
  }
  .fld > span {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .drives {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .acc,
  .sizes {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .sw {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
    font-weight: 700;
  }
  .sw.on {
    box-shadow: inset 0 0 0 2px var(--ac);
  }
  .dotc {
    width: 16px;
    height: 16px;
    border-radius: 50%;
  }
  .gfx {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
  }
  .gf {
    display: grid;
    gap: 2px;
    padding: 12px 14px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
    text-align: left;
  }
  .gf span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .gf.on {
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 2px var(--ac);
  }
</style>
