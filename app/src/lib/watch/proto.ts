// «Смотреть друга»: сообщения канала данных WebRTC между зрителем и стримером. Всё, что пришло от другой стороны, —
// данные, а не команды: только белый список типов, размер ограничен, эмодзи — только из шести своих.

export const REACTIONS = [
  { code: 'fire', emoji: '🔥', label: 'Огонь' },
  { code: 'lol', emoji: '😂', label: 'Смешно' },
  { code: 'wow', emoji: '😮', label: 'Ого' },
  { code: 'clap', emoji: '👏', label: 'Браво' },
  { code: 'heart', emoji: '❤️', label: 'Класс' },
  { code: 'skull', emoji: '💀', label: 'Рип' },
] as const;
export type ReactionCode = (typeof REACTIONS)[number]['code'];
export const emojiOf = (code: ReactionCode) => REACTIONS.find((r) => r.code === code)!.emoji;

export type Msg =
  | { t: 'reaction'; code: ReactionCode }
  | { t: 'voice-ask' }
  | { t: 'voice-ok' }
  | { t: 'voice-no' }
  | { t: 'voice-off' }
  /** перезапуск переговоров для голоса — по каналу данных, без сайта */
  | { t: 'sdp'; d: { type: 'offer' | 'answer'; sdp: string } }
  | { t: 'ice'; d: RTCIceCandidateInit }
  /** стример сообщает зрителю состояние показа */
  | { t: 'state'; quality: string; paused: boolean; why?: string }
  | { t: 'bye' };

/** Обычные сообщения — до 1 КБ; описания соединения для голоса — до 16 КБ. */
export const SMALL = 1024;
export const BIG = 16384;

const isStr = (v: unknown, max: number): v is string => typeof v === 'string' && v.length <= max;

export function parseMsg(raw: unknown): Msg | null {
  if (typeof raw !== 'string' || raw.length > BIG) return null;
  let m: Record<string, unknown>;
  try {
    m = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!m || typeof m !== 'object' || Array.isArray(m)) return null;
  const small = raw.length <= SMALL;
  switch (m.t) {
    case 'reaction':
      return small && REACTIONS.some((r) => r.code === m.code) ? { t: 'reaction', code: m.code as ReactionCode } : null;
    case 'voice-ask':
    case 'voice-ok':
    case 'voice-no':
    case 'voice-off':
    case 'bye':
      return small ? ({ t: m.t } as Msg) : null;
    case 'state':
      return small && isStr(m.quality, 20) && typeof m.paused === 'boolean' ? { t: 'state', quality: m.quality, paused: m.paused, why: isStr(m.why, 80) ? m.why : undefined } : null;
    case 'sdp': {
      const d = m.d as Record<string, unknown> | null;
      if (!d || (d.type !== 'offer' && d.type !== 'answer') || !isStr(d.sdp, BIG) || !d.sdp.startsWith('v=0')) return null;
      // голос идёт по тому же зашифрованному соединению: описание без DTLS-отпечатка не принимаем
      if (!/\r?\na=fingerprint:sha-(256|384|512) /i.test(d.sdp)) return null;
      return { t: 'sdp', d: { type: d.type, sdp: d.sdp } };
    }
    case 'ice': {
      const d = m.d as Record<string, unknown> | null;
      if (!small || !d || !isStr(d.candidate, 600)) return null;
      return { t: 'ice', d: { candidate: d.candidate, sdpMid: isStr(d.sdpMid, 16) ? d.sdpMid : null, sdpMLineIndex: typeof d.sdpMLineIndex === 'number' ? d.sdpMLineIndex : null } };
    }
    default:
      return null;
  }
}

/** Не чаще одного раза в `ms` (реакции — 1,5 с). Время передаётся явно — для тестов. */
export class Throttle {
  #last = -Infinity;
  constructor(readonly ms: number) {}
  take(now: number) {
    if (now - this.#last < this.ms) return false;
    this.#last = now;
    return true;
  }
}

/** Тексты для «Не получилось соединиться»: что видит зритель при разных причинах закрытия. */
export function closeText(reason: string | null | undefined): string {
  switch (reason) {
    case 'declined':
      return 'Друг сейчас не хочет показывать игру.';
    case 'stopped':
      return 'Друг остановил показ.';
    case 'timeout':
      return 'Друг не ответил — попробуй позже.';
    case 'not_friend':
      return 'Показ закончился.';
    case 'replaced':
      return 'Ты открыл другой показ.';
    case 'p2p':
      return 'Не получилось соединиться напрямую: у кого-то из вас строгий роутер или мобильный интернет. Попробуйте другую сеть — или просто присоединись к игре.';
    default:
      return 'Показ закончился.';
  }
}
