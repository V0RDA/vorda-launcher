//! FPS-бустер под конкретный ПК и человеческим языком (docs/reports/boost/research.md, docs/handoff/boost-max.md).
//!
//! * `profile` — класс ПК по правилам `packs/pc-classes.json`: слабый / средний / мощный, класс видеокарты, ноутбук.
//! * `options_for` — что бустер понижает в настройках игры на этом классе. Только вниз, и только то, что даёт кадры:
//!   лимит FPS и VSync — комфорт игрока (нагрев, тиринг), бустер их не трогает, иначе и замер упрётся в лимит.
//! * `gc_flags` — сборщик мусора: лаунчер всем ставит G1 Mojang; бустер на мощном ПК с Java 21+ — generational ZGC
//!   (как Mojang по умолчанию с 26.1), но строже по железу: клиентских замеров G1 против ZGC ни у кого нет.
//! * `mod_line` / `option_line` / `advice` — что изменилось и что ещё сделать, по-русски.
use crate::system::SystemInfo;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PcProfile {
    /// weak | medium | strong
    pub tier: String,
    /// unsupported | integrated | entry | strong | unknown
    pub gpu_class: String,
    pub gpu: String,
    pub ram_gb: u32,
    pub threads: usize,
    /// Две видеокарты или мобильная — почти наверняка ноутбук.
    pub laptop: bool,
    /// Игра пойдёт на встроенной, хотя есть дискретная.
    pub game_on_integrated: bool,
    /// «Слабый ПК: встроенная Intel UHD Graphics 620, 8 ГБ памяти, 4 потока».
    pub summary: String,
}

fn tokens(name: &str) -> Vec<String> {
    name.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

/// Номер модели после серии: «RTX 4060», слитно «RTX4060», «GTX 1650 Ti».
fn model(t: &[String], family: &str) -> Option<u32> {
    let i = t.iter().position(|x| x == family);
    i.and_then(|i| t.get(i + 1)).and_then(|n| n.parse().ok()).or_else(|| t.iter().find_map(|x| x.strip_prefix(family).and_then(|n| n.parse().ok())))
}

/// Класс видеокарты: unsupported (программная или виртуальная — нет нормального OpenGL), integrated, entry, strong,
/// unknown. `discrete` — как решил `platform::sysinfo::is_discrete`.
pub fn gpu_class(name: &str, vram_mb: u64, discrete: bool) -> &'static str {
    let n = name.to_ascii_lowercase();
    const SOFT: &[&str] = &["basic render", "basic display", "virtio", "vmware svga", "remote display", "llvmpipe", "softpipe", "gdi generic", "virtualbox"];
    if n.trim().is_empty() {
        return "unknown";
    }
    if SOFT.iter().any(|s| n.contains(s)) {
        return "unsupported";
    }
    if !discrete {
        return "integrated";
    }
    let t = tokens(name);
    // «Сильная» серия с малой видеопамятью (ноутбучная RTX 3050 на 4 ГБ) — начальный уровень.
    let strong = || if vram_mb == 0 || vram_mb >= 6 * 1024 { "strong" } else { "entry" };
    if let Some(m) = model(&t, "rtx") {
        return if m >= 2000 { strong() } else { "entry" };
    }
    if model(&t, "gtx").is_some() || model(&t, "gt").is_some() || model(&t, "mx").is_some() {
        return "entry";
    }
    if let Some(m) = model(&t, "rx") {
        return match m {
            400..=599 | 6300..=6599 | 7300..=7599 => "entry",
            5600..=5799 | 6600..=6999 | 7600..=7999 | 9000..=9999 => strong(),
            _ => "unknown",
        };
    }
    if t.iter().any(|x| x == "arc") {
        let series = t.iter().find(|x| x.len() == 4 && (x.starts_with('a') || x.starts_with('b')) && x[1..].bytes().all(|b| b.is_ascii_digit()));
        if let Some(s) = series {
            return if s.starts_with("a3") { "entry" } else { strong() };
        }
    }
    "unknown"
}

/// «NVIDIA GeForce RTX 4060 Laptop GPU» → «RTX 4060 Laptop GPU»; «Intel(R) UHD Graphics 620» → «Intel UHD Graphics 620».
pub fn short_gpu(name: &str) -> String {
    let cleaned = name.replace("(R)", "").replace("(TM)", "").replace("(tm)", "").replace("NVIDIA GeForce ", "").replace("NVIDIA ", "").replace("AMD ", "");
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn plural(n: usize, one: &str, few: &str, many: &str) -> String {
    let (m10, m100) = (n % 10, n % 100);
    let word = if m10 == 1 && m100 != 11 {
        one
    } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
        few
    } else {
        many
    };
    format!("{n} {word}")
}

