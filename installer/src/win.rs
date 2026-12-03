//! Тонкий слой над Win32: реестр, ярлыки, папки оболочки, диски, процессы, WebView2, диалоги.
#![allow(clippy::missing_safety_doc)]

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HWND, LPARAM, WPARAM};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ,
};

pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

fn from_wide(buf: &[u16]) -> PathBuf {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    PathBuf::from(OsString::from_wide(&buf[..len]))
}

// ───────────────────────── Реестр (HKCU) ─────────────────────────

pub const HKCU: HKEY = HKEY_CURRENT_USER;

fn check(code: u32, what: &str) -> std::io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::new(std::io::Error::from_raw_os_error(code as i32).kind(), format!("{what}: {}", std::io::Error::from_raw_os_error(code as i32))))
    }
}

pub fn reg_set_str(key: &str, name: &str, value: &str) -> std::io::Result<()> {
    let data = wide(value);
    let code = unsafe {
        RegSetKeyValueW(HKCU, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, data.as_ptr() as _, (data.len() * 2) as u32)
    };
    check(code, key)
}

pub fn reg_set_dword(key: &str, name: &str, value: u32) -> std::io::Result<()> {
    let code = unsafe { RegSetKeyValueW(HKCU, wide(key).as_ptr(), wide(name).as_ptr(), REG_DWORD, &value as *const u32 as _, 4) };
    check(code, key)
}

pub fn reg_get_str(key: &str, name: &str) -> Option<String> {
    let (k, n) = (wide(key), wide(name));
    let mut size = 0u32;
    unsafe {
        if RegGetValueW(HKCU, k.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        let mut size = (buf.len() * 2) as u32;
        if RegGetValueW(HKCU, k.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut size) != ERROR_SUCCESS {
            return None;
        }
        Some(from_wide(&buf).to_string_lossy().into_owned())
    }
}

pub fn reg_delete_value(key: &str, name: &str) -> std::io::Result<()> {
    let code = unsafe { RegDeleteKeyValueW(HKCU, wide(key).as_ptr(), wide(name).as_ptr()) };
    if code == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(code, key) }
}

pub fn reg_delete_tree(key: &str) -> std::io::Result<()> {
    let k = wide(key);
    let code = unsafe { RegDeleteTreeW(HKCU, k.as_ptr()) };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(code, key)?;
    // RegDeleteTreeW чистит содержимое; сам пустой ключ удаляем отдельно.
    let code = unsafe { windows_sys::Win32::System::Registry::RegDeleteKeyW(HKCU, k.as_ptr()) };
    if code == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(code, key) }
}

// ───────────────────────── Папки оболочки ─────────────────────────

pub enum Folder {
    Desktop,
    Programs,
    RoamingAppData,
    LocalAppData,
}

pub fn known_folder(which: Folder) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    let id = match which {
        Folder::Desktop => &FOLDERID_Desktop,
        Folder::Programs => &FOLDERID_Programs,
        Folder::RoamingAppData => &FOLDERID_RoamingAppData,
        Folder::LocalAppData => &FOLDERID_LocalAppData,
    };
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = PathBuf::from(OsString::from_wide(raw.as_wide()));
        windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as _));
        Some(path)
    }
}

/// Сообщает Проводнику, что ярлыки на рабочем столе изменились (иначе значок появляется не сразу).
pub fn notify_shell() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as _, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}

// ───────────────────────── Ярлыки ─────────────────────────

pub struct ComGuard(bool);
impl ComGuard {
    pub fn init() -> ComGuard {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        ComGuard(hr.is_ok())
    }
}
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

