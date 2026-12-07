// Студия: world — «Мир и спавн». Типы = ядро src-tauri/src/studio_world.rs (serde camelCase).

import type { EditGroup } from './edits';
import type { Look } from '$lib/museum/api';

export type SourceKind = '' | 'world' | 'museum' | 'file' | 'ai';
export type Mode = 'template' | 'structure';
export type Generator = 'normal' | 'flat' | 'void';
export type Difficulty = 'peaceful' | 'easy' | 'normal' | 'hard';
export type GameMode = 'survival' | 'creative' | 'adventure' | 'spectator';

export interface SourceInfo {
  kind: SourceKind;
  /** Папка мира, id снимка Музея или имя файла */
  reference: string;
  title: string;
  size: [number, number, number];
  blocks: number;
}

export interface KitItem {
  /** устойчивый ключ (Студия вдвоём) */
  key?: string;
  id: string;
  count: number;
}

export interface WorldConfig {
  version: number;
  mode: Mode;
  source: SourceInfo;
  name: string;
  seed: string;
  generator: Generator;
  structures: boolean;
  /** Нижний угол постройки после поворота */
  place: [number, number, number];
  rotation: 0 | 90 | 180 | 270;
  clearAir: boolean;
  surface: boolean;
  sink: number;
  spawn: [number, number, number];
  /** 0 — юг, 90 — запад, 180 — север, −90 — восток (как в игре) */
  yaw: number;
  pitch: number;
  difficulty: Difficulty;
  gamemode: GameMode;
  hardcore: boolean;
  cheats: boolean;
  dayTime: number;
  rules: Record<string, boolean | number>;
  /** Стартовой книги здесь нет: она одна на сборку, в «Проверке и выпуске». */
  kit: KitItem[];
  autostart: boolean;
  /** Правки поверх постройки (3D-редактор): отдельный слой, исходник не меняется. Места — в системе исходника. */
  edits: EditGroup[];
  /** Слой правок включён (выключенный не запекается) */
  editsOn: boolean;
}

export interface SaveInfo {
  folder: string;
  name: string;
  bytes: number;
  studio: boolean;
}

export interface MuseumItem {
  id: string;
  title: string;
  size: [number, number, number];
  blocks: number;
}

export interface Played {
  folder: string;
  version: number;
  exists: boolean;
}

export interface WorldState {
  config: WorldConfig | null;
  mc: string;
  loader: string;
  supportsStructure: boolean;
  supportsSurface: boolean;
  supportsRules: boolean;
  worlds: SaveInfo[];
  museum: MuseumItem[];
  templateBytes: number | null;
  played: Played | null;
  canUndo: boolean;
  /** Русские названия правил из ru_ru игры, как в её меню (старое ядро не присылает) */
  ruleNames?: Record<string, string>;
}

/** Страница каталога предметов сборки (общий поиск Студии) */
export interface ItemPage {
  total: number;
  rows: { id: string; tagSize?: number; items?: string[] }[];
  names: Record<string, string>;
}

export interface Picked {
  source: SourceInfo;
  mode: Mode;
  place: [number, number, number];
  spawn: [number, number, number];
  yaw: number;
  parts: number;
  warnings: string[];
}

export interface PreviewRaw {
  vmuw: string;
  /** kind 'blocks': блоки ванили и модов сборки, которые можно ставить */
  blocks?: string[];
  /** kind 'look': вид блоков палитры (текстуры игры и модов сборки) */
  look?: Look;
  origin: [number, number, number];
  size: [number, number, number];
}

export interface SaveReport {
  config: WorldConfig;
  templateBytes: number;
  parts: number;
  warnings: string[];
  snapshotId: string;
  changed: string[];
}

export interface PlayPrep {
  status: 'ready' | 'update';
  world: string;
  name: string;
  created: boolean;
  haveVersion: number;
  newVersion: number;
}

export const DEFAULT_CONFIG: WorldConfig = {
  version: 0,
  mode: 'structure',
  source: { kind: '', reference: '', title: '', size: [0, 0, 0], blocks: 0 },
  name: 'Мир',
  seed: '',
  generator: 'normal',
  structures: true,
  place: [0, 64, 0],
  rotation: 0,
  clearAir: true,
  surface: false,
  sink: 0,
  spawn: [0, 65, 0],
  yaw: 180,
  pitch: 0,
  difficulty: 'normal',
  gamemode: 'survival',
  hardcore: false,
  cheats: false,
  dayTime: 1000,
  rules: {},
  kit: [],
  autostart: true,
  edits: [],
  editsOn: true,
};

/** Правила мира, которые показываем переключателями (остальные — в «Все правила»). Значения по умолчанию — как в игре. */
export const RULES: { key: string; label: string; def: boolean | number }[] = [
  { key: 'doDaylightCycle', label: 'Смена дня и ночи', def: true },
  { key: 'doWeatherCycle', label: 'Погода', def: true },
  { key: 'keepInventory', label: 'Вещи остаются после смерти', def: false },
  { key: 'doMobSpawning', label: 'Мобы появляются', def: true },
  { key: 'mobGriefing', label: 'Мобы ломают блоки', def: true },
  { key: 'doFireTick', label: 'Огонь распространяется', def: true },
  { key: 'doInsomnia', label: 'Фантомы', def: true },
  { key: 'doImmediateRespawn', label: 'Возрождение без экрана смерти', def: false },
  { key: 'announceAdvancements', label: 'Сообщать о достижениях', def: true },
  { key: 'naturalRegeneration', label: 'Здоровье восстанавливается', def: true },
  { key: 'randomTickSpeed', label: 'Скорость роста (randomTickSpeed)', def: 3 },
];
