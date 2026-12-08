//! Идентификатор компьютера для лимитов ИИ (заголовок `X-Vorda-Hw`, сайт: `lib/moderation.mjs::clientOf`).
//!
//! Тот же расчёт, что у старого лаунчера (`game/device.cjs` + `game/device-id.cjs`), чтобы хеши совпали с уже
//! записанными в базе:
//! - `machine` — SHA-256 от `vorda-device:v1:` + MachineGuid Windows (без него — случайный id в папке лаунчера);
//! - `board`, `bios`, `disk` — серийник платы, UUID SMBIOS, серийник системного диска: каждый — SHA-256 с солью
//!   `vorda-hw:v1:<вид>:`; пустые и «заводские» значения (To be filled by O.E.M., Default string, одни нули…)
//!   отбрасываются — они совпали бы у тысяч чужих ПК;
//! - `id` — SHA-256 от всех четырёх частей вместе.
//!
//! Серийники с ПК не уходят — только хеши (политика конфиденциальности, п. 2.4, «Идентификатор компьютера»).
//! Ещё в заголовке — ОС, процессор, видеокарта, ОЗУ и версия лаунчера для карточки игрока у админа.
//! Считается один раз за запуск, без окон консоли, с таймаутом. Не вышло — заголовка нет, запрос идёт как раньше.
//! Пока шлётся только на ИИ-строитель и ИИ-агента квестов (`wants`): компьютерные баны на все запросы — отдельное
//! решение владельца.
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::OnceCell;

const SALT: &str = "vorda-hw:v1:";
const MACHINE_SALT: &str = "vorda-device:v1:";
/// Столько ждём PowerShell со сведениями о железе (как старый лаунчер).
const CIM_TIMEOUT: Duration = Duration::from_secs(15);

/// Маршруты, которым нужен заголовок: лимиты «на компьютер» ИИ-строителя и ИИ-агента квестов (lib/ai-quota.mjs).
pub fn wants(route: &str) -> bool {
    let first = route.split(['/', '?']).next().unwrap_or_default();
    matches!(first, "builder" | "ai-quests")
}

fn sha(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Пробелы в смысле JavaScript `\s` (без управляющих — их убираем раньше).
fn js_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(js_space)
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Первые `max` единиц UTF-16 (как `String.prototype.slice`), не разрывая символ.
fn js_slice(s: &str, max: usize) -> String {
    let mut used = 0;
    s.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= max
        })
        .collect()
}

/// `o\.?e\.?m\.?`
fn oem_dots(s: &str) -> bool {
    let mut rest = s;
    for letter in ['o', 'e', 'm'] {
        let Some(tail) = rest.strip_prefix(letter) else { return false };
        rest = tail.strip_prefix('.').unwrap_or(tail);
    }
    rest.is_empty()
}

/// «Серийника нет» у разных производителей (тот же список, что `PLACEHOLDER` в device.cjs).
fn placeholder(s: &str) -> bool {
    const FIXED: &[&str] = &[
        "to be filled", "default", "default string", "none", "null", "n/a", "na", "not applicable", "not available", "not specified", "not defined", "unknown",
        "system serial number", "chassis serial number", "baseboard serial number", "base board serial number", "serial", "serial number", "sn", "oem",
        "123456789", "1234567890", "0123456789", "03000200-0400-0500-0006-000700080009", "empty", "invalid", "undefined",
    ];
    let l = s.to_ascii_lowercase();
    FIXED.contains(&l.as_str()) || oem_dots(&l) || l.strip_prefix("to be filled by ").is_some_and(oem_dots)
}

/// Сравнение без регистра, как `/…/i` в JavaScript без флага `u`: не-ASCII никогда не равен ASCII.
fn canon(unit: u16) -> u32 {
    match char::from_u32(u32::from(unit)) {
        Some(c) if c.is_ascii() => u32::from(c.to_ascii_uppercase()),
        Some(c) => {
            let mut up = c.to_uppercase();
            match (up.next(), up.next()) {
                (Some(u), None) if !u.is_ascii() && u.len_utf16() == 1 => u32::from(u),
                _ => u32::from(unit),
            }
        }
        None => u32::from(unit),
    }
}

