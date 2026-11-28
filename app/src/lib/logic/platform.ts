// Тексты, зависящие от ОС (Linux-порт, docs/reports/platforms.md). Нет поля platform — старое ядро, значит Windows.
import type { SystemInfo } from '../bridge';

export type Platform = 'windows' | 'linux';
export const platformOf = (s: Pick<SystemInfo, 'platform'> | null | undefined): Platform => s?.platform ?? 'windows';
/** «в проводнике» / «в файловом менеджере» */
export const inFileManager = (p: Platform) => (p === 'linux' ? 'в файловом менеджере' : 'в проводнике');