/// Создаёт `.lnk`. `app_id` — AppUserModelID лаунчера: без него уведомления Windows и группировка
/// на панели задач у установленного Tauri-приложения работают неверно.
pub fn create_shortcut(lnk: &Path, target: &Path, args: &str, description: &str, app_id: &str) -> std::io::Result<()> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let _com = ComGuard::init();
    let io = |e: windows::core::Error| std::io::Error::other(format!("ярлык {}: {e}", lnk.display()));
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(io)?;
        link.SetPath(&HSTRING::from(target.as_os_str())).map_err(io)?;
        link.SetArguments(&HSTRING::from(args)).map_err(io)?;
        if let Some(dir) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())).map_err(io)?;
        }
        link.SetDescription(&HSTRING::from(description)).map_err(io)?;
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0).map_err(io)?;
        let store: IPropertyStore = link.cast().map_err(io)?;
        store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(app_id)).map_err(io)?;
        store.Commit().map_err(io)?;
        if let Some(dir) = lnk.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file: IPersistFile = link.cast().map_err(io)?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true).map_err(io)?;
    }
    Ok(())
}

/// Куда указывает ярлык (None — ярлыка нет или он не читается).
pub fn shortcut_target(lnk: &Path) -> Option<PathBuf> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};
    if !lnk.is_file() {
        return None;
    }
    let _com = ComGuard::init();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        Some(from_wide(&buf))
    }
}

// ───────────────────────── Диски ─────────────────────────

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    /// `C:\`
    pub root: String,
    pub label: String,
    pub free: u64,
    pub total: u64,
    pub removable: bool,
    pub system: bool,
}

pub fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_ascii_uppercase() + "\\"
}

/// Свободное место для текущего пользователя (с учётом квот) на томе, где лежит `path` или его ближайший предок.
pub fn free_space(path: &Path) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut probe = Some(path);
    while let Some(dir) = probe {
        if dir.is_dir() {
            let (mut free, mut total) = (0u64, 0u64);
            let ok = unsafe { GetDiskFreeSpaceExW(wide(dir).as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
            return (ok != 0).then_some((free, total));
        }
        probe = dir.parent();
    }
    None
}

pub fn drives() -> Vec<Drive> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    let system = system_drive();
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let root = format!("{}:\\", (b'A' + i) as char);
            let w = wide(&root);
            let kind = unsafe { GetDriveTypeW(w.as_ptr()) };
            // Сетевые, CD и RAM-диски не предлагаем: сборки с них грузятся медленно или пропадают.
            if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
                return None;
            }
            let (free, total) = free_space(Path::new(&root))?;
            if total == 0 {
                return None;
            }
            let mut name = [0u16; 261];
            unsafe {
                GetVolumeInformationW(w.as_ptr(), name.as_mut_ptr(), name.len() as u32, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0);
            }
            Some(Drive {
                system: root.eq_ignore_ascii_case(&system),
                root,
                label: from_wide(&name).to_string_lossy().into_owned(),
                free,
                total,
                removable: kind == DRIVE_REMOVABLE,
            })
        })
        .collect()
}

// ───────────────────────── Процессы ─────────────────────────

/// PID процессов, чей exe лежит внутри `dir`.
pub fn processes_in(dir: &Path) -> Vec<u32> {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    let prefix = crate::layout::norm(dir);
    let me = std::process::id();
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            let pid = entry.th32ProcessID;
            if pid != me && pid != 0 {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if !handle.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) != 0 {
                        let image = crate::layout::norm(&from_wide(&buf[..len as usize]));
                        if image.starts_with(&(prefix.clone() + "\\")) {
                            out.push(pid);
                        }
                    }
                    CloseHandle(handle);
                }
            }
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// Путь exe родительского процесса (кто нас запустил) — пока он ещё жив. 29.11: лаунчер 2.0.1 зовёт обновление без
/// --root; по его пути установщик находит ту самую копию, а не ту, что записана в реестре (у кого их две).
pub fn parent_exe() -> Option<PathBuf> {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    let me = std::process::id();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut parent = 0u32;
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            if entry.th32ProcessID == me {
                parent = entry.th32ParentProcessID;
                break;
            }
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
        if parent == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, parent);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(handle);
        ok.then(|| PathBuf::from(from_wide(&buf[..len as usize])))
    }
}