/// Серийник как есть или `None`, если он пустой, заводской или из одного повторённого знака (`cleanSerial`).
pub fn clean_serial(value: &str) -> Option<String> {
    let no_ctrl: String = value.chars().filter(|c| !('\u{0}'..='\u{1f}').contains(c)).collect();
    let mut collapsed = String::with_capacity(no_ctrl.len());
    let mut in_space = false;
    for c in no_ctrl.chars() {
        if js_space(c) {
            if !in_space {
                collapsed.push(' ');
            }
            in_space = true;
        } else {
            collapsed.push(c);
            in_space = false;
        }
    }
    let s = js_trim(&collapsed);
    let len = utf16_len(s);
    if !(4..=128).contains(&len) || placeholder(s) {
        return None;
    }
    let bare: Vec<u16> = s.chars().filter(|c| !matches!(c, '-' | '.' | ':' | '_') && !js_space(*c)).collect::<String>().encode_utf16().collect();
    if bare.len() < 4 || bare.iter().all(|u| canon(*u) == canon(bare[0])) {
        return None;
    }
    Some(s.to_string())
}

/// Хеш части: вид внутри, чтобы серийник диска не совпал с серийником платы (`partHash`).
pub fn part_hash(kind: &str, value: &str) -> String {
    sha(&format!("{SALT}{kind}:{}", js_trim(value).to_lowercase()))
}

/// Хеш MachineGuid (`device-id.cjs`): тот же, что у пробного «Сервера 24/7» старого лаунчера.
pub fn machine_hash(guid: &str) -> String {
    sha(&format!("{MACHINE_SALT}{}", js_trim(guid).to_lowercase()))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_guid(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Что удалось прочитать с компьютера (серийники — уже очищенные, `machine` — уже хеш).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raw {
    pub machine: Option<String>,
    pub board: Option<String>,
    pub bios: Option<String>,
    pub disk: Option<String>,
    pub gpu: Option<String>,
    pub cpu: Option<String>,
    pub ram: Option<u64>,
    pub os: Option<String>,
    pub version: Option<String>,
}

/// Тело заголовка (`buildInfo`). `None`, если не прочитано ни одной части: общий для всех «пустой» id хуже, чем
/// никакого (лимит тогда идёт по сети, как раньше).
pub fn build_info(raw: &Raw) -> Option<Value> {
    let machine = raw.machine.clone().filter(|m| is_hex64(m));
    let board = raw.board.as_deref().map(|v| part_hash("board", v));
    let bios = raw.bios.as_deref().map(|v| part_hash("bios", v));
    let disk = raw.disk.as_deref().map(|v| part_hash("disk", v));
    let parts = [&machine, &board, &bios, &disk];
    if parts.iter().all(|p| p.is_none()) {
        return None;
    }
    let joined = parts.iter().map(|p| p.as_deref().unwrap_or("")).collect::<Vec<_>>().join("|");
    let mut out = Map::new();
    out.insert("id".into(), json!(sha(&format!("{SALT}id:{joined}"))));
    out.insert("machine".into(), json!(machine));
    out.insert("board".into(), json!(board));
    out.insert("bios".into(), json!(bios));
    out.insert("disk".into(), json!(disk));
    out.insert("os".into(), json!(raw.os.as_deref().map(|s| js_slice(s, 80))));
    out.insert("cpu".into(), json!(raw.cpu.as_deref().map(|s| js_slice(js_trim(s), 120)).filter(|s| !s.is_empty())));
    out.insert("gpu".into(), json!(raw.gpu));
    out.insert("ram".into(), json!(raw.ram.filter(|r| *r > 0)));
    out.insert("v".into(), json!(raw.version));
    Some(Value::Object(out))
}

/// base64url без `=` (как `Buffer.toString('base64url')`).
pub fn base64url(bytes: &[u8]) -> String {
    crate::library::base64(bytes).trim_end_matches('=').replace('+', "-").replace('/', "_")
}

pub fn header_of(info: &Value) -> String {
    base64url(info.to_string().as_bytes())
}

/// Ответ PowerShell `{b,u,d,g}` → серийники платы, BIOS, диска и имя видеокарты (`parseCim`).
pub fn parse_cim(out: &str) -> Option<(Option<String>, Option<String>, Option<String>, Option<String>)> {
    let j: Value = serde_json::from_str(js_trim(out)).ok()?;
    let j = j.as_object()?;
    let serial = |k: &str| j.get(k).and_then(Value::as_str).and_then(clean_serial);
    let gpu = j.get("g").and_then(Value::as_str).map(js_trim).filter(|g| !g.is_empty()).map(|g| js_slice(g, 120));
    Some((serial("b"), serial("u"), serial("d"), gpu))
}

/// Один запуск PowerShell (wmic в новых Windows нет) — тот же скрипт, что у старого лаунчера.
const CIM_SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue';\
$b=(Get-CimInstance Win32_BaseBoard|Select-Object -First 1).SerialNumber;\
$u=(Get-CimInstance Win32_ComputerSystemProduct|Select-Object -First 1).UUID;\
$d=(Get-Partition -DriveLetter $env:SystemDrive.Substring(0,1)|Get-Disk).SerialNumber;\
if(-not $d){$d=(Get-CimInstance Win32_DiskDrive|Sort-Object Index|Select-Object -First 1).SerialNumber};\
$g=(Get-CimInstance Win32_VideoController|ForEach-Object{$_.Name}) -join '; ';\
[pscustomobject]@{b=[string]$b;u=[string]$u;d=[string]$d;g=[string]$g}|ConvertTo-Json -Compress";

#[cfg(windows)]
async fn read_cim() -> Option<String> {
    let mut command = tokio::process::Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", CIM_SCRIPT])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: никакого окна консоли
        .kill_on_drop(true);
    let out = tokio::time::timeout(CIM_TIMEOUT, command.output()).await.ok()?.ok()?;
    if !out.status.success() || out.stdout.len() > 65536 {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(windows))]
async fn read_cim() -> Option<String> {
    None
}

#[cfg(windows)]
fn machine_guid() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (key, value) = (wide(r"SOFTWARE\Microsoft\Cryptography"), wide("MachineGuid"));
    let mut buffer = vec![0u16; 128];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: буфер и размер согласованы; строка завершается нулём; только чтение.
    let status = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut size)
    };
    if status != 0 {
        return None;
    }
    let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]).trim().to_string()).filter(|g| is_guid(g))
}

