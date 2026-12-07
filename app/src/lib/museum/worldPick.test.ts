import { describe, expect, it } from 'vitest';
import { pickInstance } from './worldPick';
import type { Instance } from '../bridge';

type Row = Pick<Instance, 'slug' | 'packId' | 'state' | 'version' | 'loader'>;
const lib: Row[] = [
  { slug: 'wb-old', packId: 'wild-blood', state: 'installing', version: '1.21.1', loader: 'Fabric' as Instance['loader'] },
  { slug: 'wb', packId: 'wild-blood', state: 'ready', version: '1.21.1', loader: 'Fabric' as Instance['loader'] },
  { slug: 'my', packId: null, state: 'ready', version: '1.20.1', loader: 'Forge' as Instance['loader'] },
  { slug: 'van', packId: null, state: 'update', version: '1.21.11', loader: 'Vanilla' as Instance['loader'] },
];

describe('мир с Витрины → сборка игрока', () => {
  it('сборка каталога — только та же и только готовая', () => {
    expect(pickInstance(lib, { id: 'x', name: 'Wild Blood', mc: '1.21.1', loader: 'fabric-0.16.9', catalog: 'wild-blood' }, null)?.slug).toBe('wb');
    expect(pickInstance(lib, { id: 'x', name: 'Epoch', mc: '1.20.1', loader: 'forge-47', catalog: 'epoch' }, null)).toBeNull();
  });
  it('своя сборка автора — та же версия и загрузчик', () => {
    expect(pickInstance(lib, { id: 'x', name: 'Моя', mc: '1.20.1', loader: 'forge-47.2.0', catalog: null }, null)?.slug).toBe('my');
    expect(pickInstance(lib, { id: 'x', name: 'Моя', mc: '1.20.1', loader: 'fabric-0.16', catalog: null }, null)).toBeNull();
    expect(pickInstance(lib, null, '1.21.11')?.slug).toBe('van');
    expect(pickInstance(lib, null, null)).toBeNull();
  });
});
