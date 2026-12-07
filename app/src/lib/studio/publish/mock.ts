// Студия: publish — мок для браузерного превью (скриншоты владельцу). Сборка «Заря пустошей», Forge 1.20.1.
import type {
  Diagnosis,
  ExportResult,
  FirstRunPreview,
  MenuKind,
  Overview,
  PageDraft,
  Patch,
  Plan,
  PlanFile,
  PublishState,
  Release,
  Stats,
  Target,
  Trial,
} from './types';

const FP = 'a41c09d2e7b3f550';

function state(): PublishState {
  return {
    name: 'Заря пустошей',
    summary: 'Выживание на руинах: дирижабли Create, редкие ресурсы и тёплые вечера у маяка.',
    description: '',
    author: 'Автор',
    versionDraft: '',
    changelogDraft: '',
    firstRun: {
      preset: 'normal',
      authorKeys: true,
      overrides: {},
      servers: [{ name: 'VORDA Hub', address: 'hub.playvorda.ru' }],
      book: {
        title: 'Добро пожаловать',
        author: 'Автор',
        pages: ['Привет! Это «Заря пустошей».', 'Начни с маяка на востоке — там первая глава квестов.'],
      },
      menu: { panorama: false, music: true, logo: false },
    },
    ownMods: ['zarya-utils-1.0.jar'],
    releases: [
      {
        version: '1.1.2',
        at: '2026-11-28T18:10:00Z',
        changelog: 'Что нового в 1.1.2\n• Исправлен вылет в Незере.',
        fingerprint: 'f0',
        mods: 206,
        snapshotId: 'pack-1764353400000',
      },
      {
        version: '1.2.0',
        at: '2026-12-05T16:42:00Z',
        changelog: 'Что нового в 1.2.0\n• Добавлены Create: Steam & Rails.',
        fingerprint: 'old-fp',
        mods: 210,
        snapshotId: 'pack-1764952920000',
      },
    ],
    trials: [
      {
        at: '2026-12-05T16:30:00Z',
        launcher: '2.0.22',
        fingerprint: 'old-fp',
        kind: 'author',
        reachedMenu: true,
        secondsToMenu: 108,
        crashed: false,
        crashTitle: null,
        mods: 210,
        renderer: 'NVIDIA GeForce GTX 1060 6GB',
      },
    ],
  };
}

