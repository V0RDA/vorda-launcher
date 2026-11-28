// Зимняя коллекция Мастерской (docs/ideas/winter-2026.md): подборка уже существующих вещей мода и фонов.
// Только данные — новых моделей нет. Фильтр «Зима» показывается в сезон (lib/state/season.svelte.ts).

/** Значение Filter.sub для зимней подборки */
export const WINTER_SUB = 'w:winter';

export const WINTER_KEYS: readonly string[] = [
  // фон витрины и карточки профиля
  'scene:taiga', 'scene:aurora',
  // голова
  'hat:santa', 'hat:ushanka', 'hat:frost-crown', 'hat:vd26-frost-brow', 'hat:polar-circlet-1', 'hair:sidecut-white', 'ears:antlers',
  // тело
  'body:sweater-navy', 'body:scarf-winter', 'body:scarf-red', 'body:puffer-frost', 'body:vd26-frost-scarf', 'body:frost-plate',
  'body:dragonscale-frost', 'body:crystal-armor-frost', 'body:bones-frost', 'body:rune-orbit-frost', 'body:orbs-frost',
  // плащи и крылья
  'cape:snow', 'cape:frostbloom', 'cape:camo-snow', 'cape:scales-ice',
  'wings:ice-rime', 'wings:ice-wings', 'wings:ice-fan', 'wings:ice-glacier', 'wings:ice-diamond', 'wings:seraph-frost', 'wings:dragon-ice', 'wings:vd26-frost-runners',
  // питомцы и ауры
  'pet:penguin', 'pet:cat-white', 'pet:fox-snow', 'pet:frost-dragonling',
  'aura:snow', 'aura:blizzard', 'aura:frost-ring', 'aura:shop-polar-crown',
  // скин и движения
  'skin:frost-mage', 'emote:penguin-dance', 'emote:ice-glide', 'emote:vd26-frost-skate', 'emote:vd26-ice-slip', 'emote:vd26-ice-pendulum',
];

export const WINTER = new Set(WINTER_KEYS);
