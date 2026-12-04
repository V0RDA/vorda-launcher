//! Оценка «насколько этот ПК годится в хосты» (0…1000) — решение владельца: хост уходит игроку с лучшим ПК и
//! интернетом. Лаунчер считает её сам и присылает ретранслятору; тот выбирает преемника по наибольшей.
//! Вес: интернет 450 (отдача 300, задержка до ретранслятора 150), процессор 150, память 150, видеокарта 100,
//! стабильность 150 (сколько раз за неделю связь/игра обрывалась у хоста).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    /// Отдача до ретранслятора, кбит/с (0 — ещё не мерили).
    pub upload_kbps: u32,
    /// Время соединения с ретранслятором, мс (0 — не мерили).
    pub rtt_ms: u32,
    pub ram_mb: u64,
    pub free_ram_mb: u64,
    pub threads: usize,
    /// Есть дискретная видеокарта / видеопамять, МБ.
    pub discrete_gpu: bool,
    pub vram_mb: u64,
    /// Обрывов хостинга за последние 7 дней.
    pub drops_week: u32,
}

fn part(value: f64, low: f64, high: f64) -> f64 {
    ((value - low) / (high - low)).clamp(0.0, 1.0)
}

pub fn score(m: &Machine) -> u32 {
    // Неизмеренная сеть — середина, а не ноль: иначе только что запущенный лаунчер всегда проигрывает.
    let upload = if m.upload_kbps == 0 { 0.4 } else { part(f64::from(m.upload_kbps), 1_000.0, 20_000.0) };
    let rtt = if m.rtt_ms == 0 { 0.5 } else { 1.0 - part(f64::from(m.rtt_ms), 25.0, 250.0) };
    let cpu = part(m.threads as f64, 2.0, 16.0);
    // Хосту нужна память под мир и гостей: общий объём и то, что свободно сейчас.
    let ram = 0.6 * part(m.ram_mb as f64, 4096.0, 16384.0) + 0.4 * part(m.free_ram_mb as f64, 1024.0, 6144.0);
    let gpu = if m.discrete_gpu { 0.6 + 0.4 * part(m.vram_mb as f64, 2048.0, 8192.0) } else { 0.3 };
    let stable = 1.0 - part(f64::from(m.drops_week), 0.0, 5.0);
    let total = 300.0 * upload + 150.0 * rtt + 150.0 * cpu + 150.0 * ram + 100.0 * gpu + 150.0 * stable;
    total.round().clamp(0.0, 1000.0) as u32
}

/// Этот компьютер сейчас: память, процессор, видеокарта (сеть и обрывы добавляет сессия).
pub fn this_machine() -> Machine {
    let (ram_mb, free_ram_mb) = crate::system::memory_mb();
    let gpus = crate::system::gpus();
    let best = gpus.iter().max_by_key(|g| (g.discrete, g.vram_mb));
    Machine {
        ram_mb,
        free_ram_mb,
        threads: crate::system::threads(),
        discrete_gpu: best.is_some_and(|g| g.discrete),
        vram_mb: best.map_or(0, |g| g.vram_mb),
        ..Machine::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(upload_kbps: u32, rtt_ms: u32, ram_gb: u64, threads: usize, discrete_gpu: bool) -> Machine {
        Machine { upload_kbps, rtt_ms, ram_mb: ram_gb * 1024, free_ram_mb: ram_gb * 512, threads, discrete_gpu, vram_mb: if discrete_gpu { 6144 } else { 0 }, drops_week: 0 }
    }

    #[test]
    fn better_pc_and_internet_win() {
        let gamer = pc(30_000, 20, 32, 16, true);
        let office = pc(5_000, 60, 8, 4, false);
        let weak_net = pc(800, 300, 32, 16, true);
        assert!(score(&gamer) > score(&office));
        assert!(score(&office) > 0 && score(&gamer) <= 1000);
        assert!(score(&gamer) > 950, "мощный ПК с хорошим интернетом — почти максимум: {}", score(&gamer));
        // сеть важнее железа: мощный ПК с плохим интернетом — не лучший хост
        assert!(score(&pc(15_000, 40, 8, 6, false)) > score(&weak_net));
        // частые обрывы опускают оценку
        let flaky = Machine { drops_week: 5, ..gamer };
        assert!(score(&flaky) < score(&gamer));
        // неизмеренная сеть не обнуляет оценку
        assert!(score(&Machine { upload_kbps: 0, rtt_ms: 0, ..office }) > 200);
    }
}