export function mockOverview(s: PublishState = state()): Overview {
  return {
    state: s,
    minecraft: '1.20.1',
    loader: 'forge',
    loaderVersion: '47.2.0',
    fingerprint: FP,
    mods: 214,
    modsBytes: 612 * 1024 * 1024,
    files: 388,
    filesBytes: 3.1 * 1024 * 1024,
    badge: 'stale',
    verified: {
      at: '2026-12-05T20:00:00Z',
      launcher: '2.0.22',
      fingerprint: 'old-fp',
      version: '1.2.0',
      bench: 'mesa',
    },
    lastRelease: s.releases.at(-1) ?? null,
    changes: {
      added: [
        { name: 'Create: Aeronautics', from: null, to: '1.1.0' },
        { name: 'Ok Zoomer', from: null, to: '5.0.0' },
        { name: 'Jade', from: null, to: '11.7.1' },
        { name: 'Cloth Config', from: null, to: '11.1.106' },
      ],
      removed: [{ name: 'JourneyMap', from: '5.9.18', to: null }],
      updated: [
        { name: 'Create', from: '0.5.1e', to: '0.5.1f' },
        { name: 'Sodium', from: '0.5.3', to: '0.5.8' },
      ],
      filesAdded: ['config/okzoomer.json5'],
      filesRemoved: [],
      filesChanged: ['config/create-common.toml', 'config/jei/jei-client.ini'],
      base: null,
    },
    hint: {
      patch: '1.2.1',
      minor: '1.3.0',
      major: '2.0.0',
      suggest: 'major',
      why: 'Убраны моды (1): их блоки и предметы пропадут из старых миров.',
    },
    changelogSuggestion:
      'Что нового в 2.0.0\n• Добавлено: Cloth Config, Create: Aeronautics, Jade, Ok Zoomer.\n• Убрано: JourneyMap.\n• Обновлено: Create 0.5.1e → 0.5.1f, Sodium 0.5.3 → 0.5.8.\n• Настройки модов: изменено 2, добавлено 1.',
    firstRun: {
      kubejs: true,
      menuMod: null,
      panoramaFaces: 0,
      music: true,
      logo: false,
      icon: false,
      bookIcon: false,
      authorOptions: [
        ['renderDistance', '12'],
        ['simulationDistance', '8'],
        ['graphicsMode', '1'],
        ['guiScale', '3'],
        ['fov', '0.25'],
        ['gamma', '0.7'],
        ['maxFps', '120'],
        ['lang', 'ru_ru'],
        ['autoJump', 'false'],
        ['soundCategory_music', '0.25'],
        ['soundCategory_hostile', '1.0'],
        ['toggleSprint', 'true'],
        ['bobView', 'false'],
        ['renderClouds', '"fast"'],
        ['particles', '1'],
      ],
      authorKeys: [
        ['key_key.jump', 'key.keyboard.space'],
        ['key_key.sprint', 'key.keyboard.left.control'],
        ['key_key.inventory', 'key.keyboard.e'],
        ['key_key.drop', 'key.keyboard.q'],
        ['key_key.togglePerspective', 'key.keyboard.f5'],
        ['key_key.zoom', 'key.keyboard.z'],
        ['key_key.jei.showRecipe', 'key.keyboard.r'],
        ['key_key.tacz.reload', 'key.keyboard.r'],
        ['key_key.xaero_open_map', 'key.keyboard.m'],
        ['key_key.ftbquests.quests', 'key.keyboard.grave.accent'],
      ],
      keyConflicts: [['key.keyboard.r', ['key.jei.showRecipe', 'key.tacz.reload']]],
      suggestKeys: [['key_key.ftbquests.quests', 'key.keyboard.grave.accent', 'В FTB Quests клавиша книги квестов по умолчанию не назначена — новичок не откроет книгу с клавиатуры.']],
      ships: ['resourcepacks/vorda_studio_menu.zip', 'options.txt', 'servers.dat', 'kubejs/server_scripts/vorda_studio_starter_book.js'],
      notes: ['Кнопки меню, картинка вместо панорамы и видео — только с модом FancyMenu: его нет в сборке. Панорама, музыка и логотип работают без модов.'],
    },
    launcher: '2.0.24',
    names: MOCK_NAMES,
    keyMods: {
      'key.zoom': 'Ok Zoomer',
      'key.jei.showRecipe': 'Just Enough Items',
      'key.tacz.reload': 'Timeless and Classics Zero',
      'key.xaero_open_map': "Xaero's World Map",
      'key.ftbquests.quests': 'FTB Quests',
    },
  };
}

/** Часть ru_ru игры и модов — как отдаёт ядро (names.rs). */
const MOCK_NAMES: Record<string, string> = {
  'key.jump': 'Прыжок',
  'key.sprint': 'Бег',
  'key.inventory': 'Открыть/закрыть инвентарь',
  'key.drop': 'Выбросить выбранный предмет',
  'key.togglePerspective': 'Сменить вид',
  'key.sneak': 'Красться',
  'key.zoom': 'Приблизить',
  'key.jei.showRecipe': 'Показать рецепт',
  'key.tacz.reload': 'Reload',
  'key.xaero_open_map': 'Открыть карту мира',
  'key.ftbquests.quests': 'Квесты',
  'key.keyboard.space': 'Пробел',
  'key.keyboard.left.control': 'Ctrl слева',
  'key.keyboard.grave.accent': '`',
  'key.mouse.left': 'ЛКМ',
  'key.categories.movement': 'Движение',
  'key.categories.inventory': 'Инвентарь',
  'key.categories.misc': 'Разное',
  'key.categories.gameplay': 'Игровой процесс',
  'options.renderDistance': 'Прорисовка',
  'options.simulationDistance': 'Симуляция',
  'options.graphics': 'Графика',
  'options.graphics.fancy': 'Детально',
  'options.graphics.fast': 'Быстро',
  'options.guiScale': 'Интерфейс',
  'options.fov': 'Поле зрения',
  'options.gamma': 'Яркость',
  'options.framerateLimit': 'Частота кадров',
  'options.language': 'Язык...',
  'options.autoJump': 'Автопрыжок',
  'options.viewBobbing': 'Покачивание камеры',
  'options.renderClouds': 'Облака',
  'options.clouds.fast': 'Быстрые',
  'options.particles': 'Частицы',
  'options.particles.decreased': 'Уменьшенные',
  'options.chunks': '%s чанков',
  'options.on': 'Вкл',
  'options.off': 'Выкл',
  'soundCategory.music': 'Музыка',
  'soundCategory.hostile': 'Враждебные существа',
  'controls.title': 'Управление',
  'options.resourcepack': 'Наборы ресурсов...',
};

