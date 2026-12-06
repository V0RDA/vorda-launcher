import { describe, expect, it } from 'vitest';
import { humanize } from './index';

// 06.12 (каталог ошибок): прежний humanize подбирал текст по подстрокам и врал игроку.
describe('humanize: понятный текст вместо сырой ошибки', () => {
  it('нехватка памяти Java — не «место на диске»', () => {
    expect(humanize('java.lang.OutOfMemoryError: Java heap space')).toMatch(/не хватило памяти/);
    expect(humanize('Could not reserve enough space for object heap')).toMatch(/не хватило памяти/);
  });

  it('«not found» и «namespace» больше не «функция недоступна» / «нет места»', () => {
    expect(humanize('Java not found')).toBe('Java not found');
    expect(humanize('HTTP 404 Not Found')).toBe('HTTP 404 Not Found');
    expect(humanize('bad namespace in mod')).toBe('bad namespace in mod');
  });

  it('ошибки Windows: что не вышло + что делать', () => {
    expect(humanize('Не удалось сохранить сборку (Отказано в доступе. (os error 5))')).toBe(
      'Не удалось сохранить сборку. Windows не дала записать файл: его держит игра или блокирует антивирус. Закрой Minecraft, добавь папку VORDA в исключения антивируса и повтори.',
    );
    expect(humanize('Не удалось записать mods/a.jar (На диске недостаточно места. (os error 112))')).toMatch(/^Не удалось записать mods\/a\.jar\. На диске не хватает места/);
    expect(humanize('The process cannot access the file because it is being used by another process. (os error 32)')).toMatch(/^Файл занят другой программой/);
    expect(humanize('The filename or extension is too long. (os error 206)')).toMatch(/длинный путь/);
  });

  it('русский текст ядра — как есть, даже со словами network/space/permission', () => {
    const t = 'Не удалось скачать x.jar: связь с cdn.modrinth.com оборвалась. [хост: cdn.modrinth.com, адрес: https://…, код: ECONNRESET]';
    expect(humanize(t)).toBe(t);
    expect(humanize('Мод spacemod не для этой сборки')).toBe('Мод spacemod не для этой сборки');
  });

  it('английские сетевые — «нет связи»; unknown command — про обновление; пустое — «что-то пошло не так»', () => {
    expect(humanize('error sending request for url (https://playvorda.ru/api)')).toMatch(/Нет связи/);
    expect(humanize('operation timed out')).toMatch(/Нет связи/);
    expect(humanize('unknown command friends_feed')).toMatch(/Обнови его/);
    expect(humanize('')).toBe('Что-то пошло не так.');
  });
});
