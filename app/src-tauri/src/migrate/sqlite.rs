//! Минимальное чтение SQLite только на чтение — для `app.db` Modrinth App (таблицы `profiles` и `settings`).
//! Без C-библиотеки: формат файла описан на sqlite.org/fileformat2.html. Умеем: B-деревья таблиц, страницы
//! переполнения, записи всех типов, журнал WAL (последние закоммиченные страницы важнее основного файла —
//! Modrinth App держит базу в режиме WAL). Индексы и запись не нужны.
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Cell {
    pub fn text(&self) -> Option<&str> {
        match self {
            Cell::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        match self {
            Cell::Int(i) => Some(*i),
            Cell::Real(f) => Some(*f as i64),
            Cell::Text(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
}

/// Строка таблицы: имя столбца (в нижнем регистре) → значение.
pub type Row = HashMap<String, Cell>;

const LIMIT: u64 = 256 * 1024 * 1024;

pub struct Db {
    page_size: usize,
    usable: usize,
    main: Vec<u8>,
    wal: HashMap<u32, Vec<u8>>,
    pages: u32,
}

impl Db {
    pub fn open(path: &Path) -> Option<Db> {
        if fs::metadata(path).ok()?.len() > LIMIT {
            return None;
        }
        let main = fs::read(path).ok()?;
        if main.len() < 100 || &main[..16] != b"SQLite format 3\0" {
            return None;
        }
        let raw = u16::from_be_bytes([main[16], main[17]]) as usize;
        let page_size = if raw == 1 { 65536 } else { raw };
        if !(512..=65536).contains(&page_size) || !page_size.is_power_of_two() {
            return None;
        }
        let usable = page_size - main[20] as usize;
        let mut wal_path = path.as_os_str().to_owned();
        wal_path.push("-wal");
        let wal = read_wal(Path::new(&wal_path), page_size);
        let mut pages = (main.len() / page_size) as u32;
        if let Some(size) = wal.1 {
            pages = size.max(1);
        }
        Some(Db { page_size, usable, main, wal: wal.0, pages })
    }

    fn page(&self, n: u32) -> Option<&[u8]> {
        if n == 0 || n > self.pages.max(1) + 1_000_000 {
            return None;
        }
        if let Some(p) = self.wal.get(&n) {
            return Some(p);
        }
        let start = (n as usize - 1) * self.page_size;
        self.main.get(start..start + self.page_size)
    }

    /// Все строки таблицы `name` (столбцы — из CREATE TABLE в sqlite_schema).
    pub fn table(&self, name: &str) -> Option<Vec<Row>> {
        let mut root = None;
        let mut sql = String::new();
        let mut schema = Vec::new();
        self.walk(1, 0, &mut |_, rec| schema.push(rec))?;
        for rec in schema {
            let kind = rec.first().and_then(Cell::text).unwrap_or_default();
            let tbl = rec.get(1).and_then(Cell::text).unwrap_or_default();
            if kind == "table" && tbl.eq_ignore_ascii_case(name) {
                root = rec.get(3).and_then(Cell::int);
                sql = rec.get(4).and_then(Cell::text).unwrap_or_default().to_string();
            }
        }
        let root = u32::try_from(root?).ok()?;
        let columns = columns(&sql);
        let rowid_alias = columns.iter().position(|c| c.1);
        let mut rows = Vec::new();
        self.walk(root, 0, &mut |rowid, rec| {
            let mut row = Row::new();
            for (i, (col, _)) in columns.iter().enumerate() {
                let mut value = rec.get(i).cloned().unwrap_or(Cell::Null);
                if Some(i) == rowid_alias && value == Cell::Null {
                    value = Cell::Int(rowid);
                }
                row.insert(col.clone(), value);
            }
            rows.push(row);
        })?;
        Some(rows)
    }

    fn walk(&self, page_no: u32, depth: u32, visit: &mut dyn FnMut(i64, Vec<Cell>)) -> Option<()> {
        if depth > 40 {
            return None;
        }
        let page = self.page(page_no)?;
        let base = if page_no == 1 { 100 } else { 0 };
        let kind = *page.get(base)?;
        let cells = u16::from_be_bytes([*page.get(base + 3)?, *page.get(base + 4)?]) as usize;
        let header = if kind == 0x05 { 12 } else { 8 };
        for i in 0..cells {
            let at = base + header + i * 2;
            let off = u16::from_be_bytes([*page.get(at)?, *page.get(at + 1)?]) as usize;
            match kind {
                0x05 => {
                    let child = u32::from_be_bytes(page.get(off..off + 4)?.try_into().ok()?);
                    self.walk(child, depth + 1, visit)?;
                }
                0x0d => {
                    let (size, a) = varint(page, off)?;
                    let (rowid, b) = varint(page, off + a)?;
                    let payload = self.payload(page, off + a + b, size as usize)?;
                    visit(rowid, record(&payload)?);
                }
                _ => return None,
            }
        }
        if kind == 0x05 {
            let right = u32::from_be_bytes(page.get(base + 8..base + 12)?.try_into().ok()?);
            self.walk(right, depth + 1, visit)?;
        }
        Some(())
    }

    fn payload(&self, page: &[u8], start: usize, size: usize) -> Option<Vec<u8>> {
        let u = self.usable;
        let x = u - 35;
        if size <= x {
            return page.get(start..start + size).map(<[u8]>::to_vec);
        }
        let m = ((u - 12) * 32 / 255) - 23;
        let k = m + ((size - m) % (u - 4));
        let local = if k <= x { k } else { m };
        let mut out = page.get(start..start + local)?.to_vec();
        let mut next = u32::from_be_bytes(page.get(start + local..start + local + 4)?.try_into().ok()?);
        let mut hops = 0;
        while out.len() < size && next != 0 && hops < 100_000 {
            let p = self.page(next)?;
            let take = (size - out.len()).min(u - 4);
            out.extend_from_slice(p.get(4..4 + take)?);
            next = u32::from_be_bytes(p.get(0..4)?.try_into().ok()?);
            hops += 1;
        }
        (out.len() == size).then_some(out)
    }
}

/// Кадры WAL: последняя закоммиченная версия каждой страницы и размер базы после последнего коммита.
fn read_wal(path: &Path, page_size: usize) -> (HashMap<u32, Vec<u8>>, Option<u32>) {
    let mut pages = HashMap::new();
    let Ok(meta) = fs::metadata(path) else { return (pages, None) };
    if meta.len() > LIMIT {
        return (pages, None);
    }
    let Ok(data) = fs::read(path) else { return (pages, None) };
    if data.len() < 32 {
        return (pages, None);
    }
    let magic = u32::from_be_bytes(data[0..4].try_into().unwrap());
    let size = u32::from_be_bytes(data[8..12].try_into().unwrap()) as usize;
    if (magic & !1) != 0x377f0682 || size != page_size {
        return (pages, None);
    }
    let salt = &data[16..24];
    let mut pending: Vec<(u32, &[u8])> = Vec::new();
    let mut last = None;
    let mut at = 32;
    while at + 24 + page_size <= data.len() {
        let head = &data[at..at + 24];
        if &head[8..16] != salt {
            break;
        }
        let n = u32::from_be_bytes(head[0..4].try_into().unwrap());
        let commit = u32::from_be_bytes(head[4..8].try_into().unwrap());
        pending.push((n, &data[at + 24..at + 24 + page_size]));
        if commit != 0 {
            for (n, p) in pending.drain(..) {
                pages.insert(n, p.to_vec());
            }
            last = Some(commit);
        }
        at += 24 + page_size;
    }
    (pages, last)
}

fn varint(buf: &[u8], at: usize) -> Option<(i64, usize)> {
    let mut v: u64 = 0;
    for i in 0..9 {
        let b = *buf.get(at + i)?;
        if i == 8 {
            v = (v << 8) | b as u64;
            return Some((v as i64, 9));
        }
        v = (v << 7) | (b & 0x7f) as u64;
        if b & 0x80 == 0 {
            return Some((v as i64, i + 1));
        }
    }
    None
}

fn record(p: &[u8]) -> Option<Vec<Cell>> {
    let (header, mut at) = varint(p, 0)?;
    let header = usize::try_from(header).ok()?;
    let mut types = Vec::new();
    while at < header {
        let (t, n) = varint(p, at)?;
        types.push(t);
        at += n;
    }
    let mut body = header;
    let mut out = Vec::with_capacity(types.len());
    for t in types {
        let int = |len: usize, body: usize| -> Option<i64> {
            let bytes = p.get(body..body + len)?;
            let mut v: i64 = if bytes[0] & 0x80 != 0 { -1 } else { 0 };
            for b in bytes {
                v = (v << 8) | *b as i64;
            }
            Some(v)
        };
        let (cell, len) = match t {
            0 => (Cell::Null, 0),
            1..=4 => (Cell::Int(int(t as usize, body)?), t as usize),
            5 => (Cell::Int(int(6, body)?), 6),
            6 => (Cell::Int(int(8, body)?), 8),
            7 => (Cell::Real(f64::from_bits(u64::from_be_bytes(p.get(body..body + 8)?.try_into().ok()?))), 8),
            8 => (Cell::Int(0), 0),
            9 => (Cell::Int(1), 0),
            n if n >= 12 && n % 2 == 0 => {
                let len = ((n - 12) / 2) as usize;
                (Cell::Blob(p.get(body..body + len)?.to_vec()), len)
            }
            n if n >= 13 => {
                let len = ((n - 13) / 2) as usize;
                (Cell::Text(String::from_utf8_lossy(p.get(body..body + len)?).into_owned()), len)
            }
            _ => return None,
        };
        out.push(cell);
        body += len;
    }
    Some(out)
}

/// Имена столбцов из `CREATE TABLE …(…)`: (имя в нижнем регистре, это INTEGER PRIMARY KEY — псевдоним rowid).
fn columns(sql: &str) -> Vec<(String, bool)> {
    let (Some(open), Some(close)) = (sql.find('('), sql.rfind(')')) else { return Vec::new() };
    if close <= open {
        return Vec::new();
    }
    let body = &sql[open + 1..close];
    let mut parts = Vec::new();
    let (mut depth, mut start, mut quote) = (0i32, 0usize, None::<char>);
    for (i, ch) in body.char_indices() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"' | '`') => quote = Some(ch),
            (None, '[') => quote = Some(']'),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, ',') if depth == 0 => {
                parts.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[start..]);
    parts
        .into_iter()
        .filter_map(|def| {
            let def = def.trim();
            let upper = def.to_ascii_uppercase();
            if ["PRIMARY ", "UNIQUE", "CHECK", "FOREIGN ", "CONSTRAINT "].iter().any(|k| upper.starts_with(k)) {
                return None;
            }
            let name: String = if let Some(q) = def.chars().next().filter(|c| "\"`[".contains(*c)) {
                let end = if q == '[' { ']' } else { q };
                def[1..].split(end).next().unwrap_or_default().to_string()
            } else {
                def.split_whitespace().next().unwrap_or_default().to_string()
            };
            let rest = upper.split_whitespace().collect::<Vec<_>>().join(" ");
            let alias = rest.contains(" INTEGER PRIMARY KEY");
            (!name.is_empty()).then(|| (name.to_ascii_lowercase(), alias))
        })
        .collect()
}

#[cfg(test)]
pub mod write {
    //! Тестовая запись простой базы SQLite (одна страница схемы + одна страница таблицы, без переполнений
    //! и со страницами переполнения) — чтобы проверять чтение без внешних инструментов.
    use super::Cell;

    fn put_varint(out: &mut Vec<u8>, v: u64) {
        if v <= 0x7f {
            out.push(v as u8);
            return;
        }
        let mut groups = Vec::new();
        let mut x = v;
        while x > 0 {
            groups.push((x & 0x7f) as u8);
            x >>= 7;
        }
        groups.reverse();
        let n = groups.len();
        for (i, g) in groups.into_iter().enumerate() {
            out.push(if i + 1 < n { g | 0x80 } else { g });
        }
    }

    pub fn record(cells: &[Cell]) -> Vec<u8> {
        let mut types = Vec::new();
        let mut body = Vec::new();
        for c in cells {
            match c {
                Cell::Null => put_varint(&mut types, 0),
                Cell::Int(i) => {
                    put_varint(&mut types, 6);
                    body.extend_from_slice(&i.to_be_bytes());
                }
                Cell::Real(f) => {
                    put_varint(&mut types, 7);
                    body.extend_from_slice(&f.to_bits().to_be_bytes());
                }
                Cell::Text(s) => {
                    put_varint(&mut types, 13 + 2 * s.len() as u64);
                    body.extend_from_slice(s.as_bytes());
                }
                Cell::Blob(b) => {
                    put_varint(&mut types, 12 + 2 * b.len() as u64);
                    body.extend_from_slice(b);
                }
            }
        }
        let mut out = Vec::new();
        // заголовок ≤ 127 байт в тестах — размер умещается в один байт
        out.push((types.len() + 1) as u8);
        out.extend(types);
        out.extend(body);
        out
    }

    /// Лист таблицы на странице `page` (1 — с заголовком файла). Записи с переполнением пишутся в `extra`.
    fn leaf(page: usize, page_size: usize, rows: &[Vec<Cell>], extra: &mut Vec<Vec<u8>>, first_extra: u32) -> Vec<u8> {
        let base = if page == 1 { 100 } else { 0 };
        let mut buf = vec![0u8; page_size];
        let usable = page_size;
        let x = usable - 35;
        let mut end = page_size;
        let mut ptrs = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let payload = record(row);
            let mut cell = Vec::new();
            put_varint(&mut cell, payload.len() as u64);
            put_varint(&mut cell, i as u64 + 1);
            if payload.len() <= x {
                cell.extend_from_slice(&payload);
            } else {
                let m = ((usable - 12) * 32 / 255) - 23;
                let k = m + ((payload.len() - m) % (usable - 4));
                let local = if k <= x { k } else { m };
                cell.extend_from_slice(&payload[..local]);
                let mut rest = &payload[local..];
                let first = first_extra + extra.len() as u32;
                cell.extend_from_slice(&first.to_be_bytes());
                while !rest.is_empty() {
                    let take = rest.len().min(usable - 4);
                    let mut p = vec![0u8; page_size];
                    let next = if rest.len() > take { first_extra + extra.len() as u32 + 1 } else { 0 };
                    p[..4].copy_from_slice(&next.to_be_bytes());
                    p[4..4 + take].copy_from_slice(&rest[..take]);
                    extra.push(p);
                    rest = &rest[take..];
                }
            }
            end -= cell.len();
            buf[end..end + cell.len()].copy_from_slice(&cell);
            ptrs.push(end as u16);
        }
        buf[base] = 0x0d;
        buf[base + 3..base + 5].copy_from_slice(&(rows.len() as u16).to_be_bytes());
        buf[base + 5..base + 7].copy_from_slice(&(end as u16).to_be_bytes());
        for (i, p) in ptrs.iter().enumerate() {
            let at = base + 8 + i * 2;
            buf[at..at + 2].copy_from_slice(&p.to_be_bytes());
        }
        buf
    }

    /// База с одной таблицей `name` (схема `sql`) и строками `rows`.
    pub fn database(name: &str, sql: &str, rows: &[Vec<Cell>]) -> Vec<u8> {
        let page_size = 1024;
        let schema = vec![vec![Cell::Text("table".into()), Cell::Text(name.into()), Cell::Text(name.into()), Cell::Int(2), Cell::Text(sql.into())]];
        let mut extra = Vec::new();
        let table = leaf(2, page_size, rows, &mut extra, 3);
        let mut p1 = leaf(1, page_size, &schema, &mut Vec::new(), 0);
        p1[..16].copy_from_slice(b"SQLite format 3\0");
        p1[16..18].copy_from_slice(&(page_size as u16).to_be_bytes());
        p1[18] = 1;
        p1[19] = 1;
        p1[20] = 0;
        let total = 2 + extra.len() as u32;
        p1[28..32].copy_from_slice(&total.to_be_bytes());
        let mut out = p1;
        out.extend(table);
        for p in extra {
            out.extend(p);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rows_with_overflow_and_altered_columns() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        let long = "x".repeat(3000);
        let sql = "CREATE TABLE profiles (path TEXT NOT NULL, name TEXT NOT NULL, game_version TEXT, \"mod_loader\" TEXT, override_mc_memory_max INTEGER NULL, groups JSONB NOT NULL DEFAULT '[]', PRIMARY KEY (path))";
        let rows = vec![
            vec![Cell::Text("Моя сборка".into()), Cell::Text("Моя сборка".into()), Cell::Text("1.20.1".into()), Cell::Text("fabric".into()), Cell::Int(6144), Cell::Text(long.clone())],
            // строка старше ALTER TABLE: столбцов меньше
            vec![Cell::Text("old".into()), Cell::Text("Old".into()), Cell::Text("1.19.2".into())],
        ];
        fs::write(&path, write::database("profiles", sql, &rows)).unwrap();
        let db = Db::open(&path).unwrap();
        let got = db.table("profiles").unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["name"].text(), Some("Моя сборка"));
        assert_eq!(got[0]["mod_loader"].text(), Some("fabric"));
        assert_eq!(got[0]["override_mc_memory_max"].int(), Some(6144));
        assert_eq!(got[0]["groups"].text().map(str::len), Some(3000));
        assert_eq!(got[1]["mod_loader"], Cell::Null);
        assert!(db.table("missing").is_none());
    }

    #[test]
    fn wal_pages_win_over_the_main_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        let sql = "CREATE TABLE settings (id INTEGER PRIMARY KEY, custom_dir TEXT)";
        let old = write::database("settings", sql, &[vec![Cell::Null, Cell::Text("C:\\old".into())]]);
        let new = write::database("settings", sql, &[vec![Cell::Null, Cell::Text("D:\\Игры\\Modrinth".into())]]);
        fs::write(&path, &old).unwrap();
        // WAL: страница 2 новой версии, кадр-коммит
        let mut wal = Vec::new();
        wal.extend_from_slice(&0x377f0682u32.to_be_bytes());
        wal.extend_from_slice(&3007000u32.to_be_bytes());
        wal.extend_from_slice(&1024u32.to_be_bytes());
        wal.extend_from_slice(&0u32.to_be_bytes());
        wal.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        wal.extend_from_slice(&[0; 8]);
        wal.extend_from_slice(&2u32.to_be_bytes());
        wal.extend_from_slice(&2u32.to_be_bytes());
        wal.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        wal.extend_from_slice(&[0; 8]);
        wal.extend_from_slice(&new[1024..2048]);
        fs::write(dir.path().join("app.db-wal"), wal).unwrap();
        let rows = Db::open(&path).unwrap().table("settings").unwrap();
        assert_eq!(rows[0]["custom_dir"].text(), Some("D:\\Игры\\Modrinth"));
        assert_eq!(rows[0]["id"].int(), Some(1), "INTEGER PRIMARY KEY берётся из rowid");
    }

    #[test]
    fn garbage_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        fs::write(&path, b"not a database at all, definitely not").unwrap();
        assert!(Db::open(&path).is_none());
        assert_eq!(columns("CREATE TABLE t (a TEXT, [b c] INT, `d` BLOB, CONSTRAINT x UNIQUE (a))"), vec![("a".into(), false), ("b c".into(), false), ("d".into(), false)]);
    }
}