/// Просит процессы закрыться (WM_CLOSE окнам), ждёт до `grace`, затем завершает принудительно.
pub fn close_processes(pids: &[u32], grace: std::time::Duration) {
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_TERMINATE, PROCESS_SYNCHRONIZE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> i32 {
        let pids = &*(data as *const Vec<u32>);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pids.contains(&pid) {
            PostMessageW(hwnd, WM_CLOSE, 0 as WPARAM, 0);
        }
        1
    }
    let list = pids.to_vec();
    unsafe {
        EnumWindows(Some(each), &list as *const Vec<u32> as LPARAM);
    }
    let deadline = std::time::Instant::now() + grace;
    for &pid in pids {
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
            if handle.is_null() {
                continue;
            }
            let left = deadline.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
            if WaitForSingleObject(handle, left) != 0 {
                TerminateProcess(handle, 1);
                WaitForSingleObject(handle, 3000);
            }
            CloseHandle(handle);
        }
    }
}

/// Запуск без наследования консоли установщика.
pub fn spawn_detached(exe: &Path, args: &[&str]) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    std::process::Command::new(exe)
        .args(args)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}

// Самоудаления через скрытый cmd («ping 127.0.0.1 -n 4 & rd /s /q …») больше нет: Защитник считал это поведением
// вредоноса (Behavior:Win32/DefenseEvasion.A!ml, 27.11). Временные папки — см. leftovers.rs.

pub fn open_in_explorer(path: &Path) {
    let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
}

pub fn open_url(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

// ───────────────────────── Права на папку установки (аудит безопасности R2-6) ─────────────────────────
//
// C:\VORDA (корень по умолчанию у всех с кириллицей в имени пользователя) и X:\VORDA наследуют от корня диска
// «Прошедшие проверку: изменение»: другой пользователь ПК мог бы подменить vorda-launcher.exe или Java.
// Поэтому корень вне профиля закрывается: полный доступ только владельцу, SYSTEM и администраторам, без наследования.

/// Учётная запись этого процесса (буфер TOKEN_USER; u64 — ради выравнивания указателей внутри).
fn token_user() -> std::io::Result<Vec<u64>> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut len = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
        let mut buf = vec![0u64; (len as usize).div_ceil(8).max(8)];
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut len);
        CloseHandle(token);
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(buf)
    }
}

fn token_sid(buf: &[u64]) -> windows_sys::Win32::Security::PSID {
    unsafe { (*(buf.as_ptr() as *const windows_sys::Win32::Security::TOKEN_USER)).User.Sid }
}

fn sid_text(sid: windows_sys::Win32::Security::PSID) -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    unsafe {
        let mut text = std::ptr::null_mut();
        if ConvertSidToStringSidW(sid, &mut text) == 0 || text.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let out = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        Some(out)
    }
}

/// SID этого пользователя строкой («S-1-5-21-…»).
pub fn my_sid() -> std::io::Result<String> {
    let buf = token_user()?;
    sid_text(token_sid(&buf)).ok_or_else(std::io::Error::last_os_error)
}

/// Что известно о правах папки.
#[derive(Debug)]
pub struct FolderSecurity {
    /// Владелец — этот пользователь, администраторы или SYSTEM (не другой обычный пользователь ПК).
    pub owner_ok: bool,
    pub owner: String,
    /// DACL защищён от наследования с диска.
    pub protected: bool,
    /// SID из разрешающих записей DACL.
    pub allowed: Vec<String>,
}

