//! План ролика 9:16 и команда ffmpeg для него. Чистые функции: время, кроп, пан, зум, размытие ников, титры —
//! всё считается здесь и проверяется тестами, а ffmpeg только исполняет готовый `filter_complex`.
use super::beat::Style;
use super::moment::Moment;

/// Что выбрал игрок в окне монтажа (уже проверено).
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Желаемая длина ролика, с (6–24).
    pub length: f32,
    pub style: Style,
    /// Высота вертикального ролика: 1280 или 1920.
    pub out_height: u32,
    pub blur_names: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Blur {
    pub from: f32,
    pub to: f32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// С какой секунды записи начинается ролик.
    pub start: f32,
    pub duration: f32,
    /// Секунда ролика, на которую приходится событие (и сильная доля бита).
    pub event: f32,
    pub crop_w: u32,
    pub crop_h: u32,
    pub crop_y: u32,
    /// Ключевые точки пана: (время ролика, левый край полосы в пикселях записи).
    pub pan: Vec<(f32, u32)>,
    pub out_w: u32,
    pub out_h: u32,
    pub blur: Vec<Blur>,
    pub style: Style,
}

pub const ZOOM: f32 = 0.18;
const PAN_STEP: f32 = 0.5;
/// Пан не быстрее четверти ширины записи в секунду: камера «ведёт», а не дёргается.
const PAN_SPEED: f32 = 0.25;
const MAX_BLUR: usize = 12;

fn even(v: f32) -> u32 {
    ((v / 2.0).round() as u32 * 2).max(2)
}

/// Фокус в момент `t` записи: линейная интерполяция дорожки, без дорожки — центр.
fn focus_at(m: &Moment, t: f32) -> f32 {
    let f = &m.focus;
    match f.iter().position(|p| p[0] > t) {
        None => f.last().map_or(0.5, |p| p[1]),
        Some(0) => f[0][1],
        Some(i) => {
            let (a, b) = (f[i - 1], f[i]);
            let span = (b[0] - a[0]).max(1e-3);
            a[1] + (b[1] - a[1]) * (t - a[0]) / span
        }
    }
}

pub fn plan(m: &Moment, o: &Options) -> Plan {
    let v = &m.video;
    let (beat, bar) = (o.style.beat(), o.style.bar());
    let length = o.length.clamp(6.0, 24.0);
    let before = v.event;
    let after = (v.duration - v.event).max(0.0);
    // Подводка — целое число тактов (~55 % ролика); если записи до события мало — целое число долей.
    let mut lead = ((length * 0.55 / bar).round().max(1.0)) * bar;
    if lead > before {
        lead = (before / beat).floor() * beat;
    }
    let tail = (length - lead).min(after).max(0.0);
    let duration = (lead + tail).max(0.5);
    let start = v.event - lead;

    // Полоса 9:16 по всей высоте записи (или по всей ширине, если запись сама узкая).
    let (w, h) = (v.width as f32, v.height as f32);
    let (crop_w, crop_h) = if h * 9.0 / 16.0 <= w { (even(h * 9.0 / 16.0).min(v.width), even(h).min(v.height)) } else { (even(w).min(v.width), even(w * 16.0 / 9.0).min(v.height)) };
    let crop_y = (v.height - crop_h) / 2;
    let max_x = v.width - crop_w;

    // Пан: точки каждые 0,5 с, ограничение скорости, затем выкидываем точки на прямой.
    let steps = (duration / PAN_STEP).ceil() as usize;
    let mut raw: Vec<(f32, f32)> = Vec::with_capacity(steps + 1);
    let mut cx = focus_at(m, start);
    for i in 0..=steps {
        let t = (i as f32 * PAN_STEP).min(duration);
        let want = focus_at(m, start + t);
        let limit = PAN_SPEED * PAN_STEP;
        cx += (want - cx).clamp(-limit, limit);
        raw.push((t, cx));
    }
    let px = |c: f32| ((c * w - crop_w as f32 / 2.0).round().max(0.0) as u32).min(max_x);
    let mut pan: Vec<(f32, u32)> = Vec::new();
    for &(t, c) in raw.iter() {
        let x = px(c);
        if pan.len() >= 2 {
            let (t0, x0) = pan[pan.len() - 2];
            let (t1, x1) = pan[pan.len() - 1];
            // Предыдущая точка лежит на прямой (t0,x0)→(t,x)? Тогда она лишняя.
            let predicted = x0 as f32 + (x as f32 - x0 as f32) * (t1 - t0) / (t - t0).max(1e-3);
            if (predicted - x1 as f32).abs() <= 2.0 {
                pan.pop();
            }
        }
        if pan.last().is_none_or(|&(lt, _)| t > lt) {
            pan.push((t, x));
        }
    }

    let out_h = if o.out_height >= 1920 { 1920 } else { 1280 };
    let out_w = out_h * 9 / 16;

    let blur = if o.blur_names { blur_windows(m, start, duration) } else { Vec::new() };
    Plan { start, duration, event: lead, crop_w, crop_h, crop_y, pan, out_w, out_h, blur, style: o.style }
}

