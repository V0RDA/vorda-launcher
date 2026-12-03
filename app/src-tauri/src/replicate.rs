//! Сборка друга «один в один» — как в лаунчере 1.x (`game/replicate.cjs`), 30.11 (владелец: «сделай, чтобы работало
//! так же, как в первом»). Гость ставит не «те же проекты свежих версий», а ровно те jar, что у хозяина:
//!   1) Modrinth — по SHA-1 файла (`/v2/version_files`), проект хозяину знать не нужно;
//!   2) CurseForge — по id файла и по отпечатку CurseForge (`cfp`, MurmurHash2 без пробельных байт) через сайт
//!      (`/api/cf/files`, `/api/cf/fingerprints`): так находятся моды, которых нет на Modrinth (FTB и т. п.).
//! Каждый файл сверяется по SHA-1 и кладётся под именем хозяина. Чего нет нигде — списком (гость увидит какие).
use crate::net;
use crate::util::{self, Cancel, Res};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SITE_API: &str = "https://playvorda.ru/api";
const MR_API: &str = "https://api.modrinth.com/v2";

#[derive(Clone, Debug, Deserialize)]
pub struct RecipeFile {
    pub path: String,
    pub sha1: String,
    #[serde(default)]
    pub cfp: Option<u64>,
    #[serde(default, rename = "fileId")]
    pub file_id: Option<u64>,
}

/// Отпечаток файла CurseForge: MurmurHash2 (seed 1) по байтам без 9, 10, 13 и 32.
pub fn cf_fingerprint(bytes: &[u8]) -> u32 {
    let b: Vec<u8> = bytes.iter().copied().filter(|c| !matches!(c, 9 | 10 | 13 | 32)).collect();
    murmur2(&b, 1)
}

fn murmur2(b: &[u8], seed: u32) -> u32 {
    const M: u32 = 0x5bd1_e995;
    let n = b.len();
    let mut h: u32 = seed ^ (n as u32);
    let mut i = 0;
    while n - i >= 4 {
        let mut k = u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        k = k.wrapping_mul(M);
        k ^= k >> 24;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M) ^ k;
        i += 4;
    }
    match n - i {
        3 => {
            h ^= (b[i + 2] as u32) << 16;
            h ^= (b[i + 1] as u32) << 8;
            h ^= b[i] as u32;
            h = h.wrapping_mul(M);
        }
        2 => {
            h ^= (b[i + 1] as u32) << 8;
            h ^= b[i] as u32;
            h = h.wrapping_mul(M);
        }
        1 => {
            h ^= b[i] as u32;
            h = h.wrapping_mul(M);
        }
        _ => {}
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^= h >> 15;
    h
}

/// Файлы рецепта, которые можно ставить: `mods/<имя>.jar` и SHA-1.
pub fn files_of(recipe: &Value) -> Vec<RecipeFile> {
    let list: Vec<RecipeFile> = recipe.get("files").cloned().and_then(|f| serde_json::from_value(f).ok()).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    list.into_iter()
        .filter(|f| file_name(&f.path).is_some() && f.sha1.len() == 40 && f.sha1.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|mut f| {
            f.sha1 = f.sha1.to_ascii_lowercase();
            f
        })
        .filter(|f| seen.insert(f.sha1.clone()))
        .take(400)
        .collect()
}

/// «mods/x.jar» → «x.jar» (только один уровень, только .jar, без особых символов).
pub fn file_name(path: &str) -> Option<String> {
    let name = path.strip_prefix("mods/")?;
    (name.to_ascii_lowercase().ends_with(".jar") && name.len() <= 140 && util::valid_file_name(name) && !name.contains(['/', '\\'])).then(|| name.to_string())
}

async fn get_json(url: &str) -> Option<Value> {
    let r = net::client().get(url).timeout(std::time::Duration::from_secs(40)).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    r.json().await.ok()
}

fn cf_url_ok(u: &str) -> bool {
    url::Url::parse(u).ok().and_then(|u| u.host_str().map(str::to_string)).is_some_and(|h| h.ends_with("forgecdn.net") || h.ends_with(".curseforge.com"))
}