export function mockDiagnosis(fingerprint = FP): Diagnosis {
  return {
    verdict: 'fatal',
    checkedAt: new Date().toISOString(),
    fingerprint,
    mods: 214,
    elapsedMs: 840,
    findings: [
      {
        severity: 'fatal',
        kind: 'missing-dependency',
        title: 'Не хватает мода',
        detail: 'Не хватает мода puzzleslib: он нужен Visual Workbench, Easy Magic.',
        mods: ['Visual Workbench', 'Easy Magic'],
        action: 'mods',
      },
      {
        severity: 'warning',
        kind: 'duplicate',
        title: 'Один мод лежит дважды',
        detail: 'jei: jei-1.20.1-forge-15.2.0.jar и jei-1.20.1-forge-15.3.0.10.jar. Оставь один.',
        mods: ['jei'],
        action: 'mods',
      },
      {
        severity: 'warning',
        kind: 'optifine',
        title: 'OptiFine нельзя раздавать',
        detail: 'Автор OptiFine запрещает выкладывать его в сборках. Для выпуска замени на Sodium/Embeddium и Iris/Oculus — или игроки поставят его сами.',
        mods: ['OptiFine_1.20.1_HD_U_I6.jar'],
        action: 'mods',
      },
      {
        severity: 'warning',
        kind: 'curseforge-only',
        title: 'На Modrinth эту сборку не выпустить',
        detail: 'Эти моды есть только на CurseForge, а лицензия запрещает класть их в архив. Выпускай для CurseForge — там они пойдут ссылками. Для Modrinth их пришлось бы убрать или заменить.',
        mods: ['FTB Quests'],
        action: 'export',
      },
      {
        severity: 'info',
        kind: 'license-unknown',
        title: 'У модов не указана лицензия',
        detail: 'Пока файл есть на Modrinth/CurseForge — это не мешает. Если нет — нужен ответ автора мода.',
        mods: ['BetterTitleScreen', 'Zarya Utils'],
        action: 'export',
      },
      {
        severity: 'info',
        kind: 'big',
        title: 'Тяжёлые моды',
        detail: 'Игроки будут дольше скачивать сборку. Проверь, все ли нужны.',
        mods: ['Create: Aeronautics — 41 МБ'],
        action: 'mods',
      },
    ],
  };
}

const f = (
  file: string,
  name: string,
  version: string,
  license: string | null,
  cls: PlanFile['licenseClass'],
  foundOn: PlanFile['foundOn'],
  decision: PlanFile['decision'],
  reason: string,
): PlanFile => ({
  file,
  name,
  version,
  size: 1_200_000,
  license,
  licenseClass: cls,
  foundOn,
  decision,
  reason,
});

export function mockPlan(target: Target): Plan {
  const mr = target === 'modrinth';
  const files: PlanFile[] = [
    f(
      'create-1.20.1-0.5.1.f.jar',
      'Create',
      '0.5.1f',
      'MIT',
      'open',
      'both',
      'link',
      mr ? 'Ссылка на Modrinth — тот же файл, байт в байт.' : 'Ссылка на CurseForge — тот же файл.',
    ),
    f('sodium-0.5.8.jar', 'Embeddium', '0.3.18', 'LGPL-3.0', 'open', 'both', 'link', 'Ссылка на площадку — тот же файл.'),
    f(
      'ftb-quests-2001.3.5.jar',
      'FTB Quests',
      '2001.3.5',
      'All Rights Reserved',
      'closed',
      'curseforge',
      mr ? 'blocked' : 'link',
      mr ? 'Файла нет на Modrinth, а лицензия запрещает раздавать. Нужно письменное разрешение автора мода или замена.' : 'Ссылка на CurseForge — тот же файл.',
    ),
    f('zarya-utils-1.0.jar', 'Zarya Utils', '1.0', null, 'unknown', 'none', 'embed', 'Твой мод: файла нет на площадке, кладём внутрь архива.'),
    f(
      'BetterTitleScreen-1.4.jar',
      'BetterTitleScreen',
      '1.4',
      null,
      'unknown',
      'none',
      'blocked',
      'Файла нет на площадке, и лицензия не указана. Спроси разрешение у автора мода или найди мод на площадке.',
    ),
    f(
      'OptiFine_1.20.1_HD_U_I6.jar',
      'OptiFine',
      'HD U I6',
      null,
      'unknown',
      'none',
      'blocked',
      'OptiFine запрещено раздавать. Замени на Sodium/Embeddium + Iris/Oculus.',
    ),
    f('jade-11.7.1.jar', 'Jade', '11.7.1', 'CC BY-NC-SA 4.0', 'open', 'both', 'link', 'Ссылка на площадку — тот же файл.'),
    f('vorda-nexus.jar', 'VORDA Nexus', '', null, 'unknown', 'none', 'skip', 'Служебный файл VORDA — лаунчер ставит его сам.'),
  ];
  const n = (d: PlanFile['decision']) => files.filter((x) => x.decision === d).length;
  return {
    target,
    files,
    links: n('link') + (mr ? 203 : 33),
    embedded: n('embed'),
    blocked: n('blocked'),
    online: true,
  };
}

