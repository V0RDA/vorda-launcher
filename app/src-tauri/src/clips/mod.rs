//! «Кинолента» (AUDIT-LAUNCHER 4.1, проект — `docs/features/clips.md`): моменты из игры → вертикальный ролик 9:16
//! под бит VORDA с подписью, водяным знаком и ссылкой-приглашением. Всё локально: модуль не ходит в сеть.
pub mod beat;
pub mod edit;
pub mod ffmpeg;
pub mod moment;
pub mod store;

use crate::util::{self, Cancel, Res};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const SETTINGS_FILE: &str = "clips-settings.json";
pub const PACK_FILE: &str = "vorda-clips.json";

/// Внутренний флаг: Кинолента — сюрприз к обновлению 01.12, в публичных сборках её нет.
/// Включается только при сборке: `VORDA_CLIPS=1 npm run tauri build` (интерфейс — `VITE_VORDA_CLIPS=1`, см. app/src/lib/clips/flag.ts).
/// Выключено → команды `clips_*` отвечают «Команда недоступна.», а мод получает не настройки, а удалённый файл —
/// и компоновщик выбрасывает весь модуль из релизного exe.
pub const ENABLED: bool = match option_env!("VORDA_CLIPS") {
    Some(v) => matches!(v.as_bytes(), b"1"),
    None => false,
};
pub const OFF: &str = "Команда недоступна.";
const LIMITS_MB: (u32, u32) = (512, 20 * 1024);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Events {
    pub boss: bool,
    pub rare_kill: bool,
    pub death: bool,
    pub find: bool,
    pub advancement: bool,
    pub record: bool,
}

impl Default for Events {
    fn default() -> Self {
        Self { boss: true, rare_kill: true, death: true, find: true, advancement: true, record: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Запись моментов в игре (мод Nexus).
    pub enabled: bool,
    /// Качество записи: `auto` (720p, мод сам снижает), `720`, `1080`.
    pub quality: String,
    pub blur_names: bool,
    pub events: Events,
    /// Лимит места под моменты, МБ.
    pub limit_mb: u32,
    /// Бит: `auto` (по типу момента), `pulse`, `drift`, `epic`.
    pub style: String,
    /// Длина ролика, с.
    pub length: u32,
    /// Ссылка-приглашение на ролике.
    pub invite: bool,
    /// Вертикаль 1920 (иначе 1280).
    pub full_hd: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            quality: "auto".into(),
            blur_names: true,
            events: Events::default(),
            limit_mb: 2048,
            style: "auto".into(),
            length: 15,
            invite: false,
            full_hd: true,
        }
    }
}

impl Settings {
    pub fn load(profile: &Path) -> Settings {
        util::read_json::<Settings>(&profile.join(SETTINGS_FILE), 64 * 1024).ok().flatten().map(|s| s.normalized()).unwrap_or_default()
    }

    fn normalized(mut self) -> Settings {
        if !["auto", "720", "1080"].contains(&self.quality.as_str()) {
            self.quality = "auto".into();
        }
        if self.style != "auto" && beat::Style::parse(&self.style).is_none() {
            self.style = "auto".into();
        }
        self.limit_mb = self.limit_mb.clamp(LIMITS_MB.0, LIMITS_MB.1);
        self.length = self.length.clamp(6, 24);
        self
    }

    /// Частичное обновление из интерфейса; неизвестные поля и неверные значения — ошибка, а не тихая правка.
    pub fn patch(profile: &Path, patch: &Value) -> Res<Settings> {
        let obj = patch.as_object().ok_or("Настройки Киноленты должны быть объектом.")?;
        let mut current = serde_json::to_value(Settings::load(profile)).map_err(|_| "Не удалось прочитать настройки.")?;
        for (k, v) in obj {
            let slot = current.get_mut(k).ok_or_else(|| format!("Неизвестная настройка Киноленты: {k}."))?;
            if k == "events" {
                let ev = v.as_object().ok_or("Неверный список событий.")?;
                for (e, on) in ev {
                    let s = slot.get_mut(e).ok_or("Неизвестное событие.")?;
                    *s = Value::Bool(on.as_bool().ok_or("Событие включается да/нет.")?);
                }
            } else {
                *slot = v.clone();
            }
        }
        let next: Settings = serde_json::from_value(current).map_err(|_| "Неверное значение настройки Киноленты.")?;
        if next != next.clone().normalized() {
            return Err("Значение настройки Киноленты вне допустимого.".into());
        }
        util::write_json(&profile.join(SETTINGS_FILE), &next)?;
        Ok(next)
    }
}

