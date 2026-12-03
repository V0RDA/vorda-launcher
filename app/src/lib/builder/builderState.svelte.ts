// Открыть сборщик: добавление в существующую сборку (окно поверх раздела) или конструктор новой
// сборки — экран во вкладке «Сборки» (OWNER-22-11, L7).
import type { Loader } from '../bridge/types';
import type { CartItem } from '../content/logic';
import { layers } from '../logic/layers';
import { go } from '../state/router.svelte';
import { sfx } from '../sound/audio';
import type { StudioStep } from './studio';

export type BuilderRequest =
  | { mode: 'create'; version: string; loader: Loader; loaderVersion: string | null; items?: CartItem[] }
  | { mode: 'add'; slug: string; name: string; items?: CartItem[] };

class BuilderState {
  request = $state.raw<BuilderRequest | null>(null);
  /** Каталог должен открыть вкладку «Собрать свою» (её читает Catalog.svelte и сбрасывает) */
  studioPending = $state(false);
  open(r: BuilderRequest) {
    layers.closePopups();
    this.request = r;
    sfx('open');
  }
  close() {
    if (!this.request) return;
    this.request = null;
    sfx('close');
  }
  /** Конструктор во вкладке «Сборки»; vanilla — сразу «Чистый Minecraft». */
  openStudio(opts: { vanilla?: boolean } = {}) {
    layers.closePopups();
    if (opts.vanilla) {
      draft.loader = 'Vanilla';
      draft.loaderVersion = null;
      draft.want = draft.version ? 'content' : 'version';
    }
    this.studioPending = true;
    go({ name: 'packs' });
  }
}

export const builder = new BuilderState();

/** Черновик конструктора: живёт, пока открыт лаунчер, — можно уйти в другой раздел и вернуться. */
class StudioDraft {
  version = $state<string | null>(null);
  loader = $state<Loader | null>(null);
  loaderVersion = $state<string | null>(null);
  /** «Minecraft + OptiFine» (03.12): без модов, OptiFine включается сразу после создания */
  optifine = $state(false);
  name = $state('');
  /** Своя обложка (адрес готового кадра или data:image) — сохраняется у лаунчера после создания сборки */
  cover = $state<string | null>(null);
  cart = $state<CartItem[]>([]);
  want = $state<StudioStep>('version');
  /** Базовые моды аддонов (снимок строки корзины) — чтобы «Вернуть» после удаления */
  bases = $state<Record<string, CartItem>>({});
  reset() {
    this.bases = {};
    this.version = null;
    this.loader = null;
    this.loaderVersion = null;
    this.optifine = false;
    this.name = '';
    this.cover = null;
    this.cart = [];
    this.want = 'version';
  }
}

export const draft = new StudioDraft();