pub fn folder_security(dir: &Path) -> std::io::Result<FolderSecurity> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        AclSizeInformation, EqualSid, GetAce, GetAclInformation, GetSecurityDescriptorControl, IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid,
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, SE_DACL_PROTECTED,
    };
    let me = token_user()?;
    unsafe {
        let (mut owner, mut dacl, mut sd) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let rc = GetNamedSecurityInfoW(
            wide(dir).as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            &mut dacl,
            std::ptr::null_mut(),
            &mut sd,
        );
        if rc != 0 {
            return Err(std::io::Error::from_raw_os_error(rc as i32));
        }
        let owner_ok = EqualSid(owner, token_sid(&me)) != 0 || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0 || IsWellKnownSid(owner, WinLocalSystemSid) != 0;
        let owner_text = sid_text(owner).unwrap_or_default();
        let (mut control, mut revision) = (0u16, 0u32);
        GetSecurityDescriptorControl(sd, &mut control, &mut revision);
        let mut allowed = Vec::new();
        if !dacl.is_null() {
            let mut size: ACL_SIZE_INFORMATION = std::mem::zeroed();
            if GetAclInformation(dacl, (&mut size as *mut ACL_SIZE_INFORMATION).cast(), std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32, AclSizeInformation) != 0 {
                for i in 0..size.AceCount {
                    let mut ace = std::ptr::null_mut();
                    if GetAce(dacl, i, &mut ace) != 0 && (*(ace as *const ACE_HEADER)).AceType == 0 {
                        let sid = &(*(ace as *const ACCESS_ALLOWED_ACE)).SidStart as *const u32 as windows_sys::Win32::Security::PSID;
                        allowed.extend(sid_text(sid));
                    }
                }
            }
        }
        LocalFree(sd.cast());
        Ok(FolderSecurity { owner_ok, owner: owner_text, protected: control & SE_DACL_PROTECTED != 0, allowed })
    }
}

/// Корень установки: полный доступ только этому пользователю, SYSTEM и администраторам, без наследования от диска.
/// Вложенные файлы и папки получают те же права (наследование от корня).
pub fn lock_down(dir: &Path) -> std::io::Result<()> {
    let sid = my_sid()?;
    set_dacl(dir, &format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"))
}

/// DACL папки из SDDL («D:P…» — без наследования от родителя). Наследуемые записи расходятся по содержимому.
pub fn set_dacl(dir: &Path, sddl: &str) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{GetSecurityDescriptorDacl, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, UNPROTECTED_DACL_SECURITY_INFORMATION};
    let protect = if sddl.starts_with("D:P") { PROTECTED_DACL_SECURITY_INFORMATION } else { UNPROTECTED_DACL_SECURITY_INFORMATION };
    let sddl = wide(sddl);
    unsafe {
        let mut sd = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let (mut present, mut dacl, mut defaulted) = (0, std::ptr::null_mut(), 0);
        let got = GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted);
        let rc = if got == 0 || present == 0 {
            5
        } else {
            SetNamedSecurityInfoW(
                wide(dir).as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | protect,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                dacl,
                std::ptr::null_mut(),
            )
        };
        LocalFree(sd.cast());
        if rc != 0 {
            return Err(std::io::Error::from_raw_os_error(rc as i32));
        }
    }
    Ok(())
}

/// Ссылка (junction, симлинк), а не обычная папка.
pub fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(path).map(|m| m.file_attributes() & 0x400 != 0).unwrap_or(false)
}

// ───────────────────────── Одна копия установщика ─────────────────────────

pub struct SingleInstance(windows_sys::Win32::Foundation::HANDLE);
impl SingleInstance {
    /// None — другая копия уже открыта (её окно выводится на передний план).
    pub fn acquire(name: &str, title: &str) -> Option<SingleInstance> {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE};
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, wide(name).as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let hwnd = FindWindowW(std::ptr::null(), wide(title).as_ptr());
                if !hwnd.is_null() {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                if !handle.is_null() {
                    CloseHandle(handle);
                }
                return None;
            }
            Some(SingleInstance(handle))
        }
    }
}
impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

// ───────────────────────── Полезная нагрузка в ресурсах ─────────────────────────

pub const PAYLOAD_RESOURCE: &str = "VORDAPAYLOAD";

