// Настройки: интерфейс ↔ ядро (BRIDGE §2 Preferences). Отдельно от tauri.ts, чтобы проверить тестом,
// что каждый контрол «Настроек» проходит туда-обратно без потерь.
import { clampUiScale } from '../logic/uiScale';
import type * as T from './types';

export interface CorePrefs {
  memoryMode: 'auto' | 'manual';
  memoryMb: number;
  javaMode: 'auto' | 'custom';
  javaPath: string;
  gameTuning: 'off' | 'auto' | 'weak';
  minimizeOnLaunch: boolean;
  accent: T.Accent;
  graphics: 'auto' | 'beautiful' | 'balanced' | 'lite';
  motion: 'system' | 'full' | 'reduced';
  windowSize: T.WindowSize;
  keyHints: boolean;
  cardEffects: boolean;
  sounds: boolean;
  soundVolume: number;
  music: boolean;
  musicVolume: number;
  doNotDisturb: boolean;
  sleep: boolean;
  shareActivity: boolean;
  usageStats: boolean;
  betaChannel: boolean;
  onboardingDone: boolean;
  favoriteThemes: string[];
  /** 1.5: окно игры */
  gameWindow: 'window' | 'fullscreen';
  /** BRIDGE 1.7: FPS-бустер во всех сборках */
  boost?: boolean;
  /** L12: дискретная видеокарта для игры (HKCU UserGpuPreferences) */
  discreteGpu?: boolean;
  vordaMod?: boolean;
  autoRussian?: boolean;
  autoOpenWorld?: boolean;
  gameWidth: number;
  gameHeight: number;
}

export const GFX_TO: Record<T.Gfx, CorePrefs['graphics']> = { auto: 'auto', beauty: 'beautiful', balance: 'balanced', low: 'lite' };
export const GFX_FROM: Record<CorePrefs['graphics'], T.Gfx> = { auto: 'auto', beautiful: 'beauty', balanced: 'balance', lite: 'low' };

/** Только интерфейсные настройки, которых нет у ядра: путь хранилища (из storage_info) и 24-часовые часы (localStorage). */
export interface LocalPrefs {
  storagePath: string;
  clock24: boolean;
  uiScale?: number;
  season?: 'auto' | 'on' | 'off';
}

export function prefsFromCore(p: CorePrefs, local: LocalPrefs): T.Preferences {
  return {
    storagePath: local.storagePath,
    memoryMb: p.memoryMb,
    memoryAuto: p.memoryMode === 'auto',
    javaPath: p.javaMode === 'custom' && p.javaPath ? p.javaPath : null,
    autoTune: p.gameTuning !== 'off',
    lowPcGame: p.gameTuning === 'weak',
    closeOnLaunch: p.minimizeOnLaunch,
    accent: p.accent,
    gfx: GFX_FROM[p.graphics],
    motion: p.motion,
    keyHints: p.keyHints,
    windowSize: p.windowSize,
    clock24: local.clock24,
    uiScale: clampUiScale(local.uiScale ?? 100),
    season: local.season ?? 'auto',
    sfx: p.sounds,
    sfxVolume: p.soundVolume,
    music: p.music,
    musicVolume: p.musicVolume,
    dnd: p.doNotDisturb,
    sleepEnabled: p.sleep,
    shareActivity: p.shareActivity,
    usageStats: p.usageStats,
    cardEffects: p.cardEffects,
    betaChannel: p.betaChannel,
    onboarded: p.onboardingDone,
    likedGenres: p.favoriteThemes as T.Genre[],
    gameFullscreen: p.gameWindow === 'fullscreen',
    gameWidth: p.gameWidth,
    gameHeight: p.gameHeight,
    boost: !!p.boost,
    discreteGpu: p.discreteGpu !== false,
    vordaMod: p.vordaMod !== false,
    autoRussian: p.autoRussian !== false,
    autoOpenWorld: !!p.autoOpenWorld,
  };
}

export function prefsToCore(v: T.Preferences): CorePrefs {
  return {
    memoryMode: v.memoryAuto ? 'auto' : 'manual',
    memoryMb: v.memoryMb,
    javaMode: v.javaPath ? 'custom' : 'auto',
    javaPath: v.javaPath ?? '',
    // «Для слабых ПК» включает и автонастройку: в ядре это одно поле
    gameTuning: v.lowPcGame ? 'weak' : v.autoTune ? 'auto' : 'off',
    minimizeOnLaunch: v.closeOnLaunch,
    accent: v.accent,
    graphics: GFX_TO[v.gfx],
    motion: v.motion,
    windowSize: v.windowSize,
    keyHints: v.keyHints,
    cardEffects: v.cardEffects,
    sounds: v.sfx,
    soundVolume: v.sfxVolume,
    music: v.music,
    musicVolume: v.musicVolume,
    doNotDisturb: v.dnd,
    sleep: v.sleepEnabled,
    shareActivity: v.shareActivity,
    usageStats: v.usageStats,
    betaChannel: v.betaChannel,
    onboardingDone: v.onboarded,
    favoriteThemes: v.likedGenres,
    gameWindow: v.gameFullscreen ? 'fullscreen' : 'window',
    gameWidth: v.gameWidth,
    gameHeight: v.gameHeight,
    boost: !!v.boost,
    discreteGpu: v.discreteGpu !== false,
    vordaMod: v.vordaMod !== false,
    autoRussian: v.autoRussian !== false,
    autoOpenWorld: !!v.autoOpenWorld,
  };
}
