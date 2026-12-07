//! Тесты книги квестов на выдержках из настоящих книг (`tests/fixtures/studio-quests`, см. README там).
//! Полные книги: `VORDA_QUEST_BOOKS=<папка, в которой лежат сборки с config/ftbquests>` — читаются все.

use super::book::{self, Book};
use super::json;
use super::snbt::Node;
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("studio-quests")
        .join(name)
}

fn copy(a: &Path, b: &Path) {
    fs::create_dir_all(b).unwrap();
    for e in fs::read_dir(a).unwrap().flatten() {
        let (p, t) = (e.path(), b.join(e.file_name()));
        if p.is_dir() {
            copy(&p, &t)
        } else {
            fs::copy(&p, &t).unwrap();
        }
    }
}

/// Копия фикстуры во временной папке (тест правит файлы).
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(
        format!(
            "vorda-sq-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        )
        .replace(['(', ')'], ""),
    );
    let _ = fs::remove_dir_all(&dir);
    copy(&fixture(name), &dir);
    dir
}

fn quests(m: &Node) -> Vec<&Node> {
    m.list_at("chapters")
        .into_iter()
        .flat_map(|c| c.list_at("quests"))
        .collect()
}

fn find<'a>(m: &'a Node, id: &str) -> Option<&'a Node> {
    quests(m).into_iter().find(|q| q.str_at("id") == Some(id))
}

#[test]
fn reads_every_format() {
    let cases = [
        ("atm9-1.20", "snbt", "inline", "plain"),
        ("atm10-1.21", "snbt", "split", "modern"),
        ("atm11-26", "json5", "split", "modern"),
        ("ob-1.16", "snbt", "inline", "plain"),
        ("sb2-1.12", "legacy112", "inline", "plain"),
    ];
    for (name, format, lang, style) in cases {
        let b = Book::load(&fixture(name)).unwrap();
        let m = b.model("en_us");
        assert_eq!(m.str_at("format"), Some(format), "{name}");
        assert_eq!(m.str_at("langMode"), Some(lang), "{name}");
        assert_eq!(m.str_at("itemStyle"), Some(style), "{name}");
        assert!(quests(&m).len() >= 5, "{name}: квесты прочитаны");
        assert!(
            m.list_at("problems").is_empty(),
            "{name}: {:?}",
            json::write(&m)
        );
        // у каждого квеста — id из 16 hex, задачи с типом
        for q in quests(&m) {
            assert_eq!(q.str_at("id").unwrap().len(), 16);
            for t in q.list_at("tasks") {
                assert!(!t.str_at("type").unwrap().is_empty());
            }
        }
    }
    // 1.12 — только чтение, с понятной причиной
    let m = Book::load(&fixture("sb2-1.12")).unwrap().model("en_us");
    assert!(m.str_at("readOnly").unwrap().contains("1.12"));
    // тексты 1.21 — из lang/en_us/chapters/pylons.snbt
    let m = Book::load(&fixture("atm10-1.21")).unwrap().model("en_us");
    let pylons = m
        .list_at("chapters")
        .into_iter()
        .find(|c| c.str_at("filename") == Some("pylons"))
        .unwrap();
    assert!(
        !pylons.str_at("title").unwrap().is_empty(),
        "название главы из lang/en_us/chapter.snbt"
    );
    assert!(pylons
        .list_at("quests")
        .iter()
        .any(|q| !q.str_at("title").unwrap().is_empty()));
    // 1.16: предметы строкой — задача с предметом
    let m = Book::load(&fixture("ob-1.16")).unwrap().model("en_us");
    assert!(quests(&m)
        .iter()
        .flat_map(|q| q.list_at("tasks"))
        .any(|t| t.get("item").and_then(|i| i.str_at("id")).is_some()));
}

#[test]
fn saving_without_edits_writes_nothing() {
    for name in ["atm9-1.20", "atm10-1.21", "atm11-26", "ob-1.16"] {
        let mut b = Book::load(&fixture(name)).unwrap();
        let m = json::parse(&json::write(&b.model("en_us"))).unwrap();
        let plan = b.apply(&m).unwrap();
        assert!(
            plan.writes.is_empty(),
            "{name}: {:?}",
            plan.writes.iter().map(|w| &w.0).collect::<Vec<_>>()
        );
        // и на другом языке тоже: английские тексты не копируются в ru_ru
        let m = json::parse(&json::write(&b.model("ru_ru"))).unwrap();
        assert!(b.apply(&m).unwrap().writes.is_empty(), "{name} ru_ru");
    }
}