/// Готовность Киноленты на этом ПК.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub ready: bool,
    /// Почему не готово (для человека).
    pub reason: Option<String>,
    pub ffmpeg: Option<String>,
    pub ffmpeg_version: Option<String>,
    pub encoder: Option<String>,
    pub used_bytes: u64,
    pub limit_bytes: u64,
    pub count: usize,
}

pub fn status(profile: &Path, store: &store::Store) -> Status {
    let settings = Settings::load(profile);
    let ffmpeg = ffmpeg::locate();
    let encoder = ffmpeg.as_deref().and_then(ffmpeg::pick_encoder);
    let reason = match (&ffmpeg, &encoder) {
        (None, _) => Some("Нет ffmpeg: переустанови лаунчер или положи ffmpeg.exe в папку resources\\ffmpeg.".into()),
        (Some(_), None) => Some("ffmpeg не нашёл рабочий кодировщик H.264 (видеокарта, Media Foundation или OpenH264).".into()),
        _ => None,
    };
    Status {
        ready: reason.is_none(),
        reason,
        ffmpeg_version: ffmpeg.as_deref().and_then(ffmpeg::version),
        ffmpeg: ffmpeg.map(|p| p.display().to_string()),
        encoder,
        used_bytes: store.used(),
        limit_bytes: settings.limit_mb as u64 * 1024 * 1024,
        count: store.list().len(),
    }
}

/// `config/vorda-clips.json` для мода (пишет лаунчер при каждом запуске сборки с Nexus).
pub fn pack_config(settings: &Settings, ffmpeg: Option<&Path>, encoder: Option<&str>) -> Value {
    let usable = settings.enabled && ffmpeg.is_some() && encoder.is_some();
    json!({
        "version": 1,
        "enabled": usable,
        "ffmpeg": if usable { ffmpeg.map(|p| p.display().to_string()) } else { None },
        "encoder": if usable { encoder } else { None },
        "height": if settings.quality == "1080" { 1080 } else { 720 },
        "fps": 30,
        "seconds": 32,
        "blurNames": settings.blur_names,
        "events": settings.events,
    })
}

pub fn write_pack_config(profile: &Path, pack_dir: &Path) -> Res<()> {
    if !ENABLED {
        // Убираем следы внутренних проверок: без файла мод не пишет ничего.
        let _ = std::fs::remove_file(pack_dir.join("config").join(PACK_FILE));
        return Ok(());
    }
    let settings = Settings::load(profile);
    let ffmpeg = if settings.enabled { ffmpeg::locate() } else { None };
    let encoder = ffmpeg.as_deref().and_then(ffmpeg::pick_encoder);
    let config = pack_dir.join("config");
    if !util::real_dir(pack_dir) {
        return Err("Папка сборки недоступна.".into());
    }
    std::fs::create_dir_all(&config).map_err(|_| "Папка config сборки недоступна.")?;
    if !util::real_dir(&config) {
        return Err("Папка config сборки ссылается на другое место.".into());
    }
    util::write_json(&config.join(PACK_FILE), &pack_config(&settings, ffmpeg.as_deref(), encoder.as_deref()))
}

/// Что игрок выбрал в окне монтажа.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RenderRequest {
    pub style: Option<String>,
    pub length: Option<u32>,
    pub caption: Option<String>,
    /// Код приглашения (10 знаков, «Приглашение по ссылке»); пусто — на ролике просто playvorda.ru.
    pub invite_code: Option<String>,
    pub blur_names: Option<bool>,
    pub full_hd: Option<bool>,
}

/// Текст под водяным знаком.
pub fn footer(invite_code: Option<&str>) -> String {
    match invite_code.filter(|c| (4..=16).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')) {
        Some(code) => format!("playvorda.ru/i/{code}"),
        None => "playvorda.ru".into(),
    }
}

fn jobs() -> &'static Mutex<HashMap<String, Cancel>> {
    static JOBS: std::sync::OnceLock<Mutex<HashMap<String, Cancel>>> = std::sync::OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn cancel_render(id: &str) -> bool {
    jobs().lock().ok().and_then(|j| j.get(id).cloned()).map(|c| c.cancel()).is_some()
}