/// Ники в окна размытия: соседние по времени и месту отметки склеиваются, рамка с запасом.
fn blur_windows(m: &Moment, start: f32, duration: f32) -> Vec<Blur> {
    let (w, h) = (m.video.width as f32, m.video.height as f32);
    struct Win {
        from: f32,
        to: f32,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
    }
    let mut wins: Vec<Win> = Vec::new();
    let mut tags: Vec<&[f32; 5]> = m.tags.iter().filter(|t| t[0] >= start - 0.5 && t[0] <= start + duration + 0.5).collect();
    tags.sort_by(|a, b| a[0].total_cmp(&b[0]));
    for t in tags {
        // Запас 30 % по ширине и 60 % по высоте: ник «плывёт» между отметками.
        let (pw, ph) = (t[3] * 0.3 + 0.01, t[4] * 0.6 + 0.01);
        let (x0, y0, x1, y1) = ((t[1] - pw).max(0.0), (t[2] - ph).max(0.0), (t[1] + t[3] + pw).min(1.0), (t[2] + t[4] + ph).min(1.0));
        let near = wins.iter_mut().find(|win| win.to >= t[0] - 0.6 && ((win.x0 + win.x1) / 2.0 - (x0 + x1) / 2.0).abs() < 0.08 && ((win.y0 + win.y1) / 2.0 - (y0 + y1) / 2.0).abs() < 0.08);
        match near {
            Some(win) => {
                win.to = t[0] + 0.3;
                win.x0 = win.x0.min(x0);
                win.y0 = win.y0.min(y0);
                win.x1 = win.x1.max(x1);
                win.y1 = win.y1.max(y1);
            }
            None => wins.push(Win { from: t[0] - 0.3, to: t[0] + 0.3, x0, y0, x1, y1 }),
        }
    }
    // Больше 12 окон — оставляем самые долгие (это ники, которые дольше всего в кадре).
    wins.sort_by(|a, b| (b.to - b.from).total_cmp(&(a.to - a.from)));
    wins.truncate(MAX_BLUR);
    wins.sort_by(|a, b| a.from.total_cmp(&b.from));
    wins.into_iter()
        .filter_map(|win| {
            let from = (win.from - start).max(0.0);
            let to = (win.to - start).min(duration);
            if to <= from {
                return None;
            }
            let x = (win.x0 * w).floor() as u32 & !1;
            let y = (win.y0 * h).floor() as u32 & !1;
            let bw = even((win.x1 - win.x0) * w).min(m.video.width - x);
            let bh = even((win.y1 - win.y0) * h).min(m.video.height - y);
            Some(Blur { from, to, x, y, w: bw.max(8), h: bh.max(8) })
        })
        .filter(|b| b.x + b.w <= m.video.width && b.y + b.h <= m.video.height)
        .collect()
}

fn n(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.to_string() }
}

/// Кусочно-линейное выражение ffmpeg по ключевым точкам: `if(lt(t,T1),…,if(lt(t,T2),…,Xn))`.
pub fn piecewise(var: &str, points: &[(f32, f32)]) -> String {
    match points {
        [] => "0".into(),
        [(_, x)] => n(*x),
        _ => {
            let mut expr = n(points[points.len() - 1].1);
            for pair in points.windows(2).rev() {
                let ((t0, x0), (t1, x1)) = (pair[0], pair[1]);
                let dx = x1 - x0;
                let seg = if dx.abs() < 1e-4 {
                    n(x0)
                } else {
                    let sign = if dx < 0.0 { '-' } else { '+' };
                    format!("{}{sign}{}*({var}-{})/{}", n(x0), n(dx.abs()), n(t0), n((t1 - t0).max(1e-3)))
                };
                expr = format!("if(lt({var},{}),{seg},{expr})", n(t1));
            }
            expr
        }
    }
}

/// Зум на событии: 1 → 1+ZOOM за 0,25 с, держим 0,6 с, обратно за 0,8 с.
pub fn zoom_expr(event: f32) -> String {
    let mut points = vec![(event, 1.0), (event + 0.25, 1.0 + ZOOM), (event + 0.85, 1.0 + ZOOM), (event + 1.65, 1.0)];
    if event > 0.0 {
        points.insert(0, (0.0, 1.0));
    }
    piecewise("it", &points)
}

