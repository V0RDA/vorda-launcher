// Обложки сборок по id каталога — для карточек друзей, лобби и пати. Сначала своя библиотека,
// потом catalog_pack (по одному запросу на id, ответ кешируется на всю сессию).
import { call } from '../bridge';
import { app } from './app.svelte';

class PackCovers {
  #cache = $state<Record<string, string | null>>({});
  #asked = new Set<string>();

  /** Обложка по id каталога или slug из библиотеки; null — нет (покажи GenCover) */
  of(id: string | null | undefined): string | null {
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
