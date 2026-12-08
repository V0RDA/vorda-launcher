//! Тесты ядра «Студии вдвоём»: пути, разница, сверка и конфликты, отмена, права гостя, файлы и полный круг
//! «хозяин + гость» на двух копиях (документы в памяти, журнал и база — на диске во временных папках).

use super::ops::{self, Op};
use super::path::{self, Step};
use super::schema::Module;
use super::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default)]
struct Mem {
    docs: BTreeMap<Module, Value>,
    saves: usize,
}

impl Docs for Mem {
    fn load(&mut self, m: Module) -> Res<Value> {
        Ok(self.docs.get(&m).cloned().unwrap_or(Value::Null))
    }
    fn save(&mut self, m: Module, _before: &Value, doc: &Value) -> Res<()> {
        self.saves += 1;
        self.docs.insert(m, doc.clone());
        Ok(())
    }
}

fn book() -> Value {
    json!({
        "format": "1.20", "lang": "ru_ru", "revs": {"chapters/mill.snbt": "abc"}, "title": "Мельница",
        "chapters": [
            {"id": "C000000000000001", "title": "Приезд", "images": [{"k": 0, "image": "a.png"}], "quests": [
                {"id": "Q000000000000001", "title": "2× хлеб", "x": 0.0, "y": 0.0, "deps": [],
                 "rewards": [{"id": "R000000000000001", "type": "item", "item": "minecraft:bread", "count": 6}]},
                {"id": "Q000000000000002", "title": "Мотыга", "x": 2.0, "y": 0.0, "deps": ["Q000000000000001"], "rewards": []}
            ]}
        ]
    })
}

fn quest_title(doc: &Value, q: &str) -> Value {
    path::get(doc, &path::parse(&format!("chapters[C000000000000001].quests[{q}].title")).unwrap(), Module::Quests.key()).cloned().unwrap_or(Value::Null)
}

fn ids() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("t{n}")
    }
}

#[test]
fn paths_parse_and_print() {
    let p = path::parse("chapters[C1].quests[Q2].title").unwrap();
    assert_eq!(p, vec![Step::Field("chapters".into()), Step::Key("C1".into()), Step::Field("quests".into()), Step::Key("Q2".into()), Step::Field("title".into())]);
    assert_eq!(path::show(&p), "chapters[C1].quests[Q2].title");
    // ключи с точками, двоеточием и ␟ (строки перевода), свойство с «неудобным» именем
    assert!(path::parse("firstRun.overrides[key_key.jump]").is_ok());
    assert!(path::parse("lines[mod:create.jar\u{1f}block.create.cogwheel]").is_ok());
    assert!(path::parse("recipes[vorda_studio:obmolot].count").is_ok());
    for bad in ["", "a..b", "a.[x]", "a[..]", "a[../x]", "a[x", "a[x\n]", "1 2", "a.b.c.d.e.f.g.h.i"] {
        assert!(path::parse(bad).is_err(), "{bad:?}");
    }
    assert!(path::parse(&"a.".repeat(200)).is_err());
}

#[test]
fn diff_by_ids_not_files() {
    let a = book();
    let mut b = a.clone();
    b["revs"] = json!({"chapters/mill.snbt": "zzz"}); // своё у каждой копии — не правка
    b["chapters"][0]["quests"][0]["title"] = json!("Хлеб для мельника");
    b["chapters"][0]["quests"][1]["x"] = json!(3.0);
    b["chapters"][0]["quests"].as_array_mut().unwrap().push(json!({"id": "Q000000000000003", "title": "Пирог", "x": 4.0, "y": 0.0, "deps": [], "rewards": []}));
    b["chapters"][0]["quests"][0]["rewards"] = json!([]);
    b["chapters"][0]["images"] = json!([{"k": 0, "image": "b.png"}]);
    let d = ops::diff(Module::Quests, &a, &b);
    let paths: Vec<&str> = d.iter().map(|(p, _, _)| p.as_str()).collect();
    assert!(paths.contains(&"chapters[C000000000000001].quests[Q000000000000001].title"));
    assert!(paths.contains(&"chapters[C000000000000001].quests[Q000000000000002].x"));
    assert!(paths.contains(&"chapters[C000000000000001].quests[Q000000000000003]"), "новый квест — одной правкой: {paths:?}");
    assert!(paths.contains(&"chapters[C000000000000001].quests[Q000000000000001].rewards[R000000000000001]"), "удалённая награда — по id");
    assert!(paths.contains(&"chapters[C000000000000001].images"), "картинки без id — целиком");
    assert!(!paths.iter().any(|p| p.starts_with("revs")));
    assert_eq!(d.len(), 5);
    // применение разницы к исходному даёт тот же документ (без локальных полей)
    let ops = ops::ops_from_diff(Module::Quests, "a", 1, &a, &b, ids());
    match ops::apply(&ops::strip(Module::Quests, &a), &ops, true) {
        ops::Outcome::Applied(done, doc) => {
            assert_eq!(done.len(), 5);
            assert_eq!(quest_title(&doc, "Q000000000000001"), json!("Хлеб для мельника"));
            assert_eq!(doc["chapters"][0]["quests"].as_array().unwrap().len(), 3);
        }
        o => panic!("{o:?}"),
    }
}