#[cfg(not(windows))]
fn machine_guid() -> Option<String> {
    None
}

/// Без MachineGuid — случайный id в папке лаунчера (`device-id`), как у старого лаунчера.
fn stored_id(dir: &Path) -> Option<String> {
    let file = dir.join("device-id");
    if let Ok(v) = std::fs::read_to_string(&file) {
        let v = v.trim();
        if is_guid(v) {
            return Some(v.to_string());
        }
    }
    let mut b = [0u8; 16];
    crate::game_bridge::fill_random(&mut b).ok()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let v = format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]);
    let _ = std::fs::write(&file, &v);
    Some(v)
}

/// Прочитать всё с компьютера (блокирующие части — в отдельном потоке).
async fn collect(dir: Option<PathBuf>) -> Raw {
    let local = tokio::task::spawn_blocking(move || {
        let guid = machine_guid().or_else(|| dir.as_deref().and_then(stored_id));
        let info = crate::system::info();
        (guid.map(|g| machine_hash(&g)), info.cpu_name, info.ram_mb, info.os)
    });
    let (cim, local) = tokio::join!(read_cim(), local);
    let (machine, cpu, ram_mb, os) = local.unwrap_or_default();
    let (board, bios, disk, gpu) = cim.as_deref().and_then(parse_cim).unwrap_or_default();
    Raw {
        machine,
        board,
        bios,
        disk,
        gpu,
        cpu: Some(cpu).filter(|c| !c.is_empty()),
        ram: Some((ram_mb + 512) / 1024).filter(|r| *r > 0),
        os: Some(os).filter(|o| !o.is_empty()),
        version: Some(env!("CARGO_PKG_VERSION").to_string()),
    }
}

