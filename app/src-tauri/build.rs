/// Системные DLL лаунчера, которых нет в KnownDLLs: иначе загрузчик ищет их сначала в папке exe.
/// Отложенная загрузка — уже после SetDefaultDllDirectories(System32) в main(). Список — по таблице импорта
/// vorda-launcher.exe (installer/assets/peimports.ps1); comctl32 разрешается через манифест (SxS).
const DELAY_LOAD: &[&str] = &["dwmapi.dll", "crypt32.dll", "secur32.dll", "opengl32.dll", "bcryptprimitives.dll"];

fn main() {
    // Аудит безопасности R2-3: подложенная рядом с exe DLL не должна грузиться вместо системной.
    // * /DEPENDENTLOADFLAG:0x800 (LOAD_LIBRARY_SEARCH_SYSTEM32) — статические импорты DLL ищутся только в System32;
    // * не входящие в KnownDLLs системные DLL — отложенно, после SetDefaultDllDirectories в main();
    // * C-рантайм вшит (.cargo/config.toml).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        for dll in DELAY_LOAD {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    tauri_build::build()
}
