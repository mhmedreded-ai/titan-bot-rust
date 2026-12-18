use std::f32::consts::{PI, TAU};

use iced::widget::canvas::{Frame, LineCap, LineJoin, Path, Stroke, Text};
use iced::{alignment, Color, Font, Point, Size};

pub const W: f32 = 320.0;
pub const H: f32 = 370.0;
pub const POWER_TIME: f64 = 5.0;

const HOOP_RX: f32 = 60.0;
const HOOP_RY: f32 = 14.0;
const HOOP_PERIOD: f64 = 0.8;
const HOOP_CENTERS: [(f32, f32); 24] = [
    (136.0, 234.5),
    (135.5, 237.5),
    (134.5, 239.5),
    (132.5, 241.0),
    (130.5, 240.0),
    (127.5, 238.0),
    (124.5, 235.0),
    (121.5, 232.5),
    (119.0, 230.5),
    (116.5, 229.5),
    (114.5, 230.5),
    (113.5, 232.5),
    (113.5, 235.5),
    (113.5, 237.5),
    (114.5, 239.5),
    (116.5, 240.5),
    (119.0, 240.0),
    (121.5, 238.0),
    (124.5, 235.0),
    (127.5, 232.5),
    (130.5, 230.5),
    (132.5, 229.5),
    (134.5, 230.5),
    (135.5, 232.5),
];

const CONFETTI_COLORS: [Color; 5] = [
    Color::from_rgb(0.0, 0.847, 1.0),      // #00d8ff
    Color::from_rgb(1.0, 0.820, 0.400),    // #ffd166
    Color::from_rgb(1.0, 0.365, 0.561),    // #ff5d8f
    Color::from_rgb(0.486, 1.0, 0.420),    // #7cff6b
    Color::from_rgb(0.698, 0.553, 1.0),    // #b28dff
];

pub fn smooth(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

pub fn power_level(t: f64) -> f64 {
    smooth(t / 0.9) * (1.0 - smooth((t - (POWER_TIME - 0.9)) / 0.9))
}

fn rgb(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, a)
}

fn accent_tones((r, g, b): (u8, u8, u8)) -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)) {
    let deep = (
        (r as f32 * 0.82).round() as u8,
        (g as f32 * 0.82).round() as u8,
        (b as f32 * 0.82).round() as u8,
    );
    let main = (r, g, b);
    let bright = (
        r.saturating_add(((255 - r) as f32 * 0.52).round() as u8),
        g.saturating_add(((255 - g) as f32 * 0.52).round() as u8),
        b.saturating_add(((255 - b) as f32 * 0.52).round() as u8),
    );
    (deep, main, bright)
}