/// Класс ПК (`packs/pc-classes.json`): слабый — встройка, программная или неизвестная карта с малой видеопамятью,
/// ОЗУ меньше 8 ГБ или меньше 4 потоков; мощный — сильная дискретная, от 16 ГБ и от 8 потоков; остальное — средний.
pub fn profile(info: &SystemInfo) -> PcProfile {
    let game = &info.game_gpu;
    let name = if game.name.is_empty() { info.gpu_name.clone() } else { game.name.clone() };
    let vram = info.gpus.iter().find(|g| g.name == name).map(|g| g.vram_mb).unwrap_or(0);
    let discrete = if game.name.is_empty() { crate::platform::sysinfo::is_discrete(&name, vram) } else { game.discrete };
    let class = gpu_class(&name, vram, discrete);
    let ram_gb = ((info.ram_mb + 512) / 1024) as u32;
    let threads = info.cpu_threads;
    let t = tokens(&name);
    let mobile = t.iter().any(|x| x == "laptop" || x == "mobile" || x == "maxq") || name.to_ascii_lowercase().contains("max-q");
    let weak_gpu = matches!(class, "integrated" | "unsupported") || (class == "unknown" && vram < 4 * 1024);
    // 7,5 ГБ: «8 ГБ» Windows показывает как 7,8–7,9 — это не «меньше 8».
    let tier = if info.weak || weak_gpu || info.ram_mb < 7 * 1024 + 512 || threads < 4 {
        "weak"
    } else if class == "strong" && info.ram_mb >= 15 * 1024 && threads >= 8 {
        "strong"
    } else {
        "medium"
    };
    let title = match tier {
        "weak" => "Слабый ПК",
        "strong" => "Мощный ПК",
        _ => "Средний ПК",
    };
    let short = short_gpu(&name);
    let gpu_part = match class {
        _ if short.is_empty() => "видеокарта не определилась".to_string(),
        "integrated" => format!("встроенная {short}"),
        "unsupported" => format!("{short} (без 3D-драйвера)"),
        _ => short,
    };
    PcProfile {
        tier: tier.into(),
        gpu_class: class.into(),
        gpu: name,
        ram_gb,
        threads,
        laptop: game.hybrid || mobile,
        game_on_integrated: info.gpus.iter().any(|g| g.discrete) && !discrete,
        summary: format!("{title}: {gpu_part}, {ram_gb} ГБ памяти, {}", plural(threads, "поток", "потока", "потоков")),
    }
}

/// Настройки игры, которые бустер понижает на этом классе ПК (ключ → значение; дальше `packtools::lower_only` —
/// только вниз). `current` — нынешний options.txt: ключи, которых в версии игры может не быть, пишем, только если они
/// уже есть в файле (`graphicsMode` до 1.21.10, `improvedTransparency` с 1.21.11).
pub fn options_for(tier: &str, minecraft: &str, current: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let minor = crate::tuning::mc_minor(minecraft);
    let mut out = BTreeMap::new();
    let mut put = |k: &str, v: &str| {
        out.insert(k.to_string(), v.to_string());
    };
    let has = |k: &str| current.contains_key(k);
    let graphics = current.get("graphicsMode").map(|v| v.trim_matches('"').to_string());
    match tier {
        "weak" => {
            put("renderDistance", "8");
            if minor >= 18 {
                put("simulationDistance", "6");
            }
            if graphics.as_deref().is_some_and(|g| g != "0") {
                put("graphicsMode", "0");
            }
            if has("improvedTransparency") {
                put("improvedTransparency", "false");
            }
            if minor >= 16 {
                put("entityDistanceScaling", "0.75");
            }
            if minor >= 13 {
                put("biomeBlendRadius", "1");
            }
            put("particles", "1");
            put("entityShadows", "false");
        }
        "medium" => {
            put("renderDistance", "16");
            if minor >= 18 {
                put("simulationDistance", "10");
            }
            // Fabulous — экранные шейдеры: на среднем ПК — «Детальная».
            if graphics.as_deref() == Some("2") {
                put("graphicsMode", "1");
            }
            if has("improvedTransparency") {
                put("improvedTransparency", "false");
            }
        }
        _ => {}
    }
    out
}

