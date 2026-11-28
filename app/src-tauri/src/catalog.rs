//! Каталог сборок (BRIDGE §4): загрузка `catalog.json` с сайта, кэш на диске, поиск, фильтры,
//! сортировка, страницы по 48, эффект карточки и оценка «потянет ли ПК».
use crate::net;
use crate::util::{self, Res};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

pub const PAGE: usize = 48;
const URL: &str = "https://playvorda.ru/library/catalog.json";
const MAX_BYTES: usize = 48 * 1024 * 1024;
/// Свежая копия скачивается не чаще раза в 6 часов (ТЗ §2: никаких частых опросов).
const REFRESH_MS: u64 = 6 * 3600 * 1000;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RawPack {
    id: String,
    name: String,
    description: String,
    playstyle: Option<String>,
    genres: Vec<String>,
    tags: Vec<String>,
    versions: Vec<String>,
    loaders: Vec<String>,
    author: String,
    image: Option<String>,
    thumbnail: Option<String>,
    order: Option<f64>,
    availability: Option<String>,
    mods: Vec<String>,
    mod_evidence: Option<String>,
    manifest_verified: Option<bool>,
    cf_id: Option<u64>,
    mr_id: Option<String>,
    compat: Option<Compat>,
    pack_version: Option<String>,
    release_id: Option<String>,
    distribution: Option<String>,
    translation: Option<String>,
    pack_url: Option<String>,
    bundle_sha256: Option<String>,
    bundle_bytes: Option<u64>,
    mod_count: Option<u32>,
    featured: Option<bool>,
    localization: Option<Value>,
    effect: Option<String>,
    /// Память по реальному запуску (заполняет сессия «Сборки»): рекомендуемая и минимальная, МБ.
    recommended_memory_mb: Option<u32>,
    min_memory_mb: Option<u32>,
    /// Сборка для телефона (читает лаунчер Android). Только для телефона — на ПК её нечем ставить.
    mobile: Option<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Compat {
    downloads: Option<u64>,
    updated: Option<String>,
    allow_distribution: Option<bool>,
}

#[derive(Deserialize)]
struct RawCatalog {
    packs: Vec<RawPack>,
}

/// Запись каталога после разбора (с готовым текстом для поиска).
#[derive(Clone, Debug)]
pub struct Entry {
    raw: RawPack,
    search: String,
    name_key: String,
    loader: Option<String>,
    ru: bool,
    effect: &'static str,
    need_mb: u32,
    install: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub name: String,
    pub phrase: String,
    pub cover: String,
    pub minecraft: Option<String>,
    pub versions: Vec<String>,
    pub loader: Option<String>,
    pub mod_count: Option<u32>,
    pub ru: bool,
    pub themes: Vec<String>,
    pub effect: &'static str,
    pub fit: &'static str,
    pub need_ram_mb: u32,
    /// Минимум памяти по реальному запуску, если сессия «Сборки» его указала.
    pub min_ram_mb: Option<u32>,
    pub install: &'static str,
    pub installed: Option<String>,
    pub featured: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FitDetails {
    pub ram_mb: u64,
    pub max_heap_mb: u64,
    pub cpu_threads: usize,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackDetail {
    #[serde(flatten)]
    pub card: Card,
    pub description: String,
    pub author: String,
    pub image: String,
    pub gallery: Vec<String>,
    pub mods: Vec<String>,
    pub mods_verified: bool,
    pub cf_id: Option<u64>,
    pub mr_id: Option<String>,
    pub pack_version: Option<String>,
    pub release_id: Option<String>,
    pub downloads: Option<u64>,
    pub updated: Option<String>,
    pub allow_distribution: bool,
    pub fit_details: FitDetails,
    pub translation: Option<String>,
}

/// Сведения для установки сборки VORDA из каталога.
#[derive(Clone, Debug)]
pub struct VordaBundle {
    pub id: String,
    pub name: String,
    pub pack_url: String,
    pub sha256: String,
    pub bytes: u64,
    pub release_id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub text: Option<String>,
    pub themes: Vec<String>,
    pub minecraft: Option<String>,
    pub loader: Option<String>,
    pub fits_pc: bool,
    pub ru: bool,
    pub installable: bool,
    pub friends: Vec<String>,
    pub sort: Option<String>,
    pub page: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub items: Vec<Card>,
    pub total: usize,
    pub page: usize,
    pub pages: usize,
    pub facets: Facets,
    pub took_ms: u64,
}

#[derive(Debug, Default, Serialize)]
pub struct Facets {
    pub themes: BTreeMap<String, usize>,
    pub versions: Vec<(String, usize)>,
    pub loaders: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub count: usize,
    pub updated_at: Option<String>,
    pub source: &'static str,
    pub refreshing: bool,
    pub error: Option<String>,
}

/// Железо, под которое оцениваем «потянет ли».
#[derive(Clone, Copy, Debug)]
pub struct Machine {
    pub ram_mb: u64,
    pub threads: usize,
}

impl Machine {
    pub fn max_heap(self) -> u64 {
        self.ram_mb.saturating_sub(2048).max(1024)
    }
}

#[derive(Default)]
struct Meta {
    fetched_at: u64,
    etag: Option<String>,
}

pub struct Catalog {
    dir: PathBuf,
    entries: RwLock<Arc<Vec<Entry>>>,
    state: Mutex<(Meta, &'static str, bool, Option<String>)>,
}

/// Одна фраза ≤ 90 знаков: «что делаешь в игре». Режем по границе слова, без многоточий посреди слова.
pub fn phrase(raw_playstyle: Option<&str>, description: &str) -> String {
    let source = raw_playstyle.filter(|p| !p.trim().is_empty()).unwrap_or(description);
    let first = source.split_inclusive(['.', '!', '?']).next().unwrap_or(source).trim();
    // «RLCraft: приключенческое…» — убираем повтор названия перед двоеточием.
    let first = first.split_once(": ").filter(|(head, _)| head.chars().count() <= 40).map(|(_, tail)| tail).unwrap_or(first);
    let mut text = util::clean_text(first, 400);
    if let Some(head) = text.chars().next() {
        text = head.to_uppercase().collect::<String>() + &text[head.len_utf8()..];
    }
    if text.chars().count() <= 90 {
        return text;
    }
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.chars().count() + word.chars().count() + 1 > 89 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    format!("{}…", out.trim_end_matches([',', ';', ':', '—', '-', ' ']))
}

fn normalize(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
}

/// Эффект карточки по жанру, если каталог его не задал.
pub fn effect_for(explicit: Option<&str>, genres: &[String]) -> &'static str {
    const ALL: &[&str] = &["embers", "snow", "leaves", "sparks", "bubbles", "stars", "aurora", "none"];
    if let Some(found) = explicit.and_then(|e| ALL.iter().find(|a| **a == e)) {
        return found;
    }
    for (genre, effect) in [
        ("technology", "sparks"),
        ("horror", "embers"),
        ("skyblock", "aurora"),
        ("pokemon", "bubbles"),
        ("rpg", "stars"),
        ("cozy", "snow"),
        ("survival", "leaves"),
    ] {
        if genres.iter().any(|g| g == genre) {
            return effect;
        }
    }
    "none"
}

/// Сколько памяти нужно сборке: по числу модов (как в старом лаунчере), иначе по загрузчику и версии.
pub fn need_mb(mod_count: Option<u32>, loader: Option<&str>, minecraft: Option<&str>, genres: &[String]) -> u32 {
    if let Some(n) = mod_count.filter(|n| *n > 0) {
        return match n {
            0..=20 => 3072,
            21..=80 => 4096,
            81..=150 => 6144,
            151..=250 => 8192,
            _ => 10240,
        };
    }
    let light = genres.iter().any(|g| g == "performance");
    let modern = minecraft.is_some_and(|v| crate::runtime::version::mc_at_least(v, 18));
    let base = match loader {
        Some("forge" | "neoforge") if modern => 6144,
        Some("forge" | "neoforge") => 5120,
        Some("fabric" | "quilt") => 4096,
        _ => 3072,
    };
    if light { base.min(4096) - 1024 } else { base }
}

/// Оценка: good — с запасом, ok — впритык, bad — не хватит памяти.
pub fn fit(need: u32, machine: Machine) -> (&'static str, Vec<String>) {
    let heap = machine.max_heap();
    let mut reasons = Vec::new();
    let mut level = if heap >= u64::from(need) + 1024 {
        0
    } else if heap * 10 >= u64::from(need) * 8 {
        reasons.push(format!("Памяти впритык: сборке нужно около {} ГБ, игре можно дать {} ГБ.", need / 1024, heap / 1024));
        1
    } else {
        reasons.push(format!("Не хватит памяти: сборке нужно около {} ГБ, а игре можно дать только {} ГБ.", need / 1024, heap / 1024));
        2
    };
    if machine.threads < 4 && level == 0 {
        reasons.push("У процессора меньше 4 потоков — возможны просадки FPS.".into());
        level = 1;
    }
    (["good", "ok", "bad"][level], reasons)
}

fn absolute(path: &str) -> String {
    if path.starts_with("https://") {
        path.to_string()
    } else if path.starts_with('/') && !path.starts_with("//") {
        format!("{}{path}", net::SITE)
    } else {
        String::new()
    }
}

fn build_entry(raw: RawPack) -> Option<Entry> {
    if raw.id.is_empty() || raw.id.len() > 120 || raw.name.trim().is_empty() {
        return None;
    }
    let loader = raw.loaders.first().map(|l| l.to_ascii_lowercase()).filter(|l| crate::runtime::LoaderKind::parse(l).is_some());
    let ru = raw.translation.is_some()
        || raw.localization.as_ref().is_some_and(|l| l["language"] == "ru_ru")
        || raw.tags.iter().any(|t| t.eq_ignore_ascii_case("RU") || t == "На русском");
    let available = raw.availability.as_deref() == Some("available");
    let allow = raw.compat.as_ref().and_then(|c| c.allow_distribution).unwrap_or(true);
    let install = if available && raw.distribution.as_deref() == Some("vorda-pack") && raw.pack_url.is_some() {
        "vorda"
    } else if raw.cf_id.is_some() && allow {
        "curseforge"
    } else if raw.mr_id.is_some() {
        "modrinth"
    } else {
        "none"
    };
    // «VORDA Мобильная» и подобные: есть только .mrpack для телефона — на ПК карточку без установки не показываем.
    if install == "none" && raw.mobile.as_ref().is_some_and(Value::is_object) {
        return None;
    }
    let mod_count = raw.mod_count.filter(|_| raw.manifest_verified == Some(true));
    let need = raw
        .recommended_memory_mb
        .filter(|m| (1024..=65536).contains(m))
        .unwrap_or_else(|| need_mb(mod_count, loader.as_deref(), raw.versions.first().map(String::as_str), &raw.genres));
    let search = normalize(&format!("{} {} {} {} {}", raw.name, raw.author, raw.description, raw.mods.join(" "), raw.tags.join(" ")));
    Some(Entry {
        name_key: normalize(&raw.name),
        search,
        loader,
        ru,
        effect: effect_for(raw.effect.as_deref(), &raw.genres),
        need_mb: need,
        install,
        raw,
    })
}

pub fn parse(bytes: &[u8]) -> Res<Vec<Entry>> {
    let catalog: RawCatalog = serde_json::from_slice(util::strip_bom(bytes)).map_err(|_| "Каталог сборок повреждён.")?;
    let mut seen = std::collections::HashSet::new();
    Ok(catalog.packs.into_iter().filter_map(build_entry).filter(|e| seen.insert(e.raw.id.clone())).collect())
}

impl Entry {
    pub fn id(&self) -> &str {
        &self.raw.id
    }

    fn mod_count(&self) -> Option<u32> {
        self.raw.mod_count.filter(|_| self.raw.manifest_verified == Some(true))
    }

    pub fn card(&self, machine: Machine, installed: Option<&String>) -> Card {
        let cover = self.raw.thumbnail.as_deref().or(self.raw.image.as_deref()).map(absolute).unwrap_or_default();
        Card {
            id: self.raw.id.clone(),
            name: util::clean_text(&self.raw.name, 80),
            phrase: phrase(self.raw.playstyle.as_deref(), &self.raw.description),
            cover,
            minecraft: self.raw.versions.first().cloned(),
            versions: self.raw.versions.clone(),
            loader: self.loader.clone(),
            mod_count: self.mod_count(),
            ru: self.ru,
            themes: self.raw.genres.clone(),
            effect: self.effect,
            fit: fit(self.need_mb, machine).0,
            need_ram_mb: self.need_mb,
            min_ram_mb: self.raw.min_memory_mb.filter(|m| (1024..=65536).contains(m)),
            install: self.install,
            installed: installed.cloned(),
            featured: self.raw.featured.unwrap_or(false),
        }
    }

    /// Предупреждение до установки: «Сборка требует 12 ГБ, у вас 16 ГБ — будет тяжело».
    pub fn memory_warning(&self, machine: Machine) -> Option<String> {
        let min = self.raw.min_memory_mb.filter(|m| (1024..=65536).contains(m)).unwrap_or(self.need_mb);
        (machine.ram_mb < u64::from(min) + 3072).then(|| {
            format!(
                "Сборке нужно не меньше {} ГБ памяти, а на этом ПК {} ГБ — будет тяжело. Включи «Для слабых ПК» и закрой лишние программы.",
                min.div_ceil(1024),
                machine.ram_mb.div_ceil(1024)
            )
        })
    }

    pub fn detail(&self, machine: Machine, installed: Option<&String>) -> PackDetail {
        let (_, mut reasons) = fit(self.need_mb, machine);
        if let Some(warning) = self.memory_warning(machine) {
            reasons.insert(0, warning);
        }
        let image = self.raw.image.as_deref().map(absolute).unwrap_or_default();
        PackDetail {
            card: self.card(machine, installed),
            description: util::clean_text(&self.raw.description, 2000),
            author: util::clean_text(&self.raw.author, 80),
            gallery: if image.is_empty() { Vec::new() } else { vec![image.clone()] },
            image,
            mods: self.raw.mods.iter().take(400).map(|m| util::clean_text(m, 80)).collect(),
            mods_verified: self.raw.manifest_verified == Some(true),
            cf_id: self.raw.cf_id,
            mr_id: self.raw.mr_id.clone(),
            pack_version: self.raw.pack_version.clone(),
            release_id: self.raw.release_id.clone(),
            downloads: self.raw.compat.as_ref().and_then(|c| c.downloads),
            updated: self.raw.compat.as_ref().and_then(|c| c.updated.clone()),
            allow_distribution: self.raw.compat.as_ref().and_then(|c| c.allow_distribution).unwrap_or(true),
            fit_details: FitDetails { ram_mb: machine.ram_mb, max_heap_mb: machine.max_heap(), cpu_threads: machine.threads, reasons },
            translation: self.raw.translation.clone(),
        }
    }

    pub fn cf_id(&self) -> Option<u64> {
        self.raw.cf_id.filter(|_| self.raw.compat.as_ref().and_then(|c| c.allow_distribution).unwrap_or(true))
    }

    pub fn mr_id(&self) -> Option<&str> {
        self.raw.mr_id.as_deref()
    }

    pub fn name(&self) -> &str {
        &self.raw.name
    }

    pub fn cover(&self) -> Option<String> {
        self.raw.image.as_deref().map(absolute).filter(|s| !s.is_empty())
    }

    /// Память из карточки: (минимум, рекомендуемая), МБ.
    pub fn memory_hint(&self) -> (Option<u32>, Option<u32>) {
        (self.raw.min_memory_mb, self.raw.recommended_memory_mb)
    }

    pub fn effect(&self) -> &'static str {
        self.effect
    }

    pub fn vorda_bundle(&self) -> Option<VordaBundle> {
        if self.install != "vorda" {
            return None;
        }
        let sha = self.raw.bundle_sha256.clone().filter(|s| util::is_hex(s, 64))?;
        let bytes = self.raw.bundle_bytes.filter(|b| (1..=1024 * 1024 * 1024).contains(b))?;
        let pack_url = self.raw.pack_url.clone().filter(|u| u.starts_with("/packs/") && !u.contains(".."))?;
        Some(VordaBundle {
            id: self.raw.id.clone(),
            name: self.raw.name.clone(),
            pack_url,
            sha256: sha,
            bytes,
            release_id: self.raw.release_id.clone().unwrap_or_default(),
        })
    }
}

fn sort_key_date(entry: &Entry) -> String {
    entry.raw.compat.as_ref().and_then(|c| c.updated.clone()).unwrap_or_default()
}

/// Фильтрация и сортировка. `installed`: catalogId → slug.
pub fn query(entries: &[Entry], q: &Query, machine: Machine, installed: &HashMap<String, String>) -> Page {
    let started = std::time::Instant::now();
    let text = q.text.as_deref().map(normalize).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let words: Vec<&str> = text.as_deref().map(|t| t.split_whitespace().collect()).unwrap_or_default();
    let loader = q.loader.as_deref().map(str::to_ascii_lowercase);
    let mut matched: Vec<(i32, &Entry)> = entries
        .iter()
        .filter(|e| q.themes.is_empty() || e.raw.genres.iter().any(|g| q.themes.contains(g)))
        .filter(|e| q.minecraft.as_ref().is_none_or(|v| e.raw.versions.contains(v)))
        .filter(|e| loader.as_ref().is_none_or(|l| e.raw.loaders.iter().any(|x| x.eq_ignore_ascii_case(l))))
        .filter(|e| !q.ru || e.ru)
        .filter(|e| !q.installable || e.install != "none")
        .filter(|e| q.friends.is_empty() || q.friends.contains(&e.raw.id))
        .filter(|e| !q.fits_pc || fit(e.need_mb, machine).0 != "bad")
        .filter_map(|e| {
            if words.is_empty() {
                return Some((0, e));
            }
            if !words.iter().all(|w| e.search.contains(w)) {
                return None;
            }
            let full = text.as_deref().unwrap_or_default();
            let score = if e.name_key == full {
                100
            } else if e.name_key.starts_with(full) {
                60
            } else if e.name_key.contains(full) {
                40
            } else if words.iter().all(|w| e.name_key.contains(w)) {
                25
            } else {
                0
            };
            Some((score, e))
        })
        .collect();
    let order = |e: &Entry| e.raw.order.unwrap_or(f64::MAX);
    match q.sort.as_deref().unwrap_or("popular") {
        "name" => matched.sort_by(|a, b| a.1.name_key.cmp(&b.1.name_key)),
        "mods" => matched.sort_by(|a, b| b.1.mod_count().unwrap_or(0).cmp(&a.1.mod_count().unwrap_or(0)).then(order(a.1).total_cmp(&order(b.1)))),
        "new" | "updated" => matched.sort_by_key(|e| std::cmp::Reverse(sort_key_date(e.1))),
        _ => matched.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then(b.1.raw.featured.unwrap_or(false).cmp(&a.1.raw.featured.unwrap_or(false)))
                .then(order(a.1).total_cmp(&order(b.1)))
        }),
    }
    let mut facets = Facets::default();
    let mut versions: HashMap<&str, usize> = HashMap::new();
    for (_, e) in &matched {
        for g in &e.raw.genres {
            *facets.themes.entry(g.clone()).or_default() += 1;
        }
        if let Some(l) = &e.loader {
            *facets.loaders.entry(l.clone()).or_default() += 1;
        }
        if let Some(v) = e.raw.versions.first() {
            *versions.entry(v.as_str()).or_default() += 1;
        }
    }
    let mut versions: Vec<(String, usize)> = versions.into_iter().map(|(v, n)| (v.to_string(), n)).collect();
    versions.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    versions.truncate(40);
    facets.versions = versions;
    let total = matched.len();
    let pages = total.div_ceil(PAGE).max(1);
    let page = q.page.min(pages - 1);
    let items = matched
        .iter()
        .skip(page * PAGE)
        .take(PAGE)
        .map(|(_, e)| e.card(machine, installed.get(&e.raw.id)))
        .collect();
    Page { items, total, page, pages, facets, took_ms: started.elapsed().as_millis() as u64 }
}

