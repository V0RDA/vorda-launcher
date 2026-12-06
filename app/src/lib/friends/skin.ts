// Скин друга для карточки и профиля (06.12). Сайт скины не хранит: берём по нику Minecraft — лицензия через
// mc-heads.net, Ely.by — через их сервер скинов (оба в CSP лаунчера). Без лицензии (ник VORDA) — стандартный скин VORDA:
// чужой скин по совпавшему нику показывать нельзя.
const NICK = /^[A-Za-z0-9_]{3,16}$/;
export const DEFAULT_SKIN = '/skins/explorer.png';

export function skinUrlFor(p: { playingAs?: { kind: 'microsoft' | 'elyby' | 'vorda'; name: string } | null; mock?: string | null }): string {
  if (p.mock && /^\/(skins|skinplus\/looks)\/[a-z0-9-]+\.png$/.test(p.mock)) return p.mock;
  const a = p.playingAs;
  if (!a || !NICK.test(a.name)) return DEFAULT_SKIN;
  if (a.kind === 'microsoft') return `https://mc-heads.net/skin/${a.name}`;
  if (a.kind === 'elyby') return `https://skinsystem.ely.by/skins/${a.name}.png`;
  return DEFAULT_SKIN;
}