fn op(m: Module, p: &str, before: Value, after: Value) -> Op {
    Op { v: 1, id: format!("x{}", p.len()), by: String::new(), at: 0, seq: 0, m, k: "set".into(), path: p.into(), before, after, label: String::new(), undoes: None }
}

#[test]
fn guest_rights_are_smaller() {
    let src = op(Module::World, "source", json!({"kind": "zip"}), json!({"kind": "vsw"}));
    assert!(ops::validate(&src, false).is_err());
    assert!(ops::validate(&src, true).is_ok());
    assert!(ops::validate(&op(Module::Publish, "ownMods", json!([]), json!(["evil.jar"])), false).is_err(), "гость не разрешает класть jar в архив");
    assert!(ops::validate(&op(Module::Recipes, "target", json!("kubejs"), json!("global")), false).is_err());
    assert!(ops::validate(&op(Module::Publish, "releases", json!([]), json!([1])), true).is_err(), "выпуски не передаются вовсе");
    let mut big = op(Module::Publish, "description", json!(""), json!("я".repeat(200_000)));
    assert!(ops::validate(&big, true).is_err());
    big.after = json!("ок");
    big.id = "../../x".into();
    assert!(ops::validate(&big, true).is_err());
}

fn two_sides() -> (tempfile::TempDir, Mem, tempfile::TempDir, Mem) {
    let (hd, gd) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut host = Mem::default();
    host.docs.insert(Module::Quests, book());
    host.docs.insert(Module::World, json!({"version": 3, "spawn": [0, 64, 0], "rules": {"doDaylightCycle": true, "randomTickSpeed": 3}, "kit": [], "source": {"kind": "zip"}}));
    host.docs.insert(Module::Publish, json!({"summary": "", "firstRun": {"overrides": {}}, "ownMods": [], "releases": []}));
    let mut guest = Mem::default();
    begin(hd.path(), &mut host).unwrap();
    for (m, doc) in snapshot(&mut host).unwrap() {
        adopt(gd.path(), &mut guest, m, &doc).unwrap();
    }
    assert_eq!(quest_title(&guest.docs[&Module::Quests], "Q000000000000001"), json!("2× хлеб"));
    (hd, host, gd, guest)
}

fn applied(r: Reply) -> Vec<Op> {
    match r {
        Reply::Applied { ops } => ops,
        other => panic!("{other:?}"),
    }
}