export function mockStats(): Stats {
  return {
    available: true,
    catalogId: 'zarya-pustoshey',
    days: 30,
    installs: 1240,
    launches: 8912,
    menuRate: 0.96,
    crashRate: 0.021,
    daily: {
      installs: [20, 35, 40, 52, 61, 70, 76, 100, 88, 92, 97, 110],
      crashes: [6, 7, 5, 4, 2, 2, 1, 1, 1, 2, 1, 1],
    },
    byVersion: [
      { version: '1.2.0', launches: 7410, menuRate: 0.97, crashRate: 0.016 },
      { version: '1.1.2', launches: 1480, menuRate: 0.91, crashRate: 0.048 },
      { version: '1.0.0', launches: null, menuRate: null, crashRate: null },
    ],
    crashGroups: [
      {
        title: 'Не хватило памяти',
        share: 0.58,
        hint: 'чаще на ПК с 8 ГБ — напиши в описании «нужно 6 ГБ»',
      },
      { title: 'Видеодрайвер', share: 0.21, hint: 'старые Intel HD' },
      {
        title: 'Прочее',
        share: 0.21,
        hint: 'в группе меньше 10 случаев — не раскрываем',
      },
    ],
  };
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Мок с памятью в пределах вкладки. */
export function createMock() {
  let s = state();
  // Файлы меню, выбранные в превью, — чтобы «Глазами игрока» показывал их
  const menu = new Map<MenuKind, string>();
  const ov = () => {
    const o = mockOverview(s);
    const faces = [0, 1, 2, 3, 4, 5].filter((i) => menu.has(`panorama_${i}` as MenuKind)).length;
    o.firstRun = {
      ...o.firstRun,
      panoramaFaces: faces,
      logo: menu.has('logo') || o.firstRun.logo,
      music: menu.has('music') || o.firstRun.music,
      icon: menu.has('icon'),
      bookIcon: menu.has('book_icon'),
    };
    return o;
  };
  return {
    async overview(): Promise<Overview> {
      await sleep(250);
      return ov();
    },
    async save(_slug: string, patch: Patch): Promise<PublishState> {
      s = { ...s, ...patch };
      return s;
    },
    async diagnose(): Promise<Diagnosis> {
      await sleep(700);
      return mockDiagnosis();
    },
    async trialFinish(): Promise<Trial> {
      const t: Trial = {
        at: new Date().toISOString(),
        launcher: '2.0.24',
        fingerprint: FP,
        kind: 'author',
        reachedMenu: true,
        secondsToMenu: 97,
        crashed: false,
        crashTitle: null,
        mods: 214,
        renderer: 'NVIDIA GeForce GTX 1060 6GB',
      };
      s = { ...s, trials: [...s.trials, t] };
      return t;
    },
    async menuFile(_slug: string, kind: MenuKind, data: string | null): Promise<void> {
      await sleep(150);
      if (data) menu.set(kind, kind === 'music' ? '' : `data:image/png;base64,${data}`);
      else menu.delete(kind);
    },
    async firstRunPreview(): Promise<FirstRunPreview> {
      await sleep(200);
      const o = ov();
      return {
        optionsTxt: mockOptions(s),
        book: null,
        status: o.firstRun,
        menu: {
          panorama: [0, 1, 2, 3].map((i) => menu.get(`panorama_${i}` as MenuKind) ?? null),
          logo: menu.get('logo') ?? null,
          icon: menu.get('icon') ?? null,
          bookIcon: menu.get('book_icon') ?? null,
        },
      };
    },
    async release(_slug: string, version: string, changelog: string): Promise<Release> {
      await sleep(900);
      const r: Release = {
        version,
        at: new Date().toISOString(),
        changelog,
        fingerprint: FP,
        mods: 214,
        snapshotId: 'pack-' + Date.now(),
      };
      s = {
        ...s,
        releases: [...s.releases, r],
        versionDraft: '',
        changelogDraft: '',
      };
      return r;
    },
    async rollback(_slug: string, version: string): Promise<string> {
      await sleep(900);
      return 'pack-' + version;
    },
    async exportPlan(_slug: string, target: Target): Promise<Plan> {
      await sleep(1100);
      return mockPlan(target);
    },
    async export(_slug: string, target: Target, personal: boolean): Promise<ExportResult> {
      await sleep(1500);
      const plan = mockPlan(target);
      if (plan.blocked && !personal) throw new Error(`${plan.blocked} мод(ов) нельзя раздавать — убери их, замени или сохрани «личную копию».`);
      return {
        path: `C:\\VORDA\\instances\\zarya\\.vorda\\studio\\out\\Заря пустошей 2.0.0${personal ? ' (личная копия)' : ''}.${target === 'modrinth' ? 'mrpack' : 'zip'}`,
        bytes: personal ? 640 * 1024 * 1024 : 4.2 * 1024 * 1024,
        plan,
        icon: menu.has('icon') ? 'C:\\VORDA\\instances\\zarya\\.vorda\\studio\\out\\Заря пустошей 2.0.0 — иконка.png' : null,
      };
    },
    async page(): Promise<PageDraft> {
      await sleep(300);
      return {
        markdown: `# Заря пустошей\n\n${s.summary}\n\n_Опиши, во что тут играть: цель, атмосфера, чем отличается от других сборок._\n\n## Что нужно\n\n- Minecraft 1.20.1, Forge 47.2.0\n- Модов: 214\n- Память: от 6 ГБ\n\n## Моды\n\n- Create 0.5.1f\n- Create: Aeronautics 1.1.0\n- Jade 11.7.1\n- …`,
        screenshots: ['2026-12-05_16.40.12.png', '2026-12-05_16.38.55.png', '2026-12-04_21.02.03.png'],
      };
    },
    async openOut(): Promise<void> {},
    // Этап 2 — только с флагом VITE_VORDA_STUDIO_CATALOG (flag.ts)
    ...(import.meta.env.VITE_VORDA_STUDIO_CATALOG === '1'
      ? {
          async submission(): Promise<string> {
            await sleep(1500);
            throw new Error('3 мод(ов) нельзя раздавать — убери их, замени или сохрани «личную копию».');
          },
          async stats(): Promise<Stats> {
            await sleep(200);
            return mockStats();
          },
        }
      : {}),
  };
}

/** options.txt новичка — как ядро собирает его из пресета (упрощённо, для превью). */
function mockOptions(s: PublishState): string {
  const p = s.firstRun.preset || 'normal';
  const [rd, sd, gm] = p === 'weak' ? [6, 5, 0] : p === 'pretty' ? [16, 10, 1] : [10, 8, 1];
  const lines =
    p === 'mine'
      ? ['renderDistance:12', 'simulationDistance:8', 'graphicsMode:1', 'lang:ru_ru', 'soundCategory_music:0.25']
      : [`renderDistance:${rd}`, `simulationDistance:${sd}`, `graphicsMode:${gm}`, 'lang:ru_ru', 'autoJump:false', 'soundCategory_music:0.4'];
  if (s.firstRun.authorKeys) lines.push('key_key.zoom:key.keyboard.z', 'key_key.jei.showRecipe:key.keyboard.r');
  if (s.firstRun.menu.panorama || s.firstRun.menu.music || s.firstRun.menu.logo) lines.push('resourcePacks:["vanilla","file/vorda_studio_menu.zip"]');
  return lines.join('\n') + '\n';
}
