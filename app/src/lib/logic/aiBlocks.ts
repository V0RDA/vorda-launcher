// Ответы VORDA AI блоками — схема `ui` версии 1 (ai/BLOCKS.md, сайт: site/public/shared/ai-blocks.mjs).
// Проверка повторяет validateUi/blockErrors сайта один в один; общие примеры — ai/blocks-examples.json (тест).
// Правила клиента: ui нет или v≠1 → показать text; кривой или неизвестный блок → показать его alt текстом;
// в историю диалога для ассистента кладём ui.plain. Тексты — только как текст (без HTML).

export const UI_VERSION = 1;
export const AI_ICONS = ['alert', 'play', 'worlds', 'server', 'x', 'gauge', 'bolt', 'clock', 'link', 'friends', 'coin', 'receipt', 'crown', 'undo', 'more', 'bug', 'memory', 'cpu', 'wrench', 'packs', 'settings', 'download', 'shield', 'puzzle', 'monitor', 'folder', 'info', 'check', 'refresh', 'search', 'user', 'key', 'mail', 'wand', 'sparkles', 'history', 'cube', 'gamepad', 'message', 'globe', 'quest', 'heart', 'star', 'terminal', 'lock', 'cloud', 'hdd', 'fire', 'trophy', 'ticket', 'gift', 'image', 'palette'] as const;
export const CARD_KINDS = ['mod', 'plugin', 'shader', 'resourcepack', 'modpack', 'instance', 'world'] as const;
export const STEP_STATES = ['done', 'current', 'todo', 'failed'] as const;
export const STATUS_LEVELS = ['ok', 'warn', 'bad', 'info'] as const;
export const CHOICE_KINDS = ['ask', 'next'] as const;
export const UI_LIMITS = { text: 8000, question: 120, title: 40, hint: 80, reply: 200, minOptions: 2, maxOptions: 6, minSteps: 2, maxSteps: 8, stepText: 90, stepsTitle: 60, cards: 12, name: 80, why: 140, actions: 4, label: 60, alt: 1200, statusTitle: 60, statusText: 200 } as const;
const OPTION_ID = /^[a-z0-9][a-z0-9-]{0,31}$/;
const SLUG = /^[a-z0-9_.-]{2,64}$/;

export type AiIcon = (typeof AI_ICONS)[number];
export interface ChoiceOption {
  id: string;
  title: string;
  reply: string;
  icon?: AiIcon;
  hint?: string;
}
export interface UiAction {
  id: string;
  args: Record<string, unknown>;
  label: string;
  confirm: string | null;
  undo: string | null;
  risk: 'none' | 'low' | 'medium' | 'high';
}
export type UiBlock =
  | { type: 'status'; level: (typeof STATUS_LEVELS)[number]; title: string; text?: string; alt: string }
  | { type: 'text'; text: string; alt?: string }
  | { type: 'steps'; title?: string; items: { text: string; state: (typeof STEP_STATES)[number] }[]; alt: string }
  | { type: 'card'; kind: (typeof CARD_KINDS)[number]; name: string; slug?: string; why?: string; alt: string }
  | { type: 'actions'; items: UiAction[]; alt: string }
  | { type: 'choices'; id: string; kind: (typeof CHOICE_KINDS)[number]; question: string; options: ChoiceOption[]; alt: string }
  /** Кривой или неизвестный блок — его alt простым текстом */
  | { type: 'alt'; text: string };
export interface Ui {
  v: number;
  blocks: unknown[];
  plain: string;
}

/* ---------- строгая проверка: как blockErrors/validateUi сайта ---------- */
type O = Record<string, unknown>;
const isObj = (o: unknown): o is O => !!o && typeof o === 'object' && !Array.isArray(o);
const keysOk = (o: unknown, required: string[], optional: string[] = []): o is O => isObj(o) && required.every((k) => Object.hasOwn(o, k)) && Object.keys(o).every((k) => required.includes(k) || optional.includes(k));
const str = (v: unknown, max: number, min = 1): v is string => typeof v === 'string' && v.length >= min && v.length <= max && !/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/.test(v);
const one = (v: unknown, max: number): v is string => str(v, max) && !/[\n\r\t<>]/.test(v as string) && v === (v as string).trim();
const inList = <T extends readonly string[]>(list: T, v: unknown): v is T[number] => typeof v === 'string' && (list as readonly string[]).includes(v);