/// Ресурс RCDATA текущего exe. Память отображена из файла — копии нет.
pub fn payload_bytes() -> Option<&'static [u8]> {
    use windows_sys::Win32::System::LibraryLoader::{FindResourceW, LoadResource, LockResource, SizeofResource};
    unsafe {
        let name = wide(PAYLOAD_RESOURCE);
        let res = FindResourceW(std::ptr::null_mut(), name.as_ptr(), 10 as _);
        if res.is_null() {
            return None;
        }
        let size = SizeofResource(std::ptr::null_mut(), res) as usize;
        let handle = LoadResource(std::ptr::null_mut(), res);
        let ptr = LockResource(handle) as *const u8;
        (!ptr.is_null() && size > 0).then(|| std::slice::from_raw_parts(ptr, size))
    }
}

// ───────────────────────── Окна и диалоги ─────────────────────────

pub fn message_box(title: &str, text: &str, error: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION};
    unsafe {
        MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), if error { MB_ICONERROR } else { MB_ICONINFORMATION });
    }
}

/// Скруглённые углы окна в Windows 11 (в Windows 10 вызов просто ничего не делает).
pub fn round_corners(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    let pref = DWMWCP_ROUND;
    unsafe {
        DwmSetWindowAttribute(hwnd as HWND, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &pref as *const _ as _, 4);
    }
}

/// Значок окна и панели задач из ресурса exe (ICON 1 в setup.rc).
pub fn set_window_icon(hwnd: isize) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, WM_SETICON};
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        for (kind, size) in [(ICON_BIG, 32), (ICON_SMALL, 16)] {
            let icon = LoadImageW(module, 1 as _, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            if !icon.is_null() {
                SendMessageW(hwnd as HWND, WM_SETICON, kind as usize, icon as LPARAM);
            }
        }
    }
}

pub fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

// ───────────────────────── WebView2 ─────────────────────────

/// Версия установленного WebView2 Runtime (или None).
pub fn webview2_version() -> Option<String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    use windows::core::{PCWSTR, PWSTR};
    unsafe {
        let mut version = PWSTR::null();
        GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version).ok()?;
        if version.is_null() {
            return None;
        }
        let text = version.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(version.0 as _));
        text.filter(|v| !v.is_empty() && v != "0.0.0.0")
    }
}

/// Официальный Evergreen Bootstrapper от Microsoft (≈2 МБ, сам докачивает Runtime).
const WEBVIEW2_BOOTSTRAPPER: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

/// Корни, от которых Microsoft подписывает свои программы. «Microsoft Identity Verification Root» сюда не входит:
/// от него идут подписи Trusted Signing сторонних компаний (так подписаны, например, node.exe и git.exe).
const MICROSOFT_ROOTS: &[&str] = &["Microsoft Root Certificate Authority 2010", "Microsoft Root Certificate Authority 2011"];

/// Подпись Authenticode самой Microsoft (аудит безопасности R2-8: раньше подходила любая доверенная подпись).
/// Цепочка до доверенного корня, отзыв по всей цепочке; издатель — «Microsoft Corporation», корень — Microsoft.
/// Если списки отзыва недоступны (сеть режет CRL/OCSP), проверка повторяется без отзыва — но отозванный сертификат
/// (CRYPT_E_REVOKED) не проходит никогда.
pub fn signed_by_microsoft(file: &Path) -> bool {
    const CRYPT_E_REVOCATION_OFFLINE: i32 = 0x8009_2013_u32 as i32;
    const CERT_E_REVOCATION_FAILURE: i32 = 0x800B_010E_u32 as i32;
    match authenticode_signer(file, true) {
        Ok(names) => is_microsoft(&names),
        Err(code) if code == CRYPT_E_REVOCATION_OFFLINE || code == CERT_E_REVOCATION_FAILURE => {
            crate::log(&format!("подпись {}: отзыв не проверить (0x{:08X}), проверяю без него", file.display(), code as u32));
            authenticode_signer(file, false).map(|n| is_microsoft(&n)).unwrap_or(false)
        }
        Err(code) => {
            crate::log(&format!("подпись {}: отказ 0x{:08X}", file.display(), code as u32));
            false
        }
    }
}

fn is_microsoft((leaf, root): &(String, String)) -> bool {
    leaf == "Microsoft Corporation" && MICROSOFT_ROOTS.contains(&root.as_str())
}

