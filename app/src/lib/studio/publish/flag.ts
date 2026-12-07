// Студия: publish — этап 2 (выпуск игроками в каталог VORDA и кабинет автора) спрятан за флагом сборки
// `VITE_VORDA_STUDIO_CATALOG=1` (решение владельца 07.12, docs/handoff/studio.md, п. 6; как Музей и «Смотреть друга»).
// Этап 1 — всё локально + экспорт .mrpack/CurseForge и страница проекта.
// Условие на import.meta.env — в этом же модуле: без флага Rollup выкидывает import() целиком, и в бандле нет ни
// заявки в каталог, ни кабинета, ни значка «Проверено VORDA», ни их строк.
export const CATALOG_ON: boolean =
  import.meta.env.VITE_VORDA_STUDIO_CATALOG === "1";

export const loadCabinet = CATALOG_ON
  ? () => import("./CabinetSection.svelte")
  : null;
export const loadCatalogCard = CATALOG_ON
  ? () => import("./CatalogCard.svelte")
  : null;
