// «Проверка VORDA» (app/src-tauri/src/selftest.rs, журнал docs/handoff/selftest.md): лаунчер сам ставит тестовые сборки,
// запускает каждую до мира, мерит FPS и собирает отчёт. Состояние — опросом selftest_status (ядро отдаёт его из памяти).

export type SelftestStatus = 'pending' | 'running' | 'ok' | 'warn' | 'fail' | 'skip';

export interface SelftestCheck {
  id: string;
  title: string;
  status: SelftestStatus;
  detail: string;
}

export interface SelftestStep {
  id: string;
  title: string;
  what: string;
  status: SelftestStatus;
  /** Что идёт сейчас */
  now: string;
  done: number | null;
  total: number | null;
  checks: SelftestCheck[];
  startedAt: number | null;
  endedAt: number | null;
  fps: { avgFps: number; low1: number; seconds?: number } | null;
  hasScreenshot: boolean;
}

export interface SelftestOptions {
  /** Мерить FPS (+2 минуты в мире на сборку с VORDA Nexus) */
  fps: boolean;
  /** Ждать друга со второго ПК в мире Fabric */
  friend: boolean;
  /** Этот ПК — гость */
  guest: boolean;
  /** Пусто — все сборки */
  packs: string[];
}

export interface SelftestRun {
  id: string;
  startedAt: string;
  finishedAt: string | null;
  state: 'running' | 'done' | 'canceled';
  options: SelftestOptions;
  steps: SelftestStep[];
  current: string | null;
  /** voice — интерфейс проверяет микрофон; friend — ждём друга; guest — подтверди вход */
  waiting: 'voice' | 'friend' | 'guest' | null;
  system: Record<string, unknown>;
  launcherVersion: string;
  report: string | null;
  sent: string | null;
}

export interface SelftestVoice {
  mic: 'ok' | 'silent' | 'denied' | 'none' | 'error';
  level: number;
  rtc: boolean;
  devices: number;
  error?: string;
}

/** Сборки проверки — как в ядре (selftest.rs → PACKS) */
export const SELFTEST_PACKS: { id: string; title: string; what: string }[] = [
  { id: 'vanilla-optifine', title: 'Minecraft 1.20.1 + OptiFine', what: 'Игра без модов с OptiFine' },
  { id: 'fabric-iris', title: 'Fabric 1.21.1 + Sodium + Iris', what: 'Шейдеры через Iris, VORDA Nexus и Link, мир для друга' },
  { id: 'forge-optifine', title: 'Forge 1.20.1 + OptiFine', what: 'OptiFine как мод Forge, шейдеры через OptiFine, Nexus и Link' },
  { id: 'challenge', title: 'Сборка испытаний (1.21.11)', what: 'Fabric, VORDA Nexus и FPS-бустер' },
];

export interface SelftestCommands {
  selftest_status: [void, SelftestRun | null];
  selftest_start: [{ options: SelftestOptions }, SelftestRun];
  selftest_cancel: [void, boolean];
  /** Не ждать друга / подтверждения гостя */
  selftest_skip: [void, void];
  selftest_voice: [{ result: SelftestVoice }, void];
  selftest_guest: [{ joined: boolean; note?: string }, void];
  /** Пересобрать архив отчёта → путь */
  selftest_report: [void, string];
  /** Показать архив в Проводнике */
  selftest_open_report: [void, void];
  /** «Отправить команде» → номер обращения */
  selftest_send: [void, string];
  /** Забыть законченную проверку */
  selftest_clear: [void, boolean];
}

type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof SelftestCommands]: (a: SelftestCommands[K][0]) => Promise<SelftestCommands[K][1]> };
type MockHandlers = { [K in keyof SelftestCommands]: (a: SelftestCommands[K][0]) => Promise<SelftestCommands[K][1]> | SelftestCommands[K][1] };

export function selftestTauri(call: Call): Handlers {
  return {
    selftest_status: () => call('selftest_status'),
    selftest_start: ({ options }) => call('selftest_start', { options }),
    selftest_cancel: () => call('selftest_cancel'),
    selftest_skip: () => call('selftest_skip'),
    selftest_voice: ({ result }) => call('selftest_voice', { result }),
    selftest_guest: ({ joined, note }) => call('selftest_guest', { joined, note: note ?? null }),
    selftest_report: () => call('selftest_report'),
    selftest_open_report: () => call('selftest_open_report'),
    selftest_send: () => call('selftest_send'),
    selftest_clear: () => call('selftest_clear'),
  };
}

/* ---------- Мок для браузерного превью: весь сценарий за ~40 секунд ---------- */

type C = SelftestCheck;
const ck = (id: string, title: string, status: SelftestStatus, detail: string): C => ({ id, title, status, detail });