/// Deterministic fast PRNG matching simple jitter for arcs without allocating.
fn det_rand(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let bits = ((*seed >> 33) as u32) as f32 / (u32::MAX as f32);
    bits
}

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32, segments: usize) -> Path {
    Path::new(|b| {
        for i in 0..=segments {
            let a = (i as f32) * TAU / (segments as f32);
            let p = Point::new(cx + a.cos() * rx, cy + a.sin() * ry);
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
        b.close();
    })
}

pub fn draw_power_back(
    frame: &mut Frame,
    origin: Point,
    now: f64,
    t: f64,
    accent: (u8, u8, u8),
) {
    let k = power_level(t) as f32;
    if k < 0.03 {
        return;
    }
    let (deep, main, bright) = accent_tones(accent);
    let cx = origin.x + W * 0.5;
    let cy = origin.y + H - 112.0;
    let now_f = now as f32;
    let pulse = 1.0 + 0.05 * (now_f * 9.0).sin();

    // Floor glow ellipse
    let g = 78.0 * k;
    frame.fill(
        &ellipse_path(cx, origin.y + H - 15.0, g, 11.0, 28),
        rgb(deep.0, deep.1, deep.2, 0.25),
    );

    // Expanding shock rings on floor
    for i in 0..3 {
        let ph = ((now * 0.9 + (i as f64) / 3.0) % 1.0) as f32;
        let r = 22.0 + ph * 125.0 * k;
        let w = (4.0 * (1.0 - ph)).round().max(1.0);
        frame.stroke(
            &ellipse_path(cx, origin.y + H - 15.0, r, r / 5.0, 28),
            Stroke::default()
                .with_color(rgb(main.0, main.1, main.2, (1.0 - ph) * 0.85))
                .with_width(w),
        );
    }

    // 3 layered translucent undulating energy auras
    let layers = [
        (86.0_f32, 126.0_f32, rgb(deep.0, deep.1, deep.2, 0.16)),
        (68.0_f32, 106.0_f32, rgb(main.0, main.1, main.2, 0.24)),
        (48.0_f32, 82.0_f32, rgb(bright.0, bright.1, bright.2, 0.28)),
    ];
    for (n, (rx, ry, color)) in layers.into_iter().enumerate() {
        let path = Path::new(|b| {
            let mut first = Point::ORIGIN;
            for i in 0..28 {
                let a = (i as f32) * TAU / 28.0;
                let flick = 1.0
                    + 0.07 * (now_f * 11.0 + (i as f32) * 2.3 + n as f32).sin()
                    + 0.05 * (now_f * 17.0 - (i as f32) * 3.1).sin();
                let lick = 1.0
                    + 0.22
                        * (0.5 + 0.5 * (now_f * 8.0 + (i as f32) * 1.7).sin())
                        * (-a.sin()).max(0.0);
                let pt = Point::new(
                    cx + a.cos() * rx * k * pulse * flick,
                    cy + a.sin() * ry * k * pulse * flick * lick,
                );
                if i == 0 {
                    first = pt;
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            b.line_to(first);
            b.close();
        });
        frame.fill(&path, color);
    }
}

pub fn draw_power_front(
    frame: &mut Frame,
    origin: Point,
    now: f64,
    t: f64,
    accent: (u8, u8, u8),
) {
    let k = power_level(t) as f32;
    if k < 0.03 {
        return;
    }
    let (deep, main, bright) = accent_tones(accent);
    let cx = origin.x + W * 0.5;
    let cy = origin.y + H - 112.0;

    let spark_colors = [
        rgb(255, 255, 255, 0.9),
        rgb(bright.0, bright.1, bright.2, 0.85),
        rgb(main.0, main.1, main.2, 0.85),
    ];
    for i in 0..26 {
        if (i as f32) / 26.0 > k {
            continue;
        }
        let ph = ((now / 1.5 + (i as f64) * 0.381) % 1.0) as f32;
        let sx = cx
            + (((i * 53) % 150) as f32 - 75.0) * (1.0 - 0.35 * ph)
            + 9.0 * (ph * 7.0 + i as f32).sin();
        let sy = origin.y + H - 18.0 - ph * 235.0;
        let r = 1.5 + 3.2 * (1.0 - ph) * if i % 3 == 0 { 1.5 } else { 1.0 };
        frame.fill(&Path::circle(Point::new(sx, sy), r), spark_colors[i % 3]);
    }

    if k > 0.5 {
        let mut seed = (now * 14.0) as u64 + 1;
        for _ in 0..3 {
            let mut a = det_rand(&mut seed) * TAU;
            let mut px = cx + a.cos() * 52.0;
            let mut py = cy + a.sin() * 78.0;
            let arc = Path::new(|b| {
                b.move_to(Point::new(px, py));
                for _ in 0..5 {
                    a += det_rand(&mut seed) - 0.5;
                    px += a.cos() * 11.0 + (det_rand(&mut seed) - 0.5) * 10.0;
                    py += a.sin() * 11.0 + (det_rand(&mut seed) - 0.5) * 10.0;
                    b.line_to(Point::new(px, py));
                }
            });
            frame.stroke(&arc, Stroke::default().with_color(rgb(deep.0, deep.1, deep.2, 0.85)).with_width(5.0));
            frame.stroke(&arc, Stroke::default().with_color(rgb(255, 255, 255, 0.95)).with_width(2.0));
        }
    }

    if t < 0.45 {
        let u = (t / 0.45) as f32;
        let r = 20.0 + u * 170.0;
        let w1 = (8.0 * (1.0 - u)).round().max(1.0);
        let w2 = (5.0 * (1.0 - u)).round().max(1.0);
        frame.stroke(
            &ellipse_path(cx, cy, r, r * 1.15, 32),
            Stroke::default().with_color(rgb(255, 255, 255, 1.0 - u)).with_width(w1),
        );
        frame.stroke(
            &ellipse_path(cx, cy, r * 0.7, r * 0.8, 32),
            Stroke::default().with_color(rgb(bright.0, bright.1, bright.2, 1.0 - u)).with_width(w2),
        );
    }
}

pub fn draw_teleport_glow(frame: &mut Frame, origin: Point, now: f64, accent: (u8, u8, u8)) {
    let (deep, main, bright) = accent_tones(accent);
    let cx = origin.x + W * 0.5;
    let cy = origin.y + H - 105.0;
    let now_f = now as f32;

    for (r, alpha) in [(112.0_f32, 0.16_f32), (88.0_f32, 0.28_f32)] {
        let path = Path::new(|b| {
            for i in 0..=24 {
                let a = (i as f32) * PI / 12.0;
                let k = r + 8.0 * (now_f * 12.0 + (i as f32) * 2.0).sin();
                let pt = Point::new(cx + a.cos() * k, cy + a.sin() * k);
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
            b.close();
        });
        frame.fill(&path, rgb(deep.0, deep.1, deep.2, alpha));
    }

    for i in 0..3 {
        let r = ((now * 90.0 + (i as f64) * 40.0) % 120.0) as f32;
        frame.stroke(
            &ellipse_path(cx, origin.y + H - 14.0, r, r / 5.0, 28),
            Stroke::default().with_color(rgb(main.0, main.1, main.2, 0.9)).with_width(2.0),
        );
    }

    for i in 0..16 {
        let sx = cx + ((i as f32) * 7.3).sin() * 95.0;
        let sy = origin.y + H - ((now * 140.0 + (i as f64) * 37.0) % 230.0) as f32;
        let line = Path::line(Point::new(sx, sy), Point::new(sx, sy - 9.0));
        frame.stroke(&line, Stroke::default().with_color(rgb(bright.0, bright.1, bright.2, 0.9)).with_width(2.0));
    }
}

pub fn draw_hoop(
    frame: &mut Frame,
    origin: Point,
    sprite_w: u32,
    sprite_h: u32,
    hoop_frame_count: usize,
    t: f64,
    front: bool,
) {
    let n_frames = hoop_frame_count.max(1);
    let idx = (((t / HOOP_PERIOD) * n_frames as f64) as usize) % n_frames;
    let p = (idx as f32) * (HOOP_CENTERS.len() as f32) / (n_frames as f32);
    let i0 = (p.floor() as usize) % HOOP_CENTERS.len();
    let i1 = (i0 + 1) % HOOP_CENTERS.len();
    let frac = p - p.floor();
    let cx = HOOP_CENTERS[i0].0 + (HOOP_CENTERS[i1].0 - HOOP_CENTERS[i0].0) * frac;
    let cy = HOOP_CENTERS[i0].1 + (HOOP_CENTERS[i1].1 - HOOP_CENTERS[i0].1) * frac;

    let ox = origin.x + W * 0.5 - (sprite_w as f32) * 0.5;
    let oy = origin.y + H - (sprite_h as f32);

    let tilt = -0.13 * (TAU * (idx as f32) / (n_frames as f32)).cos();
    let spin = ((t / HOOP_PERIOD) * std::f64::consts::TAU) as f32;
    let (ct, st) = (tilt.cos(), tilt.sin());
    let segments = 44;

    let at = |a: f32| -> Point {
        let px = HOOP_RX * a.cos();
        let py = HOOP_RY * a.sin();
        Point::new(ox + cx + px * ct - py * st, oy + cy + px * st + py * ct)
    };

    for s in 0..segments {
        let a0 = (s as f32) * TAU / (segments as f32);
        let a1 = ((s + 1) as f32) * TAU / (segments as f32);
        let mid = 0.5 * (a0 + a1);
        if (mid.sin() > 0.0) != front {
            continue;
        }
        let glint = (mid - spin).cos();
        let color = if front {
            if glint > 0.85 {
                rgb(255, 244, 194, 1.0)
            } else if glint > 0.4 {
                rgb(255, 224, 138, 1.0)
            } else {
                rgb(255, 206, 92, 1.0)
            }
        } else if glint > 0.85 {
            rgb(224, 178, 74, 1.0)
        } else if glint > 0.4 {
            rgb(201, 154, 53, 1.0)
        } else {
            rgb(167, 123, 37, 1.0)
        };
        let seg = Path::line(at(a0), at(a1));
        frame.stroke(
            &seg,
            Stroke::default()
                .with_color(color)
                .with_width(if front { 5.0 } else { 3.0 })
                .with_line_cap(LineCap::Round),
        );
    }
}

pub fn draw_gun(frame: &mut Frame, origin: Point, t: f64, accent: (u8, u8, u8)) {
    if t < 0.45 {
        return;
    }
    let kick = if t > 1.3 && t < 1.45 { -6.0 } else { 0.0 };
    let hx = origin.x + W * 0.5 + 66.0 + kick;
    let hy = origin.y + H - 99.0;

    let grip = Path::new(|b| {
        b.move_to(Point::new(hx - 6.0, hy + 2.0));
        b.line_to(Point::new(hx + 4.0, hy + 2.0));
        b.line_to(Point::new(hx + 1.0, hy + 18.0));
        b.line_to(Point::new(hx - 10.0, hy + 16.0));
        b.close();
    });
    frame.fill(&grip, rgb(13, 27, 42, 1.0));
    frame.stroke(
        &grip,
        Stroke::default()
            .with_color(rgb(accent.0, accent.1, accent.2, 1.0))
            .with_width(1.5),
    );

    let body = Path::rectangle(Point::new(hx - 8.0, hy - 11.0), Size::new(34.0, 14.0));
    frame.fill(&body, rgb(232, 251, 255, 1.0));
    frame.stroke(&body, Stroke::default().with_color(rgb(13, 27, 42, 1.0)).with_width(2.0));

    let tip_cap = Path::rectangle(Point::new(hx + 26.0, hy - 9.0), Size::new(8.0, 10.0));
    frame.fill(&tip_cap, rgb(255, 140, 26, 1.0));
    frame.stroke(&tip_cap, Stroke::default().with_color(rgb(13, 27, 42, 1.0)).with_width(2.0));

    if t < 1.3 {
        return;
    }

    let k = ((t - 1.3) / 0.25).min(1.0) as f32;
    let tip = hx + 34.0 + 28.0 * k;
    frame.stroke(
        &Path::line(Point::new(hx + 34.0, hy - 4.0), Point::new(tip, hy - 4.0)),
        Stroke::default().with_color(rgb(232, 251, 255, 1.0)).with_width(3.0),
    );

    let flag = Path::rectangle(Point::new(tip, hy - 20.0), Size::new(52.0 * k, 26.0));
    frame.fill(&flag, rgb(255, 209, 102, 1.0));
    frame.stroke(&flag, Stroke::default().with_color(rgb(13, 27, 42, 1.0)).with_width(1.5));

    if k >= 0.99 {
        frame.fill_text(Text {
            content: "BANG!".to_string(),
            position: Point::new(tip + 26.0, hy - 7.0),
            color: rgb(13, 27, 42, 1.0),
            size: 10.0.into(),
            font: Font::DEFAULT,
            align_x: alignment::Horizontal::Center.into(),
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }

    let s = (t - 1.3) as f32;
    if s < 2.0 {
        let reach_scale = (s * 2.0).min(1.0);
        for i in 0..28 {
            let angle = -1.1 + ((i % 9) as f32) * 0.22;
            let reach = (30 + (i * 17) % 70) as f32;
            let px = hx + 34.0 + angle.cos() * reach * reach_scale;
            let py = hy - 4.0 + angle.sin() * reach * reach_scale + 45.0 * s * s;
            frame.fill(
                &Path::rectangle(Point::new(px, py), Size::new(5.0, 5.0)),
                CONFETTI_COLORS[i % 5],
            );
        }
    }
}

pub fn draw_hearts(frame: &mut Frame, origin: Point, now: f64, hearts_until: f64) {
    if now >= hearts_until {
        return;
    }
    for i in 0..5 {
        let k = ((now * 0.8 + (i as f64) / 5.0) % 1.0) as f32;
        let x = origin.x + W * 0.5 + ((i as f32) - 2.0) * 32.0 + (k * 7.0).sin() * 8.0;
        let y = origin.y + H - 150.0 - k * 110.0;
        frame.fill_text(Text {
            content: "♥".to_string(),
            position: Point::new(x, y),
            color: rgb(255, 93, 143, 1.0 - k * 0.35),
            size: (20.0 - 10.0 * k).max(8.0).into(),
            font: Font::DEFAULT,
            align_x: alignment::Horizontal::Center.into(),
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

pub fn draw_sleep_fx(
    frame: &mut Frame,
    origin: Point,
    now: f64,
    action_start: f64,
    is_sleep: bool,
    is_grumpy_angry: bool,
) {
    let t = now - action_start;
    if is_sleep {
        let j_min = (((t - 0.8 - 3.6) / 1.4).floor() as i64).max(0);
        let j_max = (((t - 0.8).max(0.0) / 1.4).floor() as i64).max(0);
        for j in j_min..=j_max {
            let k = ((t - 0.8 - (j as f64) * 1.4) / 3.6) as f32;
            if !(0.0..=1.0).contains(&k) {
                continue;
            }
            let px = origin.x + 150.0 + 55.0 * k + 9.0 * (k * 9.0 + j as f32).sin();
            let py = origin.y + 272.0 - 125.0 * k;
            let r = (127.0 - 90.0 * k).clamp(0.0, 255.0) as u8;
            let g = (243.0 - 150.0 * k).clamp(0.0, 255.0) as u8;
            let b = (255.0 - 120.0 * k).clamp(0.0, 255.0) as u8;
            let size = 9.0 + 17.0 * k;
            let letter = if j % 3 == 0 { "Z" } else { "z" };

            frame.fill_text(Text {
                content: letter.to_string(),
                position: Point::new(px + 1.5, py + 1.5),
                color: rgb(4, 16, 28, 1.0 - k * 0.4),
                size: size.into(),
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
            frame.fill_text(Text {
                content: letter.to_string(),
                position: Point::new(px, py),
                color: rgb(r, g, b, 1.0 - k * 0.25),
                size: size.into(),
                align_x: alignment::Horizontal::Center.into(),
                align_y: alignment::Vertical::Center,
                ..Text::default()
            });
        }
    } else if is_grumpy_angry {
        let cx = origin.x + W * 0.5 + 46.0;
        let cy = origin.y + H - 207.0 + 34.0;
        let s = 9.0 + 2.5 * ((now * 14.0) as f32).sin();
        for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let vein = Path::new(|b| {
                b.move_to(Point::new(cx + sx * s, cy + sy * s * 0.35));
                b.line_to(Point::new(cx + sx * s * 0.35, cy + sy * s * 0.35));
                b.line_to(Point::new(cx + sx * s * 0.35, cy + sy * s));
            });
            frame.stroke(
                &vein,
                Stroke::default()
                    .with_color(rgb(255, 77, 94, 1.0))
                    .with_width(3.0)
                    .with_line_cap(LineCap::Round)
                    .with_line_join(LineJoin::Round),
            );
        }
    }
}

pub fn draw_fly_smoke(frame: &mut Frame, origin: Point, now: f64, vx: f64, vy: f64, hover: f32) {
    let speed_now = vx.hypot(vy);
    for i in 0..7 {
        let k = ((now * 1.8 + (i as f64) / 7.0) % 1.0) as f32;
        let px = origin.x + W * 0.5 - (vx as f32) * k * 26.0 + ((i as f32) * 9.0).sin() * 8.0;
        let py = origin.y + H - hover - 18.0 - (vy as f32) * k * 26.0
            + k * if speed_now < 1.2 { 30.0 } else { 6.0 };
        let r = 3.0 + k * 9.0;
        frame.fill(
            &Path::circle(Point::new(px, py), r),
            rgb(159, 220, 255, 0.5 * (1.0 - k * 0.7)),
        );
    }
}

pub fn draw_moonwalk_notes(frame: &mut Frame, origin: Point, t: f64) {
    let t_f = t as f32;
    for i in 0..4 {
        let x = origin.x + W * 0.5 + (t_f * 2.0 + (i as f32) * 1.6).sin() * 110.0;
        let y = origin.y + H - 215.0 - (i as f32) * 22.0;
        frame.fill_text(Text {
            content: if i % 2 == 0 { "♪" } else { "♫" }.to_string(),
            position: Point::new(x, y),
            color: CONFETTI_COLORS[i],
            size: 20.0.into(),
            align_x: alignment::Horizontal::Center.into(),
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }
}