#[test]
fn guest_edit_reaches_host_with_label_and_number() {
    let (hd, mut host, gd, mut guest) = two_sides();
    // гость поменял название квеста у себя (его модуль сохранил как обычно)
    let mut g = guest.docs[&Module::Quests].clone();
    g["chapters"][0]["quests"][0]["title"] = json!("Хлеб для мельника");
    guest.docs.insert(Module::Quests, g);
    let out = local_ops(gd.path(), &mut guest, Module::Quests, "Mykola_Bud", 5, ids()).unwrap();
    assert_eq!(out.len(), 1);
    let done = applied(host_receive(hd.path(), &mut host, out, "Mykola_Bud", false, 7).unwrap());
    assert_eq!(done[0].seq, 1);
    assert_eq!(done[0].by, "Mykola_Bud");
    assert_eq!(done[0].label, "Квест «2× хлеб»: название «2× хлеб» → «Хлеб для мельника»");
    assert_eq!(quest_title(&host.docs[&Module::Quests], "Q000000000000001"), json!("Хлеб для мельника"));
    assert_eq!(host.docs[&Module::Quests]["revs"], json!({"chapters/mill.snbt": "abc"}), "revs хозяина не трогаем");
    // подтверждение вернулось гостю: у него ничего не меняется, база догнала
    let saves = guest.saves;
    guest_receive(gd.path(), &mut guest, &done).unwrap();
    assert_eq!(guest.saves, saves);
    assert!(local_ops(gd.path(), &mut guest, Module::Quests, "Mykola_Bud", 9, ids()).unwrap().is_empty());
    assert_eq!(journal(hd.path()).len(), 1);
    assert_eq!(journal(gd.path()).len(), 1);
}

#[test]
fn same_object_both_sides_is_a_clear_choice() {
    let (hd, mut host, gd, mut guest) = two_sides();
    // хозяин и гость одновременно меняют одну награду
    let mut h = host.docs[&Module::Quests].clone();
    h["chapters"][0]["quests"][0]["rewards"][0]["count"] = json!(4);
    host.docs.insert(Module::Quests, h);
    let mine = local_ops(hd.path(), &mut host, Module::Quests, "author", 1, ids()).unwrap();
    applied(host_receive(hd.path(), &mut host, mine, "author", true, 2).unwrap());

    let mut g = guest.docs[&Module::Quests].clone();
    g["chapters"][0]["quests"][0]["rewards"][0]["count"] = json!(10);
    guest.docs.insert(Module::Quests, g);
    let theirs = local_ops(gd.path(), &mut guest, Module::Quests, "Mykola_Bud", 3, ids()).unwrap();
    let r = host_receive(hd.path(), &mut host, theirs.clone(), "Mykola_Bud", false, 4).unwrap();
    let Reply::Conflict { conflicts } = r else { panic!("{r:?}") };
    assert_eq!(conflicts[0].now, json!(4));
    assert_eq!(conflicts[0].now_by.as_deref(), Some("author"));
    assert!(conflicts[0].label.contains("Награда"), "{}", conflicts[0].label);
    assert_eq!(host.docs[&Module::Quests]["chapters"][0]["quests"][0]["rewards"][0]["count"], json!(4), "ничего не применено");

    // «Оставить моё» — правка поверх значения хозяина проходит
    let again = keep_mine(&conflicts[0]);
    let done = applied(host_receive(hd.path(), &mut host, vec![again], "Mykola_Bud", false, 5).unwrap());
    assert_eq!(host.docs[&Module::Quests]["chapters"][0]["quests"][0]["rewards"][0]["count"], json!(10));
    assert_eq!(done[0].seq, 2);

    // другой путь: «Взять у хозяина» — у гостя ставится значение хозяина и правки больше нет
    let (hd2, mut host2, gd2, mut guest2) = two_sides();
    let mut h = host2.docs[&Module::Quests].clone();
    h["title"] = json!("Мельница у реки");
    host2.docs.insert(Module::Quests, h);
    let mine = local_ops(hd2.path(), &mut host2, Module::Quests, "author", 1, ids()).unwrap();
    applied(host_receive(hd2.path(), &mut host2, mine, "author", true, 2).unwrap());
    let mut g = guest2.docs[&Module::Quests].clone();
    g["title"] = json!("Старая мельница");
    guest2.docs.insert(Module::Quests, g);
    let theirs = local_ops(gd2.path(), &mut guest2, Module::Quests, "g", 3, ids()).unwrap();
    let Reply::Conflict { conflicts } = host_receive(hd2.path(), &mut host2, theirs, "g", false, 4).unwrap() else { panic!() };
    take_theirs(gd2.path(), &mut guest2, &conflicts[0]).unwrap();
    assert_eq!(guest2.docs[&Module::Quests]["title"], json!("Мельница у реки"));
    assert!(local_ops(gd2.path(), &mut guest2, Module::Quests, "g", 5, ids()).unwrap().is_empty());
}

