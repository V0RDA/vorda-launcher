// «Собрать целиком» (OWNER 23.11): VORDA AI собирает ПОЛНУЮ сборку, а не пару модов. Игрок выбирает до 9 жанров
// крупными иконками и размер (20/50/100/150 или своё число 10–150). Состав:
//   1. Обязательный набор для FPS под загрузчик (Sodium/Embeddium, FerriteCore, ModernFix, EntityCulling…).
//   2. Основа удобства (рецепты, подсказки, карта) — по одному из каждого «семейства».
//   3. Крупные моды жанров и их аддоны — проверенный список VORDA (slug'и Modrinth сверены 23.11), по кругу между жанрами.
//   4. Находки VORDA AI (сайт: режим build, <pick full>) — интересное сверх основы.
//   5. Добор до размера — популярные моды категорий жанра на Modrinth/CurseForge (поиск только совместимого).
// Потом — план ядра вместе с корзиной: то, что не встанет или конфликтует, выкидывается (с причиной), библиотеки-
// зависимости план добавляет сам. Один загрузчик и одна версия — это цель конструктора; из каждого семейства
// (движок рендера, мини-карта, просмотр рецептов, боевая система…) — только один мод.
import type { IconName } from '../icons/icons';
import type { CatalogKind, ContentApi, ContentHit, ContentPlan, ContentTarget, ItemRef, PlanItem } from '../bridge/content';
import { matchHit, type CartLike } from './aiSuggest';

export type GenreId = 'tech' | 'magic' | 'adventure' | 'bosses' | 'survival' | 'horror' | 'building' | 'rpg' | 'space' | 'cozy';
/** Сколько модов в сборке: готовые размеры или своё число (план ядра принимает до 150 позиций). */
export type PackSize = number;
export const PACK_SIZES: PackSize[] = [20, 50, 100, 150];
export const MIN_SIZE = 10;
export const MAX_SIZE = 150;
/** До 9 жанров (владелец 24.11: «7–9 жанров»); десятый клик снимает самый первый. */
export const MAX_GENRES = 9;
/** Своё число модов → в допустимых границах, целое. */
export function clampSize(n: number): PackSize {
  return Number.isFinite(n) ? Math.min(MAX_SIZE, Math.max(MIN_SIZE, Math.round(n))) : 50;
}

/** Мод из списка VORDA: slug на Modrinth, зачем он, для каких загрузчиков (fabric = Fabric/Quilt, forge = Forge/NeoForge). */
export interface CuratedMod {
  slug: string;
  title: string;
  why: string;
  only?: 'fabric' | 'forge';
  /** Аддон: ставим, только если базовый мод (slug) тоже в сборке */
  base?: string;
}
export interface Genre {
  id: GenreId;
  label: string;
  icon: IconName;
  hint: string;
  tone: string;
  /** Категории Modrinth для добора */
  categories: string[];
  /** Английские запросы для добора «по теме» */
  words: string[];
  mods: CuratedMod[];
}

const m = (slug: string, title: string, why: string, extra: Partial<CuratedMod> = {}): CuratedMod => ({ slug, title, why, ...extra });

