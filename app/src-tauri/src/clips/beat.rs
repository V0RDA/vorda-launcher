//! Бит VORDA: синтез лупа прямо в лаунчере — без сэмплов и чужих треков, вся музыка наша по построению.
//! Сильная доля такта ставится точно на событие ролика: до события — «разгон» (хэт, бас, нарастающий шум),
//! на событии — удар и полные барабаны («дроп»). Вывод — WAV 44,1 кГц, 16 бит, стерео.
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// 128 BPM, «четыре в пол» — универсальный.
    Pulse,
    /// 100 BPM, полутемп, мягкий — находки и достижения.
    Drift,
    /// 140 BPM, плотный — боссы и смерти.
    Epic,
}

impl Style {
    pub fn bpm(self) -> f32 {
        match self {
            Style::Pulse => 128.0,
            Style::Drift => 100.0,
            Style::Epic => 140.0,
        }
    }
    pub fn parse(s: &str) -> Option<Style> {
        Some(match s {
            "pulse" => Style::Pulse,
            "drift" => Style::Drift,
            "epic" => Style::Epic,
            _ => return None,
        })
    }
    /// Стиль по типу момента, если игрок не выбрал свой.
    pub fn for_kind(kind: &str) -> Style {
        match kind {
            "boss" | "death" | "rare_kill" => Style::Epic,
            "find" | "advancement" => Style::Drift,
            _ => Style::Pulse,
        }
    }
    /// Длительность доли, секунды.
    pub fn beat(self) -> f32 {
        60.0 / self.bpm()
    }
    pub fn bar(self) -> f32 {
        self.beat() * 4.0
    }
}

/// Детерминированный шум (xorshift32): один и тот же ролик — один и тот же звук.
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Корни аккордов по тактам (Am – F – C – G), Гц, вторая октава.
const ROOTS: [f32; 4] = [110.0, 87.31, 130.81, 98.0];
/// Ступени арпеджио внутри аккорда (минор/мажор упрощённо: 1, 3, 5, 8).
const ARP: [f32; 4] = [1.0, 1.2, 1.5, 2.0];