/** Ошибки одного блока ([] — блок годный). Неизвестный type — ошибка (клиент покажет alt). */
export function blockErrors(b: unknown): string[] {
  const L = UI_LIMITS;
  const e: string[] = [];
  if (!isObj(b)) return ['не объект'];
  const altOk = b.alt === undefined || str(b.alt, L.alt);
  switch (b.type) {
    case 'text':
      if (!keysOk(b, ['type', 'text'], ['alt']) || !str(b.text, L.text)) e.push('text: поля');
      break;
    case 'choices': {
      if (!keysOk(b, ['type', 'id', 'kind', 'question', 'options', 'alt']) || typeof b.id !== 'string' || !OPTION_ID.test(b.id) || !inList(CHOICE_KINDS, b.kind) || !(b.question === '' || one(b.question, L.question))) {
        e.push('choices: поля');
        break;
      }
      if (!Array.isArray(b.options) || b.options.length < L.minOptions || b.options.length > L.maxOptions) {
        e.push('choices: 2–6 вариантов');
        break;
      }
      const ids = new Set<unknown>();
      for (const o of b.options as unknown[]) {
        const oo = o as O;
        if (!keysOk(o, ['id', 'title', 'reply'], ['icon', 'hint']) || typeof oo.id !== 'string' || !OPTION_ID.test(oo.id) || ids.has(oo.id) || !one(oo.title, L.title) || !one(oo.reply, L.reply) || (oo.icon !== undefined && !inList(AI_ICONS, oo.icon)) || (oo.hint !== undefined && !one(oo.hint, L.hint)))
          e.push('choices: вариант ' + JSON.stringify(oo?.id));
        ids.add(oo?.id);
      }
      break;
    }
    case 'steps': {
      if (!keysOk(b, ['type', 'items', 'alt'], ['title']) || (b.title !== undefined && !one(b.title, L.stepsTitle)) || !Array.isArray(b.items) || b.items.length < L.minSteps || b.items.length > L.maxSteps) {
        e.push('steps: поля');
        break;
      }
      const items = b.items as O[];
      if (items.some((i) => !keysOk(i, ['text', 'state']) || !one(i.text, L.stepText) || !inList(STEP_STATES, i.state))) e.push('steps: шаг');
      if (items.filter((i) => i?.state === 'current').length > 1) e.push('steps: два текущих шага');
      break;
    }
    case 'status':
      if (!keysOk(b, ['type', 'level', 'title', 'alt'], ['text']) || !inList(STATUS_LEVELS, b.level) || !one(b.title, L.statusTitle) || (b.text !== undefined && !one(b.text, L.statusText))) e.push('status: поля');
      break;
    case 'card':
      if (!keysOk(b, ['type', 'kind', 'name', 'alt'], ['slug', 'why']) || !inList(CARD_KINDS, b.kind) || !one(b.name, L.name) || (b.slug !== undefined && !(typeof b.slug === 'string' && SLUG.test(b.slug))) || (b.why !== undefined && !one(b.why, L.why))) e.push('card: поля');
      break;
    case 'actions': {
      if (!keysOk(b, ['type', 'items', 'alt']) || !Array.isArray(b.items) || !b.items.length || b.items.length > L.actions) {
        e.push('actions: поля');
        break;
      }
      const items = b.items as O[];
      if (
        items.some(
          (a) =>
            !keysOk(a, ['id', 'args', 'label', 'confirm', 'undo', 'risk']) ||
            typeof a.id !== 'string' ||
            !isObj(a.args) ||
            !one(a.label, L.label) ||
            !(a.confirm === null || typeof a.confirm === 'string') ||
            !(a.undo === null || typeof a.undo === 'string') ||
            !['none', 'low', 'medium', 'high'].includes(a.risk as string),
        )
      )
        e.push('actions: кнопка');
      break;
    }
    default:
      e.push('неизвестный блок ' + JSON.stringify(b.type));
  }
  if (!altOk) e.push(b.type + ': alt');
  return e;
}

/** Проверка ответа целиком: {ok, errors}. Версия выше известной — клиент показывает text. */
export function validateUi(ui: unknown): { ok: boolean; errors: string[] } {
  if (!keysOk(ui, ['v', 'blocks', 'plain'])) return { ok: false, errors: ['ui: поля'] };
  if (ui.v !== UI_VERSION) return { ok: false, errors: ['ui: версия ' + ui.v] };
  if (!Array.isArray(ui.blocks) || typeof ui.plain !== 'string') return { ok: false, errors: ['ui: blocks/plain'] };
  const blocks = ui.blocks as unknown[];
  const errors = blocks.flatMap((b, i) => blockErrors(b).map((x) => '#' + i + ' ' + x));
  if (blocks.filter((b) => (b as O)?.type === 'choices').length > 1) errors.push('больше одного блока choices');
  if (blocks.filter((b) => (b as O)?.type === 'status').length > 1) errors.push('больше одного блока status');
  return { ok: !errors.length, errors };
}

