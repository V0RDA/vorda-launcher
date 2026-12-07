// Заготовки ИИ-строителя: готовые сцены, которые ставятся без сети и без ИИ (файлы — в public/studio/world).
// Сцену делает tools/ai-builder (docs/handoff/ai-builder.md), экспорт: node tools/ai-builder/export/nbt.mjs --scene <id>.

export type Preset = {
  id: string;
  title: string;
  about: string;
  size: [number, number, number];
  /** .nbt структуры (gzip) */
  file: string;
  /** кадр рендера строителя */
  image: string;
};

export const PRESETS: Preset[] = [
  {
    id: 'mill',
    title: 'Мельница в тумане',
    about: 'Ночь, туман, пшеничное поле и тропа к старой мельнице',
    size: [192, 62, 192],
    file: '/studio/world/preset-mill.nbt',
    image: '/studio/world/preset-mill.jpg',
  },
];

/** Файл заготовки — как будто его выбрали с диска: имя даёт название карты. */
export async function presetFile(p: Preset): Promise<File> {
  const r = await fetch(p.file);
  if (!r.ok) throw new Error(`Заготовка «${p.title}» не загрузилась. Переустанови лаунчер или выбери файл с диска.`);
  return new File([await r.blob()], `${p.title}.nbt`);
}
