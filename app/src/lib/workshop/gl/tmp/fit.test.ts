import { it } from 'vitest';
import fs from 'node:fs';
import models from '../../../../../public/nexus/models.json';
import sp from '../../../../../public/skinplus/catalog.json';
import { hairFit, hatCovers } from '../../headFit';
import type { VModel } from '../../vox';
import type { Catalog } from '../../../skins/skinplus';

it('fit', () => {
  const M = models as unknown as Record<string, VModel>;
  const out: string[] = [];
  const band: string[] = [], cover: string[] = [];
  for (const k of Object.keys(M)) if (k.startsWith('hat:')) (hatCovers(M[k]) ? cover : band).push(k.slice(4));
  out.push('BAND ' + band.join(' '));
  out.push('COVER ' + cover.length);
  for (const [id, h] of Object.entries((sp as unknown as Catalog).hair)) out.push(id + ' ' + JSON.stringify(hairFit(h.pieces)));
  fs.writeFileSync('C:/Users/Player/AppData/Local/Temp/claude/4f6f5b75aaff079b/987c0a41-0341-4451-9a7f-e86b7a216297/scratchpad/fit.txt', out.join('\n'));
});
