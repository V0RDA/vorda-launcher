//! Картинки для иконок без внешних библиотек (только `flate2`, уже есть в лаунчере): чтение PNG текстур из JAR,
//! первый кадр анимации, изометрический кубик блока (верх + две грани, как в инвентаре) и запись PNG.
use std::io::{Read, Write};

/// RGBA, 8 бит на канал.
#[derive(Clone, Debug, PartialEq)]
pub struct Img {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Img {
    pub fn get(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    /// Первый кадр анимированной текстуры (кадры идут столбиком): квадрат w×w сверху.
    pub fn first_frame(mut self) -> Img {
        if self.h > self.w && self.w > 0 {
            self.px.truncate((self.w * self.w * 4) as usize);
            self.h = self.w;
        }
        self
    }
    /// HD-текстура → не больше `max` по стороне (целым шагом, без размытия: пиксели остаются пикселями).
    pub fn shrink(self, max: u32) -> Img {
        if self.w <= max && self.h <= max || self.w == 0 || self.h == 0 {
            return self;
        }
        let k = self.w.max(self.h).div_ceil(max);
        let (w, h) = ((self.w / k).max(1), (self.h / k).max(1));
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                px.extend_from_slice(&self.get(x * k, y * k));
            }
        }
        Img { w, h, px }
    }
}

const MAX_SIDE: u32 = 1024;

/// PNG → RGBA. Поддерживаются все цветовые типы, глубина 1–16 бит; чересстрочные (Adam7) — нет (None).
pub fn decode(bytes: &[u8]) -> Option<Img> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let (mut w, mut h, mut depth, mut color) = (0u32, 0u32, 0u8, 0u8);
    let mut palette: Vec<[u8; 4]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat = Vec::new();
    let mut i = 8;
    while i + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[i..i + 4].try_into().ok()?) as usize;
        let kind = &bytes[i + 4..i + 8];
        let data = bytes.get(i + 8..i + 8 + len)?;
        match kind {
            b"IHDR" => {
                if len < 13 {
                    return None;
                }
                w = u32::from_be_bytes(data[0..4].try_into().ok()?);
                h = u32::from_be_bytes(data[4..8].try_into().ok()?);
                depth = data[8];
                color = data[9];
                if data[12] != 0 {
                    return None; // Adam7
                }
            }
            b"PLTE" => palette = data.chunks_exact(3).map(|c| [c[0], c[1], c[2], 255]).collect(),
            b"tRNS" => trns = data.to_vec(),
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
        i += 12 + len;
    }
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE * 64 || (w as u64 * h as u64) > (1 << 22) {
        return None;
    }
    for (k, t) in trns.iter().enumerate() {
        if let Some(p) = palette.get_mut(k) {
            p[3] = *t;
        }
    }
    let channels: u32 = match color {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    if ![1, 2, 4, 8, 16].contains(&depth) || (depth < 8 && !matches!(color, 0 | 3)) || (depth == 16 && color == 3) {
        return None;
    }
    let bits = channels * depth as u32;
    let stride = ((w * bits + 7) / 8) as usize;
    let bpp = ((bits + 7) / 8).max(1) as usize;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    flate2::read::ZlibDecoder::new(&idat[..]).take(((stride + 1) * h as usize) as u64 + 1).read_to_end(&mut raw).ok()?;
    if raw.len() < (stride + 1) * h as usize {
        return None;
    }
    // снять фильтры строк
    let mut rows = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let f = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        let (done, cur) = rows.split_at_mut(y * stride);
        let prev: &[u8] = if y == 0 { &[] } else { &done[(y - 1) * stride..] };
        let cur = &mut cur[..stride];
        for x in 0..stride {
            let a = if x >= bpp { cur[x - bpp] as i32 } else { 0 };
            let b = if y > 0 { prev[x] as i32 } else { 0 };
            let c = if y > 0 && x >= bpp { prev[x - bpp] as i32 } else { 0 };
            let v = src[x] as i32;
            cur[x] = match f {
                0 => v,
                1 => v + a,
                2 => v + b,
                3 => v + (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    v + if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                }
                _ => return None,
            } as u8;
        }
    }
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    let sample = |row: &[u8], idx: u32| -> u8 {
        // idx-й отсчёт строки при глубине depth (масштаб в 0..255)
        match depth {
            16 => row[(idx * 2) as usize],
            8 => row[idx as usize],
            d => {
                let bit = idx * d as u32;
                let byte = row[(bit / 8) as usize];
                let v = (byte >> (8 - d as u32 - bit % 8)) & ((1u16 << d) - 1) as u8;
                if color == 3 {
                    v
                } else {
                    (v as u32 * 255 / ((1u32 << d) - 1)) as u8
                }
            }
        }
    };
    for y in 0..h as usize {
        let row = &rows[y * stride..(y + 1) * stride];
        for x in 0..w {
            let base = x * channels;
            let p = match color {
                0 => {
                    let g = sample(row, base);
                    [g, g, g, 255]
                }
                2 => [sample(row, base), sample(row, base + 1), sample(row, base + 2), 255],
                3 => *palette.get(sample(row, base) as usize).unwrap_or(&[0, 0, 0, 0]),
                4 => {
                    let g = sample(row, base);
                    [g, g, g, sample(row, base + 1)]
                }
                _ => [sample(row, base), sample(row, base + 1), sample(row, base + 2), sample(row, base + 3)],
            };
            px.extend_from_slice(&p);
        }
    }
    Some(Img { w, h, px })
}

