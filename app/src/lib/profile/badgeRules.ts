// Значки, пока сайт их не отдаёт (до выкладки site/lib/profile-badges.mjs): только ПОКАЗ по данным, которые сайт уже
// присылает в профиле — VORDA+ (hosting/plan), дата регистрации, часы по сборкам. Те же правила, что на сервере; ничего
// не выдаётся и не сохраняется с клиента. Как только сайт пришлёт поле badges — показывается только оно.
import type { ProfileBadge } from '../bridge';

const EARLY_UNTIL = Date.parse('2027-01-01T00:00:00+03:00');
const TIERS = [10, 50, 100, 500] as const;
const RARITY: Record<number, string> = { 10: 'common', 50: 'rare', 100: 'epic', 500: 'legendary' };

export function provisionalBadges(p: { plus: { active: boolean }; joinedAt: number | null; playtime: { seconds: number }[] }, now = Date.now()): ProfileBadge[] {
  const hours = Math.floor(p.playtime.reduce((s, x) => s + x.seconds, 0) / 3600);
  const out: ProfileBadge[] = [];
  if (p.plus.active) out.push({ id: 'plus', rarity: 'epic' });
  if (p.joinedAt && p.joinedAt < EARLY_UNTIL && hours >= 1) out.push({ id: 'early', rarity: 'legendary' });
  const tier = [...TIERS].reverse().find((t) => hours >= t);
  if (tier) out.push({ id: 'hours', tier, rarity: RARITY[tier] });
  if (p.joinedAt && now - p.joinedAt >= 365 * 864e5 && hours >= 20) out.push({ id: 'veteran', rarity: 'rare' });
  out.push({ id: 'first', rarity: 'common', at: p.joinedAt ? new Date(p.joinedAt).toISOString() : null });
  return out;
}
