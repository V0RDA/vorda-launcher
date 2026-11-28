//! Сетевые файловые системы на Linux (аудит R2-12): своя Java или импортируемый файл с NFS/SMB/sshfs —
//! это код с другого компьютера, как `\\host\share` на Windows (`util::local_disk_path`).
#![cfg_attr(windows, allow(dead_code))]
use std::path::Path;

/// Типы ФС, которые считаем сетевыми.
const NETWORK: &[&str] = &[
    "nfs", "nfs4", "cifs", "smb3", "smbfs", "ncpfs", "afs", "ceph", "glusterfs", "9p", "davfs", "fuse.sshfs", "sshfs",
    "fuse.rclone", "fuse.gvfsd-fuse", "fuse.s3fs", "fuse.davfs2",
];

/// `/proc/mounts` кодирует пробел, таб, перевод строки и `\` восьмеричными escape-последовательностями.
fn unescape(field: &str) -> String {
    let mut out = String::with_capacity(field.len());
    let mut rest = field;
    while let Some(index) = rest.find('\\') {
        out.push_str(&rest[..index]);
        let code = rest.get(index + 1..index + 4).and_then(|d| u8::from_str_radix(d, 8).ok());
        match code {
            Some(byte) => {
                out.push(byte as char);
                rest = &rest[index + 4..];
            }
            None => {
                out.push('\\');
                rest = &rest[index + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Лежит ли `path` на сетевой ФС по тексту `/proc/mounts`: решает самая длинная точка монтирования-префикс.
pub fn on_network_mount(mounts: &str, path: &Path) -> bool {
    let mut best: Option<(usize, bool)> = None;
    for line in mounts.lines() {
        let mut fields = line.split_whitespace();
        let (Some(_device), Some(point), Some(kind)) = (fields.next(), fields.next(), fields.next()) else { continue };
        let point = unescape(point);
        if !path.starts_with(Path::new(&point)) {
            continue;
        }
        let depth = Path::new(&point).components().count();
        if best.is_none_or(|(d, _)| depth >= d) {
            best = Some((depth, NETWORK.contains(&kind)));
        }
    }
    best.is_some_and(|(_, network)| network)
}

/// Проверка по текущим монтированиям. Нет `/proc/mounts` — не мешаем (как и раньше).
#[cfg(target_os = "linux")]
pub fn network_path(path: &Path) -> bool {
    std::fs::read_to_string("/proc/mounts").is_ok_and(|mounts| on_network_mount(&mounts, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "/dev/nvme0n1p2 / ext4 rw,relatime 0 0\n\
        proc /proc proc rw 0 0\n\
        nas:/export /mnt/nas nfs4 rw,vers=4.2 0 0\n\
        //nas/games /media/steve/Games\\040Share cifs rw 0 0\n\
        /dev/sdb1 /mnt/nas/local ext4 rw 0 0\n\
        user@host:/data /home/steve/remote fuse.sshfs rw 0 0\n";

    #[test]
    fn network_mounts() {
        assert!(!on_network_mount(MOUNTS, Path::new("/usr/lib/jvm/java-21/bin/java")));
        assert!(on_network_mount(MOUNTS, Path::new("/mnt/nas/jdk/bin/java")));
        assert!(!on_network_mount(MOUNTS, Path::new("/mnt/nas/local/jdk/bin/java")), "вложенный локальный диск");
        assert!(on_network_mount(MOUNTS, Path::new("/media/steve/Games Share/pack.mrpack")));
        assert!(!on_network_mount(MOUNTS, Path::new("/media/steve/Games")), "другой путь с тем же началом");
        assert!(on_network_mount(MOUNTS, Path::new("/home/steve/remote/java")));
        assert!(!on_network_mount("", Path::new("/x")));
        assert_eq!(unescape("a\\040b\\134c\\x"), "a b\\c\\x");
    }
}
