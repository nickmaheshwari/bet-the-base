//! Shared drawing helpers: flat shapes with a thin dark outline, matching assets/reference.png.
use macroquad::prelude::*;
use macroquad::window::get_internal_gl;
use std::f32::consts::TAU;

pub const W: f32 = 1280.;
pub const H: f32 = 720.;
pub const FIELD_H: f32 = 470.;

pub const INK: Color = rgb(52, 42, 55);
pub const CREAM: Color = rgb(250, 242, 222);
pub const DARK: Color = rgb(70, 40, 50);
pub const GOLD_C: Color = rgb(245, 200, 70);
pub const PANEL_BG: Color = rgb(85, 24, 48);
pub const TEAL: Color = rgb(80, 165, 165);
pub const RED_C: Color = rgb(205, 70, 72);
pub const GREEN_C: Color = rgb(95, 175, 110);
pub const PILL: Color = rgb(70, 45, 60);

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255., g as f32 / 255., b as f32 / 255., 1.)
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.), (c.g * k).min(1.), (c.b * k).min(1.), c.a)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

pub fn blob(x: f32, y: f32, r: f32, c: Color) {
    draw_circle(x, y, r + 2.5, INK);
    draw_circle(x, y, r, c);
}

/// Blob with a soft highlight, for a little volume.
pub fn gloss(x: f32, y: f32, r: f32, c: Color) {
    blob(x, y, r, c);
    draw_circle(x - r * 0.3, y - r * 0.35, r * 0.4, Color::new(1., 1., 1., 0.22));
}

pub fn boxy(x: f32, y: f32, w: f32, h: f32, c: Color) {
    draw_rectangle(x - 2.5, y - 2.5, w + 5., h + 5., INK);
    draw_rectangle(x, y, w, h, c);
}

pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    let r = r.min(w / 2.).min(h / 2.).max(0.);
    draw_rectangle(x + r, y, w - 2. * r, h, c);
    draw_rectangle(x, y + r, w, h - 2. * r, c);
    for (cx, cy) in [(x + r, y + r), (x + w - r, y + r), (x + r, y + h - r), (x + w - r, y + h - r)] {
        draw_circle(cx, cy, r, c);
    }
}

/// Outlined rounded rectangle.
pub fn panel(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    rrect(x - 2.5, y - 2.5, w + 5., h + 5., r + 2.5, INK);
    rrect(x, y, w, h, r, c);
}

pub fn stick(x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
    for (w, col) in [(t + 4., INK), (t, c)] {
        draw_line(x1, y1, x2, y2, w, col);
        draw_circle(x1, y1, w / 2., col);
        draw_circle(x2, y2, w / 2., col);
    }
}

/// Outlined triangle (outline approximated by a scaled-up copy).
pub fn tri(a: Vec2, b: Vec2, c: Vec2, col: Color) {
    let m = (a + b + c) / 3.;
    let g = |p: Vec2| m + (p - m) * 1.0 + (p - m).normalize_or_zero() * 3.;
    draw_triangle(g(a), g(b), g(c), INK);
    draw_triangle(a, b, c, col);
}

pub fn shadow(x: f32, y: f32, w: f32, h: f32) {
    draw_ellipse(x, y, w, h, 0., Color::new(0., 0., 0., 0.18));
}

pub fn coin(x: f32, y: f32, r: f32) {
    blob(x, y, r, rgb(245, 195, 50));
    draw_circle_lines(x, y, r * 0.72, 1.5, rgb(200, 145, 30));
    draw_poly(x, y, 4, r * 0.38, 0., rgb(200, 145, 30));
    draw_circle(x - r * 0.35, y - r * 0.4, r * 0.25, Color::new(1., 1., 1., 0.35));
}

/// Top-down poker chip.
pub fn chip(x: f32, y: f32, r: f32, c: Color) {
    blob(x, y, r, c);
    for k in 0..6 {
        let a = k as f32 * TAU / 6.;
        draw_circle(x + a.cos() * r * 0.78, y + a.sin() * r * 0.78, r * 0.17, CREAM);
    }
    draw_circle(x, y, r * 0.5, shade(c, 1.15));
    draw_circle_lines(x, y, r * 0.5, 1., CREAM);
}

/// Side-on stack of `n` chips with its base at y.
pub fn chip_stack(x: f32, y: f32, n: usize, c: Color) {
    for i in 0..n {
        let cy = y - i as f32 * 4.;
        draw_ellipse(x, cy, 15., 7., 0., INK);
        draw_ellipse(x, cy - 1., 12.5, 5., 0., c);
        draw_rectangle(x - 2., cy - 3., 4., 3., CREAM);
    }
    draw_ellipse(x, y - (n as f32 - 1.) * 4. - 1., 6., 2.4, 0., shade(c, 1.3));
}