/// Путь для значения опции фильтра в одинарных кавычках: `\` → `/`, `:` → `\:`. Кавычку в пути не пропускаем.
pub fn filter_path(path: &str) -> Option<String> {
    if path.contains('\'') || path.contains('\n') {
        return None;
    }
    Some(path.replace('\\', "/").replace(':', "\\:"))
}

/// Перенос подписи по словам: не длиннее `width` знаков в строке, не больше трёх строк.
pub fn wrap(text: &str, width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines.truncate(3);
    lines.join("\n")
}

/// `filter_complex`: размытие ников → кроп 9:16 с паном → зум → подпись → водяной знак и ссылка.
/// Тексты берутся из файлов `caption.txt` и `footer.txt` в рабочей папке (без экранирования и подстановок).
pub fn filter_graph(p: &Plan, font: &str) -> String {
    let mut g = String::new();
    let mut cur = "0:v".to_string();
    for (i, b) in p.blur.iter().enumerate() {
        let (a, c, bl, out) = (format!("ba{i}"), format!("bc{i}"), format!("bb{i}"), format!("bo{i}"));
        let radius = (b.h / 3).clamp(4, 20);
        g.push_str(&format!(
            "[{cur}]split[{a}][{c}];[{c}]crop={}:{}:{}:{},boxblur={radius}:2[{bl}];[{a}][{bl}]overlay={}:{}:enable='between(t,{},{})'[{out}];",
            b.w, b.h, b.x, b.y, b.x, b.y, n(b.from), n(b.to)
        ));
        cur = out;
    }
    let pan: Vec<(f32, f32)> = p.pan.iter().map(|&(t, x)| (t, x as f32)).collect();
    let size = p.out_w as f32;
    let cap = (size * 0.066).round();
    let mark = (size * 0.058).round();
    let foot = (size * 0.034).round();
    let e = n(p.event);
    g.push_str(&format!(
        "[{cur}]crop=w={cw}:h={ch}:x='{px}':y={cy},\
zoompan=z='{z}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=1:s={ow}x{oh}:fps=30,\
drawtext=fontfile='{font}':textfile=caption.txt:expansion=none:text_align=C:fontsize={cap}:line_spacing={ls}:fontcolor=white:borderw={bw}:bordercolor=black@0.55:x=(w-text_w)/2:y=h*0.11:alpha='if(lt(t,{e}),0,min(1,(t-{e})/0.3))',\
drawtext=fontfile='{font}':text=VORDA:expansion=none:fontsize={mark}:fontcolor=white@0.92:borderw=3:bordercolor=black@0.4:x=(w-text_w)/2:y=h*0.835,\
drawtext=fontfile='{font}':textfile=footer.txt:expansion=none:fontsize={foot}:fontcolor=white@0.8:borderw=2:bordercolor=black@0.4:x=(w-text_w)/2:y=h*0.835+{gap},\
format=yuv420p[v]",
        cw = p.crop_w,
        ch = p.crop_h,
        cy = p.crop_y,
        px = piecewise("t", &pan),
        z = zoom_expr(p.event),
        ow = p.out_w,
        oh = p.out_h,
        ls = (cap * 0.25).round(),
        bw = (cap / 14.0).round().max(2.0),
        gap = (mark * 1.35).round(),
    ));
    g
}

/// Аргументы кодировщика H.264 (LGPL-совместимые: аппаратные, Media Foundation или OpenH264 — без libx264).
pub fn encoder_args(encoder: &str, out_h: u32) -> Vec<String> {
    let rate = if out_h >= 1920 { 8 } else { 5 };
    let b = format!("{rate}M");
    let max = format!("{}M", rate * 3 / 2);
    let buf = format!("{}M", rate * 2);
    let v: Vec<&str> = match encoder {
        "h264_nvenc" => vec!["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-b:v", &b, "-maxrate", &max, "-bufsize", &buf, "-profile:v", "high"],
        "h264_qsv" => vec!["-c:v", "h264_qsv", "-preset", "medium", "-b:v", &b, "-maxrate", &max, "-profile:v", "high"],
        "h264_amf" => vec!["-c:v", "h264_amf", "-quality", "quality", "-rc", "vbr_peak", "-b:v", &b, "-maxrate", &max, "-profile:v", "high"],
        "h264_mf" => vec!["-c:v", "h264_mf", "-rate_control", "pc_vbr", "-b:v", &b],
        _ => vec!["-c:v", "libopenh264", "-b:v", &b, "-maxrate", &max, "-allow_skip_frames", "0"],
    };
    let mut out: Vec<String> = v.into_iter().map(String::from).collect();
    out.extend(["-g", "60", "-pix_fmt", "yuv420p"].map(String::from));
    out
}

