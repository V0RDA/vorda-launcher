// Внутренний флаг «Киноленты»: сюрприз к обновлению 01.12, в публичных сборках её нет.
// Включается только при сборке: `VITE_VORDA_CLIPS=1` (интерфейс) и `VORDA_CLIPS=1` (ядро, clips::ENABLED).
// Значение подставляется на этапе сборки: при выключенном флаге ветка с import() — мёртвый код, и Rollup
// не кладёт в бандл ни галерею, ни мост, ни мок, ни строки Киноленты.
export const CLIPS_ON: boolean = import.meta.env.VITE_VORDA_CLIPS === '1';

export const loadMoments = CLIPS_ON ? () => import('./Moments.svelte') : null;