/** Что «увидит» мок в каждой сборке (одно замечание и одна поломка — чтобы было видно все цвета) */
const MOCK_RESULT: Record<string, { checks: C[]; fps?: { avgFps: number; low1: number } }> = {
  'vanilla-optifine': {
    checks: [
      ck('prepare', 'Подготовка сборки', 'ok', 'Сборка и мир созданы, скачаны: OptiFine'),
      ck('start', 'Запуск игры', 'ok', 'Java запустилась'),
      ck('menu', 'Главное меню', 'ok', 'Через 41 с после запуска'),
      ck('world', 'Новый мир', 'ok', 'Создан и загружен за 18 с'),
      ck('stable', 'Без вылетов', 'ok', '46 с в мире'),
      ck('optifine', 'OptiFine', 'ok', 'OptiFine 1.20.1 HD U I6'),
      ck('exit', 'Выход из игры', 'ok', 'Игра закрыта проверкой'),
    ],
  },
  'fabric-iris': {
    fps: { avgFps: 74, low1: 31 },
    checks: [
      ck('prepare', 'Подготовка сборки', 'ok', 'Сборка и мир созданы, скачаны: моды с Modrinth, шейдеры MakeUp'),
      ck('start', 'Запуск игры', 'ok', 'Java запустилась'),
      ck('menu', 'Главное меню', 'ok', 'Через 52 с после запуска'),
      ck('world', 'Новый мир', 'ok', 'Создан и загружен за 23 с'),
      ck('stable', 'Без вылетов', 'ok', '131 с в мире'),
      ck('sodium', 'Sodium', 'ok', 'Загружен'),
      ck('iris', 'Iris', 'ok', 'Загружен'),
      ck('shaders', 'Шейдеры', 'warn', 'MakeUp загружены через Iris, но в журнале есть ошибки шейдеров: 2'),
      ck('nexus', 'VORDA Nexus', 'ok', 'Мод загрузился'),
      ck('bridge', 'Мод ↔ лаунчер', 'ok', 'Мод обращается к лаунчеру: social, status'),
      ck('cosmetics', 'Косметика', 'ok', 'Образ из Мастерской передан моду — как выглядит, видно в игре (F5)'),
      ck('fps', 'FPS', 'ok', 'В среднем 74 FPS, 1 % худших кадров — 31 FPS'),
      ck('link', 'VORDA Link', 'ok', 'мод на месте 1.0.4 (сайт)'),
      ck('exit', 'Выход из игры', 'ok', 'Игра закрыта проверкой'),
    ],
  },
  'forge-optifine': {
    checks: [
      ck('prepare', 'Подготовка сборки', 'ok', 'Сборка и мир созданы, скачаны: OptiFine, шейдеры MakeUp'),
      ck('start', 'Запуск игры', 'ok', 'Java запустилась'),
      ck('menu', 'Главное меню', 'ok', 'Через 96 с после запуска'),
      ck('world', 'Новый мир', 'ok', 'Создан и загружен за 31 с'),
      ck('stable', 'Без вылетов', 'fail', 'Шейдеры уронили игру'),
      ck('optifine', 'OptiFine', 'ok', 'OptiFine 1.20.1 HD U I6'),
      ck('shaders', 'Шейдеры', 'warn', 'В журнале не видно, что OptiFine включил MakeUp — посмотри на снимок'),
      ck('nexus', 'VORDA Nexus', 'ok', 'Мод загрузился'),
      ck('exit', 'Выход из игры', 'ok', 'Игра закрылась'),
    ],
  },
  challenge: {
    fps: { avgFps: 142, low1: 64 },
    checks: [
      ck('prepare', 'Подготовка сборки', 'ok', 'Сборка и тестовый мир созданы'),
      ck('start', 'Запуск игры', 'ok', 'Java запустилась'),
      ck('menu', 'Главное меню', 'ok', 'Через 38 с после запуска'),
      ck('world', 'Новый мир', 'ok', 'Создан и загружен за 15 с'),
      ck('stable', 'Без вылетов', 'ok', '128 с в мире'),
      ck('nexus', 'VORDA Nexus', 'ok', 'Мод загрузился'),
      ck('fps', 'FPS', 'ok', 'В среднем 142 FPS, 1 % худших кадров — 64 FPS'),
      ck('boost', 'FPS-бустер', 'ok', 'Подключено модов: 6'),
      ck('exit', 'Выход из игры', 'ok', 'Игра закрыта проверкой'),
    ],
  },
};

const verdict = (checks: C[]): SelftestStatus =>
  checks.some((c) => c.status === 'fail') ? 'fail' : checks.some((c) => c.status === 'warn') ? 'warn' : checks.length && checks.every((c) => c.status === 'skip') ? 'skip' : 'ok';