#[test]
fn host_edits_merge_into_guest_without_losing_unsent_work() {
    let (hd, mut host, gd, mut guest) = two_sides();
    // гость правит квест 2 и ещё не отправил
    let mut g = guest.docs[&Module::Quests].clone();
    g["chapters"][0]["quests"][1]["title"] = json!("Мотыга и семена");
    guest.docs.insert(Module::Quests, g);
    // хозяин поменял квест 1 и добавил квест 3
    let mut h = host.docs[&Module::Quests].clone();
    h["chapters"][0]["quests"][0]["title"] = json!("Хлеб");
    h["chapters"][0]["quests"].as_array_mut().unwrap().push(json!({"id": "Q000000000000003", "title": "Пирог", "x": 4.0, "y": 0.0, "deps": [], "rewards": []}));
    host.docs.insert(Module::Quests, h);
    let mine = local_ops(hd.path(), &mut host, Module::Quests, "author", 1, ids()).unwrap();
    let done = applied(host_receive(hd.path(), &mut host, mine, "author", true, 2).unwrap());
    assert_eq!(done.len(), 2);
    assert!(done.iter().any(|o| o.label == "Добавлено: квест «Пирог»"), "{:?}", done.iter().map(|o| &o.label).collect::<Vec<_>>());
    guest_receive(gd.path(), &mut guest, &done).unwrap();
    let gq = &guest.docs[&Module::Quests];
    assert_eq!(quest_title(gq, "Q000000000000001"), json!("Хлеб"));
    assert_eq!(quest_title(gq, "Q000000000000003"), json!("Пирог"));
    assert_eq!(quest_title(gq, "Q000000000000002"), json!("Мотыга и семена"), "неотправленная правка гостя на месте");
    // и она по-прежнему считается его правкой
    let pending = local_ops(gd.path(), &mut guest, Module::Quests, "g", 3, ids()).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].path, "chapters[C000000000000001].quests[Q000000000000002].title");
}

#[test]
fn undo_someone_elses_edit() {
    let (hd, mut host, gd, mut guest) = two_sides();
    let mut g = guest.docs[&Module::World].clone();
    g["spawn"] = json!([10, 70, 5]);
    g["rules"]["doDaylightCycle"] = json!(false);
    g["rules"]["randomTickSpeed"] = json!(10);
    guest.docs.insert(Module::World, g);
    let out = local_ops(gd.path(), &mut guest, Module::World, "Mykola_Bud", 1, ids()).unwrap();
    let done = applied(host_receive(hd.path(), &mut host, out, "Mykola_Bud", false, 2).unwrap());
    assert_eq!(done.len(), 3);
    let spawn = done.iter().find(|o| o.path == "spawn").unwrap();
    assert_eq!(spawn.label, "Мир и спавн: точка спавна 0, 64, 0 → 10, 70, 5");
    assert_eq!(host.docs[&Module::World]["version"], json!(3), "служебное поле хозяина не трогаем");
    // хозяин отменяет правку спавна
    let inv = undo_op(hd.path(), spawn.seq, "author", "u1".into(), 3).unwrap();
    let undone = applied(host_receive(hd.path(), &mut host, vec![inv], "author", true, 4).unwrap());
    assert!(undone[0].label.starts_with("Отмена: "));
    assert_eq!(undone[0].undoes, Some(spawn.seq));
    assert_eq!(host.docs[&Module::World]["spawn"], json!([0, 64, 0]));
    assert_eq!(host.docs[&Module::World]["rules"]["doDaylightCycle"], json!(false), "вторая правка гостя осталась");
    assert!(undo_op(hd.path(), spawn.seq, "author", "u2".into(), 5).is_err(), "дважды не отменить");
    // отмена после того, как место снова поменяли, — конфликт, а не тихая потеря
    let rule = done.iter().find(|o| o.path == "rules.randomTickSpeed").unwrap();
    let mut h = host.docs[&Module::World].clone();
    h["rules"]["randomTickSpeed"] = json!(5);
    host.docs.insert(Module::World, h);
    let mine = local_ops(hd.path(), &mut host, Module::World, "author", 6, ids()).unwrap();
    applied(host_receive(hd.path(), &mut host, mine, "author", true, 7).unwrap());
    let inv = undo_op(hd.path(), rule.seq, "Mykola_Bud", "u3".into(), 8).unwrap();
    assert!(matches!(host_receive(hd.path(), &mut host, vec![inv], "Mykola_Bud", false, 9).unwrap(), Reply::Conflict { .. }));
}

