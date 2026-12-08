//! Схемы модулей: какой список по какому ключу, что меняется целиком, что не синхронизируется, что правит только
//! хозяин, и как назвать объект и поле по-русски в журнале. Договор — docs/handoff/studio-duo.md.

use super::path::Step;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Module {
    Quests,
    World,
    Recipes,
    Translate,
    Publish,
}

pub const ALL: [Module; 5] = [Module::Quests, Module::World, Module::Recipes, Module::Translate, Module::Publish];

impl Module {
    pub fn id(self) -> &'static str {
        match self {
            Module::Quests => "quests",
            Module::World => "world",
            Module::Recipes => "recipes",
            Module::Translate => "translate",
            Module::Publish => "publish",
        }
    }

    pub fn parse(s: &str) -> Option<Module> {
        ALL.into_iter().find(|m| m.id() == s)
    }

    pub fn title(self) -> &'static str {
        match self {
            Module::Quests => "Квесты",
            Module::World => "Мир и спавн",
            Module::Recipes => "Рецепты",
            Module::Translate => "Перевод",
            Module::Publish => "Проверка и выпуск",
        }
    }

    /// Ключевое поле элементов списка, лежащего в поле `list`. None — список меняется целиком.
    pub fn key(self) -> super::path::KeyFn {
        match self {
            Module::Quests => |list| match list {
                "groups" | "chapters" | "quests" | "tasks" | "rewards" | "links" | "tables" | "tabs" | "advancements" => Some("id"),
                _ => None,
            },
            Module::Recipes => |list| match list {
                "recipes" => Some("name"),
                "unify" => Some("material"),
                "loot" => Some("table"),
                "ores" => Some("feature"),
                "spawns" => Some("entity"),
                "trades" => Some("id"),
                "removed" => Some(super::path::SELF_KEY),
                _ => None,
            },
            // мир: группы правок и предметы набора с ключом `key` (studio_world, 07.12); в старых конфигах ключей нет —
            // такой список diff меняет целиком, пока панель не выдаст ключи при следующем сохранении
            Module::World => |list| match list {
                "edits" | "kit" => Some("key"),
                _ => None,
            },
            Module::Translate | Module::Publish => |_| None,
        }
    }

    /// Поля верхнего уровня, которые не синхронизируются вовсе (служебные, свои у каждой копии).
    pub fn local_only(self, top: &str) -> bool {
        match self {
            Module::Quests => matches!(top, "revs" | "format"),
            Module::World => matches!(top, "version"),
            Module::Recipes => false,
            Module::Translate => false,
            Module::Publish => matches!(top, "releases" | "trials"),
        }
    }

    /// Пути, которые гость менять не может: что опасно (jar в архив, куда писать) или что меняет файлы целиком.
    pub fn host_only(self, p: &[Step]) -> bool {
        let top = match p.first() {
            Some(Step::Field(f)) => f.as_str(),
            _ => return false,
        };
        match self {
            Module::World => matches!(top, "source" | "mode"),
            Module::Recipes => matches!(top, "target"),
            Module::Publish => matches!(top, "ownMods"),
            Module::Quests | Module::Translate => false,
        }
    }

    /// Как назвать элемент списка в журнале: «Квест», «Глава»… и поле с его названием.
    pub fn noun(self, list: &str) -> Option<(&'static str, &'static [&'static str])> {
        const T: &[&str] = &["title", "name"];
        Some(match (self, list) {
            (Module::Quests, "chapters") => ("Глава", T),
            (Module::Quests, "quests") => ("Квест", T),
            (Module::Quests, "tasks") => ("Задача", &["title", "item", "type"]),
            (Module::Quests, "rewards") => ("Награда", &["title", "item", "type"]),
            (Module::Quests, "groups") => ("Группа глав", T),
            (Module::Quests, "links") => ("Ссылка на квест", &["id"]),
            (Module::Quests, "tables") => ("Таблица наград", T),
            (Module::Quests, "tabs") => ("Вкладка достижений", T),
            (Module::Quests, "advancements") => ("Достижение", T),
            (Module::Recipes, "recipes") => ("Рецепт", &["name"]),
            (Module::Recipes, "unify") => ("Объединение", &["material"]),
            (Module::Recipes, "loot") => ("Добыча", &["table"]),
            (Module::Recipes, "ores") => ("Руда", &["feature"]),
            (Module::Recipes, "spawns") => ("Появление мобов", &["entity"]),
            (Module::Recipes, "trades") => ("Торговля", &["profession", "id"]),
            (Module::Translate, "lines") => ("Строка", &[]),
            _ => return None,
        })
    }

    /// Значение-слово по-русски, как в панели: «normal» → «Нормальная». Неизвестное — None.
    pub fn value(self, f: &str, v: &str) -> Option<&'static str> {
        Some(match (self, f, v) {
            (Module::World, "difficulty", "peaceful") => "Мирная",
            (Module::World, "difficulty", "easy") => "Лёгкая",
            (Module::World, "difficulty", "normal") => "Нормальная",
            (Module::World, "difficulty", "hard") => "Сложная",
            (Module::World, "gamemode", "survival") => "Выживание",
            (Module::World, "gamemode", "creative") => "Творчество",
            (Module::World, "gamemode", "adventure") => "Приключение",
            (Module::World, "gamemode", "spectator") => "Наблюдение",
            (Module::World, "generator", "normal") => "Обычная",
            (Module::World, "generator", "flat") => "Плоская",
            (Module::World, "generator", "void") => "Пустота",
            (Module::World, "mode", "structure") => "Постройка в новом мире",
            (Module::World, "mode", "template") => "Мир-шаблон",
            _ => return None,
        })
    }

    /// Поле по-русски для журнала. Неизвестное — как есть.
    pub fn field(self, f: &str) -> String {
        let s = match (self, f) {
            (_, "title") => "название",
            (_, "subtitle") => "подзаголовок",
            (_, "description") => "описание",
            (_, "icon") => "значок",
            (_, "name") => "название",
            (Module::Quests, "x" | "y") => "место на холсте",
            (Module::Quests, "deps") => "связи",
            (Module::Quests, "shape") => "форма",
            (Module::Quests, "size") => "размер",
            (Module::Quests, "optional") => "необязательный",
            (Module::Quests, "hideLines") => "скрыть линии",
            (Module::Quests, "group") => "группа",
            (Module::Quests, "order") => "порядок",
            (Module::Quests, "images") => "картинки",
            (Module::Quests, "count") => "количество",
            (Module::Quests, "item") => "предмет",
            (Module::World, "spawn") => "точка спавна",
            (Module::World, "yaw" | "pitch") => "взгляд при появлении",
            (Module::World, "place") => "место постройки",
            (Module::World, "rotation") => "поворот постройки",
            (Module::World, "difficulty") => "сложность",
            (Module::World, "gamemode") => "режим игры",
            (Module::World, "hardcore") => "хардкор",
            (Module::World, "cheats") => "читы",
            (Module::World, "dayTime") => "время суток",
            (Module::World, "rules") => "правила",
            (Module::World, "kit") => "стартовый набор",
            (Module::World, "seed") => "сид",
            (Module::World, "generator") => "генератор",
            (Module::World, "structures") => "постройки мира",
            (Module::World, "clearAir") => "расчистить место",
            (Module::World, "autostart") => "играть сразу в этот мир",
            (Module::World, "edits" | "editsOn") => "правки мира",
            (Module::Recipes, "removed") => "удалённые рецепты",
            (Module::Recipes, "result") => "результат",
            (Module::Recipes, "ingredients" | "key" | "pattern") => "ингредиенты",
            (Module::Recipes, "auPriorities") => "порядок модов при объединении",
            (Module::Translate, "ru") => "перевод",
            (Module::Translate, "ok") => "проверено",
            (Module::Publish, "summary") => "коротко о сборке",
            (Module::Publish, "author") => "автор",
            (Module::Publish, "versionDraft") => "номер версии",
            (Module::Publish, "changelogDraft") => "что нового",
            (Module::Publish, "firstRun") => "первое впечатление",
            (Module::Publish, "preset") => "пресет настроек",
            (Module::Publish, "authorKeys") => "клавиши автора",
            (Module::Publish, "overrides") => "отдельные настройки",
            (Module::Publish, "servers") => "серверы",
            (Module::Publish, "book") => "стартовая книга",
            (Module::Publish, "menu") => "меню игры",
            _ => return f.to_string(),
        };
        s.to_string()
    }
}