/// Полная команда сборки ролика. Рабочая папка ffmpeg — папка момента: там `list.txt`, `beat.wav`,
/// `caption.txt`, `footer.txt`, сегменты; `output` — имя файла в ней же.
pub fn render_args(p: &Plan, font: &str, encoder: &str, output: &str) -> Vec<String> {
    let mut a: Vec<String> = [
        "-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-progress", "pipe:1", "-nostats",
        "-ss", &n(p.start), "-f", "concat", "-i", "list.txt",
        "-i", "beat.wav",
        "-filter_complex", &filter_graph(p, font),
        "-map", "[v]", "-map", "1:a",
        "-t", &n(p.duration), "-r", "30",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    a.extend(encoder_args(encoder, p.out_h));
    a.extend(["-c:a", "aac", "-b:a", "160k", "-ar", "44100", "-movflags", "+faststart", "-metadata", "comment=VORDA Кинолента", output].map(String::from));
    a
}

/// Превью для галереи: кадр события, 360 px по ширине.
pub fn thumb_args(event: f32) -> Vec<String> {
    ["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-ss", &n(event.max(0.0)), "-f", "concat", "-i", "list.txt", "-frames:v", "1", "-vf", "scale=360:-2", "-q:v", "4", "thumb.jpg"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Содержимое `list.txt` для concat-демуксера: только проверенные имена сегментов.
pub fn concat_list(files: &[String]) -> String {
    files.iter().map(|f| format!("file '{f}'\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::moment::sample;

    fn opts() -> Options {
        Options { length: 15.0, style: Style::Pulse, out_height: 1920, blur_names: true }
    }

    #[test]
    fn event_lands_on_a_bar_and_window_fits_the_recording() {
        let m = sample(); // запись 24 с, событие на 19,6 с
        let p = plan(&m, &opts());
        let bar = Style::Pulse.bar();
        assert!(((p.event / bar) - (p.event / bar).round()).abs() < 1e-3, "событие не на такте: {}", p.event);
        assert!((p.start - (19.6 - p.event)).abs() < 1e-4);
        assert!(p.start >= 0.0 && p.start + p.duration <= 24.0 + 1e-3);
        // После события в записи 4,4 с — ролик короче 15, но развязка целиком.
        assert!((p.duration - (p.event + 4.4)).abs() < 1e-3, "{p:?}");
    }

    #[test]
    fn short_recording_before_event_uses_whole_beats() {
        let mut m = sample();
        m.video.event = 2.0;
        let p = plan(&m, &opts());
        let beat = Style::Pulse.beat();
        assert!(p.event <= 2.0 && ((p.event / beat) - (p.event / beat).round()).abs() < 1e-3);
        assert!(p.start >= 0.0);
        m.video.event = 0.0;
        let p = plan(&m, &opts());
        assert_eq!(p.event, 0.0);
        assert!(p.duration >= 0.5);
    }

    #[test]
    fn crop_is_vertical_and_pan_stays_inside_and_moves_slowly() {
        let mut m = sample();
        // Окно ролика — 12,1…24 с записи: фокус уходит вправо (0,85), потом влево (0,2).
        m.focus = vec![[12.0, 0.5, 0.5], [15.0, 0.85, 0.5], [21.0, 0.2, 0.5]];
        let p = plan(&m, &opts());
        assert_eq!((p.crop_w, p.crop_h, p.crop_y), (406, 720, 0));
        assert_eq!((p.out_w, p.out_h), (1080, 1920));
        assert!(p.pan.iter().all(|&(_, x)| x + p.crop_w <= 1280));
        for pair in p.pan.windows(2) {
            let speed = (pair[1].1 as f32 - pair[0].1 as f32).abs() / (pair[1].0 - pair[0].0);
            assert!(speed <= PAN_SPEED * 1280.0 + 3.0, "пан слишком быстрый: {speed}");
        }
        // Пан идёт в обе стороны, а ровные участки сжаты в две точки.
        let xs: Vec<u32> = p.pan.iter().map(|&(_, x)| x).collect();
        let peak = *xs.iter().max().unwrap();
        assert!(peak > xs[0] && peak > *xs.last().unwrap(), "{xs:?}");
        assert!(xs.windows(3).all(|w| !(w[0] == w[1] && w[1] == w[2])), "лишние точки: {xs:?}");
        // Без дорожки — ровно по центру: начало и конец, без промежуточных точек.
        let mut still = sample();
        still.focus.clear();
        let p = plan(&still, &opts());
        assert!(p.pan.len() <= 2 && p.pan.iter().all(|&(_, x)| x == (1280 - 406) / 2), "{:?}", p.pan);
    }

    #[test]
    fn names_are_blurred_only_when_asked_and_inside_the_frame() {
        let mut m = sample();
        m.tags = (0..40).map(|i| [13.0 + i as f32 * 0.1, 0.6, 0.2, 0.06, 0.03]).collect();
        m.tags.push([22.0, 0.95, 0.97, 0.1, 0.05]);
        let p = plan(&m, &opts());
        assert_eq!(p.blur.len(), 2, "{:?}", p.blur);
        let b = &p.blur[0];
        assert!(b.to - b.from > 3.5, "склейка соседних отметок: {b:?}");
        for b in &p.blur {
            assert!(b.x + b.w <= 1280 && b.y + b.h <= 720 && b.from >= 0.0 && b.to <= p.duration, "{b:?}");
        }
        assert!(plan(&m, &Options { blur_names: false, ..opts() }).blur.is_empty());
        m.tags = (0..100).map(|i| [12.5 + i as f32 * 0.1, (i % 10) as f32 * 0.09, (i / 10) as f32 * 0.09, 0.03, 0.02]).collect();
        assert!(plan(&m, &opts()).blur.len() <= MAX_BLUR);
    }

    #[test]
    fn expressions() {
        assert_eq!(piecewise("t", &[(0.0, 10.0)]), "10");
        assert_eq!(piecewise("t", &[(0.0, 0.0), (2.0, 100.0)]), "if(lt(t,2),0+100*(t-0)/2,100)");
        assert_eq!(piecewise("t", &[(0.0, 5.0), (1.0, 5.0), (3.0, 9.0)]), "if(lt(t,1),5,if(lt(t,3),5+4*(t-1)/2,9))");
        assert_eq!(zoom_expr(2.0), "if(lt(it,2),1,if(lt(it,2.25),1+0.18*(it-2)/0.25,if(lt(it,2.85),1.18,if(lt(it,3.65),1.18-0.18*(it-2.85)/0.8,1))))");
        assert_eq!(piecewise("t", &[(0.0, 9.0), (2.0, 1.0)]), "if(lt(t,2),9-8*(t-0)/2,1)");
        assert_eq!(filter_path(r"C:\Windows\Fonts\segoeuib.ttf").unwrap(), r"C\:/Windows/Fonts/segoeuib.ttf");
        assert!(filter_path("C:\\a'b.ttf").is_none());
        assert_eq!(wrap("Испытание: «Как мы сюда попали?»", 18), "Испытание: «Как мы\nсюда попали?»");
        assert_eq!(wrap("a b c d e f g h", 1).lines().count(), 3);
        assert_eq!(concat_list(&["seg_000.ts".into(), "seg_001.ts".into()]), "file 'seg_000.ts'\nfile 'seg_001.ts'\n");
    }

    #[test]
    fn render_command_is_lgpl_safe_and_complete() {
        let mut m = sample();
        m.tags.push([14.0, 0.6, 0.2, 0.06, 0.03]);
        let p = plan(&m, &opts());
        assert_eq!(p.blur.len(), 1);
        let font = filter_path(r"C:\Windows\Fonts\segoeuib.ttf").unwrap();
        for enc in ["h264_nvenc", "h264_qsv", "h264_amf", "h264_mf", "libopenh264"] {
            let a = render_args(&p, &font, enc, "out.mp4");
            assert!(!a.iter().any(|s| s.contains("libx264")), "GPL-кодек в команде");
            assert!(a.windows(2).any(|w| w[0] == "-c:v" && w[1] == enc));
            assert_eq!(a.last().unwrap(), "out.mp4");
        }
        let g = filter_graph(&p, &font);
        assert!(g.contains("[0:v]split") && g.contains("boxblur") && g.contains("enable='between(t,"));
        assert!(g.contains("crop=w=406:h=720:x='if(") && g.contains("zoompan=z='if(lt(it,") && g.contains("s=1080x1920"));
        assert!(g.contains("textfile=caption.txt") && g.contains("text=VORDA") && g.contains("textfile=footer.txt"));
        assert!(g.ends_with("format=yuv420p[v]"));
        // Ни одной запятой вне кавычек внутри выражений: каждое выражение — в одинарных кавычках.
        let unquoted: String = g.split('\'').step_by(2).collect();
        assert!(!unquoted.contains("if("), "выражение без кавычек");
    }
}
