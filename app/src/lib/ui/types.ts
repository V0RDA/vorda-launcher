import type { IconName } from '$lib/icons/icons';

/** Вариант Segmented */
export interface SegOption<V> {
  value: V;
  label?: string;
  icon?: IconName;
  title?: string;
  disabled?: boolean;
  /** бейдж с числом справа от подписи: «Оружие 3» */
  count?: number | string;
}