export const GENRES: Genre[] = [
  {
    id: 'tech', label: 'Технологии', icon: 'settings', hint: 'Механизмы, заводы, энергия', tone: '#e0a040',
    categories: ['technology', 'storage', 'transportation'], words: ['automation', 'machines'],
    mods: [
      m('create', 'Create', 'Механизмы на шестерёнках — сердце любой техно-сборки', { only: 'forge' }),
      m('create-fabric', 'Create Fabric', 'Механизмы на шестерёнках — сердце техно-сборки', { only: 'fabric' }),
      m('ae2', 'Applied Energistics 2', 'Цифровое хранилище и автокрафт на тысячи предметов'),
      m('mekanism', 'Mekanism', 'Переработка руды x5, энергия, реакторы', { only: 'forge' }),
      m('modern-industrialization', 'Modern Industrialization', 'Индустриальные цепочки в духе GregTech, но мягче', { only: 'fabric' }),
      m('createaddition', 'Create Crafts & Additions', 'Электричество для Create: моторы, провода', { base: 'create' }),
      m('create-steam-n-rails', "Create: Steam 'n' Rails", 'Поезда Create: паровозы, стрелки, вагоны', { base: 'create' }),
      m('create-enchantment-industry', 'Create: Enchantment Industry', 'Зачарование и опыт на конвейере', { base: 'create' }),
      m('create-new-age', 'Create: New Age', 'Электричество и ядерная энергия к Create', { base: 'create' }),
      m('mekanism-generators', 'Mekanism Generators', 'Турбины, солнечные панели, термоядерный реактор', { base: 'mekanism' }),
      m('extended-ae', 'Extended AE', 'Большие шаблоны и ускорители для AE2', { base: 'ae2' }),
      m('powah', 'Powah!', 'Простая энергия: генераторы и аккумуляторы'),
      m('create-big-cannons', 'Create Big Cannons', 'Пушки и броня на механизмах Create', { base: 'create' }),
      m('sophisticated-storage', 'Sophisticated Storage', 'Сундуки с улучшениями: сортировка, магнит', { only: 'forge' }),
      m('pipez', 'Pipez', 'Трубы для предметов, жидкостей и энергии', { only: 'forge' }),
      m('refined-storage', 'Refined Storage', 'Сеть хранения попроще AE2'),
      m('industrial-foregoing', 'Industrial Foregoing', 'Автоматизация ферм и мобов', { only: 'forge' }),
      m('create-deco', 'Create Deco', 'Индустриальный декор: решётки, лампы, двери', { base: 'create' }),
    ],
  },
  {
    id: 'magic', label: 'Магия', icon: 'wand', hint: 'Заклинания, ритуалы, артефакты', tone: '#9b7be3',
    categories: ['magic'], words: ['magic', 'spells'],
    mods: [
      m('irons-spells-n-spellbooks', "Iron's Spells 'n Spellbooks", 'Сотни заклинаний, книги и маги-боссы', { only: 'forge' }),
      m('ars-nouveau', 'Ars Nouveau', 'Свои заклинания из глифов, магическая автоматизация', { only: 'forge' }),
      m('botania', 'Botania', 'Магия цветов и маны — классика'),
      m('wizards', 'Wizards (RPG Series)', 'Классы магов: огонь, лёд, тайная магия'),
      m('spectrum', 'Spectrum', 'Большое магическое приключение с самоцветами', { only: 'fabric' }),
      m('occultism', 'Occultism', 'Призыв духов, которые работают на тебя', { only: 'forge' }),
      m('forbidden-arcanus', 'Forbidden and Arcanus', 'Тёмные ритуалы и древние артефакты', { only: 'forge' }),
      m('malum', 'Malum', 'Магия душ: необычная и красивая'),
      m('enchancement', 'Enchancement', 'Переделанные зачарования: рывок, двойной прыжок', { only: 'fabric' }),
      m('ars-creo', 'Ars Creo', 'Связка Ars Nouveau и Create', { base: 'ars-nouveau' }),
      m('runes', 'Runes', 'Руны для заклинаний RPG Series', { base: 'wizards' }),
      m('theurgy', 'Theurgy', 'Алхимия: превращение веществ', { only: 'forge' }),
    ],
  },
  {
    id: 'adventure', label: 'Приключения', icon: 'map', hint: 'Подземелья, биомы, исследование', tone: '#3fb68b',
    categories: ['adventure', 'worldgen'], words: ['dungeons', 'structures'],
    mods: [
      m('terralith', 'Terralith', '~100 новых биомов без новых блоков'),
      m('when-dungeons-arise', 'When Dungeons Arise', 'Огромные данжи-крепости с лутом'),
      m('yungs-better-dungeons', "YUNG's Better Dungeons", 'Ванильные данжи стали интересными'),
      m('yungs-better-strongholds', "YUNG's Better Strongholds", 'Крепость Края — целый лабиринт'),
      m('dungeons-and-taverns', 'Dungeons and Taverns', 'Таверны, башни и подземелья по миру'),
      m('aether', 'The Aether', 'Небесное измерение с боссами'),
      m('artifacts', 'Artifacts', 'Редкие артефакты в сундуках и мимики'),
      m('alexs-caves', "Alex's Caves", 'Пять необычных подземных биомов', { only: 'forge' }),
      m('l_enders-cataclysm', "L_Ender's Cataclysm", 'Эпичные боссы и их крепости', { only: 'forge' }),
      m('bosses-of-mass-destruction', 'Bosses of Mass Destruction', 'Четыре сильных босса с наградами', { only: 'fabric' }),
      m('yungs-better-mineshafts', "YUNG's Better Mineshafts", 'Шахты разных стилей'),
      m('towns-and-towers', 'Towns and Towers', 'Деревни и аванпосты разных стилей'),
      m('explorify', 'Explorify', 'Небольшие находки по всему миру'),
      m('tectonic', 'Tectonic', 'Горы, каньоны и рельеф поинтереснее'),
      m('waystones', 'Waystones', 'Телепорты между найденными камнями'),
      m('yungs-better-ocean-monuments', "YUNG's Better Ocean Monuments", 'Подводные храмы стали опаснее'),
    ],
  },
  {
    id: 'bosses', label: 'Боссы', icon: 'crown', hint: 'Сильные боссы и их логова', tone: '#d1495b',
    categories: ['mobs', 'adventure'], words: ['boss', 'bosses'],
    mods: [
      m('l_enders-cataclysm', "L_Ender's Cataclysm", 'Эпичные боссы и их крепости', { only: 'forge' }),
      m('bosses-of-mass-destruction', 'Bosses of Mass Destruction', 'Четыре сильных босса с наградами', { only: 'fabric' }),
      m('mowzies-mobs', "Mowzie's Mobs", 'Фростмо, Умвуту и другие боссы с анимациями', { only: 'forge' }),
      m('ice-and-fire-dragons', 'Ice and Fire', 'Драконы, гидры, горгоны — и их логова', { only: 'forge' }),
      m('aether', 'The Aether', 'Небесное измерение с тремя боссами'),
      m('blue-skies', 'Blue Skies', 'Два измерения с боссами по сезонам', { only: 'forge' }),
      m('adventurez', 'AdventureZ', 'Новые мобы и боссы: Void Shadow, The Iron Golem'),
      m('mutant-monsters', 'Mutant Monsters', 'Мутанты: гигантские зомби и криперы'),
      m('bygone-nether', 'Bygone Nether', 'Старый Незер с крепостями и Wither Warriors'),
      m('alexs-mobs', "Alex's Mobs", 'Сотня мобов, часть — почти боссы', { only: 'forge' }),
    ],
  },
  {
    id: 'survival', label: 'Выживание', icon: 'fire', hint: 'Хардкор, холод, жажда', tone: '#e5534b',
    categories: ['game-mechanics', 'food'], words: ['survival', 'hardcore'],
    mods: [
      m('tough-as-nails', 'Tough As Nails', 'Температура и жажда — надо одеваться и пить'),
      m('serene-seasons', 'Serene Seasons', 'Времена года: зимой не растёт урожай'),
      m('cold-sweat', 'Cold Sweat', 'Реалистичная температура тела', { only: 'forge' }),
      m('hardcore-revival', 'Hardcore Revival', 'Друг успеет поднять тебя до смерти'),
      m('corpse', 'Corpse', 'После смерти вещи остаются в теле', { only: 'forge' }),
      m('gravestone-mod', 'GraveStone Mod', 'Надгробие с вещами на месте смерти', { only: 'forge' }),
      m('improved-mobs', 'Improved Mobs', 'Мобы умнее и сильнее со временем'),
      m('enhanced-ai', 'Enhanced AI', 'Мобы копают, строят и обходят ловушки', { only: 'forge' }),
      m('parcool', 'ParCool!', 'Паркур: лазать, катиться, бегать по стенам', { only: 'forge' }),
      m('travelersbackpack', "Traveler's Backpack", 'Рюкзак с баком и спальником'),
      m('comforts', 'Comforts', 'Спальник: отдохнуть, не сбрасывая точку'),
      m('enhanced-celestials', 'Enhanced Celestials', 'Кровавая луна: ночи опаснее'),
    ],
  },
  {
    id: 'horror', label: 'Хоррор', icon: 'skull', hint: 'Зомби, туман, жуткие ночи', tone: '#7a6a8a',
    categories: ['mobs'], words: ['horror', 'zombie'],
    mods: [
      m('the-graveyard-forge', 'The Graveyard', 'Кладбища, склепы и нежить', { only: 'forge' }),
      m('the-graveyard-fabric', 'The Graveyard', 'Кладбища, склепы и нежить', { only: 'fabric' }),
      m('from-the-fog', 'From The Fog', 'Херобрин следит из тумана'),
      m('zombie-awareness', 'Zombie Awareness', 'Зомби слышат шум и идут на свет'),
      m('deeperdarker', 'Deeper and Darker', 'Измерение за порталом древнего города'),
      m('the-man-from-the-fog', 'The Man From The Fog', 'Существо в тумане, которое лучше не видеть', { only: 'forge' }),
      m('sanity-descent-into-madness', 'Sanity: Descent Into Madness', 'Рассудок падает в темноте', { only: 'forge' }),
      m('mutant-monsters', 'Mutant Monsters', 'Мутанты: гигантские зомби и криперы'),
      m('enhanced-celestials', 'Enhanced Celestials', 'Кровавая луна: орды по ночам'),
      m('sound-physics-remastered', 'Sound Physics Remastered', 'Эхо в пещерах — звук стал жутким'),
      m('nyfs-spiders', "Nyf's Spiders", 'Пауки ползают по стенам и потолку'),
      m('creeper-overhaul', 'Creeper Overhaul', 'Криперы под каждый биом'),
    ],
  },
  {
    id: 'building', label: 'Строительство', icon: 'cube', hint: 'Мебель, блоки, красивые дома', tone: '#56b8e6',
    categories: ['decoration'], words: ['furniture', 'building'],
    mods: [
      m('handcrafted', 'Handcrafted', 'Мебель: стулья, столы, полки'),
      m('supplementaries', 'Supplementaries', 'Сотни мелочей: банки, знаки, фонари'),
      m('chipped', 'Chipped', 'Тысячи вариантов ванильных блоков'),
      m('macaws-windows', "Macaw's Windows", 'Окна и ставни любых стилей'),
      m('macaws-roofs', "Macaw's Roofs", 'Крыши: скаты, черепица'),
      m('macaws-furniture', "Macaw's Furniture", 'Мебель для каждой породы дерева'),
      m('macaws-doors', "Macaw's Doors", 'Двери и калитки'),
      m('macaws-bridges', "Macaw's Bridges", 'Мосты из всех материалов'),
      m('another-furniture', 'Another Furniture', 'Уютная мебель в стиле ванили'),
      m('rechiseled', 'Rechiseled', 'Резные варианты блоков'),
      m('effortless-building', 'Effortless Building', 'Строить стены и линии одним движением'),
      m('framedblocks', 'FramedBlocks', 'Блоки с текстурой любого блока', { only: 'forge' }),
      m('macaws-fences-and-walls', "Macaw's Fences and Walls", 'Заборы и стены'),
      m('macaws-paths-and-pavings', "Macaw's Paths and Pavings", 'Дорожки и мостовые'),
      m('macaws-lights-and-lamps', "Macaw's Lights and Lamps", 'Фонари и люстры'),
    ],
  },
  {
    id: 'rpg', label: 'RPG и классы', icon: 'sword', hint: 'Классы, навыки, снаряжение', tone: '#c07a4a',
    categories: ['equipment'], words: ['rpg', 'classes'],
    mods: [
      m('better-combat', 'Better Combat', 'Бой как в RPG: комбо и замахи'),
      m('wizards', 'Wizards (RPG Series)', 'Класс мага'),
      m('paladins-and-priests', 'Paladins & Priests (RPG Series)', 'Классы паладина и жреца'),
      m('archers', 'Archers (RPG Series)', 'Класс лучника'),
      m('rogues-and-warriors', 'Rogues & Warriors (RPG Series)', 'Классы разбойника и воина'),
      m('jewelry', 'Jewelry (RPG Series)', 'Кольца и амулеты с бонусами'),
      m('combat-roll', 'Combat Roll', 'Перекат в бою'),
      m('simply-swords', 'Simply Swords', 'Уникальное оружие с особыми ударами'),
      m('immersive-armors', 'Immersive Armors', 'Десяток комплектов брони'),
      m('mythic-upgrades', 'Mythic Upgrades', 'Улучшения брони кристаллами'),
      m('bountiful', 'Bountiful', 'Доска заданий с наградами'),
      m('minecraft-comes-alive-reborn', 'MCA Reborn', 'Живые жители: диалоги, семьи'),
      m('lootr', 'Lootr', 'У каждого игрока свой лут в сундуках'),
    ],
  },
  {
    id: 'space', label: 'Космос', icon: 'moon', hint: 'Ракеты, планеты, станции', tone: '#5b8def',
    categories: ['technology'], words: ['space', 'planets', 'rocket'],
    mods: [
      m('ad-astra', 'Ad Astra', 'Ракеты и планеты: Луна, Марс, Венера'),
      m('stellaris', 'Stellaris', 'Космос с ракетами и станциями'),
      m('northstar-redux', 'Create: Northstar - Redux', 'Ракеты на механизмах Create', { base: 'create' }),
      m('create', 'Create', 'Механизмы — основа космической техники', { only: 'forge' }),
      m('create-fabric', 'Create Fabric', 'Механизмы — основа космической техники', { only: 'fabric' }),
      m('mekanism', 'Mekanism', 'Энергия и снаряжение для полётов', { only: 'forge' }),
    ],
  },
  {
    id: 'cozy', label: 'Уют и ферма', icon: 'mug', hint: 'Ферма, кухня, деревня', tone: '#e3b341',
    categories: ['food', 'decoration'], words: ['farming', 'cooking'],
    mods: [
      m('farmers-delight', "Farmer's Delight", 'Кулинария и новые культуры', { only: 'forge' }),
      m('farmers-delight-refabricated', "Farmer's Delight Refabricated", 'Кулинария и новые культуры', { only: 'fabric' }),
      m('lets-do-vinery', "[Let's Do] Vinery", 'Виноградники и винодельня'),
      m('lets-do-meadow', "[Let's Do] Meadow", 'Альпийские луга, сыроварня'),
      m('chefs-delight', "Chef's Delight", 'Повара в деревнях', { base: 'farmers-delight' }),
      m('ends-delight', "End's Delight", 'Блюда из Края', { base: 'farmers-delight' }),
      m('brewin-and-chewin', "Brewin' And Chewin'", 'Медовуха, сыры и соленья', { base: 'farmers-delight' }),
      m('serene-seasons', 'Serene Seasons', 'Времена года и сезонный урожай'),
      m('naturalist', 'Naturalist', 'Олени, медведи, змеи — живая природа'),
      m('handcrafted', 'Handcrafted', 'Мебель для уютного дома'),
      m('easy-villagers', 'Easy Villagers', 'Жители в руках и маленькие фермы', { only: 'forge' }),
      m('comforts', 'Comforts', 'Гамаки и спальники'),
      m('ecologics', 'Ecologics', 'Пляжи, белки, бабочки'),
      m('another-furniture', 'Another Furniture', 'Уютная мебель'),
    ],
  },
];