/**
 * Что рисовать: null — ui нет / не та версия / сломан каркас → показать text.
 * Иначе блоки по порядку: годные — как есть, кривые — {type:'alt'} с их alt (нет alt — пропускаем);
 * второй choices/status тоже уходят в alt. plain — для истории диалога.
 */
export function parseUi(ui: unknown): { blocks: UiBlock[]; plain: string } | null {
  if (!keysOk(ui, ['v', 'blocks', 'plain']) || ui.v !== UI_VERSION || !Array.isArray(ui.blocks) || typeof ui.plain !== 'string') return null;
  const out: UiBlock[] = [];
  let choices = 0;
  let status = 0;
  for (const b of ui.blocks as unknown[]) {
    const o = b as O;
    const dup = (o?.type === 'choices' && choices++ > 0) || (o?.type === 'status' && status++ > 0);
    if (!dup && blockErrors(b).length === 0) out.push(b as UiBlock);
    else if (isObj(b) && str(b.alt, UI_LIMITS.alt)) out.push({ type: 'alt', text: b.alt as string });
  }
  return { blocks: out, plain: ui.plain as string };
}

/* ---------- кнопки: команда белого списка → действие интерфейса (таблица в ai/BLOCKS.md) ---------- */
export type ActionPlan =
  | { do: 'fix' }
  | { do: 'optimize' }
  | { do: 'set_memory'; mb: number }
  | { do: 'repair' }
  | { do: 'folder'; folder: 'root' | 'mods' | 'saves' | 'logs' | 'screenshots' | 'config' }
  | { do: 'route'; route: string }
  | { do: 'tab'; tab: 'crash' | 'ticket'; topic?: string; summary?: string }
  | { do: 'url'; url: string }
  | { do: 'core'; fix: Record<string, unknown> }
  /** Подбор (OWNER 04.12): поставить сборку каталога — после подтверждения, тем же путём, что кнопка в каталоге */
  | { do: 'install'; pack: string }
  /** Конструктор «Собрать свою» во вкладке «Сборки» */
  | { do: 'studio' }
  | null;

const FOLDERS: Record<string, 'root' | 'mods' | 'saves' | 'logs' | 'screenshots' | 'config'> = { root: 'root', mods: 'mods', saves: 'saves', screenshots: 'screenshots', logs: 'logs', 'crash-reports': 'logs', 'launcher-logs': 'logs', config: 'config', resourcepacks: 'root', shaderpacks: 'root', data: 'root' };
// Сразу из чата (через crash_fix ядра) — только то, что легко вернуть и не ставит чужой код
const CORE_FIXES = ['disable-mod', 'enable-mod', 'snapshot', 'reset-config', 'java-auto', 'reset-jvm-args', 'change-port', 'restore-modfile', 'content-verify', 'disable-shaders'];
/** Ставят, заменяют или удаляют код в сборке (или переставляют Java): из чата — только через «Исправить с VORDA AI»:
 * там план целиком, снимок сборки на диске и «Откатить всё» после перезапуска (аудит AI: A8.2, A1) */
const VIA_FIX_PLAN = ['install-dependency', 'update-mod', 'replace-mod-version', 'remove-mod', 'set-loader-version', 'reinstall-java'];

/** id сборки каталога (как slug карточки) — то, что сервер проверил по каталогу */
const PACK_ID = /^[a-z0-9][a-z0-9_.-]{1,63}$/;

/** Раздел из `open-section target` → маршрут интерфейса (parseRoute) */
export function sectionRoute(target: string): string | { tab: 'crash' | 'ticket' } | null {
  if (target.startsWith('settings.')) {
    const g = target.slice(9).split('.')[0];
    return 'settings:' + (['game', 'ui', 'sound', 'account', 'updates'].includes(g) ? g : 'game');
  }
  if (target === 'settings') return 'settings';
  if (target === 'friends' || target === 'worlds') return target;
  if (target === 'catalog') return 'packs';
  if (target === 'wallet') return 'profile';
  if (target === 'profile.workshop') return 'workshop';
  if (target === 'ai.crash') return { tab: 'crash' };
  if (target === 'ai.support') return { tab: 'ticket' };
  return null;
}

