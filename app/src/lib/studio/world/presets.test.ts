// @ts-nocheck — тест читает файлы public/ с диска (node:fs)
import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PRESETS } from './presets';

// Заготовки ИИ-строителя лежат в public/ и попадают в установщик: файл и кадр должны быть на месте.
describe('заготовки ИИ-строителя', () => {
  const pub = path.resolve(import.meta.dirname, '../../../../public');
  it.each(PRESETS)('$title — структура gzip NBT и кадр', (p) => {
    const nbt = fs.readFileSync(path.join(pub, p.file));
    expect([nbt[0], nbt[1]]).toEqual([0x1f, 0x8b]);
    expect(nbt.length).toBeLessThan(32 * 1024 * 1024);
    expect(fs.statSync(path.join(pub, p.image)).size).toBeGreaterThan(1000);
    expect(p.title).toMatch(/^[^<>:"/\|?*]+$/);
  });
});