/// Сборщик мусора бустера поверх G1 лаунчера: generational ZGC только на мощном железе с Java 21+ и кучей от 6 ГБ.
/// Свой сборщик у игрока — ничего не ставим. Java 21–22: нужен `ZGenerational`; с 24 он устарел (JEP 490).
pub fn gc_flags(java: u32, threads: usize, ram_mb: u64, heap_mb: u32, user_jvm: &str) -> Option<Vec<String>> {
    if user_jvm.contains("-XX:+Use") || java < 21 || threads < 8 || ram_mb < 15 * 1024 || heap_mb < 6 * 1024 {
        return None;
    }
    let mut flags = vec!["-XX:+UseZGC".to_string()];
    if java < 23 {
        flags.push("-XX:+ZGenerational".to_string());
    }
    Some(flags)
}

/// Мод слоя по-человечески: (название, что даёт).
pub fn mod_line(slug: &str) -> (String, String) {
    let s = slug.to_ascii_lowercase();
    let (name, text) = match s.as_str() {
        "sodium" => ("Sodium", "новый движок отрисовки мира — главный прирост FPS"),
        "embeddium" | "rubidium" => ("Embeddium", "движок отрисовки мира (Sodium для Forge) — главный прирост FPS"),
        "lithium" => ("Lithium", "ускоряет логику мира: мобов, редстоун, тики. Правила игры не меняет"),
        "canary" | "radium" => ("Canary", "ускоряет логику мира (Lithium для Forge)"),
        "ferrite-core" | "ferritecore" => ("FerriteCore", "игра занимает меньше памяти"),
        "modernfix" | "modernfix-mvus" => ("ModernFix", "быстрее запуск и меньше памяти"),
        "immediatelyfast" => ("ImmediatelyFast", "быстрее рисует интерфейс, текст, карты и таблички"),
        "entityculling" => ("EntityCulling", "не рисует мобов и сундуки, которых не видно за стенами"),
        "moreculling" => ("MoreCulling", "не рисует скрытые грани блоков: листву, стекло"),
        "dynamic-fps" | "dynamic_fps" => ("Dynamic FPS", "когда окно свёрнуто, игра почти не грузит ПК — меньше нагрев"),
        "krypton" | "krypton-fnp" | "krypton-reno" => ("Krypton", "быстрее сетевой код"),
        "badoptimizations" => ("BadOptimizations", "мелкие ускорения отрисовки"),
        "memoryleakfix" => ("Memory Leak Fix", "закрывает утечки памяти в долгой игре"),
        "vintagefix" => ("VintageFix", "быстрее загрузка и меньше памяти на 1.12.2"),
        "universal-tweaks" => ("Universal Tweaks", "исправления и ускорения для 1.12.2"),
        "noisium" | "zfastnoise" => ("FastNoise", "быстрее генерация нового мира"),
        "fabric-api" | "cloth-config" | "indium" | "mixinbooter" | "configanytime" => ("", "нужен другим модам бустера"),
        _ => ("", "мод оптимизации"),
    };
    let name = if name.is_empty() { slug.replace(['-', '_'], " ") } else { name.to_string() };
    (name, text.to_string())
}

fn option_value(key: &str, v: &str) -> String {
    let v = v.trim_matches('"');
    match key {
        "renderDistance" | "simulationDistance" => v.parse::<usize>().map(|n| plural(n, "чанк", "чанка", "чанков")).unwrap_or_else(|_| v.to_string()),
        "graphicsMode" => match v {
            "0" => "быстрая".into(),
            "1" => "детальная".into(),
            "2" => "Fabulous".into(),
            _ => v.into(),
        },
        "particles" => match v {
            "0" => "все".into(),
            "1" => "меньше".into(),
            "2" => "минимум".into(),
            _ => v.into(),
        },
        "entityDistanceScaling" => v.parse::<f64>().map(|x| format!("{} %", (x * 100.0).round())).unwrap_or_else(|_| v.to_string()),
        _ => match v {
            "true" => "вкл".into(),
            "false" => "выкл".into(),
            _ => v.into(),
        },
    }
}

