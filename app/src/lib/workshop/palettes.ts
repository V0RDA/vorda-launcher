// Палитры вещей Мастерской (поле p каталога) → [основной, второй, акцент].
// Неизвестная палитра получает стабильные цвета из имени — карточка никогда не остаётся серой.
const P: Record<string, [string, string, string]> = {
  white: ['#f4f4f6', '#cfd6e4', '#ffffff'], black: ['#25232b', '#43404d', '#8a7dff'], gold: ['#ffcb45', '#c98a1c', '#fff1b0'],
  silver: ['#d7dde8', '#9aa3b5', '#ffffff'], iron: ['#c7ccd4', '#8b929e', '#eef1f5'], steel: ['#8c9bb0', '#5b6577', '#c8d4e6'],
  copper: ['#e08a52', '#a65a2e', '#ffc39b'], brass: ['#d9b25a', '#99772c', '#ffe7a6'], diamond: ['#7ff3f0', '#2bb9c4', '#e6ffff'],
  emerald: ['#3ddc84', '#16935a', '#b8ffd6'], amethyst: ['#b685ff', '#7442d6', '#e7d6ff'], netherite: ['#4a4148', '#2c262b', '#8e7d86'],
  obsidian: ['#2b1d42', '#120c1f', '#8f5cff'], crimson: ['#d9324b', '#8f1428', '#ff9aa8'], red: ['#e5484d', '#9c2226', '#ffb3b3'],
  wine: ['#8e2448', '#561129', '#e58bab'], pink: ['#ff8fcf', '#d35a9d', '#ffe0f2'], rose: ['#ff7a9a', '#c94466', '#ffd6e0'],
  sakura: ['#ffc2e6', '#ff8fcf', '#fff0f8'], violet: ['#9b6bff', '#5d36c4', '#d6c4ff'], indigo: ['#5b5bd6', '#33338f', '#b9b9ff'],
  navy: ['#2c3e74', '#18234a', '#8aa2e6'], blue: ['#3f8cff', '#1f56b8', '#b5d4ff'], ocean: ['#1f7fbf', '#0b4a75', '#8fe1ff'],
  aqua: ['#4be0e6', '#1a9aa8', '#d2fbff'], frost: ['#a8e6ff', '#5ab0e6', '#f0fbff'], glacier: ['#bfefff', '#76b9d9', '#ffffff'],
  mint: ['#7ff0c0', '#3bb48a', '#e0fff2'], olive: ['#7d8a3a', '#525c22', '#c9d68a'], oak: ['#a5793f', '#6e4d23', '#d9b47a'],
  wood: ['#9a6b3c', '#634224', '#cfa36d'], leather: ['#8a5a35', '#5a3920', '#c99467'], straw: ['#e8cf7a', '#b39340', '#fff2c0'],
  autumn: ['#e07b2f', '#a8461c', '#ffd27a'], sunset: ['#ff8a4c', '#d9466f', '#ffd36b'], fire: ['#ff7a2e', '#d9321c', '#ffcb45'],
  ember: ['#ff6a2a', '#8f2410', '#ffb84d'], magma: ['#ff5a1f', '#5c1a0c', '#ffb347'], soul: ['#5ee2ff', '#2a7f9e', '#d6f7ff'],
  void: ['#1c1030', '#0a0614', '#b685ff'], ender: ['#2a1645', '#120a20', '#d17bff'], neon: ['#39ff9c', '#ff3fd2', '#fff36b'],
  rainbow: ['#ff5d5d', '#5db8ff', '#ffe45d'], grey: ['#9097a3', '#5e646f', '#d0d4db'], bone: ['#ece4cf', '#b8ad8f', '#ffffff'],
  pearl: ['#f3eef8', '#cfc4dc', '#ffffff'], luna: ['#c9d4ff', '#7b86c9', '#ffffff'], starlight: ['#fff6d6', '#ffcb45', '#ffffff'],
  monarch: ['#ff8c1a', '#2b1a10', '#ffd27a'], morpho: ['#2f8cff', '#0d2a66', '#9fd4ff'], atlas: ['#c2552b', '#5c2412', '#ffcf9a'],
  rosy: ['#ff9ab8', '#c45b7d', '#ffe0ea'], greenfire: ['#5dff7a', '#1f9e3a', '#e2ffd1'], voidfire: ['#9b5cff', '#2a0f5c', '#e3c9ff'],
  pinkfire: ['#ff5ec4', '#9e1f6e', '#ffd1ef'], bee: ['#ffcf3d', '#2b2418', '#fff3b0'], acid: ['#b6ff3d', '#5c9e12', '#efffb8'],
  flowers: ['#ff8fcf', '#7ff0c0', '#ffe45d'], violetgold: ['#8a4fff', '#ffcb45', '#e7d6ff'], redblue: ['#e5484d', '#3f8cff', '#ffffff'],
  kitsune: ['#ffffff', '#e5484d', '#1c1a22'], fur: ['#8a6a4a', '#5c4530', '#c9a882'], brownfur: ['#7a5234', '#4d3220', '#b58a62'],
  blackcat: ['#2a272e', '#16141a', '#7cff8a'], ginger: ['#e88a3a', '#b25e1c', '#ffd2a1'], whitecat: ['#f2f0ee', '#cfcac4', '#ff9ab8'],
  fox: ['#e8742a', '#ffffff', '#2a2420'], snowfox: ['#f4f7fb', '#c5d2e0', '#2a2e36'], panda: ['#f2f2f2', '#222222', '#ff9ab8'],
  penguin: ['#232a36', '#f2f2f2', '#ffb03a'], turtle: ['#4f9e4a', '#7a5a2e', '#c9e8a0'], pig: ['#ffa3b5', '#e07a8f', '#ffe0e6'],
  capy: ['#a5774a', '#6e4d2e', '#d9b48a'], hedgehog: ['#7a5a3a', '#e8d3b0', '#2a2018'], mooshroom: ['#c8332f', '#f2f2f2', '#ffd6d6'],
  chick: ['#ffe45d', '#ff9a3c', '#ffffff'], bunny: ['#f0e6dc', '#c9b8a6', '#ff9ab8'], choco: ['#6b4430', '#432a1d', '#d9a98a'],
  frog: ['#5cc45c', '#2e8a3a', '#fff36b'], poisonfrog: ['#3f8cff', '#1c1c2a', '#ff5d5d'], slime: ['#7fdc5a', '#4fa83a', '#d6ffbf'],
  axolotl: ['#ffb3d1', '#e06aa0', '#7a2a4a'], redshroom: ['#e0312b', '#f2f2f2', '#ffd6d6'], owl: ['#9a7a54', '#5c4630', '#ffcb45'],
  redparrot: ['#e5332b', '#3f8cff', '#ffe45d'], blueparrot: ['#3f8cff', '#ffd23f', '#e5332b'], ghost: ['#eef2ff', '#b7c2e6', '#8a7dff'],
  helper: ['#5bc6fa', '#2a6f94', '#ffffff'], jelly: ['#ff8fd8', '#9b6bff', '#ffffff'], cloud: ['#ffffff', '#cfdcec', '#8fc8ff'],
  skin: ['#e0b08a', '#b5835c', '#ffd8b8'], pumpkin: ['#f28a1f', '#5c8a2a', '#ffd27a'], ocean2: ['#1f7fbf', '#0b4a75', '#8fe1ff'],
  brownhair: ['#6b4430', '#432a1d', '#9c6a4a'], blonde: ['#f2d27a', '#c9a24a', '#fff2c0'], blackhair: ['#231f26', '#0f0d12', '#4a4452'],
  redhair: ['#c8452b', '#8a2a17', '#ff8a5c'], pinkhair: ['#ff8fcf', '#d35a9d', '#ffd1ec'], greenhair: ['#4fd18a', '#2a8a55', '#b8ffd6'],
  bluehair: ['#4f8cff', '#2a52b8', '#b5d0ff'], lilachair: ['#c4a2ff', '#8a62d6', '#efe4ff'], whitehair: ['#f2f2f2', '#c9c9c9', '#ffffff'],
  auburn: ['#a8462a', '#6e2a17', '#d9805c'], purplehair: ['#8a4fd6', '#55278f', '#c9a2ff'], sunsethair: ['#ff8a4c', '#d9466f', '#ffd36b'],
};

function hashColor(s: string, shift = 0): string {
  let h = 0;
  for (const ch of s) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return `hsl(${(h + shift) % 360} 70% ${55 + (shift % 3) * 8}%)`;
}

export function palette(name: string | null | undefined, fallback = ''): [string, string, string] {
  const key = name || fallback;
  return P[key] ?? [hashColor(key), hashColor(key, 47), hashColor(key, 133)];
}

/** Цвет оттенка: k>0 светлее, k<0 темнее (для граней кубиков). */
export function shade(color: string, k: number): string {
  const pct = Math.round(Math.abs(k) * 100);
  return k >= 0 ? `color-mix(in srgb, ${color}, #fff ${pct}%)` : `color-mix(in srgb, ${color}, #000 ${pct}%)`;
}
