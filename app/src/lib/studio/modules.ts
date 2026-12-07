// «Студия» сборки (владелец 07.12): всё для автора сборки — в карточке сборки, вкладка «Студия».
// Каждый модуль живёт в своей папке `lib/studio/<id>/Panel.svelte` и подхватывается сам (import.meta.glob):
// сессии модулей не правят этот список и не мешают друг другу. Устройство и правила — docs/handoff/studio.md.
import type { IconName } from '$lib/icons/icons';

export type StudioModuleId = 'translate' | 'world' | 'quests' | 'recipes' | 'publish';

export interface StudioModule {
  id: StudioModuleId;
  title: string;
  /** Одна строка: что даёт модуль автору сборки */
  hint: string;
  icon: IconName;
}

export const STUDIO_MODULES: StudioModule[] = [
  { id: 'translate', title: 'Перевод', hint: 'Сборка на русском: предметы, квесты, книги модов', icon: 'globe' },
  { id: 'world', title: 'Мир и спавн', hint: 'Своя карта или постройка, точка появления, правила мира', icon: 'map' },
  { id: 'quests', title: 'Квесты и достижения', hint: 'Главы FTB Quests на холсте, награды, свои достижения', icon: 'flag' },
  { id: 'recipes', title: 'Рецепты и баланс', hint: 'Рецепты, добыча, торговля, руды и мобы', icon: 'layers' },
  { id: 'publish', title: 'Проверка и выпуск', hint: 'Первый запуск, проверка, версии, файлы для Modrinth и CurseForge', icon: 'sparkles' },
];

/** Пропсы панели любого модуля */
export interface StudioPanelProps {
  slug: string;
  pack: { name: string; minecraft: string; loader: string };
}

type PanelModule = { default: import('svelte').Component<StudioPanelProps> };

// Ленивая загрузка: панель модуля попадает в бандл отдельным куском и грузится, только когда её открыли.
const panels = import.meta.glob<PanelModule>('./*/Panel.svelte');

/** Загрузчик панели модуля или null — модуль ещё не готов (показываем «в работе») */
export function panelOf(id: StudioModuleId): (() => Promise<PanelModule>) | null {
  return panels[`./${id}/Panel.svelte`] ?? null;
}
