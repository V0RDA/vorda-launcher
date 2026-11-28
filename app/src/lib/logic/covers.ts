// Обложки сборок: по какому адресу пробовать картинку и что делать, если она не грузится (OWNER-22-11, L17).
//
// Причина «битых» картинок в списках: карточка каталога берёт превью `thumbnail`
// (`/library/covers/thumb/<id>-<хэш>.webp`), а на сайте этих превью нет — 404. Страница сборки берёт
// полную `image` (`/library/covers/<id>-<хэш>.webp`), она есть, поэтому «при клике картинка появляется».
// Запасной путь: превью → полная обложка → обложка из packs/covers.json → иконка проекта на сгенерированной
// сцене → сгенерированная плашка с названием.

const failed = new Set<string>();
const loaded = new Set<string>();

/** Превью сайта → полная обложка: тот же файл без `/thumb/`. */
export function fullCover(url: string): string | null {
  const m = /^(.*\/covers)\/thumb\/([^/?#]+)$/.exec(url);
  return m ? `${m[1]}/${m[2]}` : null;
}

/**
 * Набор размеров для обложки VORDA: превью 384×216 и полная 1200×675 (тот же файл без /thumb/).
 * Браузер сам берёт нужную по размеру на экране и масштабу Windows (125–200 %): мелкие карточки — превью,
 * крупные и на 4K — полную. Для полных обложек и чужих адресов (CurseForge, Modrinth, data:) — null.
 */
export function coverSrcset(url: string | null | undefined): string | null {
  if (!url) return null;
  const full = fullCover(url);
  // только для превью: у полной обложки превью может не быть (на сайте thumb бывает 404) — не предлагаем его
  return full ? `${url} 384w, ${full} 1200w` : null;
}

/** Адреса по порядку, без пустых и повторов; заведомо битые (уже падали в этой сессии) — пропускаем. */
export function coverCandidates(src: string | null | undefined, extra: (string | null | undefined)[] = [], skip: ReadonlySet<string> = failed): string[] {
  const out: string[] = [];
  const add = (u: string | null | undefined) => {
    if (u && !out.includes(u) && !skip.has(u)) out.push(u);
  };
  if (src) {
    add(src);
    add(fullCover(src));
  }
  for (const e of extra) {
    add(e);
    if (e) add(fullCover(e));
  }
  return out;
}

/** Картинка не загрузилась — больше не пробуем её в этой сессии (виртуальная сетка пересоздаёт карточки). */
export function markFailed(url: string) {
  if (!loaded.has(url)) failed.add(url);
}
export function markLoaded(url: string) {
  loaded.add(url);
  failed.delete(url);
}
/**
 * Для маленьких `<img>` без своей заглушки (поиск, подбор, первый запуск): `onerror={retryImg}`.
 * Превью → полная обложка; если и она не грузится — картинка прячется, остаётся фон ячейки.
 */
export function retryImg(e: Event) {
  const img = e.currentTarget as HTMLImageElement;
  const src = img.getAttribute('src') ?? '';
  markFailed(src);
  const next = fullCover(src);
  if (next && !failed.has(next)) img.src = next;
  else img.style.visibility = 'hidden';
}

/** Уже грузилась без ошибок — можно показать сразу, без проявления. */
export function wasLoaded(url: string) {
  return loaded.has(url);
}
