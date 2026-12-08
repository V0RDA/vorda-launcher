// Общие контролы Студии: числа, короткий выбор, цвета, группы. Значение — через onchange (без bind:),
// ширина — по контейнеру, без горизонтального переполнения. Переключатель — общий components/Switch.
export { default as ColorPick } from './ColorPick.svelte';
export { default as Field } from './Field.svelte';
export { default as Group } from './Group.svelte';
export { default as Segmented } from './Segmented.svelte';
export { default as Slider } from './Slider.svelte';
export { default as Stepper } from './Stepper.svelte';
export { default as Toggle } from '../components/Switch.svelte';
export type { SegOption } from './types';