#[test]
fn guest_cannot_sneak_host_only_fields() {
    let (hd, mut host, gd, mut guest) = two_sides();
    let mut g = guest.docs[&Module::Publish].clone();
    g["ownMods"] = json!(["stealer.jar"]);
    g["summary"] = json!("Мельница и квесты");
    guest.docs.insert(Module::Publish, g);
    let out = local_ops(gd.path(), &mut guest, Module::Publish, "g", 1, ids()).unwrap();
    let r = host_receive(hd.path(), &mut host, out, "g", false, 2).unwrap();
    assert!(matches!(r, Reply::Rejected { .. }), "{r:?}");
    assert_eq!(host.docs[&Module::Publish]["ownMods"], json!([]));
    assert_eq!(host.docs[&Module::Publish]["summary"], json!(""), "пакет — всё или ничего");
    // правка «от хозяина», присланная гостем по сети, получает права гостя: флаг ставит принимающий
    let mut evil = op(Module::World, "source", json!({"kind": "zip"}), json!({"kind": "vsw"}));
    evil.by = "author".into();
    assert!(matches!(host_receive(hd.path(), &mut host, vec![evil], "g", false, 3).unwrap(), Reply::Rejected { .. }));
}

#[test]
fn translate_lines_and_overrides_with_dotted_keys() {
    let (hd, mut host, gd, mut guest) = two_sides();
    host.docs.insert(Module::Translate, json!({"lines": {}}));
    begin(hd.path(), &mut host).unwrap();
    adopt(gd.path(), &mut guest, Module::Translate, &json!({"lines": {}})).unwrap();
    let id = "mod:create.jar\u{1f}block.create.cogwheel";
    guest.docs.insert(Module::Translate, json!({"lines": {id: {"ru": "Шестерня", "ok": true}}}));
    let out = local_ops(gd.path(), &mut guest, Module::Translate, "g", 1, ids()).unwrap();
    assert_eq!(out[0].path, format!("lines[{id}]"));
    let done = applied(host_receive(hd.path(), &mut host, out, "g", false, 2).unwrap());
    assert_eq!(done[0].label, "Добавлено: строка block.create.cogwheel");
    assert_eq!(host.docs[&Module::Translate]["lines"][id]["ru"], json!("Шестерня"));

    let mut g = guest.docs[&Module::Publish].clone();
    g["firstRun"]["overrides"]["key_key.ftbquests.quests"] = json!("key.keyboard.grave.accent");
    guest.docs.insert(Module::Publish, g);
    let out = local_ops(gd.path(), &mut guest, Module::Publish, "g", 3, ids()).unwrap();
    assert_eq!(out[0].path, "firstRun.overrides[key_key.ftbquests.quests]");
    let done = applied(host_receive(hd.path(), &mut host, out, "g", false, 4).unwrap());
    assert_eq!(host.docs[&Module::Publish]["firstRun"]["overrides"]["key_key.ftbquests.quests"], json!("key.keyboard.grave.accent"));
    assert!(done[0].label.starts_with("Проверка и выпуск: первое впечатление → отдельные настройки → key_key.ftbquests.quests"), "{}", done[0].label);
}