/// 3 сборки под этот ПК и любимые темы: ставятся кнопкой, потянет ПК, разные жанры.
pub fn recommend(entries: &[Entry], themes: &[String], limit: usize, machine: Machine, installed: &HashMap<String, String>) -> Vec<Card> {
    let mut picked: Vec<&Entry> = Vec::new();
    let mut candidates: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.install != "none" && fit(e.need_mb, machine).0 != "bad" && !installed.contains_key(&e.raw.id))
        .collect();
    candidates.sort_by(|a, b| {
        let liked = |e: &Entry| e.raw.genres.iter().filter(|g| themes.contains(g)).count();
        liked(b)
            .cmp(&liked(a))
            .then(b.raw.featured.unwrap_or(false).cmp(&a.raw.featured.unwrap_or(false)))
            .then((fit(a.need_mb, machine).0 != "good").cmp(&(fit(b.need_mb, machine).0 != "good")))
            .then(a.raw.order.unwrap_or(f64::MAX).total_cmp(&b.raw.order.unwrap_or(f64::MAX)))
    });
    for e in &candidates {
        if picked.len() >= limit {
            break;
        }
        let main = e.raw.genres.first();
        if picked.iter().all(|p| p.raw.genres.first() != main) || candidates.len() <= limit {
            picked.push(e);
        }
    }
    for e in &candidates {
        if picked.len() >= limit {
            break;
        }
        if !picked.iter().any(|p| p.raw.id == e.raw.id) {
            picked.push(e);
        }
    }
    picked.into_iter().map(|e| e.card(machine, None)).collect()
}

