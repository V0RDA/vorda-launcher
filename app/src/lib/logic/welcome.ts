// Приветствие при открытии лаунчера (волна 3): «С возвращением, <ник>», при первом входе — другое.
import { relTime } from './text';

interface Last {
  name: string;
  lastPlayed: number | null;
}

export function greeting(o: { nick: string; first: boolean; hour: number; last: Last | null }): { title: string; text: string } {
  const nick = o.nick || 'игрок';
  if (o.first) return { title: `Добро пожаловать в VORDA, ${nick}!`, text: 'Выбери сборку — моды, Java и память лаунчер настроит сам.' };
  const part = o.hour < 5 ? 'Доброй ночи' : o.hour < 12 ? 'Доброе утро' : o.hour < 18 ? 'Добрый день' : 'Добрый вечер';
  const text = o.last?.lastPlayed ? `${part}! Продолжим «${o.last.name}»? Последний раз — ${relTime(o.last.lastPlayed)}.` : `${part}! Всё готово к игре.`;
  return { title: `С возвращением, ${nick}`, text };
}
