// Облачные миры VORDA+ и миры на Витрине Музея (docs/features/cloud-worlds.md) — следующая версия, в публичных сборках нет.
// Включается только при сборке: `VITE_VORDA_CLOUD=1` (интерфейс) и `VORDA_CLOUD=1` (ядро, cloud_world::ENABLED).
// При выключенном флаге ветки с import() — мёртвый код, Rollup не кладёт облако в бандл.
export const CLOUD_ON: boolean = import.meta.env.VITE_VORDA_CLOUD === '1';

export const loadCloudStrip = CLOUD_ON ? () => import('./CloudStrip.svelte') : null;
