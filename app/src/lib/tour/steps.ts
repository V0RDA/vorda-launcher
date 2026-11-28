// Обучение новичка (просьба владельца 26.11): «спросить, нужен ли гайд, и показать, как в рамочку, что где».
// Шаг = раздел + элемент, который обводим, + короткое пояснение. Элемент ищем по нескольким признакам (класс, текст,
// aria-label) — разметку чужих экранов не трогаем; не нашёлся или за краем окна — карточка по центру без рамки.
import type { Route } from '../logic/routes';

export interface TourTarget {
  /** CSS-селектор */
  css?: string;
  /** Видимый текст кнопки или ссылки (начало, без учёта регистра) */
  text?: string;
  /** Начало aria-label */
  aria?: string;
}

export interface TourStep {
  id: string;
  route: Route;
  /** Кандидаты по порядку: первый найденный и видимый */
  targets: TourTarget[];
  title: string;
  text: string;
}

export const TOUR_STEPS: TourStep[] = [
  {
    id: 'catalog',
    route: { name: 'packs' },
    targets: [{ css: '.toolbar .search' }, { text: 'Сборки', css: '.top nav button' }],
    title: 'Каталог сборок',
    text: 'Тысячи модпаков с CurseForge и Modrinth. Ищи по названию, моду или автору, слева — темы и версии. Нажал «Установить» — моды, Minecraft и Java скачаются сами.',
  },
  {
    id: 'ai-pick',
    route: { name: 'packs' },
    targets: [{ css: '.aibtn' }, { text: 'Подобрать с VORDA AI' }],
    title: 'Не знаешь, что выбрать?',
    text: 'VORDA AI подберёт сборку под твои вкусы и под твой компьютер — чтобы игра не тормозила.',
  },
  {
    id: 'builder',
    route: { name: 'packs' },
    targets: [{ aria: 'Собрать свою' }, { text: 'Собрать свою' }],
    title: 'Своя сборка',
    text: 'Собери модпак из любимых модов. Лаунчер сам добавит нужные библиотеки и проверит, что моды уживаются друг с другом.',
  },
  {
    id: 'library',
    route: { name: 'library' },
    targets: [{ css: '.lib .toolbar' }, { text: 'Библиотека', css: '.top nav button' }],
    title: 'Библиотека',
    text: 'Всё, что ты установил. «Играть» — прямо на карточке; моды, память, снимки «Машины времени» и починка — внутри сборки.',
  },
  {
    id: 'party',
    route: { name: 'friends' },
    targets: [{ text: 'Создать пати' }, { text: 'Друзья', css: '.top nav button' }],
    title: 'Друзья и пати',
    text: 'Добавляй друзей, собирай пати и заходи в мир друга одной кнопкой — без IP, портов и настройки роутера.',
  },
  {
    id: 'worlds',
    route: { name: 'worlds' },
    targets: [{ text: 'Миры', css: '.top nav button' }],
    title: 'Свой мир для друзей',
    text: 'Открой мир друзьям прямо из игры (Shift Tab) — бесплатно через VORDA Link. А «Сервер 24/7» живёт в облаке, даже когда твой ПК выключен.',
  },
  {
    id: 'ai',
    route: { name: 'home' },
    targets: [{ aria: 'VORDA AI' }, { text: 'VORDA AI' }],
    title: 'Помощник VORDA AI',
    text: 'Игра вылетела или что-то непонятно — спроси здесь. Он разберёт журнал игры и предложит исправление, которое можно отменить.',
  },
  {
    id: 'profile',
    route: { name: 'home' },
    targets: [{ aria: 'Меню профиля' }],
    title: 'Профиль и настройки',
    text: 'Здесь аккаунт, Мастерская со скинами и косметикой и «Настройки»: память, Java, язык игры, звук.',
  },
  {
    id: 'done',
    route: { name: 'home' },
    targets: [{ text: 'Главная', css: '.top nav button' }],
    title: 'Вот и всё',
    text: 'На главной — твоя последняя сборка и кто из друзей сейчас играет. Пройти обучение ещё раз: Настройки → Интерфейс.',
  },
];

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Где поставить карточку пояснения рядом с обведённым элементом: снизу, если помещается, иначе сверху, иначе
 * по центру окна; по горизонтали — вровень с элементом, но не за краем окна. `target` null — по центру.
 */
export function placeCard(target: Box | null, card: { w: number; h: number }, view: { w: number; h: number }, gap = 14, margin = 12): { x: number; y: number; side: 'below' | 'above' | 'center' } {
  const center = { x: Math.max(margin, (view.w - card.w) / 2), y: Math.max(margin, (view.h - card.h) / 2), side: 'center' as const };
  if (!target) return center;
  const x = Math.min(Math.max(margin, target.x + target.w / 2 - card.w / 2), Math.max(margin, view.w - card.w - margin));
  if (target.y + target.h + gap + card.h + margin <= view.h) return { x, y: target.y + target.h + gap, side: 'below' };
  if (target.y - gap - card.h >= margin) return { x, y: target.y - gap - card.h, side: 'above' };
  return center;
}

/** Элемент виден в окне хотя бы наполовину — иначе рамку не рисуем (шапка в узком окне уезжает за край). */
export function visibleEnough(b: Box, view: { w: number; h: number }): boolean {
  if (b.w <= 0 || b.h <= 0) return false;
  const w = Math.min(b.x + b.w, view.w) - Math.max(b.x, 0);
  const h = Math.min(b.y + b.h, view.h) - Math.max(b.y, 0);
  return w > 0 && h > 0 && w * h >= (b.w * b.h) / 2;
}