impl Catalog {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, entries: RwLock::new(Arc::new(Vec::new())), state: Mutex::new((Meta::default(), "none", false, None)) }
    }

    fn file(&self) -> PathBuf {
        self.dir.join("catalog.json")
    }

    fn meta_file(&self) -> PathBuf {
        self.dir.join("catalog.meta.json")
    }

    pub fn entries(&self) -> Arc<Vec<Entry>> {
        self.entries.read().map(|e| e.clone()).unwrap_or_default()
    }

    pub fn status(&self) -> Status {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Status {
            count: self.entries().len(),
            updated_at: (state.0.fetched_at > 0).then(|| util::iso_from_ms(state.0.fetched_at)),
            source: state.1,
            refreshing: state.2,
            error: state.3.clone(),
        }
    }

    /// Читает кэш с диска (быстро, при старте).
    pub fn load_cache(&self) {
        let Ok(Some(bytes)) = util::read_limited(&self.file(), MAX_BYTES as u64) else { return };
        let Ok(entries) = parse(&bytes) else { return };
        let meta: Value = util::read_json(&self.meta_file(), 4096).ok().flatten().unwrap_or_default();
        if let Ok(mut slot) = self.entries.write() {
            *slot = Arc::new(entries);
        }
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.0 = Meta { fetched_at: meta["fetchedAt"].as_u64().unwrap_or(0), etag: meta["etag"].as_str().map(str::to_owned) };
        state.1 = "cache";
    }

    pub fn stale(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        util::time_ms().saturating_sub(state.0.fetched_at) > REFRESH_MS || self.entries().is_empty()
    }

    /// Скачивает каталог (с ETag, чтобы не тянуть 6 МБ без изменений). Возвращает true, если данные обновились.
    pub async fn refresh(&self) -> Res<bool> {
        let etag = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.2 {
                return Ok(false);
            }
            state.2 = true;
            state.0.etag.clone().filter(|_| !self.entries().is_empty())
        };
        let result = self.fetch(etag).await;
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.2 = false;
        match result {
            Ok(Some((entries, tag))) => {
                if let Ok(mut slot) = self.entries.write() {
                    *slot = Arc::new(entries);
                }
                state.0 = Meta { fetched_at: util::time_ms(), etag: tag };
                state.1 = "network";
                state.3 = None;
                let _ = util::write_json(&self.meta_file(), &serde_json::json!({"fetchedAt": state.0.fetched_at, "etag": state.0.etag}));
                Ok(true)
            }
            Ok(None) => {
                state.0.fetched_at = util::time_ms();
                state.1 = "network";
                state.3 = None;
                let _ = util::write_json(&self.meta_file(), &serde_json::json!({"fetchedAt": state.0.fetched_at, "etag": state.0.etag}));
                Ok(false)
            }
            Err(error) => {
                state.3 = Some(error.clone());
                Err(error)
            }
        }
    }

    async fn fetch(&self, etag: Option<String>) -> Res<Option<(Vec<Entry>, Option<String>)>> {
        let mut request = net::client().get(URL).timeout(std::time::Duration::from_secs(90));
        if let Some(tag) = &etag {
            request = request.header("If-None-Match", tag);
        }
        let response = request.send().await.map_err(|_| format!("Каталог сборок недоступен. {}", net::OFFLINE))?;
        if response.status().as_u16() == 304 {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(format!("Каталог сборок недоступен (HTTP {}).", response.status().as_u16()));
        }
        let tag = response.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_owned);
        let bytes = response.bytes().await.map_err(|_| "Каталог сборок скачался не полностью.")?;
        if bytes.len() > MAX_BYTES {
            return Err("Каталог сборок слишком большой.".into());
        }
        let entries = tokio::task::spawn_blocking({
            let bytes = bytes.clone();
            move || parse(&bytes)
        })
        .await
        .map_err(|_| "Разбор каталога прервался.")??;
        if entries.is_empty() {
            return Err("Сайт прислал пустой каталог — оставляю прежний.".into());
        }
        util::atomic_write(&self.file(), &bytes)?;
        Ok(Some((entries, tag)))
    }

    pub fn find(&self, id: &str) -> Option<Entry> {
        self.entries().iter().find(|e| e.raw.id == id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<Entry> {
        let data = json!({"packs": [
            {"id": "rlcraft", "name": "RLCraft", "description": "RLCraft: приключенческое прохождение для тех, кому хочется развивать героя. Второе.",
             "playstyle": "За пределами базы есть повод искать новые места и менять привычный маршрут.",
             "genres": ["rpg", "survival"], "tags": ["Forge"], "versions": ["1.12.2"], "loaders": ["Forge"], "author": "Shivaxi",
             "image": "/library/covers/thumb/rlcraft.webp", "order": 1, "availability": "preview", "mods": ["Ice and Fire"],
             "cfId": 285109, "compat": {"downloads": 30508709, "updated": "2025-04-02", "allowDistribution": true}},
            {"id": "aeronautics", "name": "All of Aeronautics", "description": "Воздушные корабли и инженерные эксперименты с Create. Ещё.",
             "genres": ["technology"], "versions": ["1.21.1"], "loaders": ["NeoForge"], "author": "MCSborki", "order": -60,
             "availability": "available", "distribution": "vorda-pack", "manifestVerified": true, "modCount": 242,
             "packUrl": "/packs/ru/vorda-aeronautics.mrpack", "bundleSha256": "798ae4d823fa731eb3dd2d132399b34952aabcd9f5a3d52bf4d25061a98a3b5f",
             "bundleBytes": 6842196, "translation": "VORDA", "featured": true, "thumbnail": "/library/covers/thumb/a.webp"},
            {"id": "closed", "name": "Ёлочный уют", "description": "Строишь домики.", "genres": ["cozy"], "versions": ["1.20.1"],
             "loaders": ["Fabric"], "author": "x", "order": 5, "cfId": 1, "compat": {"allowDistribution": false}},
            {"id": "", "name": "broken"}
        ]});
        parse(&serde_json::to_vec(&data).unwrap()).unwrap()
    }

    const PC: Machine = Machine { ram_mb: 16384, threads: 12 };

    #[test]
    fn parses_and_builds_cards() {
        let entries = sample();
        assert_eq!(entries.len(), 3);
        let card = entries[0].card(PC, None);
        assert_eq!(card.phrase, "За пределами базы есть повод искать новые места и менять привычный маршрут.");
        assert_eq!(card.cover, "https://playvorda.ru/library/covers/thumb/rlcraft.webp");
        assert_eq!(card.install, "curseforge");
        assert_eq!(card.mod_count, None);
        assert_eq!(card.effect, "stars");
        let vorda = entries[1].card(PC, None);
        assert_eq!(vorda.install, "vorda");
        assert_eq!(vorda.mod_count, Some(242));
        assert!(vorda.ru);
        assert_eq!(vorda.effect, "sparks");
        assert_eq!(vorda.need_ram_mb, 8192);
        assert_eq!(entries[2].card(PC, None).install, "none");
        assert!(entries[1].vorda_bundle().is_some());
        assert!(entries[0].vorda_bundle().is_none());
    }

    #[test]
    fn phone_only_pack_is_hidden_on_pc() {
        let mobile = json!({"minecraft": "1.21.4", "loader": "fabric", "mods": 13,
            "mrpack": {"url": "https://cdn.playvorda.ru/packs/mobile/vorda-mobile-1.0.0.mrpack", "sha512": "a", "size": 1}});
        let data = json!({"packs": [
            {"id": "vorda-mobile", "name": "VORDA Мобильная", "versions": ["1.21.4"], "loaders": ["Fabric"], "author": "VORDA",
             "availability": "available", "distribution": "vorda-pack", "mobile": mobile},
            {"id": "both", "name": "Есть и на ПК", "versions": ["1.21.1"], "loaders": ["Fabric"], "author": "x", "mrId": "abc", "mobile": mobile}
        ]});
        let entries = parse(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert_eq!(entries.len(), 1, "сборка только для телефона на ПК не видна");
        assert_eq!(entries[0].card(PC, None).install, "modrinth");
    }

    #[test]
    fn phrases_are_short_and_clean() {
        assert_eq!(phrase(None, "RLCraft: приключенческое прохождение. Дальше."), "Приключенческое прохождение.");
        let long = "Строишь огромные заводы, поезда, ракеты, космические станции и автоматизируешь всё вокруг себя до последнего винтика";
        let p = phrase(None, long);
        assert!(p.chars().count() <= 90, "{p}");
        assert!(p.ends_with('…'));
    }

    #[test]
    fn query_filters_sorts_and_pages() {
        let entries = sample();
        let installed = HashMap::from([("aeronautics".to_string(), "vorda-aeronautics".to_string())]);
        let page = query(&entries, &Query::default(), PC, &installed);
        assert_eq!(page.total, 3);
        assert_eq!(page.items[0].id, "aeronautics");
        assert_eq!(page.items[0].installed.as_deref(), Some("vorda-aeronautics"));
        let page = query(&entries, &Query { text: Some("елочный".into()), ..Query::default() }, PC, &installed);
        assert_eq!(page.items.len(), 1);
        let page = query(&entries, &Query { text: Some("ice and fire".into()), ..Query::default() }, PC, &installed);
        assert_eq!(page.items[0].id, "rlcraft");
        let page = query(&entries, &Query { themes: vec!["technology".into()], ..Query::default() }, PC, &installed);
        assert_eq!(page.total, 1);
        let page = query(&entries, &Query { loader: Some("forge".into()), minecraft: Some("1.12.2".into()), ..Query::default() }, PC, &installed);
        assert_eq!(page.total, 1);
        let page = query(&entries, &Query { installable: true, ru: true, ..Query::default() }, PC, &installed);
        assert_eq!(page.total, 1);
        let weak = Machine { ram_mb: 4096, threads: 2 };
        let page = query(&entries, &Query { fits_pc: true, ..Query::default() }, weak, &installed);
        assert!(page.items.iter().all(|c| c.fit != "bad"));
        let page = query(&entries, &Query { page: 99, ..Query::default() }, PC, &installed);
        assert_eq!(page.page, 0);
    }

    #[test]
    fn fit_levels() {
        assert_eq!(fit(4096, Machine { ram_mb: 16384, threads: 8 }).0, "good");
        assert_eq!(fit(6144, Machine { ram_mb: 8192, threads: 8 }).0, "ok");
        assert_eq!(fit(10240, Machine { ram_mb: 8192, threads: 8 }).0, "bad");
        assert_eq!(fit(3072, Machine { ram_mb: 16384, threads: 2 }).0, "ok");
        assert_eq!(need_mb(None, Some("forge"), Some("1.20.1"), &[]), 6144);
        assert_eq!(need_mb(None, Some("fabric"), Some("1.20.1"), &["performance".into()]), 3072);
        assert_eq!(need_mb(Some(10), None, None, &[]), 3072);
    }

    #[test]
    fn recommend_respects_pc_and_themes() {
        let entries = sample();
        let cards = recommend(&entries, &["rpg".into()], 3, PC, &HashMap::new());
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].id, "rlcraft");
        let none = recommend(&entries, &[], 3, Machine { ram_mb: 2048, threads: 2 }, &HashMap::new());
        assert!(none.iter().all(|c| c.fit != "bad"));
    }

    #[test]
    fn memory_from_the_card_wins_and_warns_before_install() {
        let data = json!({"packs": [{"id": "heavy", "name": "Heavy", "description": "x", "recommendedMemoryMb": 12288, "minMemoryMb": 10240, "cfId": 1}]});
        let entries = parse(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert_eq!(entries[0].card(PC, None).need_ram_mb, 12288);
        let warn = entries[0].memory_warning(Machine { ram_mb: 12288, threads: 8 }).unwrap();
        assert!(warn.contains("10 ГБ") && warn.contains("12 ГБ"), "{warn}");
        assert!(entries[0].memory_warning(Machine { ram_mb: 32768, threads: 8 }).is_none());
    }

    #[test]
    fn effects() {
        assert_eq!(effect_for(Some("snow"), &[]), "snow");
        assert_eq!(effect_for(Some("lava"), &["horror".into()]), "embers");
        assert_eq!(effect_for(None, &["other".into()]), "none");
    }
}

#[cfg(test)]
mod real {
    /// Прогон на настоящем каталоге: `VORDA_CATALOG=путь cargo test real_catalog -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_catalog() {
        let path = std::env::var("VORDA_CATALOG").expect("VORDA_CATALOG");
        let bytes = std::fs::read(path).unwrap();
        let started = std::time::Instant::now();
        let entries = super::parse(&bytes).unwrap();
        println!("parsed {} in {:?}", entries.len(), started.elapsed());
        let pc = super::Machine { ram_mb: 16384, threads: 12 };
        let none = std::collections::HashMap::new();
        let page = super::query(&entries, &super::Query::default(), pc, &none);
        println!("total {} took {} ms; first {:?}", page.total, page.took_ms, page.items.iter().take(3).map(|c| (&c.name, &c.phrase, c.fit, c.install)).collect::<Vec<_>>());
        let page = super::query(&entries, &super::Query { text: Some("create".into()), ..Default::default() }, pc, &none);
        println!("create: {} took {} ms; {:?}", page.total, page.took_ms, page.items.iter().take(5).map(|c| &c.name).collect::<Vec<_>>());
        let long = entries.iter().map(|e| e.card(pc, None).phrase).filter(|p| p.chars().count() > 90).count();
        assert_eq!(long, 0);
        let install: std::collections::BTreeMap<&str, usize> = entries.iter().fold(Default::default(), |mut m, e| { *m.entry(e.card(pc, None).install).or_default() += 1; m });
        println!("install {install:?}");
    }
}
