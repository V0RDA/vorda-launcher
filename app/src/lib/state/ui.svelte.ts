// Оверлеи поверх разделов: одновременно открыт только один (ТЗ §2: одна backdrop-панель).
import { sfx } from '../sound/audio';
import { layers } from '../logic/layers';

export type Overlay = 'search' | 'control' | 'ai' | 'notifications' | 'menu' | 'quests' | 'pass' | 'gifts' | 'add' | 'migrate' | 'referral' | null;

class UiState {
  overlay = $state<Overlay>(null);
  /** Сообщение, с которым открыть VORDA AI */
  aiSeed = $state<string | null>(null);
  /** Персонаж: последняя реакция (для главной) */
  charCue = $state<{ kind: 'wave' | 'turn' | 'jump' | 'emote' | 'dive'; at: number; e?: string } | null>(null);
  /** Сцена, которую показать вместо сцены выбранной сборки (страница сборки из каталога) */
  scene = $state.raw<{ id: string; cover: string | null; effect: import('../bridge/types').Effect; calm?: boolean } | null>(null);
  /** Волна 3: экран «Исправить с VORDA AI» и лист «Оптимизировать» (slug сборки) */
  fix = $state.raw<{ slug: string; fromCrash?: boolean } | null>(null);
  optimize = $state<string | null>(null);
  /** 29.11: лист «Поделиться сборкой» (shell/SharePack.svelte) — slug сборки */
  sharePack = $state<string | null>(null);
  /** 07.12 «Подарок» (shell/ReferralGift.svelte): какую вкладку открыть — друзья или «Контент-мейкер» */
  giftTab = $state<'friends' | 'creators'>('friends');
  /** Подсказки клавиш текущего раздела: [клавиша, действие] */
  hints = $state.raw<[string, string][]>([]);

  open(o: Exclude<Overlay, null>) {
    // «Battle Pass» теперь «Тропа сезона» на странице «Задания» (quests-v2): прежние кнопки ведут туда
    if (o === 'pass') {
      this.close();
      void import('./router.svelte').then((m) => m.go({ name: 'quests', tab: 'trail' }));
      return;
    }
    if (this.overlay === o) return this.close();
    // одновременно открыт только один всплывающий элемент
    layers.closePopups();
    this.overlay = o;
    sfx('open');
  }
  close() {
    if (!this.overlay) return false;
    this.overlay = null;
    sfx('close');
    return true;
  }
  ai(seed?: string) {
    layers.closePopups();
    this.aiSeed = seed ?? null;
    this.overlay = 'ai';
    sfx('open');
  }
  /** e — какую эмоцию показать (для emote; иначе «ура») */
  cue(kind: 'wave' | 'turn' | 'jump' | 'emote' | 'dive', e?: string) {
    this.charCue = { kind, at: performance.now(), e };
  }
}

export const ui = new UiState();
