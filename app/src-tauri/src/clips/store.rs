//! Галерея «Моменты» на диске: `<хранилище игр>/moments/<id>/` (переезжает вместе с библиотекой).
//! Мод пишет моменты в `<сборка>/vorda-clips/<id>/`; лаунчер переносит их к себе (импорт), чтобы сборки
//! не пухли, и держит общий лимит места. Ничего не уходит в сеть.
use super::moment::{self, Moment};
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const META: &str = "meta.json";
const MOMENT: &str = "moment.json";
pub const OUTPUT: &str = "vorda-clip.mp4";
const SEGMENT_LIMIT: u64 = 64 * 1024 * 1024;
const MOMENT_LIMIT: u64 = 512 * 1024 * 1024;
const DAY_MS: u64 = 24 * 3600 * 1000;
/// Сырой момент без ролика живёт 30 дней (избранное — пока игрок сам не удалит).
pub const RAW_DAYS: u64 = 30;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rendered {
    pub at: String,
    pub bytes: u64,
    pub seconds: f32,
    pub caption: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// Сборка, из которой пришёл момент.
    #[serde(default)]
    pub pack: String,
    #[serde(default)]
    pub imported: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub rendered: Option<Rendered>,
}

/// Карточка для интерфейса.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub caption: String,
    pub at: String,
    pub pack: String,
    pub pinned: bool,
    pub bytes: u64,
    /// Длина записи, с.
    pub seconds: f32,
    pub has_raw: bool,
    pub has_thumb: bool,
    pub rendered: Option<Rendered>,
    pub minecraft: String,
}

pub struct Store {
    pub root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn dir(&self, id: &str) -> Res<PathBuf> {
        if !moment::valid_id(id) {
            return Err("Неверный id момента.".into());
        }
        let dir = self.root.join(id);
        if !util::real_dir(&dir) {
            return Err("Момент не найден — возможно, его удалили.".into());
        }
        Ok(dir)
    }

    pub fn moment(&self, id: &str) -> Res<Moment> {
        let bytes = util::read_limited(&self.dir(id)?.join(MOMENT), 1024 * 1024)?.ok_or("У момента нет описания.")?;
        Moment::parse(&bytes)
    }

    pub fn meta(&self, id: &str) -> Meta {
        self.dir(id).ok().and_then(|d| util::read_json::<Meta>(&d.join(META), 64 * 1024).ok().flatten()).unwrap_or_default()
    }

    pub fn save_meta(&self, id: &str, meta: &Meta) -> Res<()> {
        util::write_json(&self.dir(id)?.join(META), meta)
    }

    /// Переносит готовые моменты из папок `vorda-clips` всех сборок. Возвращает число перенесённых.
    /// Готовый = есть `moment.json` (мод пишет его последним). Битые моменты остаются на месте — их видно в логе мода.
    pub fn import(&self, instances: &Path) -> usize {
        let Ok(packs) = fs::read_dir(instances) else { return 0 };
        let mut count = 0;
        for pack in packs.flatten() {
            let slug = pack.file_name().to_string_lossy().into_owned();
            let clips = pack.path().join("vorda-clips");
            if !util::valid_slug(&slug) || !util::real_dir(&clips) {
                continue;
            }
            let Ok(list) = fs::read_dir(&clips) else { continue };
            for entry in list.flatten() {
                let id = entry.file_name().to_string_lossy().into_owned();
                if !moment::valid_id(&id) || !util::real_dir(&entry.path()) {
                    continue; // .buffer (кольцо мода) и чужие папки не трогаем
                }
                if self.import_one(&entry.path(), &id, &slug).is_ok() {
                    count += 1;
                }
            }
        }
        count
    }

