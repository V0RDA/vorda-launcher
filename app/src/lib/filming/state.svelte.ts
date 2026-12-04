// «VORDA Съёмка» (filming.rs): окно открывает ссылка vorda://filming (файл VORDA-Съёмка.cmd), второй ПК —
// vorda://filming/friend (VORDA-Съёмка-друг.cmd). Установку ведёт ядро; окно её начинает и показывает ход.
import type { FilmingPart } from '../bridge/filming';

class FilmingUi {
  open = $state(false);
  /** Второй ПК: лёгкие шейдеры, вместо «Играть» — «жди приглашения» */
  friend = $state(false);

  show(friend = false) {
    this.friend = friend;
    this.open = true;
  }

  close() {
    this.open = false;
  }
}

export const filmingUi = new FilmingUi();

/** Сколько частей готово: «4 из 7» */
export function progress(parts: FilmingPart[]): { done: number; total: number } {
  return { done: parts.filter((p) => p.status === 'ok').length, total: parts.length };
}

/** Имя шейдеров для людей: «ComplementaryReimagined_r5.4.zip» → «Complementary Reimagined r5.4» */
export function shaderName(file: string): string {
  const base = file.replace(/\.zip$/i, '');
  if (/^complementary/i.test(base)) return `Complementary Reimagined${base.match(/_(r[\d.]+)/i) ? ' ' + base.match(/_(r[\d.]+)/i)![1] : ''}`;
  if (/^makeup/i.test(base)) return 'MakeUp Ultra Fast';
  return base;
}