#[test]
fn deleted_object_edit_is_a_conflict_not_a_crash() {
    let (hd, mut host, gd, mut guest) = two_sides();
    let mut h = host.docs[&Module::Quests].clone();
    h["chapters"][0]["quests"].as_array_mut().unwrap().remove(1);
    host.docs.insert(Module::Quests, h);
    let mine = local_ops(hd.path(), &mut host, Module::Quests, "author", 1, ids()).unwrap();
    let done = applied(host_receive(hd.path(), &mut host, mine, "author", true, 2).unwrap());
    assert_eq!(done[0].label, "Удалено: квест «Мотыга»");
    let mut g = guest.docs[&Module::Quests].clone();
    g["chapters"][0]["quests"][1]["title"] = json!("Мотыга+");
    guest.docs.insert(Module::Quests, g);
    let theirs = local_ops(gd.path(), &mut guest, Module::Quests, "g", 3, ids()).unwrap();
    let Reply::Conflict { conflicts } = host_receive(hd.path(), &mut host, theirs, "g", false, 4).unwrap() else { panic!() };
    assert_eq!(conflicts[0].now, Value::Null);
    assert_eq!(conflicts[0].now_by.as_deref(), Some("author"));
}

#[test]
fn files_are_data_only() {
    use super::files::check;
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&64u32.to_be_bytes());
    png.extend_from_slice(&64u32.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0]);
    assert!(check(Module::Quests, "coin_1a2b.png", &png, false).is_ok());
    assert!(check(Module::Quests, "coin.png", b"MZ\x90\x00not a png at all..........", false).is_err(), "exe под видом png");
    assert!(check(Module::Quests, "../coin.png", &png, false).is_err());
    assert!(check(Module::Quests, "coin.jar", &png, false).is_err());
    assert!(check(Module::Recipes, "x.png", &png, false).is_err(), "в рецептах файлов нет");
    assert!(check(Module::Publish, "music.ogg", b"OggS\0\x02rest", false).is_ok());
    assert!(check(Module::Publish, "music.ogg", b"RIFFxxxxWAVE", false).is_err());

    let zip_with = |names: &[&str]| -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for n in names {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                std::io::Write::write_all(&mut z, b"x").unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    };
    let world = zip_with(&["world/level.dat", "world/region/r.0.0.mca"]);
    assert!(check(Module::World, "template.zip", &world, true).is_ok());
    assert!(check(Module::World, "template.zip", &world, false).is_err(), "карту присылает только хозяин");
    assert!(check(Module::World, "template.zip", &zip_with(&["world/level.dat", "mods/evil.jar"]), true).is_err());
    assert!(check(Module::World, "template.zip", &zip_with(&["world/datapacks/x/data/a.js"]), true).is_err());
    assert!(check(Module::World, "template.zip", &zip_with(&["../../evil.txt"]), true).is_err());
}

#[test]
fn journal_keeps_limit_and_author_lookup() {
    let d = tempfile::tempdir().unwrap();
    let mk = |seq: u64, p: &str, by: &str| Op { seq, by: by.into(), ..op(Module::Quests, p, json!(1), json!(2)) };
    append(d.path(), &[mk(1, "chapters[A].quests[B].title", "a"), mk(2, "chapters[A].quests[B]", "b")]).unwrap();
    let j = journal(d.path());
    assert_eq!(j.len(), 2);
    assert_eq!(last_author(&j, Module::Quests, "chapters[A].quests[B].title").as_deref(), Some("b"), "удаление квеста задевает его поля");
    assert_eq!(last_author(&j, Module::Quests, "chapters[A].quests[C].title"), None);
    assert_eq!(next_seq(d.path()), 3);
}

#[test]
fn translate_keys_fit_paths_and_come_back() {
    use super::adapters::{line_key, translate_changes, translate_doc};
    use crate::studio_translate::DuoLine;
    let plain = "ars_nouveau:book\u{1f}worn_notebook/entries/x.json#pages.0.text";
    assert_eq!(line_key(plain), plain, "обычный id — как есть");
    let odd = "src\u{1f}pages[0].text";
    let long = format!("src\u{1f}{}", "a".repeat(260));
    for id in [odd, long.as_str(), "~tilde"] {
        let k = line_key(id);
        assert!(k.starts_with('~') && k.len() == 33, "{id} → {k}");
        assert!(path::parse(&format!("lines[{k}].ru")).is_ok());
    }
    assert_ne!(line_key(odd), line_key(&long));
    // документ на ключах → правки на настоящих id; чужой ключ, которого у меня нет, отбрасывается
    let ids: BTreeMap<String, String> = [plain, odd].iter().map(|i| (line_key(i), i.to_string())).collect();
    let line = |ru: &str, ok: bool, o: &str| DuoLine { ru: ru.into(), ok, o: o.into() };
    let before = translate_doc([(plain.to_string(), line("Блокнот", false, "ai"))].into());
    assert_eq!(before["lines"][plain], json!({"ru": "Блокнот", "ok": false, "o": "ai"}));
    let doc = json!({"lines": {line_key(odd): {"ru": "Страница", "ok": true, "o": "manual"}, "~00000000000000000000000000000000": {"ru": "x"}}});
    let mut e = translate_changes(&before, &doc, &ids);
    e.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(e, vec![(plain.to_string(), None), (odd.to_string(), Some(line("Страница", true, "manual")))]);
    // пустой текст — убрать свою строку; ok без «o» — ручная правка
    let doc = json!({"lines": {plain: {"ru": "  ", "ok": true}, line_key(odd): {"ru": "Лист", "ok": true}}});
    let mut e = translate_changes(&before, &doc, &ids);
    e.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(e, vec![(plain.to_string(), None), (odd.to_string(), Some(line("Лист", true, "manual")))]);
}

