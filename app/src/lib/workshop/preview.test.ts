// @ts-nocheck — тест читает файлы мода и public с диска (node:fs), как catalog.test.ts
// Карточка = примерка (правка владельца 06.12: «Морозный дух» на карточке — синий куб с точками, надетый — дух с
// глазами и пламенем). Для КАЖДОЙ объёмной вещи каталога решение карточки (preview.ts previewOf) должно совпасть с тем,
// что ставит на манекен примерка (gl/look.ts lookOf → wornOf): тот же питомец Bedrock и текстура, та же модель мода,
// те же коробки, та же форма SVG-крыльев. И питомцы в лаунчере — те же, что в игре (индекс питомцев мода).
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildItems } from './catalog';
import { previewOf, SOLID, wornOf } from './preview';

const read = (p: string) => JSON.parse(readFileSync(new URL(p, import.meta.url), 'utf8'));
const items = buildItems(read('./catalog.json'), null, 0);
const models = read('../../../public/nexus/models.json');
const pets = read('../../../public/nexus/pets/pets.json');
const solid = items.filter((i) => SOLID.has(i.slot));

const same = (a, b) => {
  if (a.kind !== b.kind) return false;
  if (a.kind === 'bedrock') return a.tex === b.tex;
  if (a.kind === 'model') return a.key === b.key && a.model === b.model;
  if (a.kind === 'boxes') return JSON.stringify(a.boxes) === JSON.stringify(b.boxes);
  if (a.kind === 'svgWings') return a.shape === b.shape;
  return true;
};

describe('карточка = примерка', () => {
  it('каждая объёмная вещь каталога: карточка рисуется тем же, что надевается', () => {
    expect(solid.length).toBeGreaterThan(400);
    const bad = solid.filter((i) => !same(previewOf(i, models, pets), wornOf(i, models, pets))).map((i) => `${i.key}: карточка ${previewOf(i, models, pets).kind}, примерка ${wornOf(i, models, pets).kind}`);
    expect(bad).toEqual([]);
  });
  it('все питомцы — модель Bedrock с той же текстурой, что в игре (а не старая воксельная модель или куб)', () => {
    const list = items.filter((i) => i.slot === 'pet');
    expect(list.length).toBeGreaterThan(40);
    for (const i of list) expect([i.id, previewOf(i, models, pets).kind]).toEqual([i.id, 'bedrock']);
    const frost = previewOf(list.find((i) => i.id === 'wisp-frost'), models, pets);
    expect(frost).toMatchObject({ kind: 'bedrock', tex: expect.stringContaining('/nexus/pets/wisp-frost.png') });
  });
  it('без модели мода — коробки, и те же, что на манекене (Путь, Battle Pass без моделей страницы)', () => {
    for (const i of solid.slice(0, 120)) expect(same(previewOf(i, {}, null), wornOf(i, {}, null))).toBe(true);
  });
  it('питомцы лаунчера = питомцы мода: вид и текстура каждого', () => {
    const mod = new URL('../../../../mod/src/main/resources/assets/vorda_nexus/pets/index.json', import.meta.url);
    if (!existsSync(mod)) return;
    const idx = JSON.parse(readFileSync(mod, 'utf8'));
    for (const [id, p] of Object.entries(pets.pets)) expect([id, idx.pets[id]]).toEqual([id, { species: p.species, texture: p.texture }]);
    for (const i of items.filter((x) => x.slot === 'pet')) expect(idx.pets[i.id], i.id).toBeTruthy();
  });
});
