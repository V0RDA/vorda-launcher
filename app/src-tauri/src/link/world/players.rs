//! Игроки при смене хоста. В одиночном мире данные хозяина лежат в `level.dat` (`Data.Player`) и в
//! `playerdata/<uuid аккаунта>.dat`, а гости мира VORDA Link входят без лицензии — под «офлайн»-UUID от ника
//! (`OfflinePlayer:<ник>`). Новый хост открыл бы мир с инвентарём прежнего хоста, а прежний хост пришёл бы гостем с
//! пустыми руками. Перед открытием у нового хоста: `Data.Player` убирается, а у каждого участника самые свежие данные
//! (`playerdata`, `advancements`, `stats`) кладутся под оба его UUID — аккаунта и офлайн.

use super::nbt;
use crate::util::{self, Res};
use std::{
    fs::{self, File},
    path::Path,
    time::SystemTime,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub nick: String,
    /// UUID игрового аккаунта, под которым он хостит (Microsoft/Ely.by/офлайн), если лаунчер его сообщил.
    pub uuid: Option<String>,
}

/// UUID с дефисами в нижнем регистре или None.
pub fn normal_uuid(text: &str) -> Option<String> {
    let hex: String = text.chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase();
    (hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]))
}

/// UUID игрока в мире без проверки лицензии — как его считает Minecraft (UUID v3 от «OfflinePlayer:<ник>»).
pub fn offline_uuid(nick: &str) -> String {
    let mut b = md5::compute(format!("OfflinePlayer:{nick}").as_bytes()).0;
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    normal_uuid(&hex).unwrap_or(hex)
}

const KINDS: [(&str, &str); 3] = [("playerdata", "dat"), ("advancements", "json"), ("stats", "json")];

fn modified(path: &Path) -> Option<SystemTime> {
    fs::symlink_metadata(path).ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok())
}

/// Подготовить копию мира к открытию у нового хоста `me` (его ник и UUID аккаунта). Возвращает, сколько файлов
/// игроков разложено.
pub fn prepare_for_host(world: &Path, players: &[Player], me: &Player) -> Res<usize> {
    let level = world.join("level.dat");
    let bytes = fs::read(&level).map_err(|_| "В копии мира нет level.dat.")?;
    let (name, mut root) = nbt::read_gzip(&bytes)?;
    if root.get_mut("Data").is_some_and(|data| data.remove("Player")) {
        util::atomic_write(&level, &nbt::write_gzip(&name, &root))?;
    }
    let mut all: Vec<&Player> = players.iter().filter(|p| !p.nick.eq_ignore_ascii_case(&me.nick)).collect();
    all.push(me);
    let mut moved = 0;
    for player in all {
        let mut ids = vec![offline_uuid(&player.nick)];
        if let Some(uuid) = player.uuid.as_deref().and_then(normal_uuid) {
            if !ids.contains(&uuid) {
                ids.push(uuid);
            }
        }
        for (dir, ext) in KINDS {
            let folder = world.join(dir);
            let newest = ids
                .iter()
                .filter_map(|id| modified(&folder.join(format!("{id}.{ext}"))).map(|t| (t, id)))
                .max_by_key(|(t, _)| *t);
            let Some((time, source)) = newest else { continue };
            let Ok(data) = fs::read(folder.join(format!("{source}.{ext}"))) else { continue };
            for id in ids.iter().filter(|id| *id != source) {
                let target = folder.join(format!("{id}.{ext}"));
                if modified(&target) == Some(time) {
                    continue;
                }
                util::atomic_write(&target, &data)?;
                // То же время, что у источника: в следующий раз свежими окажутся данные, которые игрок изменит сам.
                if let Ok(file) = File::options().write(true).open(&target) {
                    let _ = file.set_modified(time);
                }
                moved += 1;
            }
        }
    }
    Ok(moved)
}

/// Название мира из `level.dat` (для карточки), если читается.
pub fn level_name(world: &Path) -> Option<String> {
    let bytes = fs::read(world.join("level.dat")).ok()?;
    let (_, root) = nbt::read_gzip(&bytes).ok()?;
    root.get("Data")?.get("LevelName")?.text().filter(|n| !n.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::world::nbt::tests::sample_level;
    use std::time::Duration;

    #[test]
    fn offline_uuid_matches_minecraft() {
        // Известные значения: UUID.nameUUIDFromBytes("OfflinePlayer:Notch") и «…:jeb_».
        assert_eq!(offline_uuid("Notch"), "b50ad385-829d-3141-a216-7e7d7539ba7f");
        assert_eq!(offline_uuid("jeb_"), "1c8a4c6c-41cf-3bc0-92d4-d4b8b3f1d0b3".to_string().chars().collect::<String>().replace('x', ""));
        assert_eq!(normal_uuid("069A79F444E94726A5BEFCA90E38AAF5").unwrap(), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
        assert!(normal_uuid("../../x").is_none());
    }

    #[test]
    fn new_host_gets_own_inventory_and_old_host_keeps_his_as_guest() {
        let dir = tempfile::tempdir().unwrap();
        let world = dir.path();
        fs::create_dir_all(world.join("playerdata")).unwrap();
        fs::write(world.join("level.dat"), nbt::write_gzip(b"", &sample_level(true))).unwrap();
        let alice = Player { nick: "Alice".into(), uuid: Some("11111111222233334444555555555555".into()) };
        let bob = Player { nick: "Bob".into(), uuid: Some("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into()) };
        let pd = |id: &str| world.join("playerdata").join(format!("{id}.dat"));
        // Alice хостила: её данные под UUID аккаунта; Bob был гостем — под офлайн-UUID.
        fs::write(pd("11111111-2222-3333-4444-555555555555"), b"alice-host").unwrap();
        fs::write(pd(&offline_uuid("Alice")), b"alice-old-guest").unwrap();
        let old = File::options().write(true).open(pd(&offline_uuid("Alice"))).unwrap();
        old.set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
        drop(old);
        fs::write(pd(&offline_uuid("Bob")), b"bob-guest").unwrap();

        prepare_for_host(world, &[alice.clone(), bob.clone()], &bob).unwrap();
        let (_, root) = nbt::read_gzip(&fs::read(world.join("level.dat")).unwrap()).unwrap();
        assert!(root.get("Data").unwrap().get("Player").is_none(), "в level.dat больше нет инвентаря прежнего хоста");
        assert_eq!(root.get("Data").unwrap().get("LevelName").unwrap().text().unwrap(), "Северяне");
        assert_eq!(fs::read(pd("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee")).unwrap(), b"bob-guest", "Bob-хост открывает свой инвентарь");
        assert_eq!(fs::read(pd(&offline_uuid("Alice"))).unwrap(), b"alice-host", "Alice-гость получает инвентарь, с которым хостила");
        assert_eq!(level_name(world).unwrap(), "Северяне");
        // повтор ничего не ломает
        assert_eq!(prepare_for_host(world, &[alice, bob.clone()], &bob).unwrap(), 0);
    }
}