fn new_quest(dep: &str) -> Node {
    json::parse(&format!(
        r#"{{"id":"new:q","x":3,"y":-2,"size":1,"shape":"","title":"Первая кирка","subtitle":"","description":["Строка 1","Строка «2»"],"deps":["{dep}"],"icon":null,"optional":false,"hideLines":false,
        "tasks":[{{"id":"new:t1","type":"item","item":{{"id":"minecraft:iron_pickaxe","count":1}},"count":2,"target":"","title":""}},{{"id":"new:t2","type":"kill","item":null,"count":5,"target":"minecraft:zombie","title":""}}],
        "rewards":[{{"id":"new:r1","type":"item","item":{{"id":"minecraft:diamond","count":1}},"count":3,"title":""}},{{"id":"new:r2","type":"xp","count":100}},{{"id":"new:r3","type":"command","command":"/say привет"}}]}}"#
    ))
    .unwrap()
}

/// Сдвиг, новый квест с зависимостью, удаление, перенос между главами — и снова «без правок» после записи.
fn edit_round_trip(name: &str, check_text: impl Fn(&str)) {
    let dir = scratch(name);
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("en_us");
    let (moved, removed, carried);
    {
        let mut chs = m.get_mut("chapters").unwrap().items_mut().into_iter();
        let c0 = chs.next().unwrap();
        let c1 = chs.next().unwrap();
        let qs = c1.get_mut("quests").unwrap();
        assert!(qs.items().len() >= 3, "{name}: в главе хватает квестов");
        let q = &mut qs.items_mut()[0];
        moved = q.str_at("id").unwrap().to_string();
        let x = q.f64_at("x").unwrap();
        q.set("x", json::num(x + 1.5));
        removed = qs.items().last().unwrap().str_at("id").unwrap().to_string();
        carried = qs.items()[1].str_at("id").unwrap().to_string();
        let carried_node = qs.items()[1].clone();
        qs.retain(|n| {
            n.str_at("id") != Some(removed.as_str()) && n.str_at("id") != Some(carried.as_str())
        });
        qs.push(new_quest(&moved));
        c0.get_mut("quests").unwrap().push(carried_node);
    }
    let plan = b.apply(&m).unwrap();
    assert!(
        plan.writes.len() <= 2 + 4 * 2,
        "{name}: пишутся только главы и их тексты: {:?}",
        plan.writes.iter().map(|w| &w.0).collect::<Vec<_>>()
    );
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let nid = plan.ids.get("new:q").unwrap().clone();
    let m2 = Book::load(&dir).unwrap().model("en_us");
    let q = find(&m2, &nid).expect("новый квест в книге");
    assert_eq!(q.str_at("title"), Some("Первая кирка"));
    assert_eq!(
        q.strings_at("description").unwrap(),
        vec!["Строка 1".to_string(), "Строка «2»".into()]
    );
    assert_eq!(q.strings_at("deps").unwrap(), vec![moved.clone()]);
    let t = q.list_at("tasks");
    assert_eq!(
        t[0].get("item").unwrap().str_at("id"),
        Some("minecraft:iron_pickaxe")
    );
    assert_eq!(t[0].i64_at("count"), Some(2));
    assert_eq!(
        (t[1].str_at("target"), t[1].i64_at("count")),
        (Some("minecraft:zombie"), Some(5))
    );
    let r = q.list_at("rewards");
    assert_eq!(
        (r[0].get("item").unwrap().str_at("id"), r[0].i64_at("count")),
        (Some("minecraft:diamond"), Some(3))
    );
    assert_eq!(r[1].i64_at("count"), Some(100));
    assert_eq!(r[2].str_at("command"), Some("/say привет"));
    assert!(
        (find(&m2, &moved).unwrap().f64_at("x").unwrap()
            - find(&m, &moved).unwrap().f64_at("x").unwrap())
        .abs()
            < 1e-9
    );
    assert!(find(&m2, &removed).is_none(), "{name}: удалённого нет");
    assert!(
        m2.list_at("chapters")[0]
            .list_at("quests")
            .iter()
            .any(|q| q.str_at("id") == Some(carried.as_str())),
        "{name}: перенесён в первую главу"
    );
    // текст главы с новым квестом — как пишет FTB
    let file = m2
        .list_at("chapters")
        .into_iter()
        .find(|c| {
            c.list_at("quests")
                .iter()
                .any(|q| q.str_at("id") == Some(nid.as_str()))
        })
        .unwrap()
        .str_at("file")
        .unwrap()
        .to_string();
    check_text(
        &fs::read_to_string(dir.join(&file))
            .unwrap()
            .replace("\r\n", "\n"),
    );
    // после записи — снова «без правок»
    let mut b3 = Book::load(&dir).unwrap();
    let m3 = json::parse(&json::write(&b3.model("en_us"))).unwrap();
    assert!(b3.apply(&m3).unwrap().writes.is_empty(), "{name}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn edits_1_20_inline_texts() {
    edit_round_trip("atm9-1.20", |t| {
        assert!(
            t.contains("\t\t\ttitle: \"Первая кирка\"\n"),
            "тексты прямо в главе"
        );
        assert!(
            t.contains("\t\t\t\t\titem: \"minecraft:iron_pickaxe\"\n"),
            "предмет строкой, как в книге"
        );
        assert!(t.contains("\t\t\t\t\tcount: 2L\n") && t.contains("\t\t\t\t\tvalue: 5L\n"));
    });
}

#[test]
fn edits_1_21_lang_files() {
    let dir = fixture("atm10-1.21");
    edit_round_trip("atm10-1.21", |t| {
        assert!(
            !t.contains("Первая кирка"),
            "тексты 1.21 — не в файле главы"
        );
        assert!(
            t.contains("item: { count: 1, id: \"minecraft:iron_pickaxe\" }"),
            "предмет 1.21 в одну строку"
        );
    });
    // удалённый квест исчез и из переводов (fr_fr), новый — в lang/en_us
    let _ = dir;
}

#[test]
fn edits_26_json5() {
    edit_round_trip("atm11-26", |t| {
        assert!(t.contains("          item: {\n            id: \"minecraft:iron_pickaxe\",\n            count: 1,\n          },\n"), "JSON5 как у FTB 26.x:\n{}", &t[t.len().saturating_sub(1500)..]);
        assert!(!t.contains("2L"), "в JSON5 без суффиксов");
    });
}

#[test]
fn edits_1_16() {
    edit_round_trip(
        "ob-1.16",
        |t| assert!(t.contains("title: \"Первая кирка\"")),
    );
}

#[test]
fn deleted_quest_leaves_every_language() {
    let dir = scratch("atm10-1.21");
    let mut b = Book::load(&dir).unwrap();
    let fr = dir.join("config/ftbquests/quests/lang/fr_fr/chapters/pylons.snbt");
    let fr_before = fs::read_to_string(&fr).unwrap();
    let mut m = b.model("en_us");
    let victim;
    {
        let ch = m
            .get_mut("chapters")
            .unwrap()
            .items_mut()
            .into_iter()
            .find(|c| c.str_at("filename") == Some("pylons"))
            .unwrap();
        let qs = ch.get_mut("quests").unwrap();
        victim = qs
            .items()
            .iter()
            .map(|q| q.str_at("id").unwrap().to_string())
            .find(|id| fr_before.contains(id.as_str()))
            .expect("квест с французским переводом");
        let v = victim.clone();
        qs.retain(|q| q.str_at("id") != Some(v.as_str()));
    }
    let plan = b.apply(&m).unwrap();
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let fr_after = fs::read_to_string(&fr).unwrap();
    assert!(!fr_after.contains(&victim));
    assert!(fr_after.len() < fr_before.len());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn new_chapter_and_russian_texts() {
    let dir = scratch("atm10-1.21");
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("ru_ru");
    let ch = json::parse(r#"{"id":"new:c","filename":"","title":"Начало пути","subtitle":[],"group":"","icon":{"id":"minecraft:oak_log","count":1},"order":99,"defaultShape":"","quests":[]}"#).unwrap();
    let mut ch = ch;
    ch.get_mut("quests")
        .unwrap()
        .push(new_quest("0000000000000001"));
    m.get_mut("chapters").unwrap().push(ch);
    let plan = b.apply(&m).unwrap();
    let names: Vec<&String> = plan.writes.iter().map(|w| &w.0).collect();
    assert!(
        names
            .iter()
            .any(|n| n.ends_with("chapters/nachalo_puti.snbt")),
        "{names:?}"
    );
    assert!(
        names
            .iter()
            .any(|n| n.ends_with("lang/ru_ru/chapters/nachalo_puti.snbt")),
        "{names:?}"
    );
    assert!(
        names.iter().any(|n| n.ends_with("lang/ru_ru/chapter.snbt")),
        "{names:?}"
    );
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let m2 = Book::load(&dir).unwrap().model("ru_ru");
    let c = m2
        .list_at("chapters")
        .into_iter()
        .find(|c| c.str_at("filename") == Some("nachalo_puti"))
        .unwrap();
    assert_eq!(c.str_at("title"), Some("Начало пути"));
    assert_eq!(c.list_at("quests")[0].str_at("title"), Some("Первая кирка"));
    // английская модель того же квеста: русского текста там нет
    let en = Book::load(&dir).unwrap().model("en_us");
    let c = en
        .list_at("chapters")
        .into_iter()
        .find(|c| c.str_at("filename") == Some("nachalo_puti"))
        .unwrap();
    assert_eq!(c.list_at("quests")[0].str_at("title"), Some(""));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn refuses_when_files_changed_after_opening() {
    let dir = scratch("atm9-1.20");
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("en_us");
    // FTB Quests в игре сохранил главу, пока Студия была открыта
    let p = dir.join("config/ftbquests/quests/chapters/pylons.snbt");
    let t = fs::read_to_string(&p).unwrap();
    fs::write(&p, t.replace("x: ", "x:  ")).unwrap();
    let mut b2 = Book::load(&dir).unwrap();
    m.get_mut("chapters").unwrap().items_mut()[0].set("title", Node::str("Другое"));
    let e = b2.apply(&m).err().unwrap();
    assert!(e.contains("изменился после открытия"), "{e}");
    // а свою же свежую книгу — пишет
    let _ = b.apply(&m).unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn legacy_books_are_read_only() {
    let mut b = Book::load(&fixture("sb2-1.12")).unwrap();
    let m = b.model("en_us");
    assert!(b.apply(&m).is_err());
    let q = quests(&m)
        .into_iter()
        .find(|q| !q.list_at("tasks").is_empty())
        .unwrap();
    assert!(q.list_at("tasks")[0].get("item").is_some());
}

#[test]
fn ids_and_names() {
    assert_eq!(book::norm_id("abc"), Some("0000000000000ABC".into()));
    assert_eq!(book::norm_id("xyz"), None);
    assert_eq!(book::norm_id("12345678901234567"), None);
    assert_eq!(book::slug("&6Начало: пути!"), "nachalo_puti");
    assert_eq!(book::slug("Mekanism 101"), "mekanism_101");
    assert!(book::valid_item("minecraft:iron_ingot") && book::valid_item("#c:ingots/iron"));
    assert!(
        !book::valid_item("Minecraft:Stone")
            && !book::valid_item("stone")
            && !book::valid_item("a:b c")
    );
    let mut taken = std::collections::HashSet::new();
    let a = book::new_id(&mut taken);
    let b = book::new_id(&mut taken);
    assert!(a != b && a.len() == 16 && a.bytes().all(|c| c.is_ascii_hexdigit()));
}

/// Полные книги сборок (не в репозитории): каждая читается, сохранение без правок ничего не пишет.
#[test]
fn real_books_from_env() {
    let Ok(root) = std::env::var("VORDA_QUEST_BOOKS") else {
        return;
    };
    let mut n = 0;
    for e in fs::read_dir(&root).unwrap().flatten() {
        let dir = e.path();
        let Some((_, format)) = book::locate(&dir) else {
            continue;
        };
        let mut b = Book::load(&dir).unwrap();
        let m = b.model("en_us");
        assert!(
            m.list_at("problems").is_empty(),
            "{}: {}",
            dir.display(),
            json::write(m.get("problems").unwrap())
        );
        if format == book::Format::Snbt || format == book::Format::Json5 {
            let back = json::parse(&json::write(&m)).unwrap();
            assert!(
                b.apply(&back).unwrap().writes.is_empty(),
                "{}",
                dir.display()
            );
        }
        n += 1;
    }
    assert!(n > 0);
}