export function planAction(a: UiAction): ActionPlan {
  const g = a.args;
  switch (a.id) {
    case 'fix-with-ai':
      return { do: 'fix' };
    case 'tuning':
      return { do: 'optimize' };
    case 'set-memory': {
      const mb = Number(g.mb);
      return Number.isFinite(mb) && mb >= 1024 && mb <= 65536 ? { do: 'set_memory', mb: Math.round(mb) } : null;
    }
    case 'repair':
      return { do: 'repair' };
    case 'open-logs':
      return { do: 'folder', folder: 'logs' };
    case 'open-folder':
      return { do: 'folder', folder: FOLDERS[String(g.folder)] ?? 'root' };
    case 'open-section': {
      const r = sectionRoute(String(g.target ?? ''));
      if (!r) return null;
      if (typeof r === 'string') return { do: 'route', route: r };
      return { do: 'tab', tab: r.tab };
    }
    case 'open-support':
      return { do: 'tab', tab: 'ticket', topic: typeof g.topic === 'string' ? g.topic : undefined, summary: typeof g.summary === 'string' ? g.summary.slice(0, 2000) : undefined };
    case 'open-guide':
      return typeof g.guide === 'string' && /^[a-z0-9-]{2,64}$/.test(g.guide) ? { do: 'url', url: `https://playvorda.ru/p/crashes/${g.guide}.html` } : null;
    case 'update-launcher':
      return { do: 'route', route: 'settings:updates' };
    // Подбор сборок: id — только из каталога (сайт проверил); ставит лаунчер после «Да», к другу — только по приглашению
    case 'install-pack':
      return typeof g.pack === 'string' && PACK_ID.test(g.pack) ? { do: 'install', pack: g.pack } : null;
    case 'open-pack':
      return typeof g.pack === 'string' && PACK_ID.test(g.pack) ? { do: 'route', route: 'pack:' + g.pack } : null;
    case 'invite-friend':
      return { do: 'route', route: 'friends' };
    case 'build-pack':
      return { do: 'studio' };
    default:
      // type — после аргументов: args не могут подменить тип исправления (аудит AI: 3)
      if (VIA_FIX_PLAN.includes(a.id)) return { do: 'fix' };
      return CORE_FIXES.includes(a.id) ? { do: 'core', fix: { ...g, type: a.id } } : null;
  }
}

/**
 * Что кнопка сделает на самом деле — подпись и подтверждение строим отсюда, по типу действия и его реальным
 * аргументам, а не из label/confirm/risk ответа AI (аудит AI: 2). warn — отдельное предупреждение (установка кода).
 */
