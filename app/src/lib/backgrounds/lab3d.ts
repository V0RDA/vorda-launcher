// Только для разработки: /vox-lab.html?s=<id>&still=1 — 3D-фоны, снимки и замеры.
import { Vox3D } from './vox3d/gl';
import { SCENE3D_BY_ID, SCENES3D } from './vox3d/scenes';

const q = new URLSearchParams(location.search);
const id = q.get('s') ?? 'sunset-sea';
const still = q.get('still') === '1';
const quality = (q.get('q') ?? 'balance') as 'beauty' | 'balance' | 'low';
const cv = document.createElement('canvas');
cv.style.cssText = 'position:fixed;inset:0;width:100%;height:100%';
document.body.appendChild(cv);
const sc = SCENE3D_BY_ID[id] ?? SCENES3D[0];
const t0 = performance.now();
const world = sc.build();
const tb = performance.now() - t0;
const r = new Vox3D(cv, sc, world, { animate: !still, quality, parallax: true });
const w = Number(q.get('w')) || innerWidth;
const h = Number(q.get('h')) || innerHeight;
if (q.get('w')) cv.style.cssText = 'position:fixed;left:0;top:0;width:' + Math.min(innerWidth, w) + 'px;height:' + (Math.min(innerWidth, w) * h) / w + 'px';
r.resize(w, h, q.get('w') ? 1 : devicePixelRatio);
r.ondone = () => ((document.title = 'done'), Object.assign(window, { __done: performance.now() - t0 }));
r.start();
addEventListener('pointermove', (e) => r.setPointer((e.clientX / innerWidth) * 2 - 1, (e.clientY / innerHeight) * 2 - 1));
Object.assign(window, { __v: { r, world, buildMs: tb, cv } });
