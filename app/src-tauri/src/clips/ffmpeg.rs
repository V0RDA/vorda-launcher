//! ffmpeg для Киноленты: поиск, выбор кодировщика H.264 и запуск с прогрессом и отменой.
//! Сборка — LGPL (без libx264): H.264 кодирует видеокарта (NVENC/QuickSync/AMF), Media Foundation Windows
//! или OpenH264. Аргументы передаются списком, без оболочки; рабочая папка — папка момента.
use crate::util::{Cancel, Res};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

/// Порядок предпочтения: аппаратные → Media Foundation (сам выберет железо или программный) → OpenH264.
pub const ENCODERS: &[&str] = &["h264_nvenc", "h264_qsv", "h264_amf", "h264_mf", "libopenh264"];

fn exe_name() -> &'static str {
    if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }
}

/// Файл называется ffmpeg и это обычный файл.
pub fn plausible(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(exe_name())) && crate::util::real_file(path)
}

/// Где искать: ресурсы рядом с лаунчером → `VORDA_FFMPEG` → PATH.
pub fn candidates(exe_dir: Option<&Path>, env: Option<PathBuf>, path_var: Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = exe_dir {
        out.push(dir.join("resources").join("ffmpeg").join(exe_name()));
        out.push(dir.join("ffmpeg").join(exe_name()));
    }
    if let Some(p) = env {
        out.push(p);
    }
    if let Some(var) = path_var {
        out.extend(std::env::split_paths(&var).map(|d| d.join(exe_name())));
    }
    out
}

pub fn locate() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    let dir = exe.as_deref().and_then(Path::parent);
    candidates(dir, std::env::var_os("VORDA_FFMPEG").map(PathBuf::from), std::env::var_os("PATH")).into_iter().find(|p| p.is_absolute() && plausible(p))
}

fn command(ffmpeg: &Path) -> Command {
    let mut c = Command::new(ffmpeg);
    c.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x0000_4000); // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
    }
    for key in crate::platform::process::foreign_env() {
        c.env_remove(key);
    }
    c
}

/// Короткая проверка: версия (первая строка `-version`).
pub fn version(ffmpeg: &Path) -> Option<String> {
    let out = command(ffmpeg).arg("-version").stdout(Stdio::piped()).stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().next().map(|l| crate::util::clean_text(l, 120))
}

/// Кодировщики, которые ffmpeg знает (`-encoders`), в порядке предпочтения.
pub fn listed(encoders_text: &str) -> Vec<&'static str> {
    ENCODERS.iter().copied().filter(|e| encoders_text.lines().any(|l| l.split_whitespace().nth(1) == Some(e))).collect()
}

