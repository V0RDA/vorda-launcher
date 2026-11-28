//! Ресурсы exe: значок, манифест (asInvoker, PerMonitorV2, Common Controls 6) и сведения о версии.
/// Системные DLL установщика, которых нет в KnownDLLs: их загрузчик иначе ищет рядом с exe.
const DELAY_LOAD: &[&str] = &["dwmapi.dll", "urlmon.dll", "wintrust.dll", "crypt32.dll", "bcryptprimitives.dll"];

fn main() {
    println!("cargo:rerun-if-changed=assets/vorda.ico");
    println!("cargo:rerun-if-changed=assets/setup.manifest");
    println!("cargo:rerun-if-changed=ui/index.html");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Аудит безопасности R2-3: установщик запускают из «Загрузок», куда можно подложить свою DLL.
    // * /DEPENDENTLOADFLAG:0x800 (LOAD_LIBRARY_SEARCH_SYSTEM32) — статические импорты ищутся только в System32;
    // * не входящие в KnownDLLs системные DLL грузятся отложенно, уже после SetDefaultDllDirectories в main();
    // * CRT вшит (installer/.cargo/config.toml), VCRUNTIME140.dll не нужен.
    // Проверка: installer/assets/peimports.ps1 в build-all.ps1.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        for dll in DELAY_LOAD {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    let dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts: Vec<u16> = version.split(['.', '-']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(4, 0);
    let comma = parts.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    let esc = |p: std::path::PathBuf| p.display().to_string().replace(std::path::MAIN_SEPARATOR, "/");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {comma}
PRODUCTVERSION {comma}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041904B0"
    BEGIN
      VALUE "CompanyName", "VORDA"
      VALUE "FileDescription", "Установка VORDA"
      VALUE "FileVersion", "{version}"
      VALUE "ProductName", "VORDA"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "VORDA-Setup.exe"
      VALUE "LegalCopyright", "VORDA, playvorda.ru"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x419, 1200
  END
END
"#,
        icon = esc(dir.join("assets").join("vorda.ico")),
        manifest = esc(dir.join("assets").join("setup.manifest")),
    );
    let rc_path = out.join("setup.rc");
    std::fs::write(&rc_path, rc).unwrap();
    embed_resource::compile(&rc_path, embed_resource::NONE).manifest_required().unwrap();
}
