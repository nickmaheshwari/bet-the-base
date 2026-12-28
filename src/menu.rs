//! Front end: title screen -> main menu -> map select / Cash In Chips (permanent perks) / Shop (soon).
use crate::game::Game;
use crate::gfx::*;
use crate::maps::{draw_prop, Track, MAPS};
use crate::save::{Save, PERKS};
use crate::sprites;
use macroquad::prelude::*;
use std::f32::consts::TAU;

/// Shown on the title banner as "<STUDIO> PRESENTS" (the user's choice).
pub const STUDIO: &str = "505 Games";

#[derive(Clone, Copy, PartialEq)]
pub enum Page { Title, Main, Resume, Maps, Perks, Settings, Replace(usize) }

/// Render targets come out vertically flipped relative to the screen in macroquad.
const PREVIEW_FLIP_Y: bool = true;

/// Draw the starting layout with the same terrain, fixtures and entrances as gameplay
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
    track.draw_bases(0, 0, 0., 0);
    use_screen();
    rt
}

const SHELVES: [&str; 5] = ["Classics", "Easy", "Medium", "Hard", "Expert"];
const PER_PAGE: usize = 3;

fn shelf_maps(shelf: usize) -> Vec<usize> {
    MAPS.iter().enumerate().filter_map(|(i, map)| {
        let group = if i < 3 { "Classics" } else { map.difficulty };
        (group == SHELVES[shelf]).then_some(i)
    }).collect()
}

pub struct Menu {
    shelf: usize,
    map_page: usize,
    previews: Vec<RenderTarget>, // kept alive: dropping the render target discards its render pass
    time: f32,
    page: Page,
    next: Option<Page>,
    resume: Option<Box<Game>>,
}

impl Menu {
    pub fn new(page: Page, save: &Save) -> Self {
        Menu { shelf: 0, map_page: 0, previews: vec![], time: 0., page, next: None, resume: Game::resume(save) }
    }

    pub fn frame(&mut self, save: &mut Save, m: Vec2, dt: f32) -> Option<Box<Game>> {
        self.time += dt;
        if let Some(p) = self.next.take() {
            self.page = p; // switch between frames so one click can't also hit the next page's buttons
        }
        self.background();
        match self.page {
            Page::Title => self.title_page(),
            Page::Main => return self.main_page(save, m),
            Page::Maps => {
                if let Some(map) = self.maps_page(save, m) {
                    if save.run.is_some() {
                        self.go(Page::Replace(map));
                    } else {
                        return Some(Game::start(map, save));
                    }
                }
            }
            Page::Resume => {
                text_co("Continue your run?", W / 2., 230., 44., GOLD_C);
                if let Some(game) = &self.resume {
                    text_c(&game.description(), W / 2., 276., 24., CREAM);
                }
                if button(Rect::new(W / 2. - 260., 320., 244., 58.), "Continue", true, m, GREEN_C, CREAM, 24.) {
                    return self.resume.take();
                }
                if button(Rect::new(W / 2. + 16., 320., 244., 58.), "New game", true, m, RED_C, CREAM, 24.) {
                    self.go(Page::Maps);
                }
                if button(Rect::new(W / 2. - 70., 400., 140., 44.), "Back", true, m, rgb(120, 28, 48), CREAM, 22.) || is_key_pressed(KeyCode::Escape) {
                    self.go(Page::Main);
                }
            }
            Page::Replace(map) => {
                text_co("Replace saved run?", W / 2., 230., 44., GOLD_C);
                if let Some(game) = &self.resume {
                    text_c(&game.description(), W / 2., 276., 24., CREAM);
                }
                text_c(&format!("Starting {} will discard the saved run without cashing out.", MAPS[map].name), W / 2., 324., 20., CREAM);
                if button(Rect::new(W / 2. - 260., 366., 244., 58.), "Keep saved run", true, m, TEAL, CREAM, 24.) || is_key_pressed(KeyCode::Escape) {
                    self.go(Page::Main);
                }
                if button(Rect::new(W / 2. + 16., 366., 244., 58.), "Start new run", true, m, RED_C, CREAM, 24.) {
                    return Some(Game::start(map, save));
                }
            }
            Page::Perks => self.perks_page(save, m),
            Page::Settings => {
                self.header("Settings", save, m);
                let (x, w) = (W / 2. - 220., 440.);
                panel(x, 170., w, 170., 18., CREAM);
                title_c("Volume", W / 2., 206., 24., DARK);
                volume_sliders(save, x, 222., w, m);
                let replay = Rect::new(W / 2. - 130., 370., 260., 52.);
                if save.tutorial_done {
                    if button(replay, "Replay tutorial", true, m, TEAL, CREAM, 22.) {
                        save.tutorial_done = false;
                        save.store();
                    }
                } else {
                    text_c("The tutorial will play at the start of your next game.", W / 2., 402., 18., CREAM);
                }
            }
        }
        None
    }

