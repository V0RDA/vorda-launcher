// Проект VORDA Genesis 2.0 — то, что присылает ИИ-архитектор сайта (site/lib/genesis.mjs) и читает мод
// (mod/genesis). Схема с пределами — docs/genesis/schema-v2.json. Здесь только то, что нужно интерфейсу.
import type { Anim, Geometry } from './model.mjs';
import type { Recipe } from './sound.mjs';

/** Сайт ещё без Genesis (прод не обновлён) или раздел закрыт: честное сообщение вместо «Раздел не найден». */
export const GENESIS_OFFLINE = 'Создание модов заработает после обновления сайта — совсем скоро.';

export type Genre = 'adventure' | 'horror' | 'magic' | 'tech' | 'survival' | 'fantasy';
export type Rarity = 'common' | 'uncommon' | 'rare' | 'epic';
export type Name = { ru: string; en?: string };
export interface Tex { shape?: string; color?: string; secondary?: string; liquid?: string; glow?: boolean; prompt?: string; colors?: { primary?: string; secondary?: string; accent?: string }; pattern?: string }
export interface Effect { type: string; effect?: string; level?: number; seconds?: number; chance?: number; cooldownSec?: number; particle?: string; count?: number; sound?: string; radius?: number; amount?: number }

export interface GMaterial { id: string; name: Name; tier: number; colors: string[]; trait?: string; kind?: string }
export interface GItem { id: string; name: Name; kind: 'material' | 'food' | 'consumable' | 'trophy' | 'misc'; rarity?: Rarity; stack?: number; lore?: string[]; texture?: Tex; food?: { nutrition: number; saturation: number; effects?: Effect[] }; use?: { cooldownSec: number; effects: Effect[] } }
export interface GWeapon { id: string; name: Name; class: string; material: string; tier?: number; damage?: number; attackSpeed?: number; durability?: number; rarity?: Rarity; lore?: string[]; texture?: Tex; onHit?: Effect[] }
export interface GTool { id: string; name: Name; class: string; material: string; tier?: number; miningSpeed?: number; durability?: number; texture?: Tex; onMine?: Effect[] }
export interface GArmor { id: string; name: Name; material: string; tier?: number; pieces: ('helmet' | 'chestplate' | 'leggings' | 'boots')[]; texture?: Tex; setBonus?: { requires: number; effects: Effect[] }; defense?: number[] }
export interface GBlock { id: string; name: Name; kind: string; light?: number; hardness?: number; texture?: { kind?: string; color?: string; accent?: string; pattern?: string; colors?: { primary?: string; accent?: string } }; generation?: { dimension: string; yMin: number; yMax: number; veinSize: number; perChunk: number } }
export interface GPotion { id: string; name: Name; color: string; effects: { effect: string; level: number; seconds: number }[]; splash?: boolean; brewing?: { base: string; ingredient: string } }

export interface CreatureModel { template: string; colors: { primary: string; secondary: string; accent: string; eyes: string }; features: string[]; scale: number }
export interface BossPhase { at: number; name: string; attacks: string[]; summon?: { creature: string; count: number } }
export interface GCreature {
  id: string; name: Name; role: 'passive' | 'neutral' | 'hostile' | 'boss' | 'companion';
  health: number; damage: number; speed: number; armor?: number;
  model: CreatureModel; geometry?: Geometry; animations?: Record<string, Anim>;
  behavior?: { ai: string; flies?: boolean; avoidsLight?: boolean; stalks?: boolean; vanishWhenSeen?: boolean };
  spawn?: { biomes: string[]; dimension?: string; light?: number; time?: 'day' | 'night' | 'any'; group?: [number, number]; weight?: number };
  drops?: { item: string; min: number; max: number; chance?: number }[];
  sounds?: { ambient?: string; hurt?: string; death?: string; attack?: string };
  boss?: { bar: string; phases: BossPhase[]; music?: string; arena?: string };
  lore?: string;
}
export interface DialogNode { text: string; mood?: 'calm' | 'happy' | 'angry' | 'scared' | 'mystery'; choices?: { text: string; next?: string; action?: { type: 'give' | 'trade' | 'quest' | 'cutscene' | 'end'; ref?: string; count?: number } }[] }
export interface GNpc { id: string; name: Name; title?: string; model: CreatureModel; geometry?: Geometry; animations?: Record<string, Anim>; dialog: { start: string; nodes: Record<string, DialogNode> }; trades?: { give: string[]; take: string[] }[]; home?: string }
export interface Shot { dur: number; title?: string; subtitle?: string; text?: string; focus?: string; camera?: { move: 'push' | 'pull' | 'orbit' | 'pan' | 'rise' | 'static'; from?: number[]; to?: number[] }; fade?: 'in' | 'out' | 'flash'; shake?: number; sound?: string }
export interface GCutscene { id: string; name: Name; trigger: { type: 'first_join' | 'boss_spawn' | 'boss_phase' | 'enter_area' | 'npc' | 'item_use' | 'night'; ref?: string }; letterbox?: boolean; shots: Shot[] }
export interface GSound { id: string; name: Name; preset?: string; recipe?: Recipe; use?: string }
export interface GAtmosphere { fog?: { color: string; density: number }; darkness?: number; ambient?: string[]; heartbeat?: boolean; scares?: { type: 'whisper' | 'footsteps' | 'shadow' | 'flicker' | 'jumpscare'; chance: number }[] }
export interface GRecipe { type: string; result: { item: string; count?: number }; [k: string]: unknown }