    fn import_one(&self, from: &Path, id: &str, slug: &str) -> Res<()> {
        let bytes = util::read_limited(&from.join(MOMENT), 1024 * 1024)?.ok_or("нет moment.json")?;
        let m = Moment::parse(&bytes)?;
        if m.id != id {
            return Err("id не совпадает с папкой".into());
        }
        let mut total = 0;
        for f in &m.video.files {
            let p = from.join(f);
            let len = fs::symlink_metadata(&p).ok().filter(|md| md.is_file()).map(|md| md.len()).ok_or("нет сегмента")?;
            if len > SEGMENT_LIMIT {
                return Err("сегмент слишком большой".into());
            }
            total += len;
        }
        if total > MOMENT_LIMIT {
            return Err("момент слишком большой".into());
        }
        let to = self.root.join(id);
        if to.exists() {
            return Err("уже есть".into());
        }
        let temp = self.root.join(format!(".import-{id}"));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(&temp).map_err(|_| "Нет доступа к папке моментов.")?;
        let copied = (|| -> Res<()> {
            for f in &m.video.files {
                // rename дешевле, но сборка может быть на другом диске — тогда копия.
                if fs::rename(from.join(f), temp.join(f)).is_err() {
                    fs::copy(from.join(f), temp.join(f)).map_err(|_| "Не удалось перенести запись.")?;
                }
            }
            util::write_json(&temp.join(MOMENT), &m)?;
            util::write_json(&temp.join(META), &Meta { pack: slug.into(), imported: util::iso_now(), ..Default::default() })?;
            fs::write(temp.join("list.txt"), super::edit::concat_list(&m.video.files)).map_err(|_| "Не удалось записать список сегментов.")?;
            fs::rename(&temp, &to).map_err(|_| "Не удалось сохранить момент.".into())
        })();
        if copied.is_err() {
            let _ = fs::remove_dir_all(&temp);
            return copied;
        }
        let _ = fs::remove_dir_all(from);
        Ok(())
    }

    pub fn list(&self) -> Vec<Item> {
        let Ok(dirs) = fs::read_dir(&self.root) else { return Vec::new() };
        let mut items: Vec<Item> = dirs
            .flatten()
            .filter_map(|e| {
                let id = e.file_name().to_string_lossy().into_owned();
                let m = self.moment(&id).ok()?;
                let meta = self.meta(&id);
                let dir = e.path();
                let rendered = meta.rendered.filter(|_| util::real_file(&dir.join(OUTPUT)));
                Some(Item {
                    caption: rendered.as_ref().map(|r| r.caption.clone()).unwrap_or_else(|| moment::caption(&m)),
                    kind: m.kind.clone(),
                    at: m.at.clone(),
                    pack: meta.pack,
                    pinned: meta.pinned,
                    bytes: util::dir_size(&dir),
                    seconds: m.video.duration,
                    has_raw: m.video.files.iter().all(|f| util::real_file(&dir.join(f))),
                    has_thumb: util::real_file(&dir.join("thumb.jpg")),
                    rendered,
                    minecraft: m.minecraft,
                    id,
                })
            })
            .collect();
        items.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
        items
    }

    pub fn delete(&self, id: &str) -> Res<()> {
        fs::remove_dir_all(self.dir(id)?).map_err(|_| "Не удалось удалить момент. Закрой плеер с этим роликом и попробуй снова.".into())
    }

    pub fn pin(&self, id: &str, pinned: bool) -> Res<()> {
        let mut meta = self.meta(id);
        meta.pinned = pinned;
        self.save_meta(id, &meta)
    }

    /// Держит лимит места и срок хранения. Удаляет: сырые моменты без ролика старше 30 дней, затем самые старые
    /// неизбранные, пока всё не влезет в лимит. Возвращает id удалённых.
    pub fn enforce(&self, limit_bytes: u64, now_ms: u64) -> Vec<String> {
        let mut removed = Vec::new();
        let mut items = self.list();
        items.retain(|it| {
            let old = util::ms_from_iso(&it.at).is_some_and(|at| now_ms.saturating_sub(at) > RAW_DAYS * DAY_MS);
            if old && !it.pinned && it.rendered.is_none() && self.delete(&it.id).is_ok() {
                removed.push(it.id.clone());
                return false;
            }
            true
        });
        let mut total: u64 = items.iter().map(|i| i.bytes).sum();
        // list() — от новых к старым: удаляем с конца.
        for it in items.iter().rev() {
            if total <= limit_bytes {
                break;
            }
            if !it.pinned && self.delete(&it.id).is_ok() {
                total = total.saturating_sub(it.bytes);
                removed.push(it.id.clone());
            }
        }
        removed
    }