export const genreOf = (id: GenreId) => GENRES.find((g) => g.id === id)!;

/** Выбор жанра: до MAX_GENRES, повторный клик снимает. */
export function toggleGenre(list: GenreId[], id: GenreId): GenreId[] {
  if (list.includes(id)) return list.filter((x) => x !== id);
  return list.length >= MAX_GENRES ? [...list.slice(1), id] : [...list, id];
}

const fabricish = (loader: string) => loader === 'fabric' || loader === 'quilt';
const modernNeo = (t: Pick<ContentTarget, 'minecraft' | 'loader'>) => t.loader === 'neoforge' && atLeast(t.minecraft, '1.20.2');
function atLeast(mc: string, min: string): boolean {
  const a = mc.split('.').map(Number);
  const b = min.split('.').map(Number);
  for (let i = 0; i < 3; i++) if ((a[i] ?? 0) !== (b[i] ?? 0)) return (a[i] ?? 0) > (b[i] ?? 0);
  return true;
}
/** Fabric-порт под своим slug (create-fabric, farmers-delight-refabricated) — та же база для аддонов. */
const baseSlug = (slug?: string) => slug?.replace(/-(fabric|refabricated|forge)$/, '');
const fits = (x: CuratedMod, loader: string) => !x.only || (x.only === 'fabric' ? fabricish(loader) : !fabricish(loader));

