<script lang="ts">
  // Неподвижный манекен-миниатюра (cosmetics-hd): рисуется общим WebGL2-контекстом (thumbs.ts) в свой 2D-холст —
  // без своего контекста, без цикла кадров, перерисовка только при смене образа. Для списков образов и витрин, где
  // манекенов много. Нет WebGL2 — неподвижный CSS-манекен. Пропсы — подмножество Mannequin.svelte.
  import Mannequin from '../Mannequin.svelte';
  import { webgl2 } from './GlMannequin.svelte';
  import { cancelThumb, requestThumb } from './thumbs';
  import { faceTexture, lookOf, petSpeciesOf, petStill, wingPalette, wingTexture } from './look';
  import { loadPets } from '../pets';
  import type { VModel } from '../vox';
  import type { WItem } from '../catalog';
  import type { SkinPlusView } from '../../skins/SkinPlusLayer.svelte';

  let {
    skin,
    slim = false,
    px = 4,
    yaw = -24,
    pitch = 0,
    items = {},
    models = null,
    cape = null,
    capeItem = null,
    skinplus = null,
    label = 'Персонаж',
  }: {
    skin: string;
    slim?: boolean;
    px?: number;
    yaw?: number;
    pitch?: number;
    items?: Partial<Record<string, WItem | null>>;
    models?: Record<string, VModel> | null;
    cape?: string | null;
    capeItem?: WItem | null;
    skinplus?: SkinPlusView | null;
    label?: string;
  } = $props();

  const CW = 46, CH = 54; // как у GlMannequin: место под крылья и питомца
  let canvas = $state<HTMLCanvasElement>();
  let pets = $state<Awaited<ReturnType<typeof loadPets>>>(null);
  $effect(() => {
    if (items.pet && !pets) void loadPets().then((b) => (pets = b));
  });
  // ключ геометрии: вещи, рост, плащ, Skin+ — скин и цвета идут текстурами и в ключ не входят
  const key = $derived(
    [slim, !!cape, Object.values(items).map((i) => i?.key ?? '').join(','), skinplus ? JSON.stringify(skinplus.sel) : '', models ? 1 : 0, pets ? 1 : 0].join('|'),
  );
  $effect(() => {
    const t = canvas;
    if (!t) return;
    const look = () => lookOf({ slim, items, models, cape, capeItem, skinplus, fx: false, pets, prop: null });
    const L = lookOf({ slim, items, models, cape, capeItem, skinplus, fx: false, pets, prop: null });
    const petSp = petSpeciesOf(items, pets);
    requestThumb({
      key,
      look,
      tex: {
        skin,
        cape,
        pet: petSp?.tex,
        sptex: skinplus?.tex,
        face: faceTexture(skinplus),
        wing: L.svgWings ? wingTexture(L.svgWings.shape, wingPalette(items.wings)) : null,
      },
      px,
      yaw,
      pitch,
      // питомец — в позе покоя примерки (раньше — в позе модели без поворотов костей)
      petPose: petSp ? petStill(petSp.sp) : null,
      petLift: petSp?.sp.hover ?? 0,
      w: CW * px,
      h: CH * px,
      target: t,
    });
    return () => cancelThumb(t);
  });
</script>

{#if !webgl2()}
  <Mannequin {skin} {slim} {px} {yaw} {pitch} {items} {models} {cape} {capeItem} {skinplus} {label} still fx={false} />
{:else}
  <div class="mq" style:width="{16 * px}px" style:height="{32 * px}px" role="img" aria-label={label}>
    <canvas bind:this={canvas} class="gl" style:width="{CW * px}px" style:height="{CH * px}px" style:left="{((16 - CW) / 2) * px}px" style:top="{(16 - CH / 2) * px}px" aria-hidden="true"></canvas>
  </div>
{/if}

<style>
  .mq {
    position: relative;
    display: block;
  }
  .gl {
    position: absolute;
    pointer-events: none;
  }
</style>