    pub fn used(&self) -> u64 {
        util::dir_size(&self.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::moment::sample;

    /// Сборка с модом, который «записал» момент.
    fn write_moment(instances: &Path, slug: &str, id: &str, at: &str, seg_bytes: usize) {
        let dir = instances.join(slug).join("vorda-clips").join(id);
        fs::create_dir_all(&dir).unwrap();
        let mut m = sample();
        m.id = id.into();
        m.at = at.into();
        m.video.files = vec!["seg_000.ts".into(), "seg_001.ts".into()];
        m.video.duration = 4.0;
        m.video.event = 3.0;
        for f in &m.video.files {
            fs::write(dir.join(f), vec![7u8; seg_bytes]).unwrap();
        }
        fs::write(dir.join(MOMENT), serde_json::to_vec(&m).unwrap()).unwrap();
    }

    #[test]
    fn import_moves_finished_moments_and_skips_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let inst = tmp.path().join("instances");
        write_moment(&inst, "pack-a", "20261120-100000-boss", "2026-11-20T10:00:00Z", 100);
        write_moment(&inst, "pack-b", "20261120-110000-find", "2026-11-20T11:00:00Z", 100);
        // Кольцо мода и недописанный момент (без moment.json) — не трогаем.
        fs::create_dir_all(inst.join("pack-a/vorda-clips/.buffer")).unwrap();
        fs::create_dir_all(inst.join("pack-a/vorda-clips/20261120-120000-death")).unwrap();
        // Момент, который ссылается на отсутствующий сегмент.
        write_moment(&inst, "pack-a", "20261120-130000-manual", "2026-11-20T13:00:00Z", 10);
        fs::remove_file(inst.join("pack-a/vorda-clips/20261120-130000-manual/seg_001.ts")).unwrap();

        let store = Store::new(tmp.path().join("moments"));
        assert_eq!(store.import(&inst), 2);
        assert!(!inst.join("pack-a/vorda-clips/20261120-100000-boss").exists());
        assert!(inst.join("pack-a/vorda-clips/.buffer").exists());
        assert!(inst.join("pack-a/vorda-clips/20261120-120000-death").exists());
        assert!(inst.join("pack-a/vorda-clips/20261120-130000-manual").exists());
        let items = store.list();
        assert_eq!(items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["20261120-110000-find", "20261120-100000-boss"]);
        assert_eq!(items[1].pack, "pack-a");
        assert_eq!(items[1].caption, "Победил Вардена за 1:24");
        assert!(items[1].has_raw && !items[1].has_thumb && items[1].rendered.is_none());
        assert!(store.dir(&items[0].id).unwrap().join("list.txt").exists());
        // Повторный импорт ничего не делает.
        assert_eq!(store.import(&inst), 0);
    }

    #[test]
    fn hostile_ids_never_escape_the_store() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().join("moments"));
        for id in ["..", "../x", "a\\b", ""] {
            assert!(store.dir(id).is_err());
            assert!(store.delete(id).is_err());
        }
    }

    #[test]
    fn limit_keeps_pinned_and_new_and_drops_old_raw() {
        let tmp = tempfile::tempdir().unwrap();
        let inst = tmp.path().join("instances");
        write_moment(&inst, "p", "a-old-raw", "2026-09-01T10:00:00Z", 1000);
        write_moment(&inst, "p", "b-old-pinned", "2026-09-02T10:00:00Z", 1000);
        write_moment(&inst, "p", "c-mid", "2026-11-18T10:00:00Z", 1000);
        write_moment(&inst, "p", "d-new", "2026-11-20T10:00:00Z", 1000);
        let store = Store::new(tmp.path().join("moments"));
        assert_eq!(store.import(&inst), 4);
        store.pin("b-old-pinned", true).unwrap();
        let now = util::ms_from_iso("2026-11-20T12:00:00Z").unwrap();
        // Лимит большой: уходит только сырой старше 30 дней.
        assert_eq!(store.enforce(u64::MAX, now), vec!["a-old-raw"]);
        // Лимит на ~2 момента: уходит самый старый неизбранный.
        let one = store.list()[0].bytes;
        assert_eq!(store.enforce(one * 2 + 10, now), vec!["c-mid"]);
        let left: Vec<String> = store.list().into_iter().map(|i| i.id).collect();
        assert_eq!(left, ["d-new", "b-old-pinned"]);
        // Даже нулевой лимит не трогает избранное.
        store.enforce(0, now);
        assert_eq!(store.list().len(), 1);
    }
}
