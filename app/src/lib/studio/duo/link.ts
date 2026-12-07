// Студия вдвоём: канал до одного участника. У хозяина — по каналу на гостя, у гостя — один до хозяина.
// Реализации: WebRTC напрямую и сайт-ретранслятор (net.ts), в превью и тестах — пара внутри окна (здесь).
import { parseMsg } from './logic';
import type { LinkPath, Msg } from './types';

export interface Link {
  readonly path: LinkPath;
  send(m: Msg): void;
  /** входящие — уже разобранные и проверенные (parseMsg); мусор отбрасывается */
  onMessage(cb: (m: Msg) => void): void;
  onClose(cb: (why: string) => void): void;
  close(why?: string): void;
}

/** Пара каналов «внутри окна»: что шлёт один, получает другой — через JSON, как по сети (та же проверка). */
export function localPair(delayMs = 30): [Link, Link] {
  const make = (): Link & { peer?: Link & { deliver(raw: string): void; shut(why: string): void }; deliver(raw: string): void; shut(why: string): void } => {
    const subs: ((m: Msg) => void)[] = [];
    const closers: ((why: string) => void)[] = [];
    let open = true;
    const self = {
      path: 'local' as LinkPath,
      peer: undefined as (Link & { deliver(raw: string): void; shut(why: string): void }) | undefined,
      send(m: Msg) {
        if (!open) return;
        const raw = JSON.stringify(m);
        setTimeout(() => self.peer?.deliver(raw), delayMs);
      },
      onMessage(cb: (m: Msg) => void) {
        subs.push(cb);
      },
      onClose(cb: (why: string) => void) {
        closers.push(cb);
      },
      deliver(raw: string) {
        if (!open) return;
        const m = parseMsg(raw);
        if (m) for (const s of subs) s(m);
      },
      shut(why: string) {
        if (!open) return;
        open = false;
        for (const c of closers) c(why);
      },
      close(why = 'left') {
        self.shut(why);
        self.peer?.shut(why);
      },
    };
    return self;
  };
  const a = make();
  const b = make();
  a.peer = b;
  b.peer = a;
  return [a, b];
}
