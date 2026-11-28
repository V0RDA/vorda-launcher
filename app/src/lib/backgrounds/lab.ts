// Только для разработки: /bg-lab.html — просмотр сцен, замер времени кадра, сохранение снимков.
import { SceneRenderer } from './renderer';
import { SCENE_LIST, SCENE_BY_ID } from './scenes';

const app = document.getElementById('app')!;
const bar = document.getElementById('bar')!;
const cv = document.createElement('canvas');
cv.style.cssText = 'width:100%;height:100%;display:block';
app.appendChild(cv);
const q = new URLSearchParams(location.search);
let id = q.get('s') ?? 'meadow';
const quality = (q.get('q') ?? 'beauty') as 'beauty' | 'balance' | 'low';
const animate = q.get('still') !== '1';
const r = new SceneRenderer(cv, SCENE_BY_ID[id], { animate, quality, parallax: true });
const fit = () => r.resize(innerWidth, innerHeight);
fit();
addEventListener('resize', fit);
addEventListener('pointermove', (e) => r.setPointer((e.clientX / innerWidth) * 2 - 1, (e.clientY / innerHeight) * 2 - 1));
r.start();
for (const s of SCENE_LIST) {
  const b = document.createElement('button');
  b.textContent = s.name;
  b.className = s.id === id ? 'on' : '';
  b.onclick = () => {
    id = s.id;
    r.setScene(s);
    for (const x of bar.children) x.className = x === b ? 'on' : '';
    history.replaceState(null, '', '?s=' + id + (q.get('q') ? '&q=' + quality : ''));
  };
  bar.appendChild(b);
}
if (q.get('ui') === '0') bar.style.display = 'none';
Object.assign(window, { __bg: { r, SCENE_LIST, SCENE_BY_ID, cv } });
