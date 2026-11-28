// Внутренний флаг «Смотреть друга»: сюрприз к обновлению 01.12, в публичных сборках функции не видно.
// Включается только при сборке: `VITE_VORDA_WATCH=1` (как VITE_VORDA_CLIPS у Киноленты и VITE_VORDA_MUSEUM у Музея).
// Без флага окно просмотра не грузится, кнопок «Смотреть» и настроек трансляции нет, watch.init() не вызывается —
// лаунчер даже не спрашивает сайт. Второй замок — на сайте (WATCH_ENABLED): без него сайт отвечает watch_disabled.
export const WATCH_ON: boolean = import.meta.env.VITE_VORDA_WATCH === '1';

// Условие на import.meta.env — в этом же модуле: при выключенном флаге Rollup выкидывает import() целиком,
// и в публичном бандле нет ни окна просмотра, ни настроек, ни логики WebRTC, ни их строк.
export const loadWatchHost = WATCH_ON ? () => import('./WatchHost.svelte') : null;
export const loadWatchSettings = WATCH_ON ? () => import('./WatchSettings.svelte') : null;
/** Состояние «Смотреть друга» (кнопки у друзей) — тоже лениво и только с флагом */
export const loadWatch = WATCH_ON ? () => import('./watch.svelte') : null;
