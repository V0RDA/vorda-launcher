// Витрина сборок VORDA для вводных экранов (вход, регистрация, «Что любишь?», загрузка).
// Обложки лежат в приложении, поэтому карусель работает до входа и без сети.
// Фразы — по описаниям каталога, «что делаешь в игре», без штампов.
import type { Effect } from '../bridge/types';

export interface ShowcasePack {
  id: string;
  name: string;
  phrase: string;
  effect: Effect;
}

export const SHOWCASE: ShowcasePack[] = [
  { id: 'immortal', name: 'Immortal', phrase: 'Качаешь навыки и магию, идёшь на боссов Cataclysm', effect: 'embers' },
  { id: 'aeronautics', name: 'All of Aeronautics', phrase: 'Строишь летающие корабли и механизмы на Create', effect: 'sparks' },
  { id: 'avaloria', name: 'Avaloria', phrase: 'Выбираешь класс и профессию, обживаешь поселения с жителями', effect: 'leaves' },
  { id: 'tlou', name: 'The Last of Us', phrase: 'Выживаешь в заражённых городах: припасы, оружие TaCZ, убежище', effect: 'snow' },
  { id: 'celestia-2', name: 'Celestia', phrase: 'Выбираешь происхождение, учишь магию и растишь поселение', effect: 'stars' },
  { id: 'edenium', name: 'Edenium', phrase: 'Колдуешь, чистишь подземелья и бьёшь боссов', effect: 'aurora' },
  { id: 'freshcraft-industry', name: 'FreshCraft Industry', phrase: 'Строишь производственные линии и автоматизацию на Create', effect: 'sparks' },
  { id: 'wild-blood', name: 'Wild Blood', phrase: 'Выживаешь с парированием, заданиями и одной жизнью', effect: 'embers' },
  { id: 'endforia', name: 'Endforia', phrase: 'Собираешь экипировку и чистишь подземелья с сильными боссами', effect: 'stars' },
  { id: 'komam', name: 'Kingdom of Might and Magic', phrase: 'Дерёшься в стиле Epic Fight: уклонения, парирование, костры', effect: 'embers' },
  { id: 'maledictom', name: 'Maledictom', phrase: 'Проходишь историю мира небольшой компанией друзей', effect: 'bubbles' },
  { id: 'vortex', name: 'Vortex', phrase: 'Совмещаешь Mekanism и магию, готовишься к экспедициям', effect: 'sparks' },
  { id: 'freshcraft-fantasy', name: 'FreshCraft Fantasy', phrase: 'Учишь заклинания, улучшаешь снаряжение и ходишь на боссов', effect: 'aurora' },
  { id: 'freshcraft', name: 'FreshCraft Vanilla', phrase: 'Обживаешь мир, автоматизируешь хозяйство на Create', effect: 'leaves' },
];