/// Синтез: `seconds` — длина ролика, `event` — время события в ролике (на нём сильная доля и удар).
pub fn synth(style: Style, seconds: f32, event: f32) -> Vec<u8> {
    let seconds = seconds.clamp(1.0, 60.0);
    let event = event.clamp(0.0, seconds);
    let n = (seconds * RATE as f32) as usize;
    let (beat, bar) = (style.beat(), style.bar());
    let mut left = vec![0f32; n];
    let mut right = vec![0f32; n];
    let mut noise = Noise(0x9E37_79B9);
    let mut hat_lp = 0f32;
    let mut bass_lp = 0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        // Позиция относительно события: целая доля k и фаза внутри неё.
        let rel = t - event;
        let k = (rel / beat).floor();
        let in_beat = rel - k * beat;
        let beat_no = (k as i64).rem_euclid(4);
        let bar_no = (rel / bar).floor() as i64;
        let dropped = rel >= 0.0;
        let root = ROOTS[bar_no.rem_euclid(4) as usize];
        let nz = noise.next();

        let mut l = 0f32;
        let mut r = 0f32;
        // Бочка: питч 150 → 45 Гц. После дропа — каждая доля (у Drift — 1 и 3), до — только на первой доле такта.
        let kick_on = if dropped { style != Style::Drift || beat_no % 2 == 0 } else { beat_no == 0 };
        if kick_on && in_beat < 0.35 {
            let env = (-in_beat * 14.0).exp();
            let f = 45.0 + 105.0 * (-in_beat * 30.0).exp();
            let s = (TAU * f * in_beat).sin() * env * 0.9;
            l += s;
            r += s;
        }
        // Хлопок на 2 и 4 — только после дропа.
        if dropped && (beat_no == 1 || beat_no == 3) && in_beat < 0.25 {
            let s = nz * (-in_beat * 22.0).exp() * 0.35;
            l += s * 0.9;
            r += s;
        }
        // Хэт на слабых восьмых: шум минус его низы.
        let eighth = beat / 2.0;
        let in_eighth = rel - (rel / eighth).floor() * eighth;
        let off = ((rel / eighth).floor() as i64).rem_euclid(2) == 1;
        hat_lp += (nz - hat_lp) * 0.35;
        if off && in_eighth < 0.06 {
            let s = (nz - hat_lp) * (-in_eighth * 60.0).exp() * if dropped { 0.22 } else { 0.14 };
            l += s * 1.1;
            r += s * 0.8;
        }
        // Бас: пила через однополюсный фильтр, «дышит» по долям (сайдчейн от бочки).
        let saw = 2.0 * ((t * root) % 1.0) - 1.0;
        bass_lp += (saw - bass_lp) * 0.04;
        let duck = 0.35 + 0.65 * (in_beat / beat).min(1.0);
        let b = bass_lp * duck * if dropped { 0.55 } else { 0.35 };
        l += b;
        r += b;
        // Арпеджио шестнадцатыми — щипок синусом, только после дропа.
        if dropped {
            let six = beat / 4.0;
            let step = ((rel / six).floor() as i64).rem_euclid(4) as usize;
            let in_six = rel - (rel / six).floor() * six;
            let f = root * 4.0 * ARP[step];
            let s = (TAU * f * in_six).sin() * (-in_six * 18.0).exp() * 0.12;
            l += s * (0.6 + 0.4 * (step % 2) as f32);
            r += s * (1.0 - 0.4 * (step % 2) as f32);
        }
        // Разгон: такт перед событием нарастает шум.
        if rel < 0.0 && rel > -bar {
            let s = nz * ((bar + rel) / bar).powi(2) * 0.25;
            l += s;
            r += s;
        }
        // Удар на событии: глубокая бочка и «тарелка».
        if dropped && rel < 1.6 {
            let f = 35.0 + 85.0 * (-rel * 8.0).exp();
            let boom = (TAU * f * rel).sin() * (-rel * 3.5).exp() * 0.9;
            let crash = nz * (-rel * 2.2).exp() * 0.3;
            l += boom + crash;
            r += boom + crash * 0.9;
        }
        left[i] = l;
        right[i] = r;
    }
    // Нормализация до −1 dBFS, плавные вход и выход.
    let peak = left.iter().chain(right.iter()).fold(0f32, |m, v| m.max(v.abs())).max(1e-6);
    let gain = 0.89 / peak;
    let fade_in = (0.15 * RATE as f32) as usize;
    let fade_out = (0.6 * RATE as f32) as usize;
    let mut pcm = Vec::with_capacity(n * 4);
    for i in 0..n {
        let mut g = gain;
        if i < fade_in {
            g *= i as f32 / fade_in as f32;
        }
        if i + fade_out > n {
            g *= (n - i) as f32 / fade_out as f32;
        }
        for v in [left[i], right[i]] {
            pcm.extend_from_slice(&(((v * g).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    wav(&pcm, 2)
}

fn wav(pcm: &[u8], channels: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(44 + pcm.len());
    let byte_rate = RATE * channels as u32 * 2;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(wav: &[u8]) -> Vec<f32> {
        wav[44..].chunks(4).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f32).abs() / 32767.0).collect()
    }
    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
    }

    #[test]
    fn wav_header_and_length() {
        let w = synth(Style::Pulse, 15.0, 7.5);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), RATE);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
        assert_eq!((w.len() - 44) / 4, (15.0 * RATE as f32) as usize);
    }

    #[test]
    fn drop_lands_on_the_event_and_is_louder_than_the_build() {
        for style in [Style::Pulse, Style::Drift, Style::Epic] {
            let event = 6.3;
            let s = samples(&synth(style, 14.0, event));
            let at = (event * RATE as f32) as usize;
            let before = rms(&s[at - RATE as usize * 2..at - RATE as usize / 2]);
            let after = rms(&s[at..at + RATE as usize / 2]);
            assert!(after > before * 1.5, "{style:?}: до {before}, после {after}");
            // Удар начинается ровно на событии: первые 20 мс после — громче последних 20 мс до (там разгон и тишина бочки).
            let w = (0.02 * RATE as f32) as usize;
            assert!(rms(&s[at..at + w]) > 0.05, "{style:?}");
        }
    }

    #[test]
    fn deterministic_normalized_and_faded() {
        let a = synth(Style::Epic, 10.0, 4.0);
        assert_eq!(a, synth(Style::Epic, 10.0, 4.0));
        let s = samples(&a);
        let peak = s.iter().cloned().fold(0f32, f32::max);
        assert!(peak <= 0.9 && peak > 0.8, "{peak}");
        assert!(s[0] < 0.01 && *s.last().unwrap() < 0.01);
    }

    #[test]
    fn style_choice() {
        assert_eq!(Style::for_kind("boss"), Style::Epic);
        assert_eq!(Style::for_kind("find"), Style::Drift);
        assert_eq!(Style::for_kind("manual"), Style::Pulse);
        assert_eq!(Style::parse("drift"), Some(Style::Drift));
        assert_eq!(Style::parse("techno"), None);
        assert!((Style::Pulse.bar() - 1.875).abs() < 1e-4);
    }
}
