//! authlib-injector: Java-агент, который направляет вход и скины игры на Ely.by.
//! Версия закреплена (размер и SHA-256, как в старом лаунчере); файл скачивается с GitHub, а не поставляется (AGPL-3.0).
use crate::net::{self, Expect};
use crate::util::{Cancel, Res};
use std::path::{Component, Path, PathBuf};

const VERSION: &str = "1.2.8";
const URL: &str = "https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar";
const BYTES: u64 = 349_681;
const SHA256: &str = "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";

pub fn jar_path(root: &Path) -> PathBuf {
    root.join("auth").join(format!("authlib-injector-{VERSION}.jar"))
}

/// Путь от папки игры до файла: `../../auth/…`. Относительный путь обходит старую Java 8,
/// которая не находит агент по пути с кириллицей или пробелами.
fn relative(from: &Path, to: &Path) -> Option<String> {
    let from: Vec<Component> = from.components().collect();
    let to: Vec<Component> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return None;
    }
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), from.len() - common).collect();
    for part in &to[common..] {
        parts.push(part.as_os_str().to_str()?.to_string());
    }
    Some(parts.join("/"))
}

fn safe(path: &str) -> bool {
    !path.is_empty() && path.chars().all(|c| c.is_ascii_graphic() && c != '=' && c != '"')
}

/// Аргумент Java: `-javaagent:<jar>=<API Ely.by>`.
pub fn argument_for(root: &Path, game_dir: &Path, api: &str) -> Res<String> {
    let jar = jar_path(root);
    let path = relative(game_dir, &jar)
        .filter(|p| safe(p))
        .or_else(|| jar.to_str().map(|p| p.replace('\\', "/")).filter(|p| safe(p)))
        .ok_or("Не удалось подключить модуль входа Ely.by: путь к папке лаунчера слишком необычный.")?;
    Ok(format!("-javaagent:{path}={api}"))
}

/// Скачивает агент (если ещё нет) и возвращает аргумент Java.
pub async fn ensure_argument(root: &Path, game_dir: &Path, api: &str, cancel: &Cancel) -> Res<String> {
    let expect = Expect { sha256: Some(SHA256.into()), size: Some(BYTES), ..Expect::default() };
    net::download(URL, &jar_path(root), &expect, cancel, &|_| {})
        .await
        .map_err(|e| format!("Не удалось скачать модуль входа Ely.by ({e}). Проверь интернет."))?;
    argument_for(root, game_dir, api)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_agent_path() {
        let root = Path::new(r"C:\Игры\VORDA data");
        let game = root.join("instances").join("pack");
        let arg = argument_for(root, &game, "https://authserver.ely.by/api/authlib-injector").unwrap();
        assert_eq!(arg, "-javaagent:../../auth/authlib-injector-1.2.8.jar=https://authserver.ely.by/api/authlib-injector");
    }

    #[test]
    fn falls_back_to_absolute_ascii_path() {
        let root = Path::new(r"C:\data");
        let game = Path::new(r"D:\games\pack");
        let arg = argument_for(root, game, "x").unwrap();
        assert_eq!(arg, "-javaagent:C:/data/auth/authlib-injector-1.2.8.jar=x");
        let odd = Path::new(r"C:\мои игры");
        assert!(argument_for(odd, Path::new(r"D:\g"), "x").is_err());
    }
}
