//! VORDA Link: «Войти к другу» (join), «Открыть мир друзьям» (host + lifecycle),
//! мод VORDA Nexus и LAN-агент (nexus), обязательный мод VORDA Link (linkmod), отпечаток сборки (identity),
//! прямое соединение хоста и гостя по QUIC с ретранслятором как запасным путём (direct, 05.12).

pub mod direct;
pub mod host;
pub mod identity;
pub mod join;
pub mod lifecycle;
pub mod linkmod;
pub mod nexus;
pub mod world;

pub use host::{agent_argument, RelayTicket};
pub use join::{JoinTarget, LaunchArgs};
pub use lifecycle::{Host, Preferences, View};
pub use nexus::{NexusBuild, NexusStatus};

/// Аккаунт вошедшего игрока — всё, что VORDA Link нужно от модуля аккаунтов.
pub trait LinkAccount: Send + Sync + 'static {
    /// POST /api/link/ticket от имени вошедшего игрока. Ошибка: ("account", текст) — нужно войти заново; ("ticket", текст) — сайт не выдал пропуск.
    fn link_ticket(&self, user_id: &str, nickname: &str) -> Result<host::RelayTicket, (&'static str, String)>;
    fn is_current_player(&self, user_id: &str, nickname: &str) -> bool;
    /// Ники друзей хозяина для `.vorda/link-host.json` (до 12, [A-Za-z0-9_]{3,16}). Пусто — файл не пишется.
    fn link_friends(&self) -> Vec<String> {
        Vec::new()
    }
    /// Только для локальных тестов с API на 127.0.0.1; по умолчанию None.
    fn local_test_relay(&self) -> Result<Option<std::net::SocketAddr>, String> {
        Ok(None)
    }
}

/// Номер версии Minecraft: «1.20.1» → [1, 20, 1], «26.1» → [26, 1].
/// Суффиксы пре-релизов («1.21.11-pre2», «26.1-rc-1», «26.1 Snapshot») отбрасываются.
/// Снапшоты вида «25w14a» и прочие строки — None.
pub(crate) fn minecraft_version(text: &str) -> Option<Vec<u32>> {
    let core = text.trim().split(['-', ' ', '+']).next()?;
    let parts = core
        .split('.')
        .map(|part| {
            (!part.is_empty() && part.len() <= 4 && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse::<u32>().ok())
                .flatten()
        })
        .collect::<Option<Vec<_>>>()?;
    (2..=3).contains(&parts.len()).then_some(parts)
}

#[cfg(test)]
mod tests {
    use super::minecraft_version;

    #[test]
    fn parses_old_and_new_version_schemes() {
        assert_eq!(minecraft_version("1.20.1"), Some(vec![1, 20, 1]));
        assert_eq!(minecraft_version("1.21.11-pre2"), Some(vec![1, 21, 11]));
        assert_eq!(minecraft_version("26.1"), Some(vec![26, 1]));
        assert_eq!(minecraft_version("26.2.1"), Some(vec![26, 2, 1]));
        assert_eq!(minecraft_version("26.1-snapshot-3"), Some(vec![26, 1]));
        for bad in ["", "25w14a", "1", "1.2.3.4", "1..2", "a.b", "1.20.1x", "99999.1"] {
            assert_eq!(minecraft_version(bad), None, "{bad}");
        }
    }
}