/// (издатель, корень) подписи файла или код ошибки WinVerifyTrust.
fn authenticode_signer(file: &Path, revocation: bool) -> Result<(String, String), i32> {
    use windows_sys::Win32::Security::Cryptography::{CertGetNameStringW, CERT_CONTEXT, CERT_NAME_SIMPLE_DISPLAY_TYPE};
    use windows_sys::Win32::Security::WinTrust::{
        WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
        WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    let name = |cert: *const CERT_CONTEXT| -> String {
        let mut buf = [0u16; 256];
        let n = unsafe { CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, std::ptr::null(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
        String::from_utf16_lossy(&buf[..n.saturating_sub(1).min(buf.len())])
    };
    let path = wide(file);
    unsafe {
        let mut info: WINTRUST_FILE_INFO = std::mem::zeroed();
        info.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
        info.pcwszFilePath = path.as_ptr();
        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = if revocation { WTD_REVOKE_WHOLECHAIN } else { WTD_REVOKE_NONE };
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous.pFile = &mut info;
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let status = WinVerifyTrust(std::ptr::null_mut(), &mut action, &mut data as *mut _ as _);
        let mut result = Err(status);
        if status == 0 {
            let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
            let signer = if provider.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(provider, 0, 0, 0) };
            result = Err(-1);
            if !signer.is_null() && (*signer).csCertChain > 0 && !(*signer).pasCertChain.is_null() {
                let chain = std::slice::from_raw_parts((*signer).pasCertChain, (*signer).csCertChain as usize);
                let (leaf, root) = (chain[0].pCert, chain[chain.len() - 1].pCert);
                if !leaf.is_null() && !root.is_null() {
                    result = Ok((name(leaf), name(root)));
                }
            }
        }
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(std::ptr::null_mut(), &mut action, &mut data as *mut _ as _);
        result
    }
}

/// Скачивает и запускает Evergreen Bootstrapper. Возвращает понятную ошибку.
pub fn install_webview2() -> Result<(), String> {
    use windows_sys::Win32::System::Com::Urlmon::URLDownloadToFileW;
    let dir = std::env::temp_dir().join(format!("vorda-webview2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("MicrosoftEdgeWebview2Setup.exe");
    let hr = unsafe { URLDownloadToFileW(std::ptr::null_mut(), wide(WEBVIEW2_BOOTSTRAPPER).as_ptr(), wide(&file).as_ptr(), 0, std::ptr::null_mut()) };
    if hr != 0 || !file.is_file() {
        return Err("Не получилось скачать WebView2. Проверьте интернет и попробуйте ещё раз.".into());
    }
    if !signed_by_microsoft(&file) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("Скачанный файл WebView2 не прошёл проверку подписи Microsoft и не будет запущен.".into());
    }
    let status = std::process::Command::new(&file).args(["/silent", "/install"]).status();
    let _ = std::fs::remove_dir_all(&dir);
    match status {
        Ok(_) if webview2_version().is_some() => Ok(()),
        Ok(s) => Err(format!("Установщик WebView2 завершился с кодом {}. Попробуйте ещё раз или установите WebView2 с сайта Microsoft.", s.code().unwrap_or(-1))),
        Err(e) => Err(format!("Не удалось запустить установщик WebView2: {e}")),
    }
}

/// Нативный диалог «Нет WebView2 — установить». true — WebView2 теперь есть.
pub fn webview2_dialog() -> bool {
    use std::sync::Mutex;
    use windows_sys::Win32::UI::Controls::{
        TaskDialogIndirect, TASKDIALOGCONFIG, TASKDIALOG_BUTTON, TDE_CONTENT, TDE_MAIN_INSTRUCTION, TDF_ALLOW_DIALOG_CANCELLATION, TDF_SHOW_MARQUEE_PROGRESS_BAR,
        TDM_CLICK_BUTTON, TDM_SET_ELEMENT_TEXT, TDM_SET_PROGRESS_BAR_MARQUEE, TDN_BUTTON_CLICKED, TDN_CREATED, TDCBF_CANCEL_BUTTON, TDF_USE_COMMAND_LINKS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, IDCANCEL};
    const INSTALL: i32 = 100;
    static RESULT: Mutex<Option<Result<(), String>>> = Mutex::new(None);
    static BUSY: Mutex<bool> = Mutex::new(false);

    unsafe extern "system" fn callback(hwnd: HWND, msg: u32, wparam: WPARAM, _: LPARAM, _: isize) -> i32 {
        const S_FALSE: i32 = 1;
        if msg == TDN_CREATED as u32 {
            return 0;
        }
        if msg == TDN_BUTTON_CLICKED as u32 {
            let id = wparam as i32;
            if id == INSTALL {
                let mut busy = BUSY.lock().unwrap();
                if !*busy {
                    *busy = true;
                    SendMessageW(hwnd, TDM_SET_PROGRESS_BAR_MARQUEE as u32, 1, 30);
                    SendMessageW(hwnd, TDM_SET_ELEMENT_TEXT as u32, TDE_MAIN_INSTRUCTION as usize, wide("Устанавливаем WebView2…").as_ptr() as LPARAM);
                    SendMessageW(hwnd, TDM_SET_ELEMENT_TEXT as u32, TDE_CONTENT as usize, wide("Скачиваем компонент Microsoft и ставим его. Обычно это меньше минуты.").as_ptr() as LPARAM);
                    let h = hwnd as isize;
                    std::thread::spawn(move || {
                        let result = install_webview2();
                        *RESULT.lock().unwrap() = Some(result);
                        *BUSY.lock().unwrap() = false;
                        SendMessageW(h as HWND, TDM_CLICK_BUTTON as u32, IDCANCEL as usize, 0);
                    });
                }
                return S_FALSE; // окно не закрываем, пока идёт установка
            }
            if id == IDCANCEL && *BUSY.lock().unwrap() {
                return S_FALSE;
            }
        }
        0
    }

    let title = wide("Установка VORDA");
    let main = wide("Нужен компонент Microsoft WebView2");
    let content = wide(
        "Окно установщика и сам лаунчер VORDA показываются через WebView2 — бесплатный компонент Windows от Microsoft. \
         На этом компьютере его нет.\n\nУстановим его сейчас: около 2 МБ загрузки, дальше Windows всё сделает сама.",
    );
    let label = wide("Установить WebView2\nСкачать с сайта Microsoft и поставить");
    let buttons = [TASKDIALOG_BUTTON { nButtonID: INSTALL, pszButtonText: label.as_ptr() }];
    loop {
        *RESULT.lock().unwrap() = None;
        *BUSY.lock().unwrap() = false;
        let mut config: TASKDIALOGCONFIG = unsafe { std::mem::zeroed() };
        config.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
        config.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_USE_COMMAND_LINKS;
        config.dwCommonButtons = TDCBF_CANCEL_BUTTON;
        config.pszWindowTitle = title.as_ptr();
        config.pszMainInstruction = main.as_ptr();
        config.pszContent = content.as_ptr();
        config.cButtons = 1;
        config.pButtons = buttons.as_ptr();
        config.nDefaultButton = INSTALL;
        config.pfCallback = Some(callback);
        let hr = unsafe { TaskDialogIndirect(&config, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        if hr != 0 {
            // Нет comctl32 v6 — простое окно.
            message_box("Установка VORDA", "Нужен компонент Microsoft WebView2. Скачайте его на go.microsoft.com/fwlink/p/?LinkId=2124703 и запустите установщик VORDA снова.", true);
            return false;
        }
        // Окно закрылось: «Отмена» или поток установки сам нажал её и оставил результат.
        match RESULT.lock().unwrap().take() {
            Some(Ok(())) => return true,
            Some(Err(why)) => message_box("Установка VORDA", &why, true),
            None => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Аудит R2-8: подпись Microsoft — да, чужая доверенная подпись — нет. Файлы берутся из системы; если какого-то нет,
    /// эта часть пропускается (WebView2 Runtime есть на любой Windows 10/11 с обновлениями).
    #[test]
    fn foreign_signed_file_is_not_microsoft() {
        let webview = std::fs::read_dir(r"C:Program Files (x86)MicrosoftEdgeWebViewApplication")
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("msedgewebview2.exe"))
            .find(|p| p.is_file());
        if let Some(ms) = webview {
            assert!(signed_by_microsoft(&ms), "{} подписан Microsoft", ms.display());
        }
        // Доверенные, но не Microsoft (Trusted Signing от корня «Microsoft Identity Verification Root»).
        for foreign in [r"C:Program Files
odejs
ode.exe", r"C:Program FilesGitcmdgit.exe"] {
            let path = Path::new(foreign);
            if path.is_file() {
                assert!(authenticode_signer(path, false).is_ok(), "{foreign}: подпись действительна");
                assert!(!signed_by_microsoft(path), "{foreign} не Microsoft");
            }
        }
        // Без подписи и не файл.
        let dir = tempfile::tempdir().unwrap();
        let unsigned = dir.path().join("unsigned.exe");
        std::fs::write(&unsigned, b"MZ not really").unwrap();
        assert!(!signed_by_microsoft(&unsigned));
        assert!(!signed_by_microsoft(&dir.path().join("missing.exe")));
        // Имя без корня Microsoft не проходит.
        assert!(!is_microsoft(&("Microsoft Corporation".into(), "Microsoft Identity Verification Root Certificate Authority 2020".into())));
        assert!(is_microsoft(&("Microsoft Corporation".into(), "Microsoft Root Certificate Authority 2011".into())));
    }

    /// Аудит R2-6: после lock_down в папку и во всё внутри пускают только владельца, SYSTEM и администраторов.
    #[test]
    fn root_is_closed_to_other_users() {
        let tmp = tempfile::tempdir().unwrap();
        let me = my_sid().unwrap();
        // «Диск» как C:\: «Прошедшие проверку» (AU, S-1-5-11) и «Все» (WD) — наследуемое «Изменение» (аудит R2-C13).
        let disk = tmp.path().join("disk");
        std::fs::create_dir(&disk).unwrap();
        set_dacl(&disk, &format!("D:P(A;OICI;FA;;;{me})(A;OICI;0x1301bf;;;AU)(A;OICI;0x1301bf;;;WD)")).unwrap();
        let root = disk.join("VORDA");
        std::fs::create_dir_all(root.join("app")).unwrap();
        std::fs::write(root.join("app").join("vorda-launcher.exe"), b"MZ").unwrap();
        let before = folder_security(&root.join("app").join("vorda-launcher.exe")).unwrap();
        assert!(before.allowed.iter().any(|x| x == "S-1-5-11"), "до: exe наследует запись для прошедших проверку");
        lock_down(&root).unwrap();
        let mut want = vec![me.clone(), "S-1-5-18".to_string(), "S-1-5-32-544".to_string()];
        want.sort();
        for path in [root.clone(), root.join("app"), root.join("app").join("vorda-launcher.exe")] {
            let s = folder_security(&path).unwrap();
            let mut sids = s.allowed.clone();
            sids.sort();
            sids.dedup();
            assert_eq!(sids, want, "{}: только я, SYSTEM и администраторы", path.display());
        }
        let s = folder_security(&root).unwrap();
        assert!(s.protected && s.owner_ok);
        // Созданное после — наследует те же права.
        std::fs::create_dir(root.join("data")).unwrap();
        let mut sids = folder_security(&root.join("data")).unwrap().allowed;
        sids.sort();
        sids.dedup();
        assert_eq!(sids, want);
        // Папка, владелец которой не я, не администраторы и не SYSTEM (System32 принадлежит TrustedInstaller).
        assert!(!folder_security(Path::new(r"C:\Windows\System32")).unwrap().owner_ok);
    }
}