/// Сборка ролика. Прогресс 0..1 — в `on_progress`. Результат — карточка момента с готовым роликом.
pub fn render(profile: &Path, store: &store::Store, id: &str, req: &RenderRequest, on_progress: &dyn Fn(f32)) -> Res<store::Item> {
    let settings = Settings::load(profile);
    let m = store.moment(id)?;
    let dir = store.dir(id)?;
    if !m.video.files.iter().all(|f| util::real_file(&dir.join(f))) {
        return Err("Запись этого момента удалена — ролик собрать не из чего.".into());
    }
    let ffmpeg = ffmpeg::locate().ok_or("Нет ffmpeg: переустанови лаунчер.")?;
    let encoder = ffmpeg::pick_encoder(&ffmpeg).ok_or("Не найден рабочий кодировщик H.264.")?;
    let font = ffmpeg::font().ok_or("Не найден шрифт для титров.")?;
    let font = edit::filter_path(&font.display().to_string()).ok_or("Путь к шрифту не подходит для ffmpeg.")?;

    let style_name = req.style.clone().unwrap_or_else(|| settings.style.clone());
    let style = beat::Style::parse(&style_name).unwrap_or_else(|| beat::Style::for_kind(&m.kind));
    let opts = edit::Options {
        length: req.length.unwrap_or(settings.length).clamp(6, 24) as f32,
        style,
        out_height: if req.full_hd.unwrap_or(settings.full_hd) { 1920 } else { 1280 },
        blur_names: req.blur_names.unwrap_or(settings.blur_names),
    };
    let plan = edit::plan(&m, &opts);
    let caption = req.caption.as_deref().map(|c| util::clean_text(&c.replace('\n', " "), 60)).filter(|c| !c.is_empty()).unwrap_or_else(|| moment::caption(&m));
    let invite = if settings.invite || req.invite_code.is_some() { req.invite_code.as_deref() } else { None };

    let cancel = Cancel::new();
    {
        let mut j = jobs().lock().map_err(|_| "Сборка ролика недоступна.")?;
        if j.contains_key(id) {
            return Err("Этот ролик уже собирается.".into());
        }
        j.insert(id.to_string(), cancel.clone());
    }
    let result = (|| -> Res<store::Item> {
        std::fs::write(dir.join("beat.wav"), beat::synth(style, plan.duration, plan.event)).map_err(|_| "Не удалось записать бит.")?;
        std::fs::write(dir.join("caption.txt"), edit::wrap(&caption, 18)).map_err(|_| "Не удалось записать подпись.")?;
        std::fs::write(dir.join("footer.txt"), footer(invite)).map_err(|_| "Не удалось записать подпись.")?;
        std::fs::write(dir.join("list.txt"), edit::concat_list(&m.video.files)).map_err(|_| "Не удалось записать список сегментов.")?;
        let temp = format!(".render-{}.mp4", std::process::id());
        let args = edit::render_args(&plan, &font, &encoder, &temp);
        let run = ffmpeg::run(&ffmpeg, &args, &dir, plan.duration, &cancel, on_progress);
        for f in ["beat.wav", "caption.txt", "footer.txt"] {
            let _ = std::fs::remove_file(dir.join(f));
        }
        if let Err(e) = run {
            let _ = std::fs::remove_file(dir.join(&temp));
            return Err(e);
        }
        std::fs::rename(dir.join(&temp), dir.join(store::OUTPUT)).map_err(|_| "Не удалось сохранить ролик.")?;
        let bytes = std::fs::metadata(dir.join(store::OUTPUT)).map(|m| m.len()).unwrap_or(0);
        let mut meta = store.meta(id);
        meta.rendered = Some(store::Rendered { at: util::iso_now(), bytes, seconds: plan.duration, caption: caption.clone() });
        store.save_meta(id, &meta)?;
        store.list().into_iter().find(|i| i.id == id).ok_or_else(|| "Момент пропал во время сборки.".into())
    })();
    if let Ok(mut j) = jobs().lock() {
        j.remove(id);
    }
    result
}

