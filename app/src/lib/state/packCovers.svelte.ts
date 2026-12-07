// Обложки сборок по id каталога — для карточек друзей, лобби и пати. Сначала своя библиотека,
// потом catalog_pack (по одному запросу на id, ответ кешируется на всю сессию).
import { call } from '../bridge';
import { app } from './app.svelte';

class PackCovers {
  #cache = $state<Record<string, string | null>>({});
  #asked = new Set<string>();
  // 07.12 (владелец: «нет аватарок на сборке» — пустая рамка в «Найти компанию»): адрес обложки есть, а картинка не
  // грузится (CDN вернул ошибку, файл удалён). Такие адреса запоминаем — дальше рисуется GenCover.
  #broken = $state<Record<string, true>>({});

  /** Обложка по id каталога или slug из библиотеки; null — нет (покажи GenCover) */
  of(id: string | null | undefined): string | null {
    const url = this.#lookup(id);
    return url && !this.#broken[url] ? url : null;
  }

  /** <img onerror>: картинка по адресу не загрузилась — больше её не показываем */
  failed(url: string | null | undefined) {
    if (url) this.#broken[url] = true;
  }

  #lookup(id: string | null | undefined): string | null {
    if (!id) return null;
    const own = app.library.find((i) => i.packId === id || i.slug === id);
    if (own?.cover) return own.cover;
    if (id in this.#cache) return this.#cache[id];
    if (!this.#asked.has(id)) {
      this.#asked.add(id);
      void call('catalog_pack', { id })
        .then((p) => (this.#cache[id] = p?.cover ?? null))
        .catch(() => (this.#cache[id] = null));
    }
    return null;
  }
}

export const packCovers = new PackCovers();
