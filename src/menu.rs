//! Front end: title screen -> main menu -> map select / Cash In Chips (permanent perks) / Shop (soon).
use crate::gfx::*;
use crate::bases;
use crate::maps::{draw_prop, Biome, Track, MAPS};
use crate::save::{Save, PERKS};
use crate::sprites;
use macroquad::prelude::*;
use std::f32::consts::TAU;

/// Shown on the title banner as "<STUDIO> PRESENTS" (the user's choice).
pub const STUDIO: &str = "505 Games";

#[derive(Clone, Copy, PartialEq)]
pub enum Page { Title, Main, Maps, Perks }

/// Render targets come out vertically flipped relative to the screen in macroquad.
const PREVIEW_FLIP_Y: bool = true;

/// Draws a map exactly as the game does (ground, road, scenery, Stone Age bases) into a texture.
fn render_preview(track: &Track) -> RenderTarget {
    let rt = render_target(W as u32, FIELD_H as u32);
    rt.texture.set_filter(FilterMode::Linear);
    let mut cam = Camera2D::from_display_rect(Rect::new(0., 0., W, FIELD_H));
    cam.render_target = Some(rt.clone());
    set_camera(&cam);
    clear_background(BLACK);
    track.draw_ground(0.);
    track.draw_road();
    for p in &track.props {
        draw_prop(p, 0.);
    }
    let snow = track.biome == Biome::Arctic;
    bases::casino(track.start(), 0, 0., snow);
    bases::camp(track.end(), 0, 0., snow);
    set_default_camera();
    rt
}

pub struct Menu {
    previews: Vec<RenderTarget>, // kept alive: dropping the render target discards its render pass
    time: f32,
    page: Page,
    next: Option<Page>,
}

impl Menu {
    pub fn new(page: Page) -> Self {
        Menu { previews: vec![], time: 0., page, next: None }
    }

    /// Returns the chosen map index when the player starts a run.
    pub fn frame(&mut self, save: &mut Save, m: Vec2, dt: f32) -> Option<usize> {
        self.time += dt;
        if let Some(p) = self.next.take() {
            self.page = p; // switch between frames so one click can't also hit the next page's buttons
        }
        self.background();
        match self.page {
            Page::Title => self.title_page(),
            Page::Main => self.main_page(save, m),
            Page::Maps => return self.maps_page(save, m),
            Page::Perks => self.perks_page(save, m),
        }
        None
    }

    fn go(&mut self, p: Page) {
        self.next = Some(p);
    }

    fn background(&self) {
        let t = self.time;
        let (top, bot) = (rgb(48, 12, 28), rgb(110, 30, 58));
        quad_grad(0., 0., W, H, [top, top, bot, bot]);
        // sweeping spotlights
        for (i, bx) in [(0, W * 0.2), (1, W * 0.8)] {
            let a = (t * 0.5 + i as f32 * 2.).sin() * 0.35 + if i == 0 { 0.25 } else { -0.25 };
            let tip = vec2(bx, H + 20.);
            let (d1, d2) = (vec2((a - 0.14).sin(), -(a - 0.14).cos()) * 900., vec2((a + 0.14).sin(), -(a + 0.14).cos()) * 900.);
            draw_triangle(tip, tip + d1, tip + d2, Color::new(1., 0.9, 0.7, 0.05));
        }
        for i in 0..28 {
            let x = (i * 173 % 1280) as f32 + (t * 0.4 + i as f32).sin() * 24.;
            let y = H + 60. - (t * (14. + (i % 5) as f32 * 4.) + i as f32 * 67.) % (H + 120.);
            suit((i % 4) as u8, x, y, 10. + (i % 3) as f32 * 5., Color::new(1., 0.9, 0.8, 0.07));
        }
        vignette(0., 0., W, H, 160., 0.45);
    }

