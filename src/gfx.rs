//! Shared drawing helpers: flat shapes with a thin dark outline, matching assets/reference.png.
use macroquad::camera::Camera;
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;
use macroquad::window::get_internal_gl;
use std::f32::consts::{PI, TAU};

pub const W: f32 = 1280.;
pub const H: f32 = 720.;
pub const FIELD_H: f32 = 470.;
pub const HUD_BOTTOM: f32 = 52.;

/// A 0-100 slider: drag (or tap) along the track. Returns the value, changed while the pointer is down on it.
pub fn slider(r: Rect, v: u8, m: Vec2) -> u8 {
    let y = r.y + r.h / 2.;
    rrect(r.x, y - 4., r.w, 8., 4., Color::new(0.25, 0.15, 0.2, 0.35));
    let x = r.x + r.w * v as f32 / 100.;
    rrect(r.x, y - 4., (x - r.x).max(8.), 8., 4., GOLD_C);
    draw_circle(x, y, 11., INK);
    draw_circle(x, y, 9., CREAM);
    let grab = Rect::new(r.x - 12., r.y - 8., r.w + 24., r.h + 16.); // generous for fingers
    if is_mouse_button_down(MouseButton::Left) && grab.contains(m) {
        (((m.x - r.x) / r.w).clamp(0., 1.) * 100.).round() as u8
    } else {
        v
    }
}

thread_local! {
    static TOUCHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static FLAGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

const DEV: u32 = 1; // the test build at betthebase.com/dev
const PHONE: u32 = 2; // a phone: bigger text and one bottom panel at a time

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn btb_flags() -> u32; // web/index.html: DEV | PHONE
}

/// Reads what the page knows about where we're running (once, at startup). Desktop: `BTB_PHONE=1` previews
/// the phone layout.
pub fn init_flags() {
    #[cfg(target_arch = "wasm32")]
    let f = unsafe { btb_flags() };
    #[cfg(not(target_arch = "wasm32"))]
    let f = if std::env::var("BTB_PHONE").is_ok() { PHONE } else { 0 };
    FLAGS.with(|c| c.set(f));
}

/// Running at betthebase.com/dev (the leaderboard stays off there).
pub fn dev() -> bool {
    FLAGS.with(|c| c.get() & DEV != 0)
}

/// A phone: the 1280x720 canvas shows at about half size, so small text grows (`fs`) and the shop and the
/// casino take turns at the bottom.
pub fn phone() -> bool {
    FLAGS.with(|c| c.get() & PHONE != 0)
}

/// On a phone keyboard shortcuts in labels mean nothing: "Hit (H)" -> "Hit", "Space bar  ·  3:2" -> "3:2".
pub fn no_keys(s: &str) -> String {
    if !phone() {
        return s.to_owned();
    }
    let mut out = s.replace("Space bar  ·  ", "").replace("Space bar", "").replace(" (or press C)", "").replace(" (Space)", "");
    // " (X)": one capital letter in brackets
    while let Some(i) = out.find(" (") {
        let tail = &out.as_bytes()[i + 2..];
        if tail.len() >= 2 && tail[0].is_ascii_uppercase() && tail[1] == b')' {
            out.replace_range(i..i + 4, "");
        } else {
            break;
        }
    }
    out
}

/// The size text is actually drawn at: on a phone anything under 26 grows (13 -> ~19, 17 -> ~21) so it
/// stays readable at half scale. Every text helper (and its measuring) goes through this.
pub fn fs(size: f32) -> f32 {
    if phone() && size < 26. { (size * 0.45 + 13.5).max(size).round() } else { size }
}

/// True once the screen has been touched (phones and tablets), for bigger tap targets; stays on.
pub fn touch_ui() -> bool {
    TOUCHED.with(|t| {
        if !touches().is_empty() {
            t.set(true);
        }
        t.get() || phone() // a phone is touch from the start
    })
}

/// Scale for the corner controls: 1.5x on touch screens.
pub fn hud_k() -> f32 {
    if touch_ui() { 1.5 } else { 1. }
}
pub const BASE_STATUS_H: f32 = 42.; // age badge, health and spacing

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

/// Blob with two-tone shading (shadowed lower-right, highlight upper-left).
pub fn gloss(x: f32, y: f32, r: f32, c: Color) {
    blob(x, y, r, shade(c, 0.86));
    draw_circle(x - r * 0.12, y - r * 0.14, r * 0.84, c);
    draw_circle(x - r * 0.32, y - r * 0.36, r * 0.36, Color::new(1., 1., 1., 0.25));
}