/// SHA-1 → адрес скачивания: Modrinth по хэшу, затем CurseForge по id файла и по отпечатку.
pub async fn locate(files: &[RecipeFile]) -> HashMap<String, String> {
    let mut urls: HashMap<String, String> = HashMap::new();
    let hashes: Vec<&str> = files.iter().map(|f| f.sha1.as_str()).collect();
    for chunk in hashes.chunks(100) {
        let req = net::client().post(format!("{MR_API}/version_files")).json(&json!({"hashes": chunk, "algorithm": "sha1"})).timeout(std::time::Duration::from_secs(40));
        let Ok(resp) = req.send().await else { continue };
        if !resp.status().is_success() {
            continue;
        }
        let data: Value = resp.json().await.unwrap_or_default();
        for (hash, version) in data.as_object().into_iter().flatten() {
            let hit = version["files"].as_array().into_iter().flatten().find(|f| f["hashes"]["sha1"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(hash)));
            if let Some(u) = hit.and_then(|f| f["url"].as_str()).filter(|u| u.starts_with("https://cdn.modrinth.com/")) {
                urls.insert(hash.to_ascii_lowercase(), u.to_string());
            }
        }
    }
    // файл CurseForge подходит, только если его SHA-1 тот же, что у хозяина
    let take = |sha1: &str, x: &Value| -> Option<String> {
        let same = x["sha1"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(sha1));
        x["downloadUrl"].as_str().filter(|u| same && cf_url_ok(u)).map(str::to_string)
    };
    let by_id: Vec<&RecipeFile> = files.iter().filter(|f| !urls.contains_key(&f.sha1) && f.file_id.is_some()).collect();
    for part in by_id.chunks(200) {
        let ids = part.iter().filter_map(|f| f.file_id).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        if let Some(r) = get_json(&format!("{SITE_API}/cf/files?ids={ids}")).await {
            for f in part {
                if let Some(u) = r["files"].as_array().into_iter().flatten().find(|x| x["id"].as_u64() == f.file_id).and_then(|x| take(&f.sha1, x)) {
                    urls.insert(f.sha1.clone(), u);
                }
            }
        }
    }
    let by_print: Vec<&RecipeFile> = files.iter().filter(|f| !urls.contains_key(&f.sha1) && f.cfp.is_some()).collect();
    for part in by_print.chunks(200) {
        let fps = part.iter().filter_map(|f| f.cfp).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        if let Some(r) = get_json(&format!("{SITE_API}/cf/fingerprints?fp={fps}")).await {
            for f in part {
                if let Some(u) = r["files"].as_array().into_iter().flatten().find_map(|x| take(&f.sha1, x)) {
                    urls.insert(f.sha1.clone(), u);
                }
            }
        }
    }
    urls
}

/// Свои служебные jar лаунчера: в рецепт не идут и при сверке/синхронизации не трогаются.
pub fn ours(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l == "vorda-nexus.jar" || l.starts_with("vorda-link") || l.starts_with("vorda-boost-") || l.starts_with("vorda-genesis")
        // OptiFine с optifine.net: в рецепт не идёт (его нельзя раздавать, а друг включит его сам)
        || l.starts_with("optifine_")
}

/// SHA-1 включённых модов сборки (без служебных), отсортировано. Кэш по (путь, размер, время): сборки на сотни
/// модов не пересчитываются при каждом входе к другу.
pub fn mods_sha1(dir: &Path) -> Vec<String> {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (u64, u128, String)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir.join("mods")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.to_ascii_lowercase().ends_with(".jar") || ours(&name) {
            continue;
        }
        let path = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let stamp = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
        let hit = cache.lock().ok().and_then(|c| c.get(&path).filter(|(l, m, _)| *l == meta.len() && *m == stamp).map(|(_, _, h)| h.clone()));
        let sha = match hit {
            Some(h) => h,
            None => {
                let Some(h) = util::sha1_file(&path) else { continue };
                if let Ok(mut c) = cache.lock() {
                    c.insert(path.clone(), (meta.len(), stamp, h.clone()));
                }
                h
            }
        };
        out.push(sha);
    }
    out.sort();
    out.dedup();
    out
}