/** Обязательный набор для FPS: один движок рендера под загрузчик и оптимизаторы памяти/логики (как у бустера). */
export function perfMods(t: Pick<ContentTarget, 'minecraft' | 'loader'>): CuratedMod[] {
  const loader = String(t.loader).toLowerCase();
  const sodiumLike = fabricish(loader) || modernNeo({ ...t, loader });
  return [
    sodiumLike ? m('sodium', 'Sodium', 'Быстрая отрисовка — FPS в разы выше') : m('embeddium', 'Embeddium', 'Быстрая отрисовка для Forge — FPS в разы выше'),
    m('ferrite-core', 'FerriteCore', 'Меньше памяти: большая сборка влезет в 4–6 ГБ'),
    m('modernfix', 'ModernFix', 'Быстрый запуск и меньше памяти'),
    m('entityculling', 'Entity Culling', 'Не рисует мобов и сундуки за стенами'),
    m('immediatelyfast', 'ImmediatelyFast', 'Быстрее интерфейс, текст и частицы'),
    ...(fabricish(loader) || modernNeo({ ...t, loader }) ? [m('lithium', 'Lithium', 'Быстрее логика мира: мобы, редстоун')] : loader === 'forge' && t.minecraft === '1.20.1' ? [m('canary', 'Canary', 'Быстрее логика мира (Lithium для Forge)')] : []),
    m('dynamic-fps', 'Dynamic FPS', 'Не грузит ПК, когда игра свёрнута'),
  ];
}

