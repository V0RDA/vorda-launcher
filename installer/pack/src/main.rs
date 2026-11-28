//! vorda-pack — собирает VORDA-Setup.exe: заготовка установщика + полезная нагрузка (VPK1) в ресурсе RCDATA.
//!
//! Нагрузка лежит ресурсом, а не «хвостом» за концом файла: так exe можно подписать Authenticode
//! после упаковки, и подпись останется действительной.
//!
//! ```text
//! vorda-pack --stub target\release\vorda-setup-stub.exe --app-dir <папка лаунчера>
//!            --version 2.0.0 --out target\release\VORDA-Setup.exe [--app-exe vorda-launcher.exe] [--level 19]
//! ```

use std::path::{Path, PathBuf};
use std::time::Instant;

pub const RESOURCE_NAME: &str = "VORDAPAYLOAD";
const UNINSTALLER: &str = "uninstall.exe";

struct Args {
    stub: PathBuf,
    app_dir: PathBuf,
    version: String,
    out: PathBuf,
    app_exe: String,
    level: i32,
}

fn parse() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let (mut stub, mut app_dir, mut version, mut out) = (None, None, None, None);
    let mut app_exe = "vorda-launcher.exe".to_string();
    let mut level = 19;
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or(format!("после {arg} нужно значение"));
        match arg.as_str() {
            "--stub" => stub = Some(PathBuf::from(value()?)),
            "--app-dir" => app_dir = Some(PathBuf::from(value()?)),
            "--version" => version = Some(value()?),
            "--out" => out = Some(PathBuf::from(value()?)),
            "--app-exe" => app_exe = value()?,
            "--level" => level = value()?.parse().map_err(|_| "--level: число 1..22")?,
            "--help" | "-h" => return Err(USAGE.into()),
            other => return Err(format!("неизвестный аргумент {other}\n{USAGE}")),
        }
    }
    Ok(Args {
        stub: stub.ok_or("нужен --stub")?,
        app_dir: app_dir.ok_or("нужен --app-dir")?,
        version: version.ok_or("нужен --version")?,
        out: out.ok_or("нужен --out")?,
        app_exe,
        level,
    })
}

const USAGE: &str = "vorda-pack --stub <stub.exe> --app-dir <папка> --version <x.y.z> --out <VORDA-Setup.exe> [--app-exe vorda-launcher.exe] [--level 19]";

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk(root, &path, out)?;
        } else {
            let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            // Отладочные символы и временные файлы сборки в установщик не берём.
            if rel.ends_with(".pdb") || rel.ends_with(".d") || rel.eq_ignore_ascii_case(UNINSTALLER) {
                continue;
            }
            out.push((rel, path));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn embed(out: &Path, data: &[u8]) -> Result<(), String> {
    use windows_sys::Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let file: Vec<u16> = out.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let name = wide(RESOURCE_NAME);
    unsafe {
        let handle = BeginUpdateResourceW(file.as_ptr(), 0);
        if handle.is_null() {
            return Err(format!("BeginUpdateResource: {}", std::io::Error::last_os_error()));
        }
        // RT_RCDATA = 10, язык нейтральный.
        let ok = UpdateResourceW(handle, 10 as _, name.as_ptr(), 0, data.as_ptr() as _, data.len() as u32);
        if ok == 0 {
            let error = std::io::Error::last_os_error();
            EndUpdateResourceW(handle, 1);
            return Err(format!("UpdateResource: {error}"));
        }
        if EndUpdateResourceW(handle, 0) == 0 {
            return Err(format!("EndUpdateResource: {}", std::io::Error::last_os_error()));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn embed(_: &Path, _: &[u8]) -> Result<(), String> {
    Err("упаковка возможна только в Windows".into())
}

fn run() -> Result<(), String> {
    let args = parse()?;
    let started = Instant::now();
    let mut files = Vec::new();
    walk(&args.app_dir, &args.app_dir, &mut files).map_err(|e| format!("папка лаунчера {}: {e}", args.app_dir.display()))?;
    if !files.iter().any(|(rel, _)| rel == &args.app_exe) {
        return Err(format!("в {} нет {}", args.app_dir.display(), args.app_exe));
    }
    // Деинсталлятор — та же заготовка без нагрузки: подписанный stub остаётся подписанным.
    files.push((UNINSTALLER.into(), args.stub.clone()));
    let payload = vorda_payload::write::build(&files, "VORDA", &args.version, &args.app_exe, args.level).map_err(|e| e.to_string())?;
    let raw: u64 = files.iter().map(|(_, p)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
    if let Some(dir) = args.out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::copy(&args.stub, &args.out).map_err(|e| format!("копирование заготовки: {e}"))?;
    if let Err(error) = embed(&args.out, &payload) {
        let _ = std::fs::remove_file(&args.out);
        return Err(error);
    }
    let stub = std::fs::metadata(&args.stub).map(|m| m.len()).unwrap_or(0);
    let total = std::fs::metadata(&args.out).map(|m| m.len()).unwrap_or(0);
    let mb = |b: u64| b as f64 / 1_048_576.0;
    println!("VORDA-Setup {}: {} файлов", args.version, files.len());
    println!("  заготовка установщика: {:.2} МБ", mb(stub));
    println!("  лаунчер: {:.2} МБ → zstd {:.2} МБ", mb(raw), mb(payload.len() as u64));
    println!("  итог: {} — {:.2} МБ ({:.1} с)", args.out.display(), mb(total), started.elapsed().as_secs_f32());
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("vorda-pack: {error}");
        std::process::exit(1);
    }
}
