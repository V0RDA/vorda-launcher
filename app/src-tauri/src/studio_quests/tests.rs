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
        ("academy-1.12", "legacy112", "inline", "plain"),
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
    // 1.12 — правится; что Студия в ней не правит — списком
    let m = Book::load(&fixture("academy-1.12")).unwrap().model("en_us");
    assert!(json::is_null(m.get("readOnly")));
    assert!(m.list_at("limits").len() >= 3);
    // главы — по chapters/index.snbt; подзаголовок квеста — `description`, описание — `text`
    let ids: Vec<&str> = m.list_at("chapters").iter().map(|c| c.str_at("filename").unwrap()).collect();
    assert_eq!(ids, ["10341042", "7f97d308", "0e7d6240"]);
    let q = find(&m, "000000000FDD32AB").unwrap();
    assert_eq!(q.str_at("subtitle"), Some("{academy.minoshroom.desc}"));
    assert_eq!(q.strings_at("description").unwrap().len(), 3);
    assert_eq!(q.strings_at("deps").unwrap(), ["0000000048385FA7"]);
    assert_eq!(q.list_at("tasks")[0].str_at("target"), Some("twilightforest:progress_labyrinth"));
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
    for name in ["atm9-1.20", "atm10-1.21", "atm11-26", "ob-1.16", "sb2-1.12", "academy-1.12"] {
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

// ------------------------------------------------------------------ 1.12: папка на главу, файл на квест

const NORMAL: &str = "config/ftbquests/normal";

/// Все файлы папки: путь от неё → байты.
fn snapshot(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, p: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(p).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(rel, fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// id Студии (16 hex) → имя файла 1.12 (8 hex, нижний регистр).
fn code(id: &str) -> String {
    id[8..].to_ascii_lowercase()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap().replace("\r\n", "\n")
}

#[test]
fn edits_1_12_quest_files() {
    let dir = scratch("academy-1.12");
    let before = snapshot(&dir);
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("en_us");
    let (moved, removed, carried);
    {
        let mut chs = m.get_mut("chapters").unwrap().items_mut().into_iter();
        let c0 = chs.next().unwrap();
        let c1 = chs.next().unwrap();
        let qs = c1.get_mut("quests").unwrap();
        assert!(qs.items().len() >= 3);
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
    let names: Vec<&String> = plan.writes.iter().map(|w| &w.0).collect();
    // сдвинутый, новый, удалённый, перенесённый (старый путь — удалить, новый — записать)
    assert_eq!(plan.writes.len(), 5, "{names:?}");
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let nid = plan.ids.get("new:q").unwrap().clone();
    assert!(nid.starts_with("00000000"), "id 1.12 — 32 бита: {nid}");
    let c0 = format!("{NORMAL}/chapters/10341042");
    let c1 = format!("{NORMAL}/chapters/7f97d308");
    let after = snapshot(&dir);
    let [f_moved, f_removed, f_carried] =
        [&moved, &removed, &carried].map(|id| format!("{c1}/{}.snbt", code(id)));
    // нетронутое — байт-в-байт
    for (rel, bytes) in &before {
        if [&f_moved, &f_removed, &f_carried].contains(&rel) {
            continue;
        }
        assert!(after.get(rel) == Some(bytes), "{rel} изменился");
    }
    assert!(!after.contains_key(&f_removed), "удалённый квест — вместе с файлом");
    assert!(!after.contains_key(&f_carried));
    assert!(
        after.get(&format!("{c0}/{}.snbt", code(&carried))) == before.get(&f_carried),
        "перенесённый квест — тот же файл в папке другой главы"
    );
    // у сдвинутого поменялась ровно строка x
    let (old, new) = (text(&before[&f_moved]), text(&after[&f_moved]));
    assert_eq!(old.lines().count(), new.lines().count());
    let diff: Vec<(&str, &str)> = old.lines().zip(new.lines()).filter(|(a, b)| a != b).collect();
    assert!(diff.len() == 1 && diff[0].1.starts_with("\tx: ") && diff[0].1.ends_with("d,"), "{diff:?}");
    // новый квест — <id>.snbt в папке главы, как пишет FTB 1.12 (запятые, CRLF как в книге)
    let raw = &after[&format!("{c1}/{}.snbt", code(&nid))];
    assert!(String::from_utf8_lossy(raw).contains("\r\n"));
    let t = text(raw);
    assert!(
        t.starts_with("{\n\ttitle: \"Первая кирка\",\n\tx: 3.0d,\n\ty: -2.0d,\n\ttext: [\n\t\t\"Строка 1\",\n\t\t\"Строка «2»\"\n\t],\n"),
        "{t}"
    );
    assert!(t.contains(&format!("\tdependencies: [\n\t\t\"{}\"\n\t],\n", code(&moved))), "{t}");
    assert!(t.contains("\ttasks: [{\n\t\tuid: \""), "{t}");
    assert!(
        t.contains("\t\ttype: \"item\",\n\t\titems: [{\n\t\t\titem: \"minecraft:iron_pickaxe\"\n\t\t}],\n\t\tcount: 2L\n\t},\n\t{\n"),
        "{t}"
    );
    assert!(t.contains("\t\ttype: \"kill\",\n\t\tentity: \"minecraft:zombie\",\n\t\tvalue: 5L\n"), "{t}");
    assert!(t.contains("\t\ttype: \"item\",\n\t\titem: \"minecraft:diamond\",\n\t\tcount: 3\n"), "{t}");
    assert!(t.contains("\t\txp: 100\n") && t.contains("\t\tcommand: \"/say привет\"\n"), "{t}");
    assert!(t.ends_with("\t}]\n}\n"), "{t}");
    // перечитанная книга
    let m2 = Book::load(&dir).unwrap().model("en_us");
    let q = find(&m2, &nid).expect("новый квест в книге");
    assert_eq!(q.str_at("title"), Some("Первая кирка"));
    assert_eq!(q.strings_at("description").unwrap(), ["Строка 1", "Строка «2»"]);
    assert_eq!(q.strings_at("deps").unwrap(), vec![moved.clone()]);
    let t = q.list_at("tasks");
    assert_eq!(t[0].get("item").unwrap().str_at("id"), Some("minecraft:iron_pickaxe"));
    assert_eq!(t[0].i64_at("count"), Some(2));
    assert_eq!((t[1].str_at("target"), t[1].i64_at("count")), (Some("minecraft:zombie"), Some(5)));
    let r = q.list_at("rewards");
    assert_eq!((r[0].get("item").unwrap().str_at("id"), r[0].i64_at("count")), (Some("minecraft:diamond"), Some(3)));
    assert_eq!(r[1].i64_at("count"), Some(100));
    assert_eq!(r[2].str_at("command"), Some("/say привет"));
    assert!(find(&m2, &removed).is_none());
    assert!(m2.list_at("chapters")[0].list_at("quests").iter().any(|q| q.str_at("id") == Some(carried.as_str())));
    // после записи — снова «без правок»
    let mut b3 = Book::load(&dir).unwrap();
    let m3 = json::parse(&json::write(&b3.model("en_us"))).unwrap();
    assert!(b3.apply(&m3).unwrap().writes.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn chapters_1_12_index_and_folders() {
    let dir = scratch("academy-1.12");
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("en_us");
    let anchor = m.list_at("chapters")[0].list_at("quests")[0].str_at("id").unwrap().to_string();
    {
        let chs = m.get_mut("chapters").unwrap();
        chs.retain(|c| c.str_at("filename") != Some("0e7d6240"));
        chs.reorder(&[1, 0]);
        let mut ch = json::parse(r#"{"id":"new:c","filename":"","title":"Начало пути","subtitle":["Подзаголовок"],"group":"","icon":{"id":"minecraft:oak_log","count":1},"order":99,"defaultShape":"","quests":[]}"#).unwrap();
        ch.get_mut("quests").unwrap().push(new_quest(&anchor));
        chs.push(ch);
    }
    let plan = b.apply(&m).unwrap();
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let (cid, qid) = (plan.ids["new:c"].clone(), plan.ids["new:q"].clone());
    let root = dir.join(NORMAL);
    assert_eq!(
        text(&fs::read(root.join("chapters/index.snbt")).unwrap()),
        format!("{{\n\tindex: [\n\t\t\"7f97d308\",\n\t\t\"10341042\",\n\t\t\"{}\"\n\t]\n}}\n", code(&cid))
    );
    assert_eq!(
        text(&fs::read(root.join(format!("chapters/{}/chapter.snbt", code(&cid)))).unwrap()),
        "{\n\ttitle: \"Начало пути\",\n\ticon: \"minecraft:oak_log\",\n\tdescription: [\n\t\t\"Подзаголовок\"\n\t],\n\talways_invisible: false,\n\tgroup: 0,\n\tdefault_quest_shape: \"\"\n}\n"
    );
    assert!(root.join(format!("chapters/{}/{}.snbt", code(&cid), code(&qid))).is_file());
    // удалённая глава — без chapter.snbt и квестов (пустую папку убирает склейка)
    assert_eq!(fs::read_dir(root.join("chapters/0e7d6240")).map(|d| d.count()).unwrap_or(0), 0);
    let m2 = Book::load(&dir).unwrap().model("en_us");
    let names: Vec<&str> = m2.list_at("chapters").iter().map(|c| c.str_at("filename").unwrap()).collect();
    assert_eq!(names, ["7f97d308", "10341042", code(&cid).as_str()]);
    let c = m2.list_at("chapters")[2];
    assert_eq!(c.str_at("title"), Some("Начало пути"));
    assert_eq!(c.strings_at("subtitle").unwrap(), ["Подзаголовок"]);
    assert_eq!(c.list_at("quests")[0].strings_at("deps").unwrap(), vec![anchor]);
    let mut b3 = Book::load(&dir).unwrap();
    let m3 = json::parse(&json::write(&b3.model("en_us"))).unwrap();
    assert!(b3.apply(&m3).unwrap().writes.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn edits_1_12_task_fields_in_place() {
    let dir = scratch("academy-1.12");
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("en_us");
    // задача «измерение»: в 1.12 это номер; предмет задачи с NBT — меняется только первый элемент `items`
    let mut dim_quest = String::new();
    for c in m.get_mut("chapters").unwrap().items_mut() {
        for q in c.get_mut("quests").unwrap().items_mut() {
            let id = q.str_at("id").unwrap().to_string();
            if let Some(tasks) = q.get_mut("tasks") {
                for t in tasks.items_mut() {
                    if t.str_at("type") == Some("dimension") {
                        t.set("target", Node::str("minecraft:the_nether"));
                        dim_quest = id.clone();
                    }
                }
            }
        }
    }
    assert!(!dim_quest.is_empty(), "в выдержке есть задача «измерение»");
    let plan = b.apply(&m).unwrap();
    assert_eq!(plan.writes.len(), 1);
    let t = text(plan.writes[0].1.as_deref().unwrap().as_bytes());
    assert!(t.contains("\t\tdim: -1"), "{t}");
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let m2 = Book::load(&dir).unwrap().model("en_us");
    let task = find(&m2, &dim_quest).unwrap().list_at("tasks").into_iter().find(|t| t.str_at("type") == Some("dimension")).unwrap();
    assert_eq!(task.str_at("target"), Some("minecraft:the_nether"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn legacy_1_12_refuses_what_it_cannot_write() {
    let dir = scratch("academy-1.12");
    let base = Book::load(&dir).unwrap().model("en_us");
    let with = |key: &str, node: &str| {
        let mut m = base.clone();
        {
            let mut chs = m.get_mut("chapters").unwrap().items_mut();
            let mut qs = chs[0].get_mut("quests").unwrap().items_mut();
            let q = &mut qs[0];
            if q.get(key).is_none() {
                q.set(key, Node::list(vec![]));
            }
            q.get_mut(key).unwrap().push(json::parse(node).unwrap());
        }
        Book::load(&dir).unwrap().apply(&m).err().unwrap_or_default()
    };
    // таблицы наград 1.12 — только в игре; задач «структура» в 1.12 нет
    assert!(with("rewards", r#"{"id":"new:r","type":"random","table":"x"}"#).contains("в игре"));
    assert!(with("tasks", r#"{"id":"new:t","type":"structure","target":"minecraft:village"}"#).contains("1.12"));
    // id не из 8 hex — отказ, а не порча книги
    assert!(with("tasks", r#"{"id":"0123456789ABCDEF","type":"checkmark"}"#).contains("1.12"));
    // файл поменялся после открытия (FTB Quests сохранил книгу в игре)
    let p = dir.join(NORMAL).join("chapters/10341042/0fdd32ab.snbt");
    let t = fs::read_to_string(&p).unwrap();
    fs::write(&p, t.replace("x: 6.0d", "x: 7.0d")).unwrap();
    let e = Book::load(&dir).unwrap().apply(&base).err().unwrap();
    assert!(e.contains("изменился после открытия"), "{e}");
    let _ = fs::remove_dir_all(&dir);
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
        if format != book::Format::Folder116 {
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

// ------------------------------------------------------------------ новые виды задач и свои картинки (07.12)

/// Первый квест первой главы: правка через замыкание, запись, перечитанный квест.
fn edit_first_quest(name: &str, f: impl FnOnce(&mut Node)) -> Result<(PathBuf, Node, String), String> {
    let dir = scratch(name);
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("en_us");
    let id;
    {
        let mut chs = m.get_mut("chapters").unwrap().items_mut();
        let mut qs = chs[0].get_mut("quests").unwrap().items_mut();
        id = qs[0].str_at("id").unwrap().to_string();
        f(&mut qs[0]);
    }
    let plan = b.apply(&m)?;
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let m2 = Book::load(&dir).unwrap().model("en_us");
    let q = find(&m2, &id).unwrap().clone();
    let text = plan.writes.iter().filter_map(|w| w.1.clone()).collect::<Vec<_>>().join("\n");
    Ok((dir, q, text))
}

#[test]
fn writes_observation_location_and_stat_tasks() {
    let (dir, q, text) = edit_first_quest("atm9-1.20", |q| {
        let tasks = q.get_mut("tasks").unwrap();
        tasks.push(json::parse(r#"{"id":"new:o","type":"observation","target":"create:mechanical_press","observe":0,"timer":40,"count":1,"title":""}"#).unwrap());
        tasks.push(json::parse(r#"{"id":"new:l","type":"location","target":"minecraft:the_nether","pos":[10,64,-5],"size":[8,4,8],"ignoreDim":false,"count":1,"title":""}"#).unwrap());
        tasks.push(json::parse(r#"{"id":"new:s","type":"stat","target":"minecraft:walk_one_cm","count":100000,"title":""}"#).unwrap());
    })
    .unwrap();
    let t = text.replace("\r\n", "\n");
    assert!(t.contains("type: \"observation\"") && t.contains("to_observe: \"create:mechanical_press\"") && t.contains("observe_type: 0") && t.contains("timer: 40L"), "{t}");
    assert!(t.contains("position: [I;10,64,-5]") && t.contains("size: [I;8,4,8]") && t.contains("dimension: \"minecraft:the_nether\""), "{t}");
    assert!(t.contains("stat: \"minecraft:walk_one_cm\"") && t.contains("value: 100000"), "{t}");
    let by = |ty: &str| q.list_at("tasks").into_iter().find(|t| t.str_at("type") == Some(ty)).unwrap().clone();
    let o = by("observation");
    assert_eq!((o.str_at("target"), o.i64_at("timer"), o.bool_at("known")), (Some("create:mechanical_press"), Some(40), Some(true)));
    let l = by("location");
    assert_eq!(l.list_at("pos").iter().map(|v| v.as_i64().unwrap()).collect::<Vec<_>>(), [10, 64, -5]);
    assert_eq!(l.str_at("target"), Some("minecraft:the_nether"));
    assert_eq!(by("stat").i64_at("count"), Some(100000));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn custom_picture_icons() {
    let tex = "vorda_studio:textures/icons/melnik_0a1b2c3d.png";
    let (dir, q, text) = edit_first_quest("atm9-1.20", |q| {
        q.set("icon", json::parse(&format!(r#"{{"id":"ftbquests:custom_icon","count":1,"texture":"{tex}"}}"#)).unwrap());
    })
    .unwrap();
    assert!(text.contains("id: \"ftbquests:custom_icon\"") && text.contains(&format!("tag: {{ Icon: \"{tex}\" }}")), "{text}");
    assert_eq!(q.get("icon").unwrap().str_at("texture"), Some(tex));
    // та же картинка второй раз — без записи
    let mut b = Book::load(&dir).unwrap();
    let m = json::parse(&json::write(&b.model("en_us"))).unwrap();
    assert!(b.apply(&m).unwrap().writes.is_empty());
    let _ = fs::remove_dir_all(&dir);
    // 1.21: FTB хранит иначе — честный отказ
    let e = edit_first_quest("atm10-1.21", |q| {
        q.set("icon", json::parse(&format!(r#"{{"id":"ftbquests:custom_icon","count":1,"texture":"{tex}"}}"#)).unwrap());
    })
    .err()
    .unwrap();
    assert!(e.contains("1.20.4"), "{e}");
}

/// Правка книги из модели целиком: подзаголовок и название главы, название книги, квест без названия.
fn edit_book(name: &str, f: impl FnOnce(&mut Node)) -> (PathBuf, book::Plan, Node) {
    let dir = scratch(name);
    let mut b = Book::load(&dir).unwrap();
    let mut m = b.model("en_us");
    f(&mut m);
    let plan = b.apply(&m).unwrap();
    book::write_plan(&dir, &b.base, &plan).unwrap();
    let m2 = Book::load(&dir).unwrap().model("en_us");
    (dir, plan, m2)
}

fn chapter_texts(m: &mut Node) {
    m.set("title", Node::str("Моя книга"));
    let mut chs = m.get_mut("chapters").unwrap().items_mut();
    chs[0].set("title", Node::str("Ферма и огород"));
    chs[0].set("subtitle", Node::list(vec![Node::str("Всё о еде")]));
    let mut qs = chs[0].get_mut("quests").unwrap().items_mut();
    qs[0].set("title", Node::str(""));
    qs[0].set("label", Node::str("2× Хлеб"));
    let x = qs[0].f64_at("x").unwrap_or(0.0) + 1.0;
    qs[0].set("x", json::num(x));
}

#[test]
fn chapter_subtitle_book_title_and_summary() {
    for name in ["atm9-1.20", "atm10-1.21"] {
        let (dir, plan, m2) = edit_book(name, chapter_texts);
        let ch = &m2.list_at("chapters")[0];
        assert_eq!(ch.strings_at("subtitle").unwrap_or_default(), ["Всё о еде"], "{name}: подзаголовок главы сохранился");
        assert_eq!(ch.str_at("title"), Some("Ферма и огород"));
        assert_eq!(m2.str_at("title"), Some("Моя книга"), "{name}: название книги");
        let c = plan.changes.join("\n");
        assert!(c.contains("переименована в «Ферма и огород»") || c.contains("Глава названа «Ферма и огород»"), "{name}: {c}");
        assert!(c.contains("Название книги: «Моя книга»") && c.contains("Квест «2× Хлеб» изменён"), "{name}: {c}");
        // второй раз то же самое — ничего не пишется
        let mut b = Book::load(&dir).unwrap();
        let again = b.apply(&b.model("en_us")).unwrap();
        assert!(again.writes.is_empty() && again.changes.is_empty(), "{name}: {:?} {:?}", again.changes, again.writes.iter().map(|w| &w.0).collect::<Vec<_>>());
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn chapter_images_shapes_and_lines() {
    for name in ["atm9-1.20", "atm10-1.21"] {
        let mut old_images = 0;
        let mut first_quest = String::new();
        let (dir, plan, m2) = edit_book(name, |m| {
            m.set("defaultShape", Node::str("hexagon"));
            let mut chs = m.get_mut("chapters").unwrap().items_mut();
            let ch = &mut chs[0];
            ch.set("hideLines", Node::bool(true));
            first_quest = ch.list_at("quests")[0].str_at("id").unwrap().to_string();
            let mut qs = ch.get_mut("quests").unwrap().items_mut();
            qs[0].set("shape", Node::str("gear"));
            qs[0].set("size", json::num(1.5));
            let imgs = ch.get_mut("images").unwrap();
            old_images = imgs.items().len();
            if let Some(i) = imgs.items_mut().into_iter().next() {
                let x = i.f64_at("x").unwrap() + 2.0;
                i.set("x", json::num(x));
            }
            let mut add = Node::compound();
            for (k, v) in [("k", -1.0), ("x", 1.5), ("y", -2.0), ("width", 2.0), ("height", 1.0), ("rotation", 15.0), ("alpha", 200.0), ("order", 2.0), ("color", 16777215.0)] {
                add.set(k, json::num(v));
            }
            add.set("image", Node::str("vorda_studio:textures/icons/spark_1234abcd.png"));
            add.set("hover", Node::list(vec![Node::str("Искра")]));
            add.set("dependency", Node::str(&first_quest));
            add.set("click", Node::str(""));
            imgs.push(add);
        });
        let ch = &m2.list_at("chapters")[0];
        let imgs = ch.list_at("images");
        assert_eq!(imgs.len(), old_images + 1, "{name}");
        let n = imgs.last().unwrap();
        assert_eq!(n.str_at("image"), Some("vorda_studio:textures/icons/spark_1234abcd.png"));
        assert_eq!((n.f64_at("x"), n.f64_at("width"), n.f64_at("rotation")), (Some(1.5), Some(2.0), Some(15.0)));
        assert_eq!((n.i64_at("alpha"), n.i64_at("order"), n.i64_at("color")), (Some(200), Some(2), Some(0xFFFFFF)));
        assert_eq!(n.strings_at("hover").unwrap(), ["Искра"]);
        // служебный щелчок (без него FTB не покажет подсказку) в модели не виден
        assert_eq!(n.str_at("click"), Some(""));
        assert_eq!(n.str_at("dependency"), Some(first_quest.as_str()));
        assert_eq!(ch.bool_at("hideLines"), Some(true));
        assert_eq!(m2.str_at("defaultShape"), Some("hexagon"));
        let q = &ch.list_at("quests")[0];
        assert_eq!((q.str_at("shape"), q.f64_at("size")), (Some("gear"), Some(1.5)));
        // в файле — как пишет FTB: белый цвет по умолчанию не пишется; click — служебный, ради подсказки
        let file = ch.str_at("file").unwrap();
        let text = fs::read_to_string(dir.join(file)).unwrap();
        let at = text.find("spark_1234abcd").unwrap();
        let block = &text[text[..at].rfind('{').unwrap()..at + text[at..].find('}').unwrap()];
        assert!(!block.contains("color:") && block.contains("click: \"custom:vorda_studio:hover\""), "{name}: {block}");
        let c = plan.changes.join("\n");
        assert!(c.contains("картинки на холсте") && c.contains("Фигура квестов в книге: hexagon"), "{name}: {c}");
        // повторно — ничего
        let mut b = Book::load(&dir).unwrap();
        let again = b.apply(&b.model("en_us")).unwrap();
        assert!(again.writes.is_empty(), "{name}: {:?}", again.changes);
        // плохой путь картинки — отказ
        let mut m = b.model("en_us");
        let mut chs = m.get_mut("chapters").unwrap().items_mut();
        let imgs = chs[0].get_mut("images").unwrap();
        imgs.items_mut().last_mut().unwrap().set("image", Node::str("x:../../evil"));
        assert!(b.apply(&m).err().unwrap_or_default().contains("неверный путь"));
        // подсказку убрали — служебный щелчок уходит; своя ссылка остаётся как есть
        let mut m = b.model("en_us");
        let mut chs = m.get_mut("chapters").unwrap().items_mut();
        let imgs = chs[0].get_mut("images").unwrap();
        imgs.items_mut().last_mut().unwrap().set("hover", Node::list(vec![]));
        let p = b.apply(&m).unwrap();
        book::write_plan(&dir, &b.base, &p).unwrap();
        let text = fs::read_to_string(dir.join(file)).unwrap();
        assert!(!text.contains("custom:vorda_studio:hover"), "{name}");
        let _ = fs::remove_dir_all(&dir);
    }
}