#[test]
fn added_element_key_must_match_its_place() {
    let key = Module::Recipes.key();
    let mut doc = json!({"recipes": [{"name": "copper_pickaxe"}]});
    let p = path::parse("recipes[other]").unwrap();
    let err = path::put(&mut doc, &p, Some(json!({"name": "copper_pickaxe", "out": "x"})), key).unwrap_err();
    assert!(err.contains("не совпадает"), "{err}");
    assert_eq!(doc["recipes"].as_array().unwrap().len(), 1, "дубль не появился");
    path::put(&mut doc, &p, Some(json!({"out": "y"})), key).unwrap();
    assert_eq!(doc["recipes"][1]["name"], "other", "ключа нет — ставится из пути");
}

#[test]
fn first_world_reaches_friend_by_fields() {
    // мира у сборки не было: хозяин впервые сохранил — правки по полям, у друга тот же конфиг (тест 08.12)
    let (hd, gd) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut host = Mem::default();
    host.docs.insert(Module::World, Value::Null);
    let mut guest = Mem::default();
    begin(hd.path(), &mut host).unwrap();
    for (m, doc) in snapshot(&mut host).unwrap() {
        adopt(gd.path(), &mut guest, m, &doc).unwrap();
    }
    let cfg = json!({"mode": "structure", "source": {"kind": "ai", "reference": "m.nbt"}, "spawn": [6, 70, 73], "kit": []});
    host.docs.insert(Module::World, cfg.clone());
    let mine = local_ops(hd.path(), &mut host, Module::World, "author", 1, ids()).unwrap();
    assert_eq!(mine.len(), 4);
    assert!(mine.iter().all(|o| !o.path.is_empty() && o.k == "add"), "{mine:?}");
    let done = applied(host_receive(hd.path(), &mut host, mine, "author", true, 2).unwrap());
    guest_receive(gd.path(), &mut guest, &done).unwrap();
    assert_eq!(guest.docs[&Module::World], cfg);
}

#[test]
fn world_lists_by_key_and_old_configs_whole() {
    let key = Module::World.key();
    assert_eq!(key("edits"), Some("key"));
    assert_eq!(key("kit"), Some("key"));
    let a = json!({"kit": [{"key": "k1", "item": "minecraft:bread", "count": 4}, {"key": "k2", "item": "minecraft:torch", "count": 8}]});
    let mut b = a.clone();
    b["kit"][1]["count"] = json!(16);
    let ops = ops::diff(Module::World, &a, &b);
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].0, "kit[k2].count");
    // старый конфиг без ключей — список целиком
    let old = json!({"kit": [{"item": "minecraft:bread", "count": 4}]});
    let mut old2 = old.clone();
    old2["kit"][0]["count"] = json!(5);
    let ops = ops::diff(Module::World, &old, &old2);
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].0, "kit");
}