/** Основа удобства: по одному из семейства. */
export function baseMods(t: Pick<ContentTarget, 'loader'>): CuratedMod[] {
  return [
    fabricish(String(t.loader)) ? m('emi', 'EMI', 'Рецепты всех модов в одном окне') : m('jei', 'Just Enough Items', 'Рецепты всех модов в одном окне'),
    m('jade', 'Jade', 'Подсказка, что за блок и из какого мода'),
    m('xaeros-minimap', "Xaero's Minimap", 'Мини-карта и точки'),
    m('xaeros-world-map', "Xaero's World Map", 'Большая карта мира', { base: 'xaeros-minimap' }),
    m('appleskin', 'AppleSkin', 'Видно, сколько сытости даёт еда'),
    m('mouse-tweaks', 'Mouse Tweaks', 'Удобный инвентарь мышью'),
    m('controlling', 'Controlling', 'Поиск по клавишам управления'),
  ];
}

/** Семейства «только один»: движок рендера, карта, рецепты, подсказка блока, боевая система, Lithium и аналоги. */
const FAMILIES: [string, RegExp][] = [
  ['render', /\b(sodium|embeddium|rubidium|magnesium|optifine|optifabric|xenon|celeritas|vulkanmod)\b/i],
  ['minimap', /xaero'?s ?minimap|journey ?map|voxel ?map|ftb chunks|antique atlas/i],
  ['recipes', /\b(jei|emi|rei)\b|just enough items|roughly enough items/i],
  ['tooltip', /\b(jade|wthit|hwyla|waila)\b|the one probe/i],
  ['combat', /better ?combat|epic ?fight/i],
  ['tick', /\b(lithium|canary|radium|roadrunner|moonrise)\b/i],
  ['lights', /dynamic ?lights/i],
];
export function familyOf(s: string): string | null {
  const x = s.replace(/[-_]/g, ' ');
  return FAMILIES.find(([, re]) => re.test(x))?.[0] ?? null;
}
const LIBRARY = /\b(api|lib|library|config|core)\b/i;
const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9а-яё]/g, '');

export type PackGroup = 'fps' | 'base' | 'genre' | 'ai' | 'extra';
export const GROUP_LABEL: Record<PackGroup, string> = { fps: 'Для FPS', base: 'Основа', genre: 'Жанры', ai: 'Находки VORDA AI', extra: 'Ещё по теме' };
export interface PackPick {
  key: string;
  kind: CatalogKind;
  title: string;
  icon: string | null;
  why: string;
  group: PackGroup;
  genre: GenreId | null;
  /** slug базового мода (у аддонов) */
  base?: string;
  slug?: string;
}
export interface FullPackChoice {
  genres: GenreId[];
  size: PackSize;
}
export interface AiFind {
  name: string;
  slug: string;
  why: string;
}
export interface FullPack {
  picks: PackPick[];
  /** Библиотеки и зависимости, которые план ядра добавит сам */
  deps: { key: string; title: string }[];
  /** Не вошло: не встанет под версию, конфликт, нет файла */
  dropped: { title: string; reason: string }[];
  plan: ContentPlan | null;
  name: string;
  /** Подпись итога: «52 мода + 14 библиотек» */
  message: string;
  aiUsed: boolean;
}

/** Название сборки по жанрам: «Технологии и Хоррор». */
export function packName(genres: GenreId[]): string {
  const l = genres.map((g) => genreOf(g).label);
  if (l.length > 3) return `${l.slice(0, 2).join(', ')} и ещё ${l.length - 2}`; // 7–9 жанров целиком не влезут в название
  return l.length ? (l.length === 1 ? l[0] : `${l.slice(0, -1).join(', ')} и ${l.at(-1)}`) : 'Моя сборка';
}

/**
 * Состав до проверки планом — без сети. Порядок важен: FPS → основа → жанры по кругу (ядро, потом аддоны) →
 * место под находки ИИ (четверть оставшегося) → остальное доберёт поиск. Из семейства — один; уже в корзине — мимо.
 */
