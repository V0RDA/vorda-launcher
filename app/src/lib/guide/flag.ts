// Внутренний флаг «Путеводителя по сборке»: сюрприз к обновлению 01.12, в публичных сборках вкладки нет.
// Включается только при сборке: `VITE_VORDA_GUIDE=1` (как VITE_VORDA_CLIPS, VITE_VORDA_MUSEUM, VITE_VORDA_WATCH).
// Без флага вкладка не показывается, а GuidePanel — динамический импорт под ложным условием — не попадает в бандл.
export const GUIDE_ON: boolean = import.meta.env.VITE_VORDA_GUIDE === '1';

// Условие на import.meta.env — в этом же модуле: при выключенном флаге Rollup выкидывает import() целиком,
// и в публичном бандле нет ни панели, ни её строк (как loadMoments у Киноленты).
export const loadGuidePanel = GUIDE_ON ? () => import('./GuidePanel.svelte') : null;