    fn go(&mut self, p: Page) {
        self.next = Some(p);
    }
}

/// Music / Sound effects / Battle volume sliders in a cream panel `w` wide (three rows from `y`), shared by
/// the Settings page and the pause menu. Saves once a drag ends.
pub fn volume_sliders(save: &mut Save, x: f32, y: f32, w: f32, m: Vec2) {
    let before = save.volume;
    for (i, label) in ["Music", "Sound effects", "Battle"].into_iter().enumerate() {
        let ry = y + i as f32 * 36.;
        draw_text(label, x + 30., ry + 19., 17., DARK);
        save.volume[i] = slider(Rect::new(x + 160., ry, 200., 26.), save.volume[i], m);
        text_r(&format!("{}%", save.volume[i]), x + w - 24., ry + 19., 16., rgb(120, 90, 95));
    }
    if save.volume != before {
        crate::sfx::set_volumes(save.volume);
    }
    if is_mouse_button_released(MouseButton::Left) && Rect::new(x, y - 10., w, 120.).contains(m) {
        save.store();
    }
}

impl Menu {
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

    fn main_page(&mut self, save: &Save, m: Vec2) -> Option<Box<Game>> {
        self.logo(148., 250.);
        let (w, x, h, step) = (440., W / 2. - 220., 72., 92.);
        if self.resume.is_none() && save.run.is_some() {
            text_c("Saved run unavailable. Chips and perks are still here.", W / 2., 286., 16., CREAM);
        }
        let mut y = 300.;
        // with a saved run, Start Game first asks whether to continue it (`Page::Resume`)
        if button(Rect::new(x, y, w, h), "Start Game", true, m, GREEN_C, CREAM, 34.) {
            self.go(if self.resume.is_some() { Page::Resume } else { Page::Maps });
        }
        y += step;
        if button(Rect::new(x, y, w, h), "Cash In Chips", true, m, GOLD_C, DARK, 34.) {
            self.go(Page::Perks);
        }
        chip(x + w - 46., y + h / 2. + 2., 15., RED_C);
        y += step;
        button(Rect::new(x, y, w, h), "", false, m, rgb(120, 110, 120), CREAM, 34.);
        title_c("Shop", W / 2., y + h / 2. + 4., 36., shade(CREAM, 0.85));
        text_c("coming soon", W / 2., y + h / 2. + 24., 15., shade(CREAM, 0.85));
        y += step;
        if button(Rect::new(x, y, w, h), "Settings", true, m, rgb(120, 28, 48), CREAM, 34.) {
            self.go(Page::Settings);
        }
        text_c(&format!("{} chips  ·  {} runs played", save.chips, save.runs), W / 2., y + h + 24., 16., alpha(CREAM, 0.6));
        text_c("Beta", W / 2., H - 14., 13., alpha(CREAM, 0.35));
        None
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
        let ids = shelf_maps(self.shelf);
        let pages = ids.len().div_ceil(PER_PAGE);
        let visible = ids.chunks(PER_PAGE).nth(self.map_page).unwrap();
        if self.previews.is_empty() {
            // Keep only this page's render targets, using the same scenery seeds as gameplay
            self.previews = visible.iter().map(|&i| render_preview(&Track::new(&MAPS[i], i as u64 + 1))).collect();
            self.background();
        }
        self.header("Choose Your Table", save, m);
        let burgundy = rgb(120, 28, 48);
        let mut next_shelf = self.shelf;
        for (i, label) in SHELVES.iter().enumerate() {
            let r = Rect::new(196. + i as f32 * 180., 112., 168., 44.);
            let (fill, ink) = if i == self.shelf { (GOLD_C, DARK) } else { (burgundy, CREAM) };
            if button(r, label, true, m, fill, ink, 22.) {
                next_shelf = i;
            }
        }
        let left = (W - (visible.len() as f32 * 410. - 30.)) / 2.;
        let mut chosen = None;
        for (slot, (&i, preview)) in visible.iter().zip(&self.previews).enumerate() {
            let map = &MAPS[i];
            let r = Rect::new(left + slot as f32 * 410., 204., 380., 290.);
            let (clicked, lift) = card(r, true, m, CREAM);
            if clicked {
                crate::sfx::play(crate::sfx::Sfx::Click);
                chosen = Some(i);
            }
            let (x, y) = (r.x, r.y + lift);
            // a real miniature of the map, rendered once from the same drawing code the game uses
            let (px, py, pw) = (x + 14., y + 14., 352.);
            let ph = pw * FIELD_H / W;
            rrect(px - 2.5, py - 2.5, pw + 5., ph + 5., 6., INK);
            draw_texture_ex(&preview.texture, px, py, WHITE, DrawTextureParams { dest_size: Some(vec2(pw, ph)), flip_y: PREVIEW_FLIP_Y, ..Default::default() });
            let size = 30. * (348. / title_w(map.name, 30.)).min(1.);
            title_at(map.name, x + 16., y + 182., size, DARK);
            draw_text(map.tagline, x + 16., y + 207., 15., rgb(120, 90, 95));
            let dc = match map.difficulty { "Easy" => GREEN_C, "Medium" => rgb(235, 165, 60), "Expert" => rgb(117, 57, 168), _ => RED_C };
            panel(x + 16., y + 232., 84., 28., 14., dc);
            title_c(map.difficulty, x + 58., y + 252., 18., CREAM);
            draw_text(&format!("Best: wave {}", save.best[i]), x + 114., y + 252., 16., DARK);
            text_r(&format!("Chips x{:.1}", map.chip_mul), x + r.w - 16., y + 252., 16., rgb(185, 35, 55));
        }
        let mut page = self.map_page;
        if pages > 1 {
            if button(Rect::new(270., 546., 150., 46.), "Previous", page > 0, m, burgundy, CREAM, 22.) || is_key_pressed(KeyCode::Left) {
                page = page.saturating_sub(1);
            }
            if button(Rect::new(860., 546., 150., 46.), "Next", page + 1 < pages, m, burgundy, CREAM, 22.) || is_key_pressed(KeyCode::Right) {
                page = (page + 1).min(pages - 1);
            }
            for p in 0..pages {
                let x = W / 2. - pages as f32 * 32. + p as f32 * 64.;
                let (fill, ink) = if p == self.map_page { (GOLD_C, DARK) } else { (burgundy, CREAM) };
                if button(Rect::new(x + 5., 546., 54., 46.), &(p + 1).to_string(), true, m, fill, ink, 22.) {
                    page = p;
                }
            }
        }
        if next_shelf != self.shelf || page != self.map_page {
            self.map_page = if next_shelf == self.shelf { page } else { 0 };
            self.shelf = next_shelf;
            self.previews.clear();
        }
        text_c("Pick a map to open the casino doors.", W / 2., 642., 18., alpha(CREAM, 0.75));
        chosen
    }

    fn perks_page(&mut self, save: &mut Save, m: Vec2) {
        self.header("Cash In Chips", save, m);
        text_c("Permanent upgrades apply to new runs. Deeper waves pay far more chips.", W / 2., 116., 16., alpha(CREAM, 0.75));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_selectable_once() {
        let mut seen = vec![];
        for shelf in 0..SHELVES.len() {
            let ids = shelf_maps(shelf);
            assert!(!ids.is_empty());
            seen.extend(ids);
        }
        seen.sort_unstable();
        assert_eq!(seen, (0..MAPS.len()).collect::<Vec<_>>());
    }
}