export function compose(t: Pick<ContentTarget, 'minecraft' | 'loader'>, choice: FullPackChoice, cart: CartLike[], aiCount = 0): { picks: PackPick[]; aiSlots: number } {
  const loader = String(t.loader).toLowerCase();
  const size = choice.size;
  const taken = new Set<string>();
  const families = new Set<string>();
  for (const c of cart) {
    taken.add(norm(c.title));
    taken.add(c.key);
    const f = familyOf(c.title) ?? familyOf(c.key);
    if (f) families.add(f);
  }
  const picks: PackPick[] = [];
  const add = (x: CuratedMod, group: PackGroup, genre: GenreId | null) => {
    const key = `mr:${x.slug}`;
    if (!fits(x, loader) || taken.has(key) || taken.has(norm(x.title))) return false;
    const f = familyOf(x.slug) ?? familyOf(x.title);
    if (f && families.has(f)) return false;
    if (x.base && !picks.some((p) => baseSlug(p.slug) === x.base) && !cart.some((c) => norm(c.title) === norm(x.base!) || c.key === `mr:${x.base}`)) return false;
    picks.push({ key, kind: 'mod', title: x.title, icon: null, why: x.why, group, genre, slug: x.slug, base: x.base });
    taken.add(key);
    taken.add(norm(x.title));
    if (f) families.add(f);
    return true;
  };
  const small = size <= 20;
  for (const x of perfMods(t).slice(0, small ? 4 : 99)) add(x, 'fps', null);
  for (const x of baseMods(t).slice(0, small ? 3 : size <= 50 ? 5 : 99)) add(x, 'base', null);
  const left = Math.max(0, size - picks.length);
  const aiSlots = Math.min(aiCount, Math.round(left / 4));
  const room = size - aiSlots;
  // Жанры по кругу: каждый получает свой крупный мод, прежде чем у одного появится десятый
  const queues = choice.genres.map((g) => ({ g, list: genreOf(g).mods.filter((x) => fits(x, loader)) }));
  for (let i = 0; picks.length < room && queues.some((q) => i < q.list.length); i++)
    for (const q of queues) if (picks.length < room && i < q.list.length) add(q.list[i], 'genre', q.g);
  // Аддоны, чья база попала позже своего аддона по кругу, — второй проход
  for (const q of queues) for (const x of q.list) if (picks.length < room && x.base) add(x, 'genre', q.g);
  return { picks, aiSlots };
}

type Api = Pick<ContentApi, 'search' | 'plan'>;
const RU_CAT: Record<string, string> = {
  worldgen: 'Новые места в мире', mobs: 'Новые мобы', equipment: 'Снаряжение', food: 'Еда и кулинария', decoration: 'Декор', storage: 'Хранение',
  technology: 'Техника', magic: 'Магия', adventure: 'Приключения', transportation: 'Транспорт', 'game-mechanics': 'Новая механика', utility: 'Удобство',
};
const fmtDl = (n: number) => (n >= 1e6 ? `${Math.round(n / 1e5) / 10} млн` : n >= 1e3 ? `${Math.round(n / 1e3)} тыс.` : String(n));

/** Почему мод из добора: тема по категории, жанр и популярность — коротко, по-русски. */
export function fillerWhy(h: ContentHit, genre: Genre): string {
  const ru = h.summaryRu?.trim();
  if (ru) return ru.length > 90 ? ru.slice(0, 88) + '…' : ru;
  const cat = h.categories.map((c) => RU_CAT[c]).find(Boolean);
  return `${cat ?? genre.label} · ${genre.label.toLowerCase()} · ${fmtDl(h.downloads)} скачиваний`;
}

/** Кандидаты добора: популярные совместимые моды категорий жанров + поиск по теме, по кругу между жанрами. */
export async function fillerPool(api: Api, t: ContentTarget, genres: GenreId[], pages = 1): Promise<{ hit: ContentHit; genre: Genre }[]> {
  if (pages <= 0) return [];
  const jobs: Promise<{ hits: ContentHit[]; genre: Genre }>[] = [];
  // 28.11: одна и та же категория у разных жанров (adventure, mobs, food, decoration, technology) — один запрос, а не два
  const asked = new Set<string>();
  const once = (id: string) => !asked.has(id) && !!asked.add(id);
  for (const g of genres.map(genreOf)) {
    for (const category of g.categories.slice(0, 2))
      for (let page = 0; page < pages; page++)
        if (once(`c:${category}:${page}`)) jobs.push(api.search({ kind: 'mod', category, target: t, onlyCompatible: true, sort: 'downloads', page }).then((p) => ({ hits: p.items, genre: g }), () => ({ hits: [], genre: g })));
    for (const text of g.words.slice(0, pages > 1 ? 2 : 1)) if (once(`w:${text}`)) jobs.push(api.search({ kind: 'mod', text, target: t, onlyCompatible: true, sort: 'relevance' }).then((p) => ({ hits: p.items, genre: g }), () => ({ hits: [], genre: g })));
  }
  const res = await Promise.all(jobs);
  // По кругу: первый результат каждого запроса, потом второй…
  const out: { hit: ContentHit; genre: Genre }[] = [];
  const max = Math.max(0, ...res.map((r) => r.hits.length));
  for (let i = 0; i < max; i++) for (const r of res) if (r.hits[i]) out.push({ hit: r.hits[i], genre: r.genre });
  return out;
}