    /// The title logo, `height` px tall, centered at (W/2, cy), with a gentle bob and a soft drop shadow.
    fn logo(&self, cy: f32, height: f32) {
        let Some(tex) = sprites::logo() else { return };
        let h = height * (1. + (self.time * 1.1).sin() * 0.012);
        let w = h * tex.width() / tex.height();
        let (x, y) = (W / 2. - w / 2., cy - h / 2. + (self.time * 1.4).sin() * 4.);
        let size = Some(vec2(w, h));
        draw_texture_ex(&tex, x + 6., y + 10., Color::new(0.05, 0., 0.03, 0.45), DrawTextureParams { dest_size: size, ..Default::default() });
        draw_texture_ex(&tex, x, y, WHITE, DrawTextureParams { dest_size: size, ..Default::default() });
        // twinkles around the marquee
        for i in 0..6 {
            let k = (self.time * 0.9 + i as f32 * 0.37) % 1.;
            let a = i as f32 * TAU / 6. + 0.4;
            let p = vec2(W / 2. + a.cos() * w * 0.48, cy + a.sin() * h * 0.42);
            let s = (k * std::f32::consts::PI).sin() * 7.;
            draw_line(p.x - s, p.y, p.x + s, p.y, 2., Color::new(1., 0.95, 0.7, 0.8));
            draw_line(p.x, p.y - s, p.x, p.y + s, 2., Color::new(1., 0.95, 0.7, 0.8));
        }
    }

    fn title_page(&mut self) {
        let t = self.time;
        // ribbon banner
        let (bw, by) = (480., 28.);
        let bx = W / 2. - bw / 2.;
        for side in [-1., 1.] {
            let ex = W / 2. + side * (bw / 2. - 6.);
            let tail = [vec2(ex, by + 6.), vec2(ex + side * 60., by + 6.), vec2(ex + side * 42., by + 28.), vec2(ex + side * 60., by + 50.), vec2(ex, by + 50.)];
            for i in 0..tail.len() {
                let (a, b) = (tail[i], tail[(i + 1) % tail.len()]);
                draw_line(a.x, a.y, b.x, b.y, 5., INK);
            }
            draw_triangle(tail[0], tail[1], tail[2], rgb(140, 25, 45));
            draw_triangle(tail[0], tail[2], tail[4], rgb(140, 25, 45));
            draw_triangle(tail[2], tail[3], tail[4], rgb(140, 25, 45));
        }
        panel(bx, by, bw, 44., 6., rgb(200, 40, 60));
        draw_line(bx + 8., by + 6., bx + bw - 8., by + 6., 2., alpha(GOLD_C, 0.8));
        draw_line(bx + 8., by + 38., bx + bw - 8., by + 38., 2., alpha(GOLD_C, 0.8));
        let presents = format!("{}  PRESENTS", STUDIO.to_uppercase());
        title_c(&presents, W / 2., by + 31., 22., CREAM);

        self.logo(338., 450.);

        let pulse = 0.5 + 0.5 * (t * 2.2).sin();
        text_co("START GAME", W / 2., 628., 46., Color::new(1., 0.93, 0.8, 0.25 + 0.75 * pulse));
        text_c("click or tap anywhere", W / 2., 668., 16., alpha(CREAM, 0.45));
        if t > 0.3 && (is_mouse_button_pressed(MouseButton::Left) || get_last_key_pressed().is_some()) {
            self.go(Page::Main);
        }
    }

    fn main_page(&mut self, save: &mut Save, m: Vec2) {
        self.logo(148., 250.);
        let (w, h, x) = (440., 72., W / 2. - 220.);
        if button(Rect::new(x, 300., w, h), "Start Game", true, m, rgb(215, 50, 60), CREAM, 34.) {
            self.go(Page::Maps);
        }
        if button(Rect::new(x, 392., w, h), "Cash In Chips", true, m, GOLD_C, DARK, 34.) {
            self.go(Page::Perks);
        }
        chip(x + w - 56., 392. + h / 2. + 2., 13., RED_C);
        text_r(&save.chips.to_string(), x + w - 76., 392. + h / 2. + 9., 20., DARK);
        button(Rect::new(x, 484., w, h), "Shop", false, m, rgb(120, 110, 120), CREAM, 34.);
        text_c("coming soon", W / 2., 484. + h + 26., 15., alpha(CREAM, 0.7));
        text_c(&format!("{} chips  ·  {} runs played", save.chips, save.runs), W / 2., 650., 16., alpha(CREAM, 0.6));
        text_c("Beta", W / 2., H - 14., 13., alpha(CREAM, 0.35));
    }