/// Ход копирования: (сделано, всего, текущий файл).
pub type Progress = Arc<dyn Fn(usize, usize, &str) + Send + Sync>;

/// Ставит в `mods/` сборки ровно файлы хозяина. Возвращает (поставлено, не найдено — имена).
pub async fn replicate(dir: &Path, files: &[RecipeFile], cancel: &Cancel, progress: Progress) -> Res<(Vec<String>, Vec<String>)> {
    replicate_with(dir, files, false, cancel, progress).await
}

/// `prune` — своя копия сборки друга: моды, которых у хозяина больше нет, убираются (служебные jar лаунчера остаются).
/// Так копия, собранная вчера, сегодня снова совпадает с его сборкой байт в байт.
pub async fn replicate_with(dir: &Path, files: &[RecipeFile], prune: bool, cancel: &Cancel, progress: Progress) -> Res<(Vec<String>, Vec<String>)> {
    let mods = dir.join("mods");
    std::fs::create_dir_all(&mods).map_err(|_| "Папка модов сборки недоступна.")?;
    if prune {
        let keep: std::collections::HashSet<&str> = files.iter().map(|f| f.sha1.as_str()).collect();
        for e in std::fs::read_dir(&mods).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.to_ascii_lowercase().ends_with(".jar") || ours(&name) {
                continue;
            }
            if util::sha1_file(&e.path()).is_some_and(|h| !keep.contains(h.as_str())) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    // уже стоит тот же файл — не качаем
    let present: std::collections::HashSet<String> = std::fs::read_dir(&mods)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".jar"))
        .filter_map(|e| util::sha1_file(&e.path()))
        .collect();
    let todo: Vec<&RecipeFile> = files.iter().filter(|f| !present.contains(&f.sha1)).collect();
    let total = files.len();
    progress(total - todo.len(), total, "Ищем файлы модов на Modrinth и CurseForge");
    let owned: Vec<RecipeFile> = todo.iter().map(|f| (*f).clone()).collect();
    let urls = locate(&owned).await;
    if cancel.is_canceled() {
        return Err(util::CANCELED.into());
    }
    let staging = dir.join(".vorda").join(format!("staging-replicate-{}", util::time_ms()));
    std::fs::create_dir_all(&staging).map_err(|_| "Не удалось подготовить загрузку.")?;
    let mut items = Vec::new();
    let mut missing = Vec::new();
    let mut names = Vec::new();
    for f in &todo {
        let name = file_name(&f.path).unwrap_or_default();
        match urls.get(&f.sha1) {
            Some(u) => {
                let dest = staging.join(&name);
                items.push(net::Item { urls: vec![u.clone()], dest: dest.clone(), expect: net::Expect::sha1(&f.sha1), label: name.clone() });
                names.push((name, dest));
            }
            None => missing.push(name),
        }
    }
    let base = total - todo.len();
    let p2 = Arc::clone(&progress);
    let result = net::download_all(items, 4, cancel, Arc::new(move |done, all, _, label| p2(base + done, base + all.max(done), label))).await;
    let mut placed = Vec::new();
    if result.is_ok() || !names.is_empty() {
        let ready: Vec<PathBuf> = names.iter().filter(|(_, p)| p.is_file()).map(|(_, p)| p.clone()).collect();
        for (n, p) in &names {
            if !p.is_file() {
                missing.push(n.clone());
            }
        }
        // Файлы хозяина кладутся как есть (SHA-1 уже сверен), как в 1.x: проверка «похоже ли на мод» здесь лишняя —
        // у хозяина этот jar работает (KotlinForForge «-all» она, например, отвергала).
        for p in &ready {
            let name = p.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            let to = mods.join(&name);
            if std::fs::rename(p, &to).is_err() && std::fs::copy(p, &to).is_err() {
                missing.push(name.to_string_lossy().into_owned());
            }
        }
        placed = names.iter().filter(|(n, _)| !missing.contains(n)).map(|(n, _)| n.clone()).collect();
    }
    let _ = std::fs::remove_dir_all(&staging);
    if let Err(e) = result {
        if cancel.is_canceled() {
            return Err(e);
        }
    }
    progress(total, total, "");
    Ok((placed, missing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_matches_the_old_launcher() {
        // значения из функции 1.x (game/replicate.cjs) на тех же байтах
        assert_eq!(cf_fingerprint(b"Hello VORDA\tLink 123\n"), 2382301939);
        assert_eq!(cf_fingerprint(b"abc"), 1621425345);
        assert_eq!(cf_fingerprint(b""), 1540447798);
    }

    #[test]
    fn recipe_files_are_checked() {
        let r = json!({"files": [
            {"path": "mods/ftb-library-forge-2001.2.13.jar", "sha1": "A".repeat(40), "cfp": 123},
            {"path": "mods/../evil.jar", "sha1": "b".repeat(40)},
            {"path": "mods/x.txt", "sha1": "c".repeat(40)},
            {"path": "mods/dup.jar", "sha1": "a".repeat(40)},
            {"path": "mods/short.jar", "sha1": "abc"}
        ]});
        let f = files_of(&r);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].sha1, "a".repeat(40));
        assert_eq!(f[0].cfp, Some(123));
        assert_eq!(file_name("mods/Krypton Reno-forge-1.20.1.jar").as_deref(), Some("Krypton Reno-forge-1.20.1.jar"));
    }

    /// Полный круг, как у игроков: рецепт хозяина (новый invite_recipe, с отпечатками CurseForge) → копия у гостя →
    /// те же файлы байт в байт. `VORDA_HOST_PACK=папка VORDA_GUEST_PACK=папка cargo test --lib replicate_round -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn replicate_round() {
        let host = PathBuf::from(std::env::var("VORDA_HOST_PACK").unwrap());
        let guest = PathBuf::from(std::env::var("VORDA_GUEST_PACK").unwrap());
        std::fs::write(host.join("vorda-instance.json"), r#"{"name":"Create Мастерская","minecraft":"1.20.1","loader":"forge-47.4.28","catalogId":"local-create-masterskaya"}"#).unwrap();
        let recipe = crate::invite_recipe(host.clone()).await.unwrap().expect("рецепт");
        let files = files_of(&recipe);
        let with_cfp = files.iter().filter(|f| f.cfp.is_some()).count();
        println!("рецепт: {} файлов, с отпечатком CurseForge {}", files.len(), with_cfp);
        let _ = std::fs::remove_dir_all(&guest);
        std::fs::create_dir_all(&guest).unwrap();
        let (ok, missing) = replicate(&guest, &files, &Cancel::new(), Arc::new(|_, _, _| {})).await.unwrap();
        println!("у гостя поставлено {}, не найдено {:?}", ok.len(), missing);
        let set = |d: &Path| -> std::collections::BTreeSet<(String, String)> {
            std::fs::read_dir(d.join("mods")).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), util::sha1_file(&e.path()).unwrap())).collect()
        };
        assert_eq!(set(&host), set(&guest), "у гостя ровно те же файлы, что у хозяина");
        assert!(missing.is_empty());
        println!("совпадает байт в байт: {} модов", set(&guest).len());
    }

    /// Живая проверка на настоящем рецепте (сборка владельца «Create Мастерская», 51 мод, 3 из них только на CurseForge):
    /// `VORDA_RECIPE=файл.json cargo test --lib replicate_live -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn replicate_live() {
        let recipe: Value = serde_json::from_slice(&std::fs::read(std::env::var("VORDA_RECIPE").unwrap()).unwrap()).unwrap();
        let files = files_of(&recipe);
        let urls = locate(&files).await;
        let miss: Vec<_> = files.iter().filter(|f| !urls.contains_key(&f.sha1)).map(|f| f.path.clone()).collect();
        println!("найдено {} из {}; нет: {miss:?}", urls.len(), files.len());
        if let Ok(dir) = std::env::var("VORDA_REPLICATE_DIR") {
            let (ok, missing) = replicate(Path::new(&dir), &files, &Cancel::new(), Arc::new(|d, t, l| eprintln!("{d}/{t} {l}"))).await.unwrap();
            println!("поставлено {}, нет {:?}", ok.len(), missing);
        }
    }
}