/**
 * Сколько страниц поиска нужно добору: с запасом ×3 на отсев (несовместимые, библиотеки, дубли), ~20 модов на страницу,
 * по два запроса категорий на жанр. Раньше сборка на 100+ модов всегда делала 3 страницы на каждый жанр — до 72 поисков,
 * упиралась в лимит Modrinth (240 запросов в минуту) и ждала его вместе с планом.
 */
export function fillerPages(need: number, genres: number): number {
  if (need <= 0) return 0;
  return Math.min(3, Math.max(1, Math.ceil((need * 3) / (Math.max(1, genres) * 2 * 20))));
}

/** Подходит ли мод из добора: совместим, не библиотека, не оптимизация (она уже есть), не второй из семейства. */
export function fillerOk(h: ContentHit, taken: Set<string>, families: Set<string>): boolean {
  if (h.kind !== 'mod' || taken.has(h.key) || taken.has(norm(h.title))) return false;
  if (h.compat && h.compat.status !== 'ok' && h.compat.status !== 'needs') return false;
  if (h.categories.includes('library') || h.categories.includes('optimization') || LIBRARY.test(h.title)) return false;
  const f = familyOf(h.title) ?? familyOf(h.sources[0]?.slug ?? '');
  return !(f && families.has(f));
}

export interface BuildHooks {
  /** Находки VORDA AI; ошибка или долгий ответ — сборка идёт без них */
  ai?: (have: string[]) => Promise<AiFind[]>;
  aiTimeoutMs?: number;
  onStage?: (text: string) => void;
}

const withTimeout = <T>(p: Promise<T>, ms: number, fallback: T) => Promise.race([p.catch(() => fallback), new Promise<T>((r) => setTimeout(() => r(fallback), ms))]);

/** Позиция плана для мода: по ключу, по названию (его передаём сами), иначе по месту в запросе (как planFor корзины). */
export function planItemFor(plan: ContentPlan, x: { key: string; title: string }, index: number): PlanItem | undefined {
  return plan.items.find((i) => i.key === x.key) ?? plan.items.find((i) => norm(i.title) === norm(x.title)) ?? plan.items[index];
}

/** Статусы плана, с которыми мод идёт в сборку без вопросов. */
const fitsPlan = (s: string | undefined) => s === 'ok' || s === 'dependency';

/**
 * Полная сборка: состав → находки ИИ → добор → план ядра вместе с корзиной → без того, что не встанет, и с
 * повторным добором, если выпало много. Возвращает итог для показа и план (install) для кнопки «Собрать».
 */