#[test]
fn whole_and_float_numbers_are_the_same_value() {
    // у хозяина конфиг мира с плавающей точкой, у гостя тот же документ прошёл через JS (тест на двух профилях, 08.12)
    let host = json!({"pitch": 0.0, "yaw": -180.0, "spawn": [6, 70, 73], "difficulty": "normal"});
    let guest = json!({"pitch": 0, "yaw": -180, "spawn": [12, 70, 73], "difficulty": "hard"});
    let d = ops::diff(Module::World, &json!({"pitch": 0, "yaw": -180, "spawn": [6, 70, 73], "difficulty": "normal"}), &guest);
    let paths: Vec<&str> = d.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(paths, ["difficulty", "spawn"]);
    let mut n = 0;
    let ops = ops::ops_from_diff(Module::World, "друг", 1, &json!({"pitch": 0, "yaw": -180, "spawn": [6, 70, 73], "difficulty": "normal"}), &guest, || {
        n += 1;
        format!("w{n}")
    });
    match ops::apply(&host, &ops, false) {
        ops::Outcome::Applied(done, doc) => {
            assert_eq!(done.len(), 2);
            assert_eq!(doc["difficulty"], "hard");
            assert_eq!(doc["spawn"], json!([12, 70, 73]));
        }
        o => panic!("ждали применения, а вышло {o:?}"),
    }
    assert!(ops::same(&json!(1.5), &json!(1.5)) && !ops::same(&json!(1), &json!(1.5)));
    assert!(!ops::same(&json!(u64::MAX), &json!(-1)));
}

#[test]
fn world_words_in_journal_like_in_panel() {
    let doc = json!({"difficulty": "normal", "spawn": [6, 70, 73]});
    let op = Op { v: 1, id: "w1".into(), by: "друг".into(), at: 1, seq: 0, m: Module::World, k: "set".into(), path: "difficulty".into(), before: json!("normal"), after: json!("hard"), label: String::new(), undoes: None };
    assert_eq!(ops::label(&op, &doc, &doc), "Мир и спавн: сложность «Нормальная» → «Сложная»");
    let op = Op { path: "spawn".into(), before: json!([6, 70, 73]), after: json!([12, 70, 73]), ..op };
    assert_eq!(ops::label(&op, &doc, &doc), "Мир и спавн: точка спавна 6, 70, 73 → 12, 70, 73");
}

#[test]
fn removed_recipes_are_a_set_not_one_list() {
    // оба убрали по рецепту одновременно: раньше конфликт «3 шт. / 3 шт.», и любой выбор терял чужое (08.12)
    let base = json!({"removed": ["ftbquests:book"], "target": ""});
    let mut mine = base.clone();
    mine["removed"] = json!(["ftbquests:book", "ftbquests:screen_1"]);
    let mut n = 0;
    let guest = ops::ops_from_diff(Module::Recipes, "друг", 1, &base, &mine, || {
        n += 1;
        format!("r{n}")
    });
    assert_eq!(guest.len(), 1);
    assert_eq!((guest[0].k.as_str(), guest[0].path.as_str()), ("add", "removed[ftbquests:screen_1]"));
    let mut host = base.clone();
    host["removed"] = json!(["ftbquests:book", "ftbquests:screen_3"]);
    let doc = match ops::apply(&host, &guest, false) {
        ops::Outcome::Applied(done, doc) => {
            assert_eq!(done.len(), 1);
            doc
        }
        o => panic!("ждали применения, а вышло {o:?}"),
    };
    assert_eq!(doc["removed"], json!(["ftbquests:book", "ftbquests:screen_3", "ftbquests:screen_1"]));
    assert_eq!(ops::label(&guest[0], &host, &doc), "Рецепты: убран «ftbquests:screen_1»");
    // вернуть рецепт — отдельная правка, «убрали оба один и тот же» — уже применено, не конфликт
    let mut back = doc.clone();
    back["removed"] = json!(["ftbquests:screen_3", "ftbquests:screen_1"]);
    let d = ops::diff(Module::Recipes, &doc, &back);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].0, "removed[ftbquests:book]");
    assert!(matches!(ops::apply(&doc, &guest, false), ops::Outcome::Applied(ref done, _) if done.is_empty()));
    // элемент не совпадает с ключом в пути — отказ
    let bad = Op { path: "removed[a:b]".into(), after: json!("c:d"), ..guest[0].clone() };
    assert!(matches!(ops::apply(&host, &[bad], false), ops::Outcome::Rejected(_)));
}