/// Vertical-gradient rounded rectangle, drawn as a single triangle-fan mesh.
pub fn rrect_grad(x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bot: Color) {
    let r = r.min(w / 2.).min(h / 2.).max(0.);
    let col = |py: f32| mix(top, bot, ((py - y) / h).clamp(0., 1.));
    let (cx, cy) = (x + w / 2., y + h / 2.);
    let mut vertices = vec![Vertex::new(cx, cy, 0., 0., 0., col(cy))];
    for (ox, oy, a0) in [(x + w - r, y + r, -PI / 2.), (x + w - r, y + h - r, 0.), (x + r, y + h - r, PI / 2.), (x + r, y + r, PI)] {
        for k in 0..=6 {
            let a = a0 + k as f32 / 6. * PI / 2.;
            let (px, py) = (ox + a.cos() * r, oy + a.sin() * r);
            vertices.push(Vertex::new(px, py, 0., 0., 0., col(py)));
        }
    }
    let n = vertices.len() as u16;
    let indices = (1..n).flat_map(|i| [0, i, if i + 1 < n { i + 1 } else { 1 }]).collect();
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// Plain gradient quad with independent corner colors (top-left, top-right, bottom-right, bottom-left).
pub fn quad_grad(x: f32, y: f32, w: f32, h: f32, c: [Color; 4]) {
    let vertices = vec![
        Vertex::new(x, y, 0., 0., 0., c[0]),
        Vertex::new(x + w, y, 0., 0., 0., c[1]),
        Vertex::new(x + w, y + h, 0., 0., 0., c[2]),
        Vertex::new(x, y + h, 0., 0., 0., c[3]),
    ];
    draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
}

/// Darkens the edges of a rectangle for a soft vignette.
pub fn vignette(x: f32, y: f32, w: f32, h: f32, depth: f32, strength: f32) {
    let (d, z) = (Color::new(0.1, 0.03, 0.08, strength), Color::new(0.1, 0.03, 0.08, 0.));
    quad_grad(x, y, w, depth, [d, d, z, z]);
    quad_grad(x, y + h - depth, w, depth, [z, z, d, d]);
    quad_grad(x, y, depth, h, [d, z, z, d]);
    quad_grad(x + w - depth, y, depth, h, [z, d, d, z]);
}

pub fn skull(cx: f32, cy: f32, k: f32) {
    panel(cx - 6. * k, cy + 4. * k, 12. * k, 8. * k, 3. * k, CREAM);
    blob(cx, cy - 2. * k, 11. * k, CREAM);
    draw_circle(cx - 4. * k, cy - 2. * k, 3.2 * k, INK);
    draw_circle(cx + 4. * k, cy - 2. * k, 3.2 * k, INK);
    draw_triangle(vec2(cx, cy + 2. * k), vec2(cx - 1.8 * k, cy + 5. * k), vec2(cx + 1.8 * k, cy + 5. * k), INK);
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

/// Outlined rounded rectangle with a gentle top-to-bottom gradient.
pub fn panel(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    rrect(x - 2.5, y - 2.5, w + 5., h + 5., r + 2.5, INK);
    rrect_grad(x, y, w, h, r, shade(c, 1.07), shade(c, 0.9));
}

pub fn stick(x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
    for (w, col) in [(t + 4., INK), (t, c)] {
        draw_line(x1, y1, x2, y2, w, col);
        draw_circle(x1, y1, w / 2., col);
        draw_circle(x2, y2, w / 2., col);
    }
}

/// Convex polygon with an ink outline (line-art style).
pub fn poly(pts: &[Vec2], c: Color) {
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        draw_line(a.x, a.y, b.x, b.y, 5., INK);
        draw_circle(a.x, a.y, 2.5, INK);
    }
    for i in 1..n.saturating_sub(1) {
        draw_triangle(pts[0], pts[i], pts[i + 1], c);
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
    if crate::sprites::draw_icon(crate::sprites::Key::Coin, vec2(x, y), r * 2.2, WHITE) {
        return; // the painted coin (lock_and_coin.jpeg)
    }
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
    measure_text(t, None, fs(size) as u16, 1.).width
}

/// Body text, left-aligned at (x, baseline y), at the phone-aware size.
pub fn text_at(t: &str, x: f32, y: f32, size: f32, c: Color) {
    draw_text(t, x, y, fs(size), c);
}

// Display font (Lilita One) for titles, buttons and big outlined text; the default font (Poppins) is for body text.
thread_local! {
    static TITLE_FONT: std::cell::RefCell<Option<Font>> = const { std::cell::RefCell::new(None) };
}

pub fn set_title_font(f: Font) {
    TITLE_FONT.with(|t| *t.borrow_mut() = Some(f));
}

pub fn title_w(t: &str, size: f32) -> f32 {
    title_w_px(t, fs(size))
}

/// `title_w` at exactly `px` (no phone growth).
fn title_w_px(t: &str, px: f32) -> f32 {
    TITLE_FONT.with(|f| measure_text(t, f.borrow().as_ref(), px as u16, 1.).width)
}

/// Text in the display font, left-aligned at (x, baseline y).
pub fn title_at(t: &str, x: f32, y: f32, size: f32, c: Color) {
    title_px(t, x, y, fs(size), c);
}

fn title_px(t: &str, x: f32, y: f32, px: f32, c: Color) {
    TITLE_FONT.with(|f| {
        let f = f.borrow();
        draw_text_ex(t, x, y, TextParams { font: f.as_ref(), font_size: px as u16, color: c, ..Default::default() });
    });
}

/// Display-font text turned to read upwards (bottom to top), centred on (cx, cy).
pub fn title_up(t: &str, cx: f32, cy: f32, size: f32, c: Color) {
    let (x, y) = (cx + fs(size) * 0.36, cy + title_w(t, size) / 2.);
    TITLE_FONT.with(|f| {
        let f = f.borrow();
        draw_text_ex(t, x, y, TextParams { font: f.as_ref(), font_size: fs(size) as u16, color: c, rotation: -PI / 2., ..Default::default() });
    });
}

pub fn title_c(t: &str, cx: f32, y: f32, size: f32, c: Color) {
    title_at(t, cx - title_w(t, size) / 2., y, size, c);
}

/// Greedy word wrap to `max_w` pixels at `size`.
pub fn wrap(t: &str, max_w: f32, size: f32) -> Vec<String> {
    wrap_measured(t, max_w, |line| text_w(line, size))
}

/// Word wrap using the display font's own width
pub fn wrap_title(t: &str, max_w: f32, size: f32) -> Vec<String> {
    wrap_measured(t, max_w, |line| title_w(line, size))
}

fn wrap_measured(t: &str, max_w: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = vec![];
    let mut cur = String::new();
    for word in t.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && width(&next) > max_w {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The game is laid out on a fixed W x H canvas. This camera draws it into the window, scaled to fit
/// with letterbox bars, so the desktop window can be resized, maximized or made fullscreen.
pub struct ScreenCam(pub Vec2); // .0 = screen-shake offset
impl Camera for ScreenCam {
    fn matrix(&self) -> Mat4 {
        Mat4::orthographic_rh_gl(self.0.x, W + self.0.x, H + self.0.y, self.0.y, -1., 1.)
    }
    fn depth_enabled(&self) -> bool {
        false
    }
    fn render_pass(&self) -> Option<RenderPass> {
        None
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        let (x, y, w, h) = letterbox();
        let d = screen_dpi_scale();
        Some(((x * d) as i32, (y * d) as i32, (w * d) as i32, (h * d) as i32))
    }
}

/// (x, y, w, h) of the game canvas inside the window.
pub fn letterbox() -> (f32, f32, f32, f32) {
    let (sw, sh) = (screen_width(), screen_height());
    let k = (sw / W).min(sh / H);
    ((sw - W * k) / 2., (sh - H * k) / 2., W * k, H * k)
}

/// Window pixels -> game canvas coordinates.
pub fn to_game(p: Vec2) -> Vec2 {
    let (x, y, w, _) = letterbox();
    (p - vec2(x, y)) * (W / w)
}

pub fn use_screen() {
    set_camera(&ScreenCam(Vec2::ZERO));
}

pub fn text_c(t: &str, cx: f32, y: f32, size: f32, c: Color) {
    text_at(t, cx - text_w(t, size) / 2., y, size, c);
}

pub fn text_r(t: &str, rx: f32, y: f32, size: f32, c: Color) {
    text_at(t, rx - text_w(t, size), y, size, c);
}

/// Centered display-font text with a dark outline.
pub fn text_co(t: &str, cx: f32, y: f32, size: f32, c: Color) {
    let x = cx - title_w(t, size) / 2.;
    let ink = alpha(INK, c.a);
    let o = (fs(size) / 14.).clamp(2., 5.);
    for k in 0..12 {
        let a = k as f32 * TAU / 12.;
        title_at(t, x + a.cos() * o, y + a.sin() * o, size, ink);
    }
    title_at(t, x, y, size, c);
}

#[allow(clippy::too_many_arguments)]
pub fn button(r: Rect, label: &str, on: bool, m: Vec2, fill: Color, text: Color, size: f32) -> bool {
    // slightly larger hit area than the drawn button, so taps on a phone land
    let hover = on && Rect::new(r.x - 3., r.y - 3., r.w + 6., r.h + 6.).contains(m);
    let dy = if hover && is_mouse_button_down(MouseButton::Left) { 3. } else { 0. };
    let c = if !on { Color::new(fill.r * 0.4 + 0.3, fill.g * 0.4 + 0.27, fill.b * 0.4 + 0.28, 1.) } else if hover { shade(fill, 1.12) } else { fill };
    let rad = (r.h / 2.).min(10.);
    panel(r.x, r.y + 4., r.w, r.h, rad, shade(c, 0.7));
    panel(r.x, r.y + dy, r.w, r.h, rad, c);
    // the shine along the top (a tall, narrow button would show it as an empty box, so those go without)
    if r.h < r.w * 1.5 {
        rrect(r.x + 4., r.y + dy + 2., r.w - 8., r.h * 0.3, rad * 0.6, Color::new(1., 1., 1., 0.12));
    }
    let label = &no_keys(label);
    if !label.is_empty() {
        // the label shrinks to fit its button (phone text is bigger than the buttons were laid out for)
        let mut px = fs(size * 1.08);
        while px > 10. && title_w_px(label, px) > r.w - 10. {
            px -= 1.;
        }
        let x = r.x + r.w / 2. - title_w_px(label, px) / 2.;
        title_px(label, x, r.y + dy + r.h / 2. + px * 0.33, px, if on { text } else { shade(text, 0.85) });
    }
    let clicked = hover && is_mouse_button_pressed(MouseButton::Left);
    if clicked {
        crate::sfx::play(crate::sfx::Sfx::Click);
    }
    clicked
}

/// Shop card; returns (clicked, hover lift).
pub fn card(r: Rect, clickable: bool, m: Vec2, fill: Color) -> (bool, f32) {
    let hover = clickable && r.contains(m);
    let lift = if hover { -4. } else { 0. };
    rrect(r.x + 3., r.y + 5., r.w, r.h, 10., Color::new(0., 0., 0., 0.3));
    panel(r.x, r.y + lift, r.w, r.h, 10., if hover { shade(fill, 1.04) } else { fill });
    (hover && is_mouse_button_pressed(MouseButton::Left), lift)
}

pub fn health_bar(x: f32, y: f32, frac: f32, color: Color) {
    rrect(x - 2., y - 2., 114., 12., 6., INK);
    rrect(x, y, 110. * frac.clamp(0., 1.), 8., 4., color);
}

pub fn bar_pill(r: Rect, frac: f32, fill: Color, left: &str, right: &str) {
    let Rect { x, y, w, h } = r;
    panel(x, y, w, h, h / 2., PILL);
    if frac > 0. {
        rrect(x, y, (w * frac.min(1.)).max(h), h, h / 2., fill);
    }
    let size = 14.;
    draw_text(left, x + 28., y + h / 2. + size * 0.36, size, CREAM);
    text_r(right, x + w - 10., y + h / 2. + size * 0.36, size, CREAM);
}

/// Restrict drawing to a screen rectangle (None to reset).
pub fn clip(r: Option<Rect>) {
    // SAFETY: macroquad's internal GL is only touched from the main thread, between draw calls.
    unsafe {
        // the scissor works in window pixels, so map the game-canvas rect through the letterbox
        let (lx, ly, w, _) = letterbox();
        let (k, d) = (w / W, screen_dpi_scale());
        let px = |v: f32| (v * d) as i32;
        get_internal_gl().quad_gl.scissor(r.map(|r| (px(lx + r.x * k), px(ly + r.y * k), px(r.w * k), px(r.h * k))));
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