/// RGBA → PNG (фильтр «нет», zlib).
pub fn encode(img: &Img) -> Vec<u8> {
    let mut raw = Vec::with_capacity(((img.w * 4 + 1) * img.h) as usize);
    for y in 0..img.h {
        raw.push(0);
        raw.extend_from_slice(&img.px[(y * img.w * 4) as usize..((y + 1) * img.w * 4) as usize]);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = z.write_all(&raw);
    let data = z.finish().unwrap_or_default();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&img.w.to_be_bytes());
    ihdr.extend_from_slice(&img.h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    for (kind, body) in [(&b"IHDR"[..], &ihdr[..]), (b"IDAT", &data[..]), (b"IEND", &[][..])] {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(body);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    }
    out
}

/// Множитель цвета (оттенок листвы/травы) и свет грани.
fn shade(p: [u8; 4], light: f32, tint: Option<[u8; 3]>) -> [u8; 4] {
    let t = tint.unwrap_or([255, 255, 255]);
    let ch = |v: u8, k: u8| ((v as f32) * (k as f32 / 255.0) * light).round().clamp(0.0, 255.0) as u8;
    [ch(p[0], t[0]), ch(p[1], t[1]), ch(p[2], t[2]), p[3]]
}

/// Изометрический кубик как в инвентаре: верх, левая грань (север/«лицо»), правая (восток). Размер — 2N×2N
/// для текстур N×N (N не больше 32: крупные текстуры уменьшаются выборкой).
pub fn cube(top: &Img, left: &Img, right: &Img, tint: Option<[u8; 3]>) -> Img {
    let n = top.w.min(left.w).min(right.w).clamp(4, 32) as f32;
    let s = (2.0 * n) as u32;
    let mut px = vec![0u8; (s * s * 4) as usize];
    let at = |img: &Img, u: f32, v: f32| -> [u8; 4] {
        let side = img.w.min(img.h);
        let x = ((u * side as f32) as u32).min(side - 1);
        let y = ((v * side as f32) as u32).min(side - 1);
        img.get(x, y)
    };
    let inside = |u: f32, v: f32| (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v);
    for y in 0..s {
        for x in 0..s {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // верх: (N,0) + u·(N, N/2) + v·(−N, N/2)
            let (tx, ty) = ((fx - n) / n, fy / n);
            let (u, v) = ((tx + 2.0 * ty) / 2.0, (2.0 * ty - tx) / 2.0);
            let p = if inside(u, v) {
                Some(shade(at(top, u, v), 1.0, tint))
            } else if fx < n {
                // левая: (0,N/2) + u·(N, N/2) + v·(0, N)
                let u = fx / n;
                let v = (fy - n / 2.0 - u * n / 2.0) / n;
                inside(u, v).then(|| shade(at(left, u, v), 0.8, tint))
            } else {
                // правая: (N,N) + u·(N, −N/2) + v·(0, N)
                let u = (fx - n) / n;
                let v = (fy - n + u * n / 2.0) / n;
                inside(u, v).then(|| shade(at(right, u, v), 0.6, tint))
            };
            if let Some(p) = p {
                let i = ((y * s + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&p);
            }
        }
    }
    Img { w: s, h: s, px }
}

/// Слой поверх слоя (альфа): размер верхнего подгоняется выборкой к нижнему.
pub fn over(base: &mut Img, top: &Img) {
    for y in 0..base.h {
        for x in 0..base.w {
            let p = top.get((x * top.w / base.w).min(top.w - 1), (y * top.h / base.h).min(top.h - 1));
            let a = p[3] as u32;
            if a == 0 {
                continue;
            }
            let i = ((y * base.w + x) * 4) as usize;
            for c in 0..3 {
                base.px[i + c] = ((p[c] as u32 * a + base.px[i + c] as u32 * (255 - a)) / 255) as u8;
            }
            base.px[i + 3] = base.px[i + 3].max(p[3]);
        }
    }
}

/// Плоская текстура с оттенком (листва и трава в инвентаре окрашены).
pub fn tinted(img: Img, tint: [u8; 3]) -> Img {
    let px = img.px.chunks_exact(4).flat_map(|p| shade([p[0], p[1], p[2], p[3]], 1.0, Some(tint))).collect();
    Img { px, ..img }
}
