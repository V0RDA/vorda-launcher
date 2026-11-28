// Пиксельные мотивы сборок (из Patina OS): маленький знак в углу обложки по главной теме.
import type { Genre } from '../bridge/types';

type R = [number, number, number, number, string];
const M: Record<string, R[]> = {
  gear: [[8, 7, 8, 10, '#F2A36C'], [7, 8, 10, 8, '#F2A36C'], [11, 3, 2, 4, '#F2A36C'], [11, 17, 2, 4, '#F2A36C'], [3, 11, 4, 2, '#F2A36C'], [17, 11, 4, 2, '#F2A36C'], [5, 5, 3, 3, '#E08A56'], [16, 5, 3, 3, '#E08A56'], [5, 16, 3, 3, '#C9773F'], [16, 16, 3, 3, '#C9773F'], [10, 10, 4, 4, '#0E2224']],
  swords: [[4, 4, 2, 2, '#9CE8FF'], [6, 6, 2, 2, '#9CE8FF'], [8, 8, 2, 2, '#9CE8FF'], [12, 12, 2, 2, '#9CE8FF'], [14, 14, 2, 2, '#FFD36B'], [16, 16, 2, 2, '#6B4A2A'], [18, 18, 2, 2, '#6B4A2A'], [18, 4, 2, 2, '#E8EEF2'], [16, 6, 2, 2, '#E8EEF2'], [14, 8, 2, 2, '#E8EEF2'], [10, 10, 4, 4, '#FFFFFF'], [8, 14, 2, 2, '#FFD36B'], [6, 16, 2, 2, '#6B4A2A'], [4, 18, 2, 2, '#6B4A2A']],
  house: [[10, 2, 4, 2, '#A3343A'], [8, 4, 8, 2, '#8E2B31'], [6, 6, 12, 2, '#7A242A'], [7, 8, 10, 9, '#C89B6A'], [15, 8, 2, 9, '#A87E52'], [11, 13, 2, 4, '#5A3A22'], [8, 10, 2, 2, '#FFE3A0'], [13, 10, 2, 2, '#FFE3A0']],
  island: [[8, 2, 8, 5, '#4E9A3A'], [9, 1, 6, 1, '#6FBF55'], [11, 7, 2, 5, '#6B4A2A'], [4, 12, 16, 2, '#7BC24F'], [5, 14, 14, 2, '#9A6640'], [7, 16, 10, 2, '#87583A'], [9, 18, 6, 2, '#808086'], [11, 20, 2, 2, '#6E6E75']],
  portal: [[6, 3, 12, 2, '#1B1030'], [6, 19, 12, 2, '#1B1030'], [6, 3, 2, 18, '#1B1030'], [16, 3, 2, 18, '#1B1030'], [8, 5, 8, 14, '#8E44EC'], [9, 6, 1, 4, '#B07CFF'], [10, 9, 1, 1, '#E2C8FF'], [13, 12, 1, 1, '#E2C8FF']],
  gem: [[9, 3, 6, 2, '#C8F8FF'], [7, 5, 10, 3, '#8CE8F8'], [5, 8, 14, 3, '#5CD0E8'], [7, 11, 10, 3, '#3AB0CC'], [9, 14, 6, 3, '#2C97B5'], [11, 17, 2, 2, '#2080A0'], [9, 5, 2, 3, '#FFFFFF']],
  shield: [[6, 3, 12, 10, '#C2343C'], [7, 13, 10, 3, '#C2343C'], [9, 16, 6, 3, '#C2343C'], [11, 19, 2, 2, '#C2343C'], [15, 3, 3, 13, '#A82B33'], [11, 5, 2, 12, '#FFD36B'], [8, 8, 8, 2, '#FFD36B']],
  tower: [[8, 5, 8, 17, '#9A9AA6'], [7, 3, 2, 2, '#9A9AA6'], [11, 3, 2, 2, '#9A9AA6'], [15, 3, 2, 2, '#9A9AA6'], [14, 5, 2, 17, '#7E7E8A'], [11, 9, 2, 3, '#FFD36B'], [10, 17, 4, 5, '#3A2A1A'], [13, 0, 3, 2, '#C2343C']],
  ball: [[7, 4, 10, 2, '#E8343C'], [5, 6, 14, 5, '#E8343C'], [5, 11, 14, 2, '#1A1A1A'], [5, 13, 14, 5, '#F4F4F4'], [7, 18, 10, 2, '#F4F4F4'], [10, 10, 4, 4, '#F4F4F4'], [11, 11, 2, 2, '#1A1A1A']],
};

const BY_GENRE: Record<Genre, string> = {
  technology: 'gear',
  rpg: 'swords',
  cozy: 'house',
  skyblock: 'island',
  other: 'portal',
  performance: 'gem',
  survival: 'shield',
  horror: 'tower',
  pokemon: 'ball',
};

const BY_EFFECT: Record<string, string> = { embers: 'swords', sparks: 'gear', snow: 'tower', leaves: 'house', bubbles: 'island', stars: 'portal', aurora: 'gem', none: 'shield' };

export function motifFor(genres: Genre[] | null, effect = 'none'): R[] {
  if (genres?.length) return M[BY_GENRE[genres[0]]] ?? M.portal;
  return M[BY_EFFECT[effect]] ?? M.shield;
}
