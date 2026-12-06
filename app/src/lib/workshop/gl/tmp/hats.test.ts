import fs from "node:fs";
import { it } from 'vitest';
import models from '../../../../../public/nexus/models.json';
import cat from '../../catalog.json';
import { Scene, newFrame, type LookInput } from '../scene';
import { apply } from '../mat';
import type { VModel } from '../../vox';

it('hats', () => {
  const M = models as unknown as Record<string, VModel>;
  const rows = (cat as unknown as { rows: string[][] }).rows.filter((r) => r[0] === 'hat');
  const out: string[] = [];
  for (const r of rows) {
    const key = 'hat:' + r[1];
    const m = M[key];
    if (!m) continue;
    const L: LookInput = { slim: false, hideHat: false, parts: [{ key, slot: 'hat', model: m }], headBoxes: [], torsoBoxes: [], petBoxes: null, cape: false, pet: null, petVox: [], petFly: false, prop: null, fx: false, lod: 1 };
    const s = new Scene(L);
    const f = newFrame(); f.yaw = 0; f.pitch = 0; f.live = false;
    const W = s.update(f);
    const cols = new Set<string>();
    let y0 = 1e9, y1 = -1e9, x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9;
    const p = [0, 0, 0];
    for (const [name, B] of Object.entries(s.B)) {
      if (name === 'skin' || name === 'halo') continue;
      for (let i = 0; i < B.n; i++) {
        const o = i * 10, bone = B.f[o + 9];
        apply(W.subarray(bone * 16, bone * 16 + 16), B.f[o], B.f[o + 1], B.f[o + 2], p);
        const x = p[0], y = p[1] - 8, z = p[2];
        y0 = Math.min(y0, y); y1 = Math.max(y1, y); x0 = Math.min(x0, x); x1 = Math.max(x1, x); z0 = Math.min(z0, z); z1 = Math.max(z1, z);
        if (y < -7.5 && Math.abs(x) < 3 && Math.abs(z) < 3) cols.add(Math.floor(x) + ',' + Math.floor(z));
      }
    }
    out.push(`${r[1].padEnd(22)} ${r[5].padEnd(12)} top-cover ${String(cols.size).padStart(2)}/36  y[${y0.toFixed(1)},${y1.toFixed(1)}] x[${x0.toFixed(1)},${x1.toFixed(1)}] z[${z0.toFixed(1)},${z1.toFixed(1)}]`);
  }
  fs.writeFileSync("C:/Users/Player/AppData/Local/Temp/claude/4f6f5b75aaff079b/987c0a41-0341-4451-9a7f-e86b7a216297/scratchpad/hats.txt", out.join('\n'));
});
