// Витрина косметики для снимков «до/после» (cosmetics-hd, 04.12). Только для разработки: открывается как
// http://127.0.0.1:1420/cos-lab.html, в сборку не входит (vite build берёт index.html).
import '../../design/tokens.css';
import '../../design/base.css';
import { mount } from 'svelte';
import CosLab from './CosLab.svelte';
import Bench from './Bench.svelte';
import SpLab from './SpLab.svelte';
import PetCheck from './PetCheck.svelte';
import ModAtlas from './ModAtlas.svelte';
import BodyLab from './BodyLab.svelte';

// ?row=bench — замер манекена (полный образ и танец), ?engine=gl — WebGL2-манекен
// ?row=sp — Skin+ × вещи головы (SpLab), ?row=pets — карточка питомца = примерка (PetCheck)
// ?row=body — вещи «Тело» спереди, сбоку, сзади (BodyLab)
// ?row=atlas — атлас миниатюр для Мастерской в игре (ModAtlas, mod/tools/art/hd-thumbs.mjs)
const row = new URLSearchParams(location.search).get('row');
mount(row === 'bench' ? Bench : row === 'sp' ? SpLab : row === 'pets' ? PetCheck : row === 'atlas' ? ModAtlas : row === 'body' ? BodyLab : CosLab, { target: document.getElementById('app')! });