export function describePlan(pl: NonNullable<ActionPlan>): { title: string; text: string; changes: boolean; warn?: string } {
  const one = (v: unknown, max = 80) => String(v ?? '').replace(/[\u0000-\u001f<>]/g, ' ').trim().slice(0, max) || '—';
  switch (pl.do) {
    case 'fix':
      return { title: 'Исправить с VORDA AI', text: 'Откроет план исправления — ничего не меняет, пока ты не согласишься', changes: false };
    case 'optimize':
      return { title: 'Оптимизировать сборку', text: 'Откроет выбор уровня — ничего не меняет, пока ты не нажмёшь «Оптимизировать»', changes: false };
    case 'set_memory':
      return { title: `Поставить ${Math.round(pl.mb / 1024)} ГБ памяти`, text: `Игре в этой сборке будет выделено ${Math.round(pl.mb / 1024)} ГБ`, changes: true };
    case 'repair':
      return { title: 'Починить файлы сборки', text: 'Проверим все файлы сборки и перекачаем повреждённые. Миры не трогаем', changes: true };
    case 'folder':
      return { title: 'Открыть папку', text: `Откроет папку сборки «${pl.folder}»`, changes: false };
    case 'route':
      if (pl.route.startsWith('pack:')) return { title: 'Открыть сборку', text: 'Откроет страницу сборки в каталоге', changes: false };
      if (pl.route === 'friends') return { title: 'Позвать друга', text: 'Откроет «Друзья» — там «Позвать» у друга; сборка у него поставится сама', changes: false };
      return { title: 'Открыть раздел', text: 'Перейдёт в нужный раздел лаунчера', changes: false };
    case 'install':
      return { title: 'Установить сборку', text: 'Скачаем Minecraft и моды этой сборки из каталога VORDA — это может занять несколько минут', changes: true };
    case 'studio':
      return { title: 'Собрать свою', text: 'Откроет конструктор сборки: версия, загрузчик и моды на твой вкус', changes: false };
    case 'tab':
      return { title: pl.tab === 'ticket' ? 'Написать в поддержку' : 'Разбор вылета', text: pl.tab === 'ticket' ? 'Откроет «Обращение» с черновиком — отправишь сам' : 'Откроет вкладку «Краш»', changes: false };
    case 'url':
      return { title: 'Открыть инструкцию', text: `Откроет в браузере ${pl.url.replace(/^https:\/\//, '')}`, changes: false };
    case 'core': {
      const f = pl.fix;
      switch (f.type) {
        case 'disable-mod':
          return { title: `Выключить ${one(f.file)}`, text: `Выключим мод ${one(f.file)} в этой сборке. Включить обратно — в «Содержимом»`, changes: true };
        case 'enable-mod':
          return { title: `Включить ${one(f.file)}`, text: `Включим мод ${one(f.file)} в этой сборке`, changes: true };
        case 'install-dependency':
          return {
            title: `Поставить мод «${one(f.modId ?? f.projectId)}»`,
            text: `Скачаем с Modrinth и поставим в сборку мод «${one(f.modId ?? f.projectId)}»`,
            changes: true,
            warn: 'Мод — это программа, которая запустится вместе с игрой. Ставь, только если знаешь этот мод.',
          };
        case 'remove-mod':
          return { title: `Удалить ${one(f.file)}`, text: `Удалим файл мода ${one(f.file)} из сборки`, changes: true };
        case 'update-mod':
        case 'replace-mod-version':
          return { title: `Заменить версию ${one(f.file ?? f.modId)}`, text: `Заменим файл ${one(f.file)} подходящей версией мода`, changes: true, warn: 'Новая версия скачается с Modrinth или CurseForge и запустится вместе с игрой.' };
        case 'set-loader-version':
          return { title: `Версия загрузчика ${one(f.version, 30)}`, text: `Поставим загрузчик версии ${one(f.version, 30)}`, changes: true };
        case 'reset-config':
          return { title: 'Сбросить настройки мода', text: `Вернём файл настроек ${one(f.path ?? f.file)} к стандартному — копия старого сохранится, отменить можно`, changes: true };
        case 'disable-shaders':
          return { title: 'Выключить шейдеры', text: 'Выключим шейдерпак сборки — он останется, включить обратно можно в игре', changes: true };
        case 'reinstall-java':
        case 'java-auto':
          return { title: 'Переставить Java', text: 'Скачаем подходящую Java для этой сборки', changes: true };
        case 'reset-jvm-args':
          return { title: 'Сбросить параметры Java', text: 'Уберём свои параметры запуска Java у этой сборки', changes: true };
        case 'snapshot':
          return { title: 'Сделать снимок', text: 'Сохраним копию сборки в «Машине времени»', changes: false };
        case 'content-verify':
          return { title: 'Проверить моды', text: 'Проверим, что моды сборки подходят друг к другу', changes: false };
        default:
          return { title: 'Исправление сборки', text: `Действие «${one(f.type, 40)}» для этой сборки`, changes: true };
      }
    }
  }
}

/* ---------- показ ---------- */

/** Сколько знаков текста ответа показать через t мс «печати» (≈ 90 знаков в секунду, с быстрым стартом) */
export function typedChars(total: number, t: number, cps = 90): number {
  if (t <= 0) return Math.min(total, 1);
  return Math.min(total, Math.ceil(4 + (t / 1000) * cps));
}

/** Лёгкий Markdown одной строки: **жирный** и `код` → куски для безопасной отрисовки (без HTML с сервера) */
export function inline(text: string): { t: string; b?: boolean; code?: boolean }[] {
  const out: { t: string; b?: boolean; code?: boolean }[] = [];
  const re = /\*\*([^*]+)\*\*|`([^`]+)`/g;
  let last = 0;
  for (let m: RegExpExecArray | null; (m = re.exec(text)); ) {
    if (m.index > last) out.push({ t: text.slice(last, m.index) });
    out.push(m[1] !== undefined ? { t: m[1], b: true } : { t: m[2], code: true });
    last = re.lastIndex;
  }
  if (last < text.length) out.push({ t: text.slice(last) });
  return out;
}

/** Абзацы и списки лёгкого Markdown: пустая строка — новый абзац, «- » / «1. » — пункты */
export function paragraphs(text: string): { kind: 'p' | 'li'; text: string }[] {
  return text
    .split(/\n+/)
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => (/^([-*•]|\d+[.)])\s+/.test(l) ? { kind: 'li' as const, text: l.replace(/^([-*•]|\d+[.)])\s+/, '') } : { kind: 'p' as const, text: l }));
}