/// Превью момента (кадр события): создаётся при первом запросе.
pub fn thumb(store: &store::Store, id: &str) -> Res<PathBuf> {
    let dir = store.dir(id)?;
    let path = dir.join("thumb.jpg");
    if util::real_file(&path) {
        return Ok(path);
    }
    let m = store.moment(id)?;
    let ffmpeg = ffmpeg::locate().ok_or("Нет ffmpeg.")?;
    std::fs::write(dir.join("list.txt"), edit::concat_list(&m.video.files)).map_err(|_| "Не удалось подготовить превью.")?;
    ffmpeg::run(&ffmpeg, &edit::thumb_args(m.video.event), &dir, 1.0, &Cancel::new(), &|_| {})?;
    if util::real_file(&path) { Ok(path) } else { Err("Не удалось сделать превью.".into()) }
}

/// Файл для показа в лаунчере: `thumb` или `video` (готовый ролик). Байты уходят в интерфейс как Blob.
pub fn media(store: &store::Store, id: &str, kind: &str) -> Res<Vec<u8>> {
    let path = match kind {
        "thumb" => thumb(store, id)?,
        "video" => store.dir(id)?.join(store::OUTPUT),
        _ => return Err("Неизвестный тип файла.".into()),
    };
    util::read_limited(&path, 96 * 1024 * 1024)?.ok_or_else(|| "Ролик ещё не собран.".into())
}

// ---------- Поделиться ----------

/// Папка «Видео\VORDA» пользователя.
pub fn videos_dir() -> Res<PathBuf> {
    let home = crate::platform::paths::home().ok_or("Не найдена папка пользователя.")?;
    Ok(home.join("Videos").join("VORDA"))
}

/// «Сохранить»: копия ролика в `Видео\VORDA\VORDA-<id>.mp4`. Возвращает путь.
pub fn export(store: &store::Store, id: &str, target_dir: Option<&Path>) -> Res<PathBuf> {
    let from = store.dir(id)?.join(store::OUTPUT);
    if !util::real_file(&from) {
        return Err("Сначала собери ролик.".into());
    }
    let dir = match target_dir {
        Some(d) => d.to_path_buf(),
        None => videos_dir()?,
    };
    std::fs::create_dir_all(&dir).map_err(|_| "Не удалось создать папку для ролика.")?;
    if !util::real_dir(&dir) {
        return Err("Папка для ролика недоступна.".into());
    }
    let to = dir.join(format!("VORDA-{id}.mp4"));
    std::fs::copy(&from, &to).map_err(|_| "Не удалось сохранить ролик — проверь место на диске.")?;
    Ok(to)
}

/// «Открыть папку»: Проводник с выделенным роликом (или папка момента).
pub fn reveal(store: &store::Store, id: &str) -> Res<()> {
    let dir = store.dir(id)?;
    let file = dir.join(store::OUTPUT);
    #[cfg(windows)]
    if util::real_file(&file) {
        use std::os::windows::process::CommandExt;
        // В путях Windows не бывает кавычек — путь из нашей же папки данных.
        let arg = format!("/select,\"{}\"", file.display());
        return std::process::Command::new("explorer.exe").raw_arg(arg).spawn().map(|_| ()).map_err(|_| "Не удалось открыть Проводник.".into());
    }
    let _ = file;
    crate::system::open_folder(&dir)
}

