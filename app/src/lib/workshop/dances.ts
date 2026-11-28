// Хореография превью: у каждой эмоции и танца — одна из семейств анимаций (dances.css).
// Подбор по id (ключевые слова), затем по подразделу. В игре движение играет мод Nexus по своей анимации;
// здесь — честное превью характера движения, а не копия кадров.
export const FAMILIES = [
  'idle', 'wave', 'clap', 'nod', 'salute', 'heart', 'victory', 'bow', 'point', 'think', 'facepalm', 'shrug', 'laugh',
  'shuffle', 'groove', 'robot', 'hop', 'spin', 'floss', 'disco', 'sway', 'squat', 'kick', 'pump', 'flail', 'slash', 'zen', 'walk',
  'dig', 'fly', 'dab', 'guitar', 'sit',
] as const;
export type Family = (typeof FAMILIES)[number];

const WORDS: [RegExp, Family][] = [
  [/dab/i, 'dab'],
  [/fly|soar|flight|wings|angel/i, 'fly'],
  [/guitar|air-?rock|rock-?star|band|drum/i, 'guitar'],
  [/^sit|sit$|chill|campfire|rest/i, 'sit'],
  [/dig|mining|miner|pickaxe|craft|build/i, 'dig'],
  [/^idle$|calm|stand|zen|meditat|float|sit|sleep|slow-vibe/i, 'zen'],
  [/wave|hello|hi$|bye|peace/i, 'wave'],
  [/clap|applau/i, 'clap'],
  [/nod|yes|agree/i, 'nod'],
  [/salut/i, 'salute'],
  [/heart|love|kiss/i, 'heart'],
  [/victor|champion|win|trophy|totem|flex|mic-drop/i, 'victory'],
  [/bow|thank|respect|kneel/i, 'bow'],
  [/point|who-me|look|there/i, 'point'],
  [/think|hmm|shh|brain|poker/i, 'think'],
  [/facepalm|cry|sad|oops/i, 'facepalm'],
  [/shrug|confus/i, 'shrug'],
  [/laugh|lol|haha/i, 'laugh'],
  [/shuffle|heel|toe|step|march|glide|stomp|tempo|knees/i, 'shuffle'],
  [/groove|roll|liquid|wobble|jelly|shimmy|bass|vibe|wave-duo|body/i, 'groove'],
  [/robot|npc|glitch|robo|mech|pixel/i, 'robot'],
  [/hop|jump|bunny|hype|bounce/i, 'hop'],
  [/spin|orbit|twirl|turn|respawn|tornado/i, 'spin'],
  [/floss|swipe|chop|lasso|arms/i, 'floss'],
  [/disco|travolta|beat|hit|code|palm|point-step/i, 'disco'],
  [/sway|pendulum|zigzag|rock|ice/i, 'sway'],
  [/squat|crouch|sneak|block/i, 'squat'],
  [/kick|cossack|kazachok|leg/i, 'kick'],
  [/pump|cheer|fist|five/i, 'pump'],
  [/flail|crazy|panic|chicken|chain/i, 'flail'],
  [/blade|cleave|fang|spear|slash|sword|lunge|dodge|combat|fight|punch/i, 'slash'],
  [/walk|run|strut/i, 'walk'],
];
const BY_SUB: Record<string, Family> = {
  street: 'shuffle', party: 'groove', classic: 'sway', funny: 'flail',
  gesture: 'wave', reaction: 'shrug', action: 'pump', pose: 'victory',
};

export function familyOf(id: string, sub = ''): Family {
  for (const [re, f] of WORDS) if (re.test(id)) return f;
  return BY_SUB[sub] ?? 'groove';
}

/** Длительность цикла превью, мс: танцы — по кругу, эмоции — один раз и пауза. */
export function loopMs(f: Family): number {
  return ['shuffle', 'groove', 'robot', 'floss', 'disco', 'sway', 'walk', 'zen', 'spin', 'flail', 'kick', 'squat', 'hop', 'dig', 'fly', 'guitar'].includes(f) ? 1600 : 2400;
}