    fn header(&mut self, title: &str, save: &Save, m: Vec2) {
        text_co(title, W / 2., 74., 54., GOLD_C);
        if button(Rect::new(30., 34., 120., 44.), "Back", true, m, rgb(120, 28, 48), CREAM, 22.) || is_key_pressed(KeyCode::Escape) {
            self.go(Page::Main);
        }
        chip(W - 160., 56., 16., RED_C);
        title_at(&format!("{} chips", save.chips), W - 136., 66., 30., CREAM);
    }

    fn maps_page(&mut self, save: &mut Save, m: Vec2) -> Option<usize> {
        if self.previews.is_empty() {
            // rendered inside a frame (render targets drawn before the first frame stay blank)
            self.previews = MAPS.iter().enumerate().map(|(i, mp)| render_preview(&Track::new(mp, i as u64 + 1))).collect();
            self.background();
        }
        self.header("Choose Your Table", save, m);
        let mut chosen = None;
        for (i, (map, preview)) in MAPS.iter().zip(&self.previews).enumerate() {
            let r = Rect::new(40. + i as f32 * 410., 190., 380., 290.);
            let (clicked, lift) = card(r, true, m, CREAM);
            if clicked {
                chosen = Some(i);
            }
            let (x, y) = (r.x, r.y + lift);
            // a real miniature of the map, rendered once from the same drawing code the game uses
            let (px, py, pw) = (x + 14., y + 14., 352.);
            let ph = pw * FIELD_H / W;
            rrect(px - 2.5, py - 2.5, pw + 5., ph + 5., 6., INK);
            draw_texture_ex(&preview.texture, px, py, WHITE, DrawTextureParams { dest_size: Some(vec2(pw, ph)), flip_y: PREVIEW_FLIP_Y, ..Default::default() });
            title_at(map.name, x + 16., y + 182., 30., DARK);
            draw_text(map.tagline, x + 16., y + 207., 15., rgb(120, 90, 95));
            let dc = match map.difficulty { "Easy" => GREEN_C, "Medium" => rgb(235, 165, 60), _ => RED_C };
            panel(x + 16., y + 232., 84., 28., 14., dc);
            title_c(map.difficulty, x + 58., y + 252., 18., CREAM);
            draw_text(&format!("Best: wave {}", save.best[i]), x + 114., y + 252., 16., DARK);
            text_r(&format!("Chips x{:.1}", map.chip_mul), x + r.w - 16., y + 252., 16., rgb(185, 35, 55));
        }
        text_c("Pick a map to open the casino doors.", W / 2., 560., 16., alpha(CREAM, 0.6));
        chosen
    }

    fn perks_page(&mut self, save: &mut Save, m: Vec2) {
        self.header("Cash In Chips", save, m);
        text_c("Permanent upgrades for every run. Deeper waves pay far more chips.", W / 2., 116., 16., alpha(CREAM, 0.75));
        for (i, perk) in PERKS.iter().enumerate() {
            let (col, row) = (i % 4, i / 4);
            let (x, y) = (52. + col as f32 * 298., 160. + row as f32 * 200.);
            panel(x, y, 280., 180., 12., CREAM);
            title_at(perk.name, x + 16., y + 34., 26., DARK);
            let lvl = save.perks[i];
            for k in 0..perk.max {
                let c = if k < lvl { GOLD_C } else { rgb(215, 205, 192) };
                draw_circle(x + 22. + k as f32 * 15., y + 56., 5.5, INK);
                draw_circle(x + 22. + k as f32 * 15., y + 56., 4., c);
            }
            draw_text(&format!("Level {lvl} / {}", perk.max), x + 16., y + 86., 15., rgb(120, 90, 95));
            draw_text(perk.per, x + 16., y + 108., 14., DARK);
            draw_text("per level", x + 16., y + 126., 14., rgb(120, 90, 95));
            let maxed = lvl >= perk.max;
            let cost = save.cost(i);
            let label = if maxed { "Maxed".to_string() } else { format!("Buy  ·  {cost} chips") };
            if button(Rect::new(x + 14., y + 138., 252., 30.), &label, !maxed && save.chips >= cost, m, RED_C, CREAM, 17.) {
                save.buy(i);
            }
        }
    }
}