/// «Скопировать»: ролик в буфер обмена как файл — вставляется в Telegram, VK, Проводник.
pub fn copy_to_clipboard(store: &store::Store, id: &str) -> Res<()> {
    let file = store.dir(id)?.join(store::OUTPUT);
    if !util::real_file(&file) {
        return Err("Сначала собери ролик.".into());
    }
    #[cfg(windows)]
    {
        // Напрямую через API буфера обмена (CF_HDROP), без скрытого PowerShell (Защитник, 27.11).
        crate::platform::clipboard::copy_file_windows(&file)
    }
    // Linux: wl-copy / xclip, `text/uri-list` (platform::clipboard).
    #[cfg(target_os = "linux")]
    {
        crate::platform::clipboard::copy_file(&file)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err("Копирование файла в буфер пока есть только в Windows и Linux — нажми «Открыть папку».".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_patch_validates() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        assert_eq!(Settings::load(d), Settings::default());
        let s = Settings::patch(d, &json!({"blurNames": false, "events": {"death": false}, "limitMb": 4096, "style": "epic"})).unwrap();
        assert!(!s.blur_names && !s.events.death && s.events.boss && s.limit_mb == 4096 && s.style == "epic");
        assert_eq!(Settings::load(d), s);
        for bad in [json!({"nope": 1}), json!({"limitMb": 10}), json!({"style": "techno"}), json!({"quality": "4k"}), json!({"events": {"x": true}}), json!({"enabled": "yes"}), json!([1])] {
            assert!(Settings::patch(d, &bad).is_err(), "{bad}");
        }
        assert_eq!(Settings::load(d), s, "неудачный патч не меняет файл");
    }

    #[test]
    fn pack_config_never_points_the_mod_at_nothing() {
        let s = Settings::default();
        let ff = PathBuf::from(r"C:\VORDA\resources\ffmpeg\ffmpeg.exe");
        let on = pack_config(&s, Some(&ff), Some("h264_mf"));
        assert_eq!(on["enabled"], true);
        assert_eq!(on["encoder"], "h264_mf");
        assert_eq!(on["height"], 720);
        assert_eq!(on["events"]["rareKill"], true);
        let off = pack_config(&s, None, None);
        assert_eq!(off["enabled"], false);
        assert!(off["ffmpeg"].is_null() && off["encoder"].is_null());
        let disabled = pack_config(&Settings { enabled: false, ..s }, Some(&ff), Some("h264_mf"));
        assert_eq!(disabled["enabled"], false);
    }

    #[test]
    fn footer_only_takes_clean_codes() {
        assert_eq!(footer(Some("Kx7Pq2mWa9")), "playvorda.ru/i/Kx7Pq2mWa9");
        assert_eq!(footer(None), "playvorda.ru");
        for bad in ["", "a b", "x/../y", "%{pts}", &"a".repeat(40)] {
            assert_eq!(footer(Some(bad)), "playvorda.ru", "{bad}");
        }
    }

    /// Полный прогон с настоящим ffmpeg: `VORDA_FFMPEG=…\ffmpeg.exe cargo test clips -- --ignored`.
    #[test]
    #[ignore]
    fn renders_a_real_vertical_clip() {
        let ff = ffmpeg::locate().expect("нужен ffmpeg (VORDA_FFMPEG)");
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path();
        let inst = data.join("instances");
        let id = "20261120-184502-boss";
        let src = inst.join("pack").join("vorda-clips").join(id);
        std::fs::create_dir_all(&src).unwrap();
        // «Игра»: 12 сегментов по 2 с, 1280×720, 30 к/с — так их пишет мод.
        let st = std::process::Command::new(&ff)
            .current_dir(&src)
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=24", "-c:v", &ffmpeg::pick_encoder(&ff).unwrap(), "-g", "60", "-f", "segment", "-segment_time", "2", "-reset_timestamps", "1", "seg_%03d.ts"])
            .status()
            .unwrap();
        assert!(st.success());
        let mut m = moment::sample();
        m.video.files = (0..12).map(|i| format!("seg_{i:03}.ts")).collect();
        std::fs::write(src.join("moment.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        let store = store::Store::new(data.join("moments"));
        assert_eq!(store.import(&inst), 1);
        let t0 = std::time::Instant::now();
        let item = render(data, &store, id, &RenderRequest { invite_code: Some("Kx7Pq2mWa9".into()), ..Default::default() }, &|p| eprintln!("{:.0}%", p * 100.0)).unwrap();
        eprintln!("ролик собран за {:?}", t0.elapsed());
        let r = item.rendered.unwrap();
        assert!(r.bytes > 100_000 && r.seconds > 10.0);
        assert!(!media(&store, id, "thumb").unwrap().is_empty());
        // Для ручного просмотра: VORDA_CLIPS_OUT=<папка> — туда кладутся ролик и превью.
        if let Some(out) = std::env::var_os("VORDA_CLIPS_OUT").map(PathBuf::from) {
            std::fs::create_dir_all(&out).unwrap();
            let dir = store.dir(id).unwrap();
            std::fs::copy(dir.join(store::OUTPUT), out.join("vorda-clip.mp4")).unwrap();
            std::fs::copy(dir.join("thumb.jpg"), out.join("thumb.jpg")).unwrap();
            eprintln!("ролик: {}", out.join("vorda-clip.mp4").display());
        }
    }
}