// 29.11: игровые механики (схема — docs/genesis/schema-v2.json; мод — mod/genesis content/Machines, Stats, Events, entity/GenesisVehicle)
export interface GMachineOutcome { result?: string; count?: number; weight: number; label?: string; rarity?: string; lose?: boolean }
export interface GMachine {
  id: string; name: Name; lore?: string[]; kind: 'upgrader' | 'lootbox'; texture?: { pattern?: string; colors?: { primary?: string; accent?: string } };
  cost?: { item: string; count: number }; spinSeconds?: number; sound?: string; winSound?: string;
  entries: { input?: string; outcomes: GMachineOutcome[] }[];
}
export interface GVehicle {
  id: string; name: Name; lore?: string[]; kind: 'car' | 'hover' | 'plane' | 'rocket'; speed?: number; health?: number; height?: number;
  fuel?: { item: string; count: number }; model: CreatureModel; geometry?: Geometry; animations?: Record<string, Anim>; sound?: string; particle?: string;
}
export interface GStat { id: string; name: Name; color: string; max: number; start?: number; regenPerSec?: number; hud?: 'bar' | 'hidden'; onEmpty?: { type: string }[]; onFull?: { type: string }[] }
export interface GScreen { id: string; title: string; text?: string; color?: string; buttons?: { label: string; action: { type: string; [k: string]: unknown } }[] }
export interface GEvent { id: string; name: Name; trigger: { type: 'random' | 'night' | 'join' | 'use'; chancePerMinute?: number; cooldownSec?: number }; actions: { type: string; [k: string]: unknown }[] }

export interface Project {
  format: 'vorda.genesis/2.0' | 'vorda.genesis/1.0';
  id: string; name: string; description?: string; revision: number; genre?: Genre;
  minecraft: '1.21.1'; loader: 'fabric'; profile?: 'single' | 'server';
  materials?: GMaterial[]; items?: GItem[]; weapons?: GWeapon[]; tools?: GTool[]; armor?: GArmor[]; blocks?: GBlock[]; recipes?: GRecipe[];
  potions?: GPotion[]; creatures?: GCreature[]; npcs?: GNpc[]; cutscenes?: GCutscene[]; sounds?: GSound[]; atmosphere?: GAtmosphere;
  machines?: GMachine[]; vehicles?: GVehicle[]; stats?: GStat[]; screens?: GScreen[]; events?: GEvent[];
}

export interface Choice { id: string; label: string; hint?: string; icon?: string; color?: string }
export interface Question { id: string; text: string; choices: Choice[]; other?: boolean }
export interface Warning { code: string; text: string; fix?: string; level?: 'warn' | 'info' }
/** base / plusFree — недельные лимиты без и с VORDA+ (сайт с 28.11; раньше их не было — тогда 7 и 14) */
export interface Quota { used: number; free: number; plus: boolean; left: number; price: number; vords: number; resetsAt: string; base?: number; plusFree?: number }
export type ChatReply =
  /** Фоновая задача на сайте (ИИ думает 30–120 с): опрашивать тем же genesis_chat {job} */
  | { kind: 'job'; job: string; stage: string; progress: number; text: string }
  | { kind: 'question'; say: string; question: Question; step: number; steps: number; genre?: Genre }
  | { kind: 'project'; say: string; project: Project; warnings: Warning[]; quota?: Quota }
  | { kind: 'refuse'; say: string; reason?: 'limit' | 'scope' | 'moderation'; quota?: Quota };
export interface Answer { question: string; choice: string; text?: string }

export interface ProjectCard {
  id: string; name: string; genre?: Genre; revision: number; status: 'draft' | 'private' | 'review' | 'published' | 'rejected' | 'removed';
  counts: Record<string, number>; hero?: { kind: 'icon' | 'creature'; tex?: Tex; model?: CreatureModel }; updatedAt: string; reason?: string;
}
export interface CatalogCard extends ProjectCard { author: string; description: string; installs: number; likes: number; liked?: boolean; tags: string[] }

export interface GenesisCommands {
  genesis_quota: [void, Quota];
  /** pay — согласие списать ворды, если бесплатные проекты недели закончились */
  genesis_chat: [{ idea: string; answers: Answer[]; project?: Project; edit?: string; pay?: boolean; bonus?: number; async?: boolean; job?: string }, ChatReply];
  genesis_save: [{ project: Project }, { id: string; revision: number }];
  genesis_projects: [void, ProjectCard[]];
  genesis_project: [{ id: string }, Project];
  genesis_describe: [{ project: Project }, { description: string; tags: string[] }];
  genesis_publish: [{ id: string; description: string; tags: string[] }, { status: 'review' | 'published' }];
  genesis_catalog: [{ sort: 'top' | 'new'; genre?: Genre | null; q?: string }, CatalogCard[]];
  genesis_like: [{ id: string; on: boolean }, { likes: number }];
  genesis_report: [{ id: string; reason: string }, void];
  genesis_install: [{ id: string; revision?: number }, { instance: string; name: string }];
  genesis_invite: [{ id: string }, { code: string; url: string }];
}