/// Значение `X-Vorda-Hw` или `None`; считается один раз за запуск. `dir` — папка лаунчера (для запасного id).
pub async fn header(dir: Option<&Path>) -> Option<String> {
    static CELL: OnceCell<Option<String>> = OnceCell::const_new();
    let dir = dir.map(Path::to_path_buf);
    CELL.get_or_init(|| async move { build_info(&collect(dir).await).map(|info| header_of(&info)) }).await.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Разбор заголовка как у сайта (`lib/moderation.mjs::clientOf`).
    fn client_of(header: &str) -> Option<Value> {
        if header.is_empty() || header.len() > 2000 || !header.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return None;
        }
        const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut bits = 0u32;
        let mut n = 0;
        let mut bytes = Vec::new();
        for c in header.bytes() {
            bits = (bits << 6) | ABC.iter().position(|x| *x == c)? as u32;
            n += 6;
            if n >= 8 {
                n -= 8;
                bytes.push((bits >> n) as u8);
            }
        }
        let d: Value = serde_json::from_slice(&bytes).ok()?;
        let id = d.get("id")?.as_str()?;
        if !is_hex64(id) {
            return None;
        }
        let mut out = json!({"id": id});
        for p in ["machine", "board", "bios", "disk"] {
            out[p] = json!(d.get(p).and_then(Value::as_str).filter(|v| is_hex64(v)));
        }
        out["os"] = d["os"].clone();
        out["cpu"] = d["cpu"].clone();
        out["gpu"] = d["gpu"].clone();
        out["launcher"] = d["v"].clone();
        out["ramGb"] = json!(d["ram"].as_u64().filter(|r| *r > 0 && *r <= 4096));
        Some(out)
    }

    #[test]
    fn serials_are_cleaned_like_the_old_launcher() {
        // Эталон — вывод старого game/device.cjs::cleanSerial (node, 08.12).
        let long_ok = format!("{}y", "x".repeat(127));
        let cases: Vec<(String, Option<&str>)> = vec![
            ("  ABC123  ".into(), Some("ABC123")),
            ("To be filled by O.E.M.".into(), None),
            ("to be filled by oem".into(), None),
            ("To Be Filled".into(), None),
            ("Default string".into(), None),
            ("O.E.M".into(), None),
            ("n/a".into(), None),
            ("NA".into(), None),
            ("abc".into(), None),
            ("0000-0000".into(), None),
            ("AAAA".into(), None),
            ("aaAA".into(), None),
            ("  PF2X3Y4Z\u{1} ".into(), Some("PF2X3Y4Z")),
            ("03000200-0400-0500-0006-000700080009".into(), None),
            ("Base Board Serial Number".into(), None),
            ("basebOard serial number".into(), None),
            ("System  Serial\tNumber".into(), Some("System SerialNumber")),
            ("ab-cd".into(), Some("ab-cd")),
            ("abcd".into(), Some("abcd")),
            ("x".repeat(129), None),
            (long_ok.clone(), Some(long_ok.as_str())),
            ("S/N 123".into(), Some("S/N 123")),
            ("ЖЖЖЖ".into(), None),
            ("ЖжЖж".into(), None),
            ("Серийник 12".into(), Some("Серийник 12")),
            ("12:34".into(), Some("12:34")),
            ("not specified".into(), None),
            ("oe.m.".into(), None),
            ("o..e.m".into(), None),
            ("\u{a0}AB12\u{a0}".into(), Some("AB12")),
        ];
        for (input, want) in cases {
            assert_eq!(clean_serial(&input).as_deref(), want, "{input:?}");
        }
    }

    #[test]
    fn hashes_match_the_old_launcher() {
        // Эталон — game/device-id.cjs::hash и game/device.cjs::buildInfo/partHash (node, 08.12).
        let m = machine_hash("7D1A3C55-0B3E-4F2A-9C11-2E5F6A7B8C9D");
        assert_eq!(m, "5072e672176459c75b1d6a36f36f2408258f1579d42659f4f512bcf640a06754");
        assert_eq!(part_hash("board", "Ab C"), "fd50d8ce41b9f1b85f1b11f475d695d7f96ee19659366bfee630c1be8789c059");
        assert_eq!(part_hash("disk", "ΣΑΣ"), "829449387539cee4cc536bf1308b3b9b4bfec2e0d32e00881454205bc7714a9d");
        let raw = Raw {
            machine: Some(m.clone()),
            board: Some("PF2X3Y4Z".into()),
            bios: Some("4C4C4544-0042-3510-8052-B4C04F4E4B32".into()),
            disk: Some("WD-WX12A3456789".into()),
            gpu: Some("Intel(R) UHD Graphics 620".into()),
            cpu: Some("Intel(R) Core(TM) i5".into()),
            ram: Some(8),
            os: Some("win10 10.0.19045".into()),
            version: Some("2.0.23".into()),
        };
        let info = build_info(&raw).unwrap();
        assert_eq!(info["id"], "ae1d107161db18b4108843a147bc15639382760a63b6ca40487c324e04b6b8d4");
        assert_eq!(info["board"], "8c56e1a67a3dd05e6bcf257c8fccfd2bae36ff7b438371158049362ef5d69cb5");
        assert_eq!(info["bios"], "f0d517afebd56abb3647fe2f1b1ce4218e1f370ad034da1363731357b5c86783");
        assert_eq!(info["disk"], "c735187485ff826f2facbd5627ca9ac6ef2598cd22eac299e1d8b4261568a230");
        let only_machine = build_info(&Raw { machine: Some(m), ..Raw::default() }).unwrap();
        assert_eq!(only_machine["id"], "82023b30df4f26de55b165e37a8cdef05cd34229c4a3a537363c10849e0800af");
        // серийники в заголовок не попадают — только хеши
        let text = info.to_string();
        for raw_value in ["PF2X3Y4Z", "4C4C4544", "WD-WX12A3456789", "7D1A3C55"] {
            assert!(!text.to_lowercase().contains(&raw_value.to_lowercase()), "{raw_value}");
        }
    }

    #[test]
    fn header_passes_the_site_parser() {
        let raw = Raw {
            machine: Some(machine_hash("7D1A3C55-0B3E-4F2A-9C11-2E5F6A7B8C9D")),
            disk: Some("WD-WX12A3456789".into()),
            gpu: Some("Видеокарта «тест» 💡".into()),
            cpu: Some("  Intel(R) Core(TM) i5  ".into()),
            ram: Some(16),
            os: Some("Windows 10 Pro 22H2".into()),
            version: Some("2.0.23".into()),
            ..Raw::default()
        };
        let info = build_info(&raw).unwrap();
        let h = header_of(&info);
        assert!(!h.contains('=') && !h.contains('+') && !h.contains('/'));
        let parsed = client_of(&h).expect("сайт принимает заголовок");
        assert_eq!(parsed["id"], info["id"]);
        assert_eq!(parsed["machine"], info["machine"]);
        assert_eq!(parsed["disk"], info["disk"]);
        assert_eq!(parsed["board"], Value::Null);
        assert_eq!(parsed["cpu"], "Intel(R) Core(TM) i5");
        assert_eq!(parsed["gpu"], "Видеокарта «тест» 💡");
        assert_eq!(parsed["ramGb"], 16);
        assert_eq!(parsed["launcher"], "2.0.23");
    }

    #[test]
    fn nothing_read_means_no_header() {
        assert_eq!(build_info(&Raw { gpu: Some("x".into()), ram: Some(8), ..Raw::default() }), None);
        assert_eq!(build_info(&Raw { machine: Some("не хеш".into()), ..Raw::default() }), None);
        assert_eq!(parse_cim(""), None);
        assert_eq!(parse_cim("Get-CimInstance : ошибка"), None);
        assert_eq!(parse_cim("[1,2]"), None);
        let (b, u, d, g) = parse_cim(r#"{"b":"To be filled by O.E.M.","u":"03000200-0400-0500-0006-000700080009","d":"  S3Z9NB0K123456X ","g":" Intel(R) UHD Graphics "}"#).unwrap();
        assert_eq!((b, u, d.as_deref(), g.as_deref()), (None, None, Some("S3Z9NB0K123456X"), Some("Intel(R) UHD Graphics")));
    }

    #[test]
    fn only_ai_routes_carry_the_header() {
        for r in ["builder/status", "builder/scenes", "builder/scenes/Xk3/file", "ai-quests/generate", "ai-quests/status?x=1", "builder"] {
            assert!(wants(r), "{r}");
        }
        for r in ["session", "auth/login", "presence", "quests", "builders/x", "assistant", "genesis/ai-quests"] {
            assert!(!wants(r), "{r}");
        }
    }

    #[test]
    fn fallback_id_is_kept_in_the_launcher_folder() {
        let dir = tempfile::tempdir().unwrap();
        let first = stored_id(dir.path()).unwrap();
        assert!(is_guid(&first));
        assert_eq!(stored_id(dir.path()).unwrap(), first);
    }

    /// Сверка на этой машине со старой формулой: `cargo test hw::tests::this_computer -- --ignored --nocapture`
    /// и `node` со старым device.cjs — печатаются только хеши.
    #[tokio::test]
    #[ignore]
    async fn this_computer() {
        let raw = collect(None).await;
        let info = build_info(&raw).expect("заголовок есть");
        println!("id={} machine={} board={} bios={} disk={}", info["id"], info["machine"], info["board"], info["bios"], info["disk"]);
    }
}