/// Кодировщик, который реально работает на этом ПК: пробуем закодировать 3 чёрных кадра.
/// Результат запоминается до перезапуска лаунчера.
pub fn pick_encoder(ffmpeg: &Path) -> Option<String> {
    static CACHE: Mutex<Option<(PathBuf, Option<String>)>> = Mutex::new(None);
    if let Ok(cache) = CACHE.lock() {
        if let Some((p, e)) = cache.as_ref() {
            if p == ffmpeg {
                return e.clone();
            }
        }
    }
    let list = command(ffmpeg).args(["-hide_banner", "-encoders"]).stdout(Stdio::piped()).stderr(Stdio::null()).output().ok();
    let text = list.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let found = listed(&text).into_iter().find(|enc| {
        command(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=black:s=256x256:r=30:d=0.1", "-frames:v", "3", "-c:v", enc, "-f", "null", "-"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    });
    let found = found.map(String::from);
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((ffmpeg.to_path_buf(), found.clone()));
    }
    found
}

/// Строка `-progress`: `out_time_us=1234567` (и устаревшее `out_time_ms`, тоже в микросекундах) → секунды.
pub fn progress_seconds(line: &str) -> Option<f32> {
    let (k, v) = line.split_once('=')?;
    if k != "out_time_us" && k != "out_time_ms" {
        return None;
    }
    v.trim().parse::<i64>().ok().filter(|v| *v >= 0).map(|us| us as f32 / 1e6)
}

/// Запуск с прогрессом (0..1) и отменой. Ошибка — с хвостом stderr ffmpeg (до 600 знаков).
pub fn run(ffmpeg: &Path, args: &[String], cwd: &Path, duration: f32, cancel: &Cancel, on_progress: &dyn Fn(f32)) -> Res<()> {
    let mut child = command(ffmpeg)
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Не удалось запустить ffmpeg.")?;
    let stdout = child.stdout.take().ok_or("ffmpeg не отдал вывод.")?;
    let mut stderr = child.stderr.take().ok_or("ffmpeg не отдал вывод.")?;
    let (tx, rx) = mpsc::channel::<f32>();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(s) = progress_seconds(&line) {
                let _ = tx.send(s);
            }
        }
    });
    let errors = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.by_ref().take(256 * 1024).read_to_end(&mut buf);
        let text = String::from_utf8_lossy(&buf).into_owned();
        let tail: String = text.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect();
        tail
    });
    let status = loop {
        if cancel.is_canceled() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return Err(crate::util::CANCELED.into());
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(s) => on_progress((s / duration.max(0.1)).clamp(0.0, 1.0)),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break child.wait().map_err(|_| "ffmpeg завершился с ошибкой.")?;
            }
        }
    };
    let _ = reader.join();
    let tail = errors.join().unwrap_or_default();
    if status.success() {
        on_progress(1.0);
        Ok(())
    } else {
        let tail = crate::util::clean_text(tail.trim(), 600);
        Err(if tail.is_empty() { "ffmpeg не смог собрать ролик.".into() } else { format!("ffmpeg не смог собрать ролик: {tail}") })
    }
}

/// Шрифт для титров: Unbounded из ресурсов лаунчера, иначе системный жирный с кириллицей.
pub fn font() -> Option<PathBuf> {
    let mut list = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
        list.push(dir.join("resources").join("fonts").join("Unbounded-Bold.ttf"));
    }
    if cfg!(windows) {
        let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        for f in ["segoeuib.ttf", "arialbd.ttf", "tahomabd.ttf"] {
            list.push(windir.join("Fonts").join(f));
        }
    } else {
        for f in ["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf"] {
            list.push(PathBuf::from(f));
        }
    }
    list.into_iter().find(|p| crate::util::real_file(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_list_keeps_preference_and_ignores_gpl() {
        let text = " V....D libx264              libx264 H.264 (codec h264)\n V....D h264_mf              H264 via MediaFoundation (codec h264)\n V....D libopenh264          OpenH264 (codec h264)\n V....D h264_nvenc           NVIDIA NVENC (codec h264)\n";
        assert_eq!(listed(text), vec!["h264_nvenc", "h264_mf", "libopenh264"]);
        assert!(listed("").is_empty());
    }

    #[test]
    fn progress_lines() {
        assert_eq!(progress_seconds("out_time_us=2500000"), Some(2.5));
        assert_eq!(progress_seconds("out_time_ms=1000000"), Some(1.0));
        assert_eq!(progress_seconds("out_time_us=N/A"), None);
        assert_eq!(progress_seconds("frame=12"), None);
    }

    #[test]
    fn lookup_order_and_name_check() {
        let dir = tempfile::tempdir().unwrap();
        let list = candidates(Some(dir.path()), Some(PathBuf::from("/x/ffmpeg")), None);
        assert_eq!(list[0], dir.path().join("resources").join("ffmpeg").join(exe_name()));
        assert_eq!(list[2], PathBuf::from("/x/ffmpeg"));
        let fake = dir.path().join("evil.exe");
        std::fs::write(&fake, b"x").unwrap();
        assert!(!plausible(&fake));
        let ok = dir.path().join(exe_name());
        std::fs::write(&ok, b"x").unwrap();
        assert!(plausible(&ok));
    }
}