export function selftestMock(): MockHandlers {
  let run: SelftestRun | null = null;
  let voice: SelftestVoice | null = null;
  let guest: { joined: boolean; note?: string } | null = null;
  let skip = false;
  let cancel = false;
  const step = (id: string) => run!.steps.find((s) => s.id === id)!;
  const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

  async function drive() {
    const r = run!;
    const sys = step('system');
    Object.assign(sys, { status: 'running', now: 'Смотрим видеокарту, память и место', startedAt: Date.now() });
    await sleep(1200);
    sys.checks = [
      ck('opengl', 'Видеокарта и OpenGL', 'ok', 'OpenGL 4.6 — NVIDIA GeForce GTX 1060 6GB'),
      ck('memory', 'Оперативная память', 'ok', '15.9 ГБ, свободно 9.2 ГБ'),
      ck('disk', 'Место на диске', 'ok', 'Свободно 58.4 ГБ'),
      ck('java', 'Java', 'ok', 'Java от Mojang — лаунчер скачает нужную версию сам'),
      ck('account', 'Аккаунт VORDA', 'ok', 'Вход выполнен'),
      ck('site', 'Связь с сайтом', 'ok', 'playvorda.ru отвечает'),
    ];
    Object.assign(sys, { status: verdict(sys.checks), now: '', endedAt: Date.now() });
    r.system = { os: 'Windows 10 Pro 22H2', cpu: 'Intel Core i5-10400F (12 потоков)', gpu: 'NVIDIA GeForce GTX 1060 6GB', gl: '4.6.0 NVIDIA 551.86', ram: '15.9 ГБ', disk: '58.4 ГБ' };

    const v = step('voice');
    Object.assign(v, { status: 'running', now: 'Проверяем микрофон и голос на сайте', startedAt: Date.now() });
    r.waiting = 'voice';
    for (let i = 0; i < 40 && !voice && !cancel; i++) await sleep(250);
    r.waiting = null;
    v.checks = [ck('voice-site', 'Голос на сайте', 'ok', 'Включён')];
    if (!voice) v.checks.push(ck('mic', 'Микрофон', 'skip', 'Окно лаунчера не ответило'));
    else {
      const mic: Record<SelftestVoice['mic'], C> = {
        ok: ck('mic', 'Микрофон', 'ok', `Слышно (уровень ${Math.round(voice.level * 100)} %), устройств ввода: ${voice.devices}`),
        silent: ck('mic', 'Микрофон', 'warn', 'Микрофон открылся, но тишина — он выключен или выбран не тот'),
        denied: ck('mic', 'Микрофон', 'fail', 'Windows не дала доступ к микрофону'),
        none: ck('mic', 'Микрофон', 'warn', 'Микрофона нет'),
        error: ck('mic', 'Микрофон', 'fail', voice.error ?? 'Не удалось открыть микрофон'),
      };
      v.checks.push(mic[voice.mic], voice.rtc ? ck('rtc', 'Связь для голоса (WebRTC)', 'ok', 'Работает') : ck('rtc', 'Связь для голоса (WebRTC)', 'fail', 'WebView не дал WebRTC'));
    }
    Object.assign(v, { status: verdict(v.checks), now: '', endedAt: Date.now() });

    for (const p of SELFTEST_PACKS.filter((p) => r.steps.some((s) => s.id === p.id))) {
      if (cancel) break;
      const s = step(p.id);
      r.current = p.id;
      Object.assign(s, { status: 'running', startedAt: Date.now() });
      const phases: [string, number][] = [
        ['Готовим тестовую сборку', 700],
        ['Скачиваем Minecraft', 1400],
        ['Скачиваем ресурсы игры', 1400],
        ['Игра загружается', 1500],
        ['Главное меню — открываем тестовый мир', 900],
      ];
      for (const [text, ms] of phases) {
        if (cancel) break;
        s.now = text;
        if (text.startsWith('Скачиваем')) {
          for (let d = 0; d <= 10 && !cancel; d++) {
            Object.assign(s, { done: d * 120, total: 1200 });
            await sleep(ms / 10);
          }
          Object.assign(s, { done: null, total: null });
        } else await sleep(ms);
      }
      const friend = p.id === 'fabric-iris' && r.options.friend;
      if (friend && !cancel) {
        r.waiting = 'friend';
        s.now = 'В мире. Позови друга: в игре Alt+V → «Позвать» или в лаунчере «Друзья» → «Позвать»';
        for (let i = 0; i < 40 && !skip && !cancel; i++) await sleep(250);
        r.waiting = null;
      }
      for (let left = 6; left > 0 && !cancel; left--) {
        s.now = r.options.fps && MOCK_RESULT[p.id].fps ? `В мире: замер FPS, ещё ~${left * 20} с` : `В мире, ещё ~${left * 7} с`;
        await sleep(400);
      }
      s.now = 'Закрываем игру';
      await sleep(500);
      const res = MOCK_RESULT[p.id];
      s.checks = cancel ? [ck('prepare', 'Подготовка сборки', 'skip', 'Прервано тестером')] : [...res.checks];
      if (!r.options.fps) s.checks = s.checks.map((c) => (c.id === 'fps' ? ck('fps', 'FPS', 'skip', 'Замер выключен') : c));
      if (friend) {
        s.checks.push(
          ck('friends-open', 'Мир открыт друзьям', 'ok', 'VORDA Link открыл мир'),
          skip ? ck('friend-join', 'Друг зашёл в мир', 'skip', 'Пропущено') : ck('friend-join', 'Друг зашёл в мир', 'warn', 'За 5 минут никто не зашёл'),
        );
        skip = false;
      }
      Object.assign(s, { status: verdict(s.checks), now: '', endedAt: Date.now(), fps: r.options.fps ? (res.fps ?? null) : null, hasScreenshot: !cancel });
    }

    if (r.options.guest && !cancel) {
      const g = step('guest');
      r.current = 'guest';
      r.waiting = 'guest';
      Object.assign(g, { status: 'running', now: 'Прими приглашение владельца и зайди к нему в мир, потом нажми «Зашёл» или «Не получилось»', startedAt: Date.now() });
      while (!guest && !skip && !cancel) await sleep(250);
      r.waiting = null;
      g.checks = [guest ? ck('guest', 'Вход в мир владельца', guest.joined ? 'ok' : 'fail', guest.joined ? 'Зашёл.' : `Не получилось. ${guest.note ?? ''}`.trim()) : ck('guest', 'Вход в мир владельца', 'skip', 'Пропущено')];
      Object.assign(g, { status: verdict(g.checks), now: '', endedAt: Date.now() });
    }
    for (const s of r.steps.filter((s) => s.status === 'pending' || s.status === 'running')) {
      Object.assign(s, { status: 'skip', now: '', checks: s.checks.length ? s.checks : [ck('skip', 'Проверка', 'skip', cancel ? 'Прервано тестером' : 'Не дошли')] });
    }
    Object.assign(r, { current: null, waiting: null, finishedAt: new Date().toISOString(), state: cancel ? 'canceled' : 'done', report: `C:\\Users\\Игрок\\Desktop\\VORDA-проверка-${r.startedAt.slice(0, 10)}.zip` });
  }

  const copy = () => (run ? (JSON.parse(JSON.stringify(run)) as SelftestRun) : null);
  return {
    selftest_status: () => copy(),
    selftest_start: ({ options }) => {
      if (run?.state === 'running') throw new Error('Проверка уже идёт.');
      voice = null;
      guest = null;
      skip = false;
      cancel = false;
      const blank = (id: string, title: string, what: string): SelftestStep => ({ id, title, what, status: 'pending', now: '', done: null, total: null, checks: [], startedAt: null, endedAt: null, fps: null, hasScreenshot: false });
      const packs = SELFTEST_PACKS.filter((p) => !options.packs.length || options.packs.includes(p.id));
      run = {
        id: String(Date.now()),
        startedAt: new Date().toISOString(),
        finishedAt: null,
        state: 'running',
        options,
        current: 'system',
        waiting: null,
        system: {},
        launcherVersion: '2.0.19',
        report: null,
        sent: null,
        steps: [
          blank('system', 'Компьютер', 'Видеокарта и OpenGL, память, место, Java, вход VORDA и связь с сайтом'),
          blank('voice', 'Голосовой чат', 'Микрофон, WebRTC и голос на сайте'),
          ...packs.map((p) => blank(p.id, p.title, p.what)),
          ...(options.guest ? [blank('guest', 'Вход к другу по приглашению', 'Второй ПК: прими приглашение владельца — лаунчер сам зайдёт в его мир')] : []),
        ],
      };
      void drive();
      return copy()!;
    },
    selftest_cancel: () => {
      cancel = true;
      return true;
    },
    selftest_skip: () => {
      skip = true;
    },
    selftest_voice: ({ result }) => {
      voice = result;
    },
    selftest_guest: (g) => {
      guest = g;
    },
    selftest_report: () => run?.report ?? '',
    selftest_open_report: () => {},
    selftest_send: async () => {
      await sleep(700);
      if (run) run.sent = 'T-48213';
      return 'T-48213';
    },
    selftest_clear: () => {
      if (run?.state === 'running') return false;
      run = null;
      return true;
    },
  };
}
