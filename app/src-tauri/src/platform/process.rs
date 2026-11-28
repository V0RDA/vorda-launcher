//! Процесс игры: принудительная остановка по кнопке «Стоп».
//! На Windows — `TerminateProcess` по дескриптору (в game.rs). На Linux — `SIGKILL` по pid. Поток игры
//! дожидается `Child` и лишь потом (под мьютексом) помечает игру завершённой — в этом коротком окне pid мог
//! освободиться, поэтому перед `kill` сверяем, что процесс с этим pid всё ещё наш ребёнок (`/proc/<pid>/stat`).

/// Завершить процесс игры. `Ok(false)` — процесса уже нет.
#[cfg(unix)]
pub fn terminate(pid: u32) -> Result<bool, String> {
    let pid = libc::pid_t::try_from(pid).map_err(|_| "Не удалось закрыть Minecraft.")?;
    if pid <= 0 {
        return Err("Не удалось закрыть Minecraft.".into());
    }
    #[cfg(target_os = "linux")]
    match std::fs::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|s| parent_of(&s)) {
        Some(parent) if parent == std::process::id() => {}
        _ => return Ok(false), // уже не наш процесс (или его нет)
    }
    // SAFETY: обычный системный вызов; pid проверен как наш дочерний процесс.
    if unsafe { libc::kill(pid, libc::SIGKILL) } == 0 {
        return Ok(true);
    }
    if std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
        Ok(false)
    } else {
        Err("Не удалось закрыть Minecraft.".into())
    }
}

#[cfg(not(unix))]
pub fn terminate(_pid: u32) -> Result<bool, String> {
    Err("Остановка по pid есть только на Linux.".into())
}

/// Родитель процесса из `/proc/<pid>/stat`: «pid (comm) state ppid …»; comm может содержать пробелы и скобки.
pub fn parent_of(stat: &str) -> Option<u32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// Переменные, которые AppImage выставляет для самого лаунчера (свои библиотеки GTK/GIO/GStreamer).
/// Дочерним процессам — Java с LWJGL/GLFW, браузеру, файловому менеджеру — они вредны: те подхватят
/// библиотеки из образа вместо системных и упадут. Вне AppImage (Windows, `.deb`) список пуст.
pub fn foreign_env() -> &'static [&'static str] {
    foreign_env_for(std::env::var_os("APPIMAGE").is_some())
}

pub fn foreign_env_for(appimage: bool) -> &'static [&'static str] {
    if !appimage || !cfg!(target_os = "linux") && !cfg!(test) {
        return &[];
    }
    &[
        "LD_LIBRARY_PATH",
        "LD_PRELOAD",
        "GIO_MODULE_DIR",
        "GIO_EXTRA_MODULES",
        "GDK_PIXBUF_MODULE_FILE",
        "GDK_PIXBUF_MODULEDIR",
        "GSETTINGS_SCHEMA_DIR",
        "GTK_PATH",
        "GTK_EXE_PREFIX",
        "GTK_DATA_PREFIX",
        "GTK_IM_MODULE_FILE",
        "GST_PLUGIN_PATH",
        "GST_PLUGIN_SYSTEM_PATH",
        "GST_PLUGIN_SYSTEM_PATH_1_0",
        "GST_PLUGIN_SCANNER",
        "PYTHONHOME",
        "PYTHONPATH",
        "PERLLIB",
        "QT_PLUGIN_PATH",
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn appimage_env() {
        assert!(super::foreign_env_for(false).is_empty());
        assert!(super::foreign_env_for(true).contains(&"LD_LIBRARY_PATH"));
        assert!(super::foreign_env().is_empty() || std::env::var_os("APPIMAGE").is_some());
    }

    #[test]
    fn proc_stat_parent() {
        assert_eq!(super::parent_of("4242 (java) S 1000 4242 4242 0 -1"), Some(1000));
        assert_eq!(super::parent_of("4242 (Render (thread) x) R 77 1 1"), Some(77));
        assert_eq!(super::parent_of("garbage"), None);
    }
}