export async function buildFullPack(api: Api, t: ContentTarget, choice: FullPackChoice, cart: CartLike[], hooks: BuildHooks = {}): Promise<FullPack> {
  const stage = hooks.onStage ?? (() => {});
  stage('Подбираю основу и FPS-набор');
  // План ядра принимает до 150 позиций вместе с корзиной
  const size = Math.max(0, Math.min(choice.size, 150 - cart.length));
  const draft = compose(t, { ...choice, size }, cart, 40);
  const picks = draft.picks;
  const taken = new Set<string>([...cart.map((c) => c.key), ...cart.map((c) => norm(c.title))]);
  const families = new Set<string>();
  const mark = (key: string, title: string) => {
    taken.add(key);
    taken.add(norm(title));
    const f = familyOf(title);
    if (f) families.add(f);
  };
  for (const c of cart) {
    const f = familyOf(c.title);
    if (f) families.add(f);
  }
  for (const p of picks) mark(p.key, p.title);

  // Находки ИИ и добор — параллельно: ждать ИИ не дольше aiTimeoutMs
  stage('VORDA AI ищет интересное под эти жанры');
  const have = [...cart.map((c) => c.title), ...picks.map((p) => p.title)].map((x) => x.slice(0, 40)).slice(0, 80);
  // 28.11: пока ИИ думает — план основы и жанров (их версии ядро кэширует на 30 минут): финальная проверка потом
  // спросит у Modrinth только новые моды, а не все сто заново
  void api.plan({ target: t, items: [...cart.map(({ key, kind, title }) => ({ key, kind, title })), ...picks.map(({ key, kind, title }) => ({ key, kind, title }))].slice(0, 150), slug: null }).catch(() => null);
  const pages = fillerPages(size - picks.length - draft.aiSlots, choice.genres.length);
  const [found, pool] = await Promise.all([
    hooks.ai ? withTimeout(hooks.ai(have), hooks.aiTimeoutMs ?? 45_000, [] as AiFind[]) : Promise.resolve([] as AiFind[]),
    fillerPool(api, t, choice.genres, pages),
  ]);
  let aiUsed = false;
  if (found.length && draft.aiSlots > 0) {
    stage('Ищу находки VORDA AI под твою версию');
    const resolved = await Promise.all(
      found.slice(0, draft.aiSlots * 2).map(async (f) => {
        const page = await api.search({ kind: 'mod', text: f.name, target: t, onlyCompatible: true, sort: 'relevance' }).catch(() => null);
        const hit = page ? matchHit({ slug: f.slug, title: f.name, why: [], group: 'ai' }, page.items) : null;
        return hit ? { hit, why: f.why } : null;
      }),
    );
    for (const r of resolved) {
      if (!r || picks.filter((p) => p.group === 'ai').length >= draft.aiSlots || !fillerOk(r.hit, taken, families)) continue;
      picks.push({ key: r.hit.key, kind: 'mod', title: r.hit.title, icon: r.hit.icon, why: r.why || fillerWhy(r.hit, genreOf(choice.genres[0] ?? 'adventure')), group: 'ai', genre: null, slug: r.hit.sources[0]?.slug });
      mark(r.hit.key, r.hit.title);
      aiUsed = true;
    }
  }
  const fill = (need: number) => {
    let n = 0;
    for (const { hit, genre } of pool) {
      if (n >= need) break;
      if (!fillerOk(hit, taken, families)) continue;
      picks.push({ key: hit.key, kind: 'mod', title: hit.title, icon: hit.icon, why: fillerWhy(hit, genre), group: 'extra', genre: genre.id, slug: hit.sources[0]?.slug });
      mark(hit.key, hit.title);
      n++;
    }
  };
  fill(size - picks.length);

  // План ядра вместе с корзиной: что не встанет — выкидываем, выпало много — добираем и проверяем ещё раз
  const dropped: FullPack['dropped'] = [];
  let plan: ContentPlan | null = null;
  const refs = (): ItemRef[] => [...cart.map(({ key, kind, title }) => ({ key, kind, title })), ...picks.map(({ key, kind, title }) => ({ key, kind, title }))];
  for (let round = 0; round < 3; round++) {
    stage(round ? 'Проверяю замену' : 'Проверяю совместимость каждого мода');
    plan = await api.plan({ target: t, items: refs().slice(0, 150), slug: null }).catch(() => null);
    if (!plan) break;
    const p = plan;
    // Ядро отвечает ключом проекта (mr:<id>), а мы спрашивали slug — сопоставляем по ключу, названию, затем позиции
    const asked = cart.length;
    const of = new Map(picks.map((x, i) => [x, planItemFor(p, x, asked + i)]));
    const bad = picks.filter((x) => !fitsPlan(of.get(x)?.status));
    // Аддон без базы (база не встала) — тоже мимо
    const gone = new Set(bad.map((b) => baseSlug(b.slug)));
    const orphan = picks.filter((x) => x.base && gone.has(x.base) && !bad.includes(x));
    for (const b of [...bad, ...orphan]) {
      const reason = (!orphan.includes(b) && of.get(b)?.reason) || (orphan.includes(b) ? 'Нет базового мода' : `Нет версии для Minecraft ${t.minecraft}`);
      dropped.push({ title: b.title, reason });
      picks.splice(picks.indexOf(b), 1);
    }
    // Ключ и название — как у ядра (у модов из списка VORDA до проверки их нет): дубли с поиском не появятся
    for (const x of picks) {
      const it = of.get(x);
      if (it && /^(mr|cf):/.test(it.key) && !taken.has(it.key)) {
        taken.add(it.key);
        x.key = it.key;
      }
      if (it?.title && x.group !== 'extra' && x.group !== 'ai' && it.title.length <= x.title.length + 20) x.title = it.title;
      // 28.11: у модов из списка VORDA иконки до плана нет — берём из ответа ядра (иначе в окне был пазл)
      if (!x.icon && it?.icon) x.icon = it.icon;
    }
    if (!bad.length && !orphan.length) break;
    if (round === 2) {
      // Последний круг: план без выкинутых — ради верного списка установки
      plan = await api.plan({ target: t, items: refs().slice(0, 150), slug: null }).catch(() => plan);
      break;
    }
    fill(size - picks.length);
  }
  const deps = (plan?.added ?? []).filter((a) => a.install).map((a) => ({ key: a.key, title: a.title }));
  const n = picks.length;
  const word = (k: number, f: [string, string, string]) => f[k % 10 === 1 && k % 100 !== 11 ? 0 : k % 10 >= 2 && k % 10 <= 4 && (k % 100 < 10 || k % 100 >= 20) ? 1 : 2];
  const message = plan
    ? `${n} ${word(n, ['мод', 'мода', 'модов'])}${deps.length ? ` + ${deps.length} ${word(deps.length, ['библиотека', 'библиотеки', 'библиотек'])} добавим сами` : ''}`
    : 'Нет связи с каталогом — проверить совместимость не вышло.';
  stage('');
  return { picks, deps, dropped, plan, name: packName(choice.genres), message, aiUsed };
}

/** Запрос «полной сборки» к VORDA AI: блок <pick full> (сайт: site/lib/pick-request.mjs) + та же мысль словами. ≤ 3800 знаков. */
export function fullPackRequest(t: Pick<ContentTarget, 'minecraft' | 'loader'>, choice: FullPackChoice, have: string[]): string {
  const words = `Полная сборка: ${choice.genres.map((g) => genreOf(g).label.toLowerCase()).join(', ')}; Minecraft ${t.minecraft} ${t.loader}; около ${choice.size} модов.`;
  let list = have.map((x) => x.slice(0, 40));
  let pick = '';
  for (;;) {
    pick = JSON.stringify({ v: 1, full: true, play: choice.genres, count: choice.size, target: { minecraft: t.minecraft, loader: String(t.loader).toLowerCase() }, have: list });
    if (pick.length + words.length < 3800 || !list.length) break;
    list = list.slice(0, Math.floor(list.length * 0.8));
  }
  return `<pick>${pick}</pick>\n${words}`;
}