/// «Дальность прорисовки: 12 чанков → 8 чанков». `before` None — ключа в файле не было (стояло значение игры).
pub fn option_line(key: &str, before: Option<&str>, after: &str) -> String {
    let title = match key {
        "renderDistance" => "Дальность прорисовки",
        "simulationDistance" => "Дальность симуляции",
        "graphicsMode" => "Графика",
        "improvedTransparency" => "Улучшенная прозрачность",
        "entityDistanceScaling" => "Дальность отрисовки существ",
        "biomeBlendRadius" => "Смешивание биомов",
        "particles" => "Частицы",
        "entityShadows" => "Тени существ",
        "maxFps" => "Лимит кадров",
        other => other,
    };
    match before {
        Some(b) => format!("{title}: {} → {}", option_value(key, b), option_value(key, after)),
        None => format!("{title}: {}", option_value(key, after)),
    }
}

/// Что известно о запуске для советов: настройки игрока, шейдеры, память.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub vsync: bool,
    /// Лимит кадров игрока; 0 — без ограничения (260 в options.txt).
    pub max_fps: u32,
    pub shaders: bool,
    pub heap_mb: u32,
    pub need_mb: u32,
}

/// Советы игроку под этот ПК — по важности, не больше пяти. Систему лаунчер сам не меняет (research.md §5).
pub fn advice(p: &PcProfile, game_gpu_note: &str, f: &Facts) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut add = |id: &str, text: String| out.push(json!({"id": id, "text": text}));
    if p.game_on_integrated {
        add("gpu", format!("Игра пойдёт на встроенной видеокарте, хотя в ПК есть мощная. {game_gpu_note} Включи «Игра на мощной видеокарте» в настройках лаунчера — на ноутбуке это даёт больше всего."));
    }
    if p.gpu_class == "unsupported" {
        add("driver", "Видеокарта видна без 3D-драйвера — Minecraft так идёт очень медленно. Установи драйвер с сайта производителя ПК или видеокарты.".into());
    }
    if f.shaders && p.tier != "strong" {
        add("shaders", "Включены шейдеры — на этом ПК они снижают FPS в разы. Выключи их в игре: Настройки → Графика → Шейдеры.".into());
    }
    if f.heap_mb >= 6 * 1024 && f.need_mb > 0 && f.heap_mb >= f.need_mb + 2048 {
        add(
            "memory",
            format!(
                "Игре выделено {} ГБ, а сборке хватает {}. Лишняя память не ускоряет, а растягивает паузы сборки мусора — поставь память «Авто» в настройках сборки.",
                f.heap_mb / 1024,
                format!("{} ГБ", f.need_mb.div_ceil(1024))
            ),
        );
    }
    if f.vsync || (f.max_fps > 0 && f.max_fps < 260) {
        let what = if f.vsync { "вертикальная синхронизация (VSync)".to_string() } else { format!("лимит {} FPS", f.max_fps) };
        add("cap", format!("В игре включена {what}: кадров не будет больше. Это бережёт ПК, но «было → стало» упрётся в лимит — для замера поставь «Без ограничения»."));
    }
    if p.gpu_class == "integrated" {
        add("dual", "Встроенная видеокарта берёт память у ОЗУ: две планки (двухканальный режим) заметно поднимают FPS — проверь, сколько планок стоит.".into());
        add("driver", "Обнови драйвер видеокарты с сайта Intel или AMD (или производителя ноутбука): со старыми драйверами Intel игра вылетает и тормозит.".into());
    }
    if p.laptop {
        add("power", "Ноутбук: играй от зарядки и включи режим «Максимальная производительность» (Параметры → Система → Питание).".into());
    }
    if p.ram_gb < 12 {
        add("ram", "Перед игрой закрой браузер и лишние программы: каждая вкладка отнимает память у игры.".into());
    }
    add("overlay", "Оверлеи Discord, Xbox Game Bar и запись NVIDIA отнимают кадры — выключи то, чем не пользуешься.".into());
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|a| seen.insert(a["id"].as_str().unwrap_or_default().to_string()));
    out.truncate(5);
    out
}

