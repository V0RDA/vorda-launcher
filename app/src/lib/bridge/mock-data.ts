// Данные браузерного мока. Только для разработки без Rust: в Tauri не грузится.
import type { AvatarId, Effect, Friend, Genre, Lobby, World } from './types';
import { SHOWCASE } from '../scene/showcase';

/** Сборки VORDA из каталога с ручными фразами «что делаешь» — общий список с витриной вводных экранов. */
export const FEATURED: Record<string, { phrase: string; effect: Effect; minRamMb?: number }> = Object.fromEntries(
  SHOWCASE.map((p) => [p.id, { phrase: p.phrase, effect: p.effect }]),
);

export const GENRE_EFFECT: Record<Genre, Effect> = {
  rpg: 'embers',
  survival: 'leaves',
  technology: 'sparks',
  performance: 'aurora',
  pokemon: 'bubbles',
  horror: 'snow',
  skyblock: 'stars',
  cozy: 'leaves',
  other: 'stars',
};

const f = (id: string, nick: string, avatar: AvatarId) => ({ id, nick, avatar });

export const FRIENDS: Friend[] = [
  { ...f('u1', 'Mykola_Bud', 'knight'), presence: 'playing', activity: 'Играет в Immortal', packId: 'immortal', joinable: true, lastSeen: null, playingAs: { kind: 'microsoft', name: 'Mykola_Bud' } },
  { ...f('u2', 'lisichka', 'fox'), linkGuests: 'licensed', presence: 'playing', activity: 'Играет в All of Aeronautics', packId: 'aeronautics', joinable: true, lastSeen: null, playingAs: { kind: 'elyby', name: 'lisichka_mc' } },
  { ...f('u3', 'Arcanist_77', 'mage'), presence: 'online', activity: 'В лаунчере', packId: null, joinable: false, lastSeen: null, playingAs: { kind: 'vorda', name: 'Arcanist_77' } },
  { ...f('u4', 'creepa', 'creeper'), presence: 'away', activity: 'Отошёл', packId: null, joinable: false, lastSeen: null },
  { ...f('u5', 'EnderVlad', 'ender'), presence: 'offline', activity: null, packId: null, joinable: false, lastSeen: Date.now() - 3 * 3600_000 },
  { ...f('u6', 'Traveler_Ann', 'traveler'), presence: 'offline', activity: null, packId: null, joinable: false, lastSeen: Date.now() - 5 * 86400_000 },
];

export const LOBBIES: Lobby[] = [
  { id: 'l1', title: 'Проходим сюжет с нуля', packId: 'maledictom', packName: 'Maledictom', host: f('u7', 'Sanya_Kot', 'traveler'), slots: 4, members: 2, lang: 'ru', voice: true, note: 'Вечером после 19:00 МСК, без спешки' },
  { id: 'l2', title: 'Строим воздушный флот', packId: 'aeronautics', packName: 'All of Aeronautics', host: f('u2', 'lisichka', 'fox'), slots: 3, members: 1, lang: 'ru', voice: false, note: 'Нужен человек на механику' },
  { id: 'l3', title: 'Хардкор на одну жизнь', packId: 'wild-blood', packName: 'Wild Blood', host: f('u8', 'Grim', 'ender'), slots: 5, members: 4, lang: 'any', voice: true, note: 'Кто умер — тот наблюдает' },
];

export const WORLDS: World[] = [
  { id: 'adventure', name: 'Атака титанов', kind: 'vorda', phrase: 'Держишь стены и учишься летать на УПМ вместе с отрядом', address: 'aot.playvorda.ru', packId: null, cover: '/art/aot.webp', online: null, maxOnline: null, since: '2025' },
  { id: 'epoch', name: 'Эпоха', kind: 'vorda', phrase: 'Растишь город из деревни и торгуешь с соседями', address: 'epoch.playvorda.ru', packId: null, cover: '/art/epoch.webp', online: null, maxOnline: null, since: '2024' },
  { id: 'naruto-modern', name: 'Наруто: Новая эра', kind: 'vorda', phrase: 'Учишь техники, выполняешь миссии деревни', address: 'naruto.playvorda.ru', packId: null, cover: '/art/naruto-modern.webp', online: null, maxOnline: null, since: '2025' },
  { id: 'naruto', name: 'Мир шиноби', kind: 'vorda', phrase: 'Классический мир шиноби: кланы, экзамены, войны', address: 'shinobi.playvorda.ru', packId: null, cover: '/art/naruto-world.webp', online: null, maxOnline: null, since: '2024' },
];