/// Card suits: 0 spade, 1 heart, 2 diamond, 3 club. `k` is roughly the half-size.
pub fn suit(s: u8, x: f32, y: f32, k: f32, c: Color) {
    match s % 4 {
        0 => {
            draw_circle(x - 0.5 * k, y + 0.15 * k, 0.55 * k, c);
            draw_circle(x + 0.5 * k, y + 0.15 * k, 0.55 * k, c);
            draw_triangle(vec2(x - 1.03 * k, y + 0.05 * k), vec2(x + 1.03 * k, y + 0.05 * k), vec2(x, y - 1.1 * k), c);
            draw_triangle(vec2(x, y + 0.2 * k), vec2(x - 0.42 * k, y + 1.05 * k), vec2(x + 0.42 * k, y + 1.05 * k), c);
        }
        1 => {
            draw_circle(x - 0.5 * k, y - 0.25 * k, 0.55 * k, c);
            draw_circle(x + 0.5 * k, y - 0.25 * k, 0.55 * k, c);
            draw_triangle(vec2(x - 1.03 * k, y - 0.1 * k), vec2(x + 1.03 * k, y - 0.1 * k), vec2(x, y + 1.05 * k), c);
        }
        2 => {
            draw_triangle(vec2(x, y - 1.1 * k), vec2(x - 0.78 * k, y), vec2(x + 0.78 * k, y), c);
            draw_triangle(vec2(x, y + 1.1 * k), vec2(x - 0.78 * k, y), vec2(x + 0.78 * k, y), c);
        }
        _ => {
            draw_circle(x, y - 0.5 * k, 0.48 * k, c);
            draw_circle(x - 0.55 * k, y + 0.12 * k, 0.48 * k, c);
            draw_circle(x + 0.55 * k, y + 0.12 * k, 0.48 * k, c);
            draw_circle(x, y, 0.3 * k, c);
            draw_triangle(vec2(x, y), vec2(x - 0.4 * k, y + 1.05 * k), vec2(x + 0.4 * k, y + 1.05 * k), c);
        }
    }
}

pub fn suit_color(s: u8) -> Color {
    if s % 4 == 1 || s % 4 == 2 { rgb(205, 50, 60) } else { rgb(45, 38, 50) }
}

pub fn text_w(t: &str, size: f32) -> f32 {
    measure_text(t, None, size as u16, 1.).width
}

pub fn text_c(t: &str, cx: f32, y: f32, size: f32, c: Color) {
    draw_text(t, cx - text_w(t, size) / 2., y, size, c);
}

pub fn text_r(t: &str, rx: f32, y: f32, size: f32, c: Color) {
    draw_text(t, rx - text_w(t, size), y, size, c);
}

/// Centered text with a dark outline.
pub fn text_co(t: &str, cx: f32, y: f32, size: f32, c: Color) {
    let x = cx - text_w(t, size) / 2.;
    let ink = alpha(INK, c.a);
    for (dx, dy) in [(-2., 0.), (2., 0.), (0., -2.), (0., 2.), (-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
        draw_text(t, x + dx, y + dy, size, ink);
    }
    draw_text(t, x, y, size, c);
}

#[allow(clippy::too_many_arguments)]
pub fn button(r: Rect, label: &str, on: bool, m: Vec2, fill: Color, text: Color, size: f32) -> bool {
    let hover = on && r.contains(m);
    let dy = if hover && is_mouse_button_down(MouseButton::Left) { 3. } else { 0. };
    let c = if !on { Color::new(fill.r * 0.4 + 0.3, fill.g * 0.4 + 0.27, fill.b * 0.4 + 0.28, 1.) } else if hover { shade(fill, 1.12) } else { fill };
    let rad = (r.h / 2.).min(10.);
    panel(r.x, r.y + 4., r.w, r.h, rad, shade(c, 0.7));
    panel(r.x, r.y + dy, r.w, r.h, rad, c);
    rrect(r.x + 4., r.y + dy + 2., r.w - 8., r.h * 0.3, rad * 0.6, Color::new(1., 1., 1., 0.12));
    if !label.is_empty() {
        text_c(label, r.x + r.w / 2., r.y + dy + r.h / 2. + size * 0.36, size, if on { text } else { shade(text, 0.85) });
    }
    hover && is_mouse_button_pressed(MouseButton::Left)
}

/// Shop card; returns (clicked, hover lift).
pub fn card(r: Rect, clickable: bool, m: Vec2, fill: Color) -> (bool, f32) {
    let hover = clickable && r.contains(m);
    let lift = if hover { -4. } else { 0. };
    rrect(r.x + 3., r.y + 5., r.w, r.h, 10., Color::new(0., 0., 0., 0.3));
    panel(r.x, r.y + lift, r.w, r.h, 10., if hover { shade(fill, 1.04) } else { fill });
    (hover && is_mouse_button_pressed(MouseButton::Left), lift)
}

#[allow(clippy::too_many_arguments)]
pub fn bar_pill(x: f32, y: f32, w: f32, h: f32, frac: f32, fill: Color, left: &str, right: &str) {
    panel(x, y, w, h, h / 2., PILL);
    if frac > 0. {
        rrect(x, y, (w * frac.min(1.)).max(h), h, h / 2., fill);
    }
    let size = 17.;
    draw_text(left, x + 14., y + h / 2. + size * 0.36, size, CREAM);
    text_r(right, x + w - 14., y + h / 2. + size * 0.36, size, CREAM);
}

/// Restrict drawing to a screen rectangle (None to reset).
pub fn clip(r: Option<Rect>) {
    // SAFETY: macroquad's internal GL is only touched from the main thread, between draw calls.
    unsafe {
        get_internal_gl().quad_gl.scissor(r.map(|r| (r.x as i32, r.y as i32, r.w as i32, r.h as i32)));
    }
}

/// Tiny deterministic RNG so maps look the same every visit.
pub struct Lcg(pub u64);
impl Lcg {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}