/// Шейдеры включены в Iris или Oculus (`config/iris.properties`, `config/oculus.properties`: `enableShaders=true`).
pub fn shaders_on(dir: &std::path::Path) -> bool {
    ["iris.properties", "oculus.properties"].iter().any(|f| {
        std::fs::read_to_string(dir.join("config").join(f))
            .map(|t| t.lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim() == "enableShaders" && v.trim() == "true")))
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysinfo::{GpuAdapter, GpuChoice};

    fn pc(gpus: &[(&str, u64, bool)], game: Option<usize>, ram_gb: u64, threads: usize) -> SystemInfo {
        let gpus: Vec<GpuAdapter> = gpus.iter().map(|(n, v, d)| GpuAdapter { name: n.to_string(), vendor: String::new(), vram_mb: *v, discrete: *d }).collect();
        let game_gpu = game.map(|i| GpuChoice { name: gpus[i].name.clone(), discrete: gpus[i].discrete, hybrid: gpus.len() > 1, ..GpuChoice::default() }).unwrap_or_default();
        SystemInfo { ram_mb: ram_gb * 1024, cpu_threads: threads, gpu_name: gpus.first().map(|g| g.name.clone()).unwrap_or_default(), gpus, game_gpu, ..SystemInfo::default() }
    }

    #[test]
    fn gpu_classes_follow_pc_classes() {
        assert_eq!(gpu_class("Intel(R) UHD Graphics 620", 128, false), "integrated");
        assert_eq!(gpu_class("Microsoft Basic Render Driver", 0, false), "unsupported");
        assert_eq!(gpu_class("llvmpipe (LLVM 17.0.6, 256 bits)", 0, false), "unsupported");
        assert_eq!(gpu_class("NVIDIA GeForce RTX 4060", 8192, true), "strong");
        assert_eq!(gpu_class("NVIDIA GeForce RTX 3050 Laptop GPU", 4096, true), "entry", "сильная серия, но 4 ГБ");
        assert_eq!(gpu_class("NVIDIA GeForce GTX 1650", 4096, true), "entry");
        assert_eq!(gpu_class("NVIDIA GeForce MX450", 2048, true), "entry");
        assert_eq!(gpu_class("AMD Radeon RX 6600", 8192, true), "strong");
        assert_eq!(gpu_class("AMD Radeon RX 580 2048SP", 8192, true), "entry");
        assert_eq!(gpu_class("Intel(R) Arc(TM) A750 Graphics", 8192, true), "strong");
        assert_eq!(gpu_class("Intel(R) Arc(TM) A380 Graphics", 6144, true), "entry");
        assert_eq!(gpu_class("NVIDIA Quadro P2000", 5120, true), "unknown");
        assert_eq!(gpu_class("", 0, false), "unknown");
    }

    #[test]
    fn profile_picks_tier_laptop_and_wrong_gpu() {
        // Встройка — слабый, даже с 16 ГБ.
        let p = profile(&pc(&[("Intel(R) UHD Graphics 620", 128, false)], None, 16, 8));
        assert_eq!((p.tier.as_str(), p.gpu_class.as_str(), p.laptop), ("weak", "integrated", false));
        assert_eq!(p.summary, "Слабый ПК: встроенная Intel UHD Graphics 620, 16 ГБ памяти, 8 потоков");
        // ПК владельца: RTX 4060, 32 ГБ, 12 потоков — мощный.
        let p = profile(&pc(&[("NVIDIA GeForce RTX 4060", 8192, true)], Some(0), 32, 12));
        assert_eq!(p.tier, "strong");
        assert!(p.summary.starts_with("Мощный ПК: RTX 4060, 32 ГБ"), "{}", p.summary);
        // GTX 1650, 16 ГБ — средний; 4 потока и 8 ГБ — тоже средний; 3 потока — слабый.
        assert_eq!(profile(&pc(&[("NVIDIA GeForce GTX 1650", 4096, true)], Some(0), 16, 8)).tier, "medium");
        assert_eq!(profile(&pc(&[("NVIDIA GeForce GTX 1650", 4096, true)], Some(0), 8, 4)).tier, "medium");
        assert_eq!(profile(&pc(&[("NVIDIA GeForce GTX 1650", 4096, true)], Some(0), 8, 3)).tier, "weak");
        // Ноутбук: игра на встроенной, хотя есть RTX — класс по той, на которой пойдёт игра, и совет.
        let p = profile(&pc(&[("AMD Radeon(TM) Graphics", 512, false), ("NVIDIA GeForce RTX 3060 Laptop GPU", 6144, true)], Some(0), 16, 16));
        assert!(p.laptop && p.game_on_integrated && p.tier == "weak");
        let p = profile(&pc(&[("AMD Radeon(TM) Graphics", 512, false), ("NVIDIA GeForce RTX 3060 Laptop GPU", 6144, true)], Some(1), 16, 16));
        assert!(p.laptop && !p.game_on_integrated && p.tier == "strong");
        assert!(advice(&p, "", &Facts::default()).iter().any(|a| a["id"] == "power"));
    }

    #[test]
    fn presets_only_touch_what_the_version_has() {
        let none = BTreeMap::new();
        let weak = options_for("weak", "1.20.1", &none);
        assert_eq!(weak.get("renderDistance").map(String::as_str), Some("8"));
        assert_eq!(weak.get("simulationDistance").map(String::as_str), Some("6"));
        assert!(!weak.contains_key("maxFps") && !weak.contains_key("enableVsync"), "лимит кадров — выбор игрока");
        assert!(!weak.contains_key("graphicsMode") && !weak.contains_key("improvedTransparency"), "ключей нет в файле — не пишем");
        let old = options_for("weak", "1.12.2", &none);
        assert!(!old.contains_key("simulationDistance") && !old.contains_key("entityDistanceScaling") && !old.contains_key("biomeBlendRadius"));
        let file: BTreeMap<String, String> = [("graphicsMode".to_string(), "2".to_string()), ("improvedTransparency".to_string(), "true".to_string())].into();
        let medium = options_for("medium", "1.21.11", &file);
        assert_eq!(medium.get("graphicsMode").map(String::as_str), Some("1"), "Fabulous → детальная");
        assert_eq!(medium.get("improvedTransparency").map(String::as_str), Some("false"));
        assert!(!medium.contains_key("particles"));
        assert_eq!(options_for("weak", "1.21.1", &file).get("graphicsMode").map(String::as_str), Some("0"));
        assert!(options_for("strong", "1.21.1", &file).is_empty(), "мощный ПК — настройки игрока");
    }

    #[test]
    fn zgc_only_on_strong_hardware_with_new_java() {
        assert_eq!(gc_flags(21, 12, 32 * 1024, 8192, ""), Some(vec!["-XX:+UseZGC".to_string(), "-XX:+ZGenerational".to_string()]));
        assert_eq!(gc_flags(25, 12, 32 * 1024, 8192, ""), Some(vec!["-XX:+UseZGC".to_string()]), "ZGenerational устарел с 24");
        assert_eq!(gc_flags(17, 12, 32 * 1024, 8192, ""), None, "на 17 ZGC без поколений");
        assert_eq!(gc_flags(21, 4, 32 * 1024, 8192, ""), None);
        assert_eq!(gc_flags(21, 12, 8 * 1024, 8192, ""), None);
        assert_eq!(gc_flags(21, 12, 32 * 1024, 4096, ""), None, "маленькая куча — G1");
        assert_eq!(gc_flags(21, 12, 32 * 1024, 8192, "-XX:+UseShenandoahGC"), None, "свой сборщик игрока");
    }

    #[test]
    fn explained_in_plain_words() {
        assert_eq!(mod_line("ferrite-core"), ("FerriteCore".to_string(), "игра занимает меньше памяти".to_string()));
        assert_eq!(mod_line("cloth-config").0, "cloth config");
        assert_eq!(option_line("renderDistance", Some("12"), "8"), "Дальность прорисовки: 12 чанков → 8 чанков");
        assert_eq!(option_line("simulationDistance", None, "6"), "Дальность симуляции: 6 чанков");
        assert_eq!(option_line("renderDistance", Some("21"), "2"), "Дальность прорисовки: 21 чанк → 2 чанка");
        assert_eq!(option_line("particles", Some("0"), "1"), "Частицы: все → меньше");
        assert_eq!(option_line("entityDistanceScaling", Some("1.0"), "0.75"), "Дальность отрисовки существ: 100 % → 75 %");
        assert_eq!(option_line("improvedTransparency", Some("true"), "false"), "Улучшенная прозрачность: вкл → выкл");
        let weak = profile(&pc(&[("Intel(R) HD Graphics 520", 128, false)], None, 8, 4));
        let a = advice(&weak, "", &Facts { vsync: true, shaders: true, heap_mb: 8192, need_mb: 4096, ..Facts::default() });
        let ids: Vec<&str> = a.iter().filter_map(|x| x["id"].as_str()).collect();
        assert_eq!(ids, vec!["shaders", "memory", "cap", "dual", "driver"], "по важности, максимум пять");
        assert!(a[1]["text"].as_str().unwrap().contains("выделено 8 ГБ, а сборке хватает 4 ГБ"));
    }

    #[test]
    fn shaders_are_read_from_iris_or_oculus() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!shaders_on(dir.path()));
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(dir.path().join("config/iris.properties"), "shaderPack=x.zip\nenableShaders=false\n").unwrap();
        assert!(!shaders_on(dir.path()));
        std::fs::write(dir.path().join("config/oculus.properties"), "enableShaders = true\n").unwrap();
        assert!(shaders_on(dir.path()));
    }
}
