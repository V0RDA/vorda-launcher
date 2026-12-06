// Единая точка входа моста. В Tauri — invoke/listen, в браузере — мок.
// Обе реализации грузятся лениво, чтобы не раздувать начальный бандл.
import type { CmdArgs, CmdName, CmdResult, Events } from './types';

export * from './types';

export interface BridgeImpl {
  call(name: string, args: unknown): Promise<unknown>;
  on(event: string, cb: (payload: unknown) => void): Promise<() => void>;
}

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

let impl: Promise<BridgeImpl> | null = null;
function load(): Promise<BridgeImpl> {
  impl ??= isTauri ? import('./tauri').then((m) => m.tauriBridge) : import('./mock').then((m) => m.mockBridge);
  return impl;
}

/** Ошибка вызова ядра с понятным текстом для человека. */
export class BridgeError extends Error {
  /** Код отказа команды (`no_pack` у friend_join и т. п.) и её данные — интерфейс по ним решает, что делать дальше */
  code?: string;
  pack?: unknown;
  constructor(
    public command: string,
    public raw: string,
    extra?: { code?: string; pack?: unknown },
  ) {
    super(humanize(raw));
    if (extra?.code) this.code = extra.code;
    if (extra?.pack !== undefined) this.pack = extra.pack;
  }
}

// 06.12 (каталог ошибок, ai/errors.json): раньше текст подбирался по подстрокам — «Java heap space» становилось «Не хватает
// места на диске», «Java not found» и любой «404 Not Found» — «функция недоступна», «namespace» — тоже «место на диске».
// Теперь: ошибки Windows (os error N) и памяти Java — точные подсказки с тем, что делать; русский текст ядра — как есть
// (ядро уже пишет по-человечески); английские сетевые — «нет связи»; «unknown command» — только про старую версию.
const OS_HINTS: [RegExp, string][] = [
  [/os error 112|no space left|not enough space on the disk|недостаточно места на диске/, 'На диске не хватает места. Освободи место или перенеси библиотеку VORDA на другой диск: Настройки → Хранилище.'],
  [/os error 32\b|being used by another process|занят другим процессом/, 'Файл занят другой программой — чаще всего игрой или антивирусом. Закрой Minecraft и повтори.'],
  [/os error 5\b|access is denied|permission denied|отказано в доступе/, 'Windows не дала записать файл: его держит игра или блокирует антивирус. Закрой Minecraft, добавь папку VORDA в исключения антивируса и повтори.'],
  [/os error (?:206|3)\b|filename or extension is too long|слишком большую длину/, 'Слишком длинный путь к файлу. Перенеси библиотеку VORDA в короткую папку, например D:\\VORDA: Настройки → Хранилище.'],
  [/outofmemoryerror|java heap space|could not reserve enough space|object heap/, 'Игре не хватило памяти. Открой сборку → «Память»: дай больше, но не больше половины ОЗУ — или закрой лишние программы.'],
];
const CYR = /[а-яё]/i;

export function humanize(raw: string): string {
  const text = String(raw ?? '').trim();
  const r = text.toLowerCase();
  for (const [re, hint] of OS_HINTS) {
    if (!re.test(r)) continue;
    // «Не удалось сохранить сборку (Отказано в доступе. (os error 5))» → что не вышло + что делать
    const lead = CYR.test(text) ? text.split(/\s*\(/)[0].replace(/[.:\s]+$/, '') : '';
    return lead && !lead.toLowerCase().includes(hint.slice(0, 20).toLowerCase()) ? `${lead}. ${hint}` : hint;
  }
  if (CYR.test(text)) return text;
  if (/^unknown command\b/.test(r)) return 'Этого ещё нет в твоей версии лаунчера. Обнови его: Настройки → Обновления.';
  if (/\b(?:network|dns|timed? ?out|connection (?:refused|reset)|error sending request|offline)\b/.test(r))
    return 'Нет связи с сервером VORDA. Проверь интернет и попробуй ещё раз.';
  return text || 'Что-то пошло не так.';
}

type ArgList<K extends CmdName> = CmdArgs<K> extends void ? [] : [CmdArgs<K>];

export async function call<K extends CmdName>(name: K, ...args: ArgList<K>): Promise<CmdResult<K>> {
  const b = await load();
  try {
    return (await b.call(name, args[0] ?? {})) as CmdResult<K>;
  } catch (e) {
    // 30.11 (владелец: «пишет, что сборки нет — так найди её»): здесь терялись код и данные отказа — `no_pack` с рецептом
    // хозяина не доходил до интерфейса, и гость с 2.0.7 ни разу не собирал сборку друга сам, а видел «нет сборки».
    const x = e && typeof e === 'object' ? (e as { code?: unknown; pack?: unknown }) : null;
    throw new BridgeError(name, e instanceof Error ? e.message : String(e), { code: typeof x?.code === 'string' ? x.code : undefined, pack: x?.pack });
  }
}

export async function on<E extends keyof Events>(event: E, cb: (payload: Events[E]) => void): Promise<() => void> {
  const b = await load();
  return b.on(event, cb as (p: unknown) => void);
}
