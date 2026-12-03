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

function humanize(raw: string): string {
  const r = raw.toLowerCase();
  if (r.includes('network') || r.includes('dns') || r.includes('timed out') || r.includes('offline'))
    return 'Нет связи с сервером VORDA. Проверь интернет и попробуй ещё раз.';
  if (r.includes('not found') || r.includes('unknown command')) return 'Эта функция пока недоступна в этой версии лаунчера.';
  if (r.includes('permission') || r.includes('access is denied')) return 'Нет доступа к файлу. Закрой игру и попробуй снова.';
  if (r.includes('disk') || r.includes('space')) return 'Не хватает места на диске.';
  return raw || 'Что-то пошло не так.';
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
