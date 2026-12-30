//! Front end: title screen -> main menu -> map select / Cash In Chips (permanent perks) / Shop (soon).
use crate::game::Game;
use crate::gfx::*;
use crate::leaderboard::{self, Entry, Period};
use crate::net::Pending;
use crate::maps::{draw_prop, tables, Track, MAPS};
use crate::save::{Save, PERKS};
use crate::sprites;
use macroquad::prelude::*;

/// Shown on the title banner as "<STUDIO> PRESENTS". Empty hides the banner: off until the studio LLC is
/// official (user request).
pub const STUDIO: &str = "";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Title, Main, Resume, Maps, Perks, Settings, Leaders, Replace(usize) }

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

const SHELVES: [&str; 4] = ["Easy", "Medium", "Hard", "Expert"];
const PER_PAGE: usize = 3;

/// Maps shown first on their shelf, in this order (user request).
const FIRST: [&str; 6] = ["Coyote Switch", "Blossom Arches", "Amethyst Coils", "Cactus Crown", "Maple Rows", "Frostbite Zigzag"];

fn shelf_maps(shelf: usize) -> Vec<usize> {
    let mut maps: Vec<usize> = tables().iter().copied().filter(|&i| MAPS[i].difficulty == SHELVES[shelf]).collect();
    maps.sort_by_key(|&i| FIRST.iter().position(|&n| n == MAPS[i].name).unwrap_or(FIRST.len())); // stable: the rest keep their order
    maps
}

/// The Leaderboard page's maps, in the same order as the map select.
fn board_maps() -> Vec<usize> {
    (0..SHELVES.len()).flat_map(shelf_maps).collect()
}

/// The board the Leaderboard page opens on: the map you've got furthest on, or the first one.
fn home_board(best: &[u32]) -> usize {
    let wave = |map: usize| best.get(map).copied().unwrap_or(0);
    let maps = board_maps();
    (0..maps.len()).rev().max_by_key(|&i| wave(maps[i])).unwrap_or(0)
}

pub struct Menu {
    shelf: usize,
    map_page: usize,
    previews: Vec<RenderTarget>, // kept alive: dropping the render target discards its render pass
    time: f32,
    page: Page,
    next: Option<Page>,
    resume: Option<Box<Game>>,
    board_map: usize,                                 // the Leaderboard page's map, as an index into `board_maps()`
    period: Period,                                   // ... and whether it shows today, this week or all time
    since: Option<String>,                            // the date the scores asked for start from
    board: Option<Pending>,                           // its scores, on their way
    rows: Option<Result<Vec<Entry>, String>>,         // ... and once they're back
    editing: Option<String>,                          // the player's name while they're changing it
}

impl Menu {
    pub fn new(page: Page, save: &Save) -> Self {
        Menu { shelf: 0, map_page: 0, previews: vec![], time: 0., page, next: None, resume: Game::resume(save), board_map: 0, period: Period::AllTime, since: None, board: None, rows: None, editing: None }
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
            Page::Leaders => self.leaders_page(save, m),
            Page::Settings => {
                self.header("Settings", save, m);
                let (x, w) = (W / 2. - 220., 440.);
                panel(x, 170., w, 200., 18., CREAM);
                title_c("Volume", W / 2., 206., 24., DARK);
                volume_sliders(save, x, 222., w, m);
                let replay = Rect::new(W / 2. - 130., 400., 260., 52.);
                if save.tutorial_done {
                    if button(replay, "Replay tutorial", true, m, TEAL, CREAM, 22.) {
                        save.tutorial_done = false;
                        save.store();
                    }
                } else {
                    text_c("The tutorial will play at the start of your next game.", W / 2., 432., 18., CREAM);
                }
            }
        }
        None
    }

    /// The screenshot tour (`BTB_SHOTS`): show page `i`; false when there are no more.
    pub fn shot(&mut self, i: usize) -> bool {
        let pages = [Page::Title, Page::Main, Page::Maps, Page::Perks, Page::Settings, Page::Leaders];
        let Some(&p) = pages.get(i) else { return false };
        self.page = p;
        true
    }

    pub fn shot_name(&self) -> String {
        format!("menu_{:?}", self.page).to_lowercase()
    }

    fn go(&mut self, p: Page) {
        self.next = Some(p);
    }
}

/// Master / Music / Sound effects / Battle volume sliders in a cream panel `w` wide (four rows from `y`), shared
/// by the Settings page and the pause menu. Saves once a drag ends.
pub fn volume_sliders(save: &mut Save, x: f32, y: f32, w: f32, m: Vec2) {
    let before = save.volume;
    // master first (it's save.volume[3], after the three it scales)
    for (row, (i, label)) in [(3, "Master"), (0, "Music"), (1, "Sound effects"), (2, "Battle")].into_iter().enumerate() {
        let ry = y + row as f32 * 32.;
        text_at(label, x + 30., ry + 19., 17., DARK);
        save.volume[i] = slider(Rect::new(x + 160., ry, 200., 26.), save.volume[i], m);
        text_r(&format!("{}%", save.volume[i]), x + w - 24., ry + 19., 16., rgb(120, 90, 95));
    }
    if save.volume != before {
        crate::sfx::set_volumes(save.volume);
    }
    if is_mouse_button_released(MouseButton::Left) && Rect::new(x, y - 10., w, 140.).contains(m) {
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

    fn title_page(&mut self) {
        let t = self.time;
        if let Some(tex) = sprites::title_art() {
            draw_texture_ex(&tex, 0., 0., WHITE, DrawTextureParams { dest_size: Some(vec2(W, H)), ..Default::default() });
        }
        // ribbon banner
        if !STUDIO.is_empty() {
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
        }

        // the art has the logo painted in, so the prompt sits above it, over the lava
        let pulse = 0.5 + 0.5 * (t * 2.2).sin();
        text_co("START GAME", W / 2., 126., 46., Color::new(1., 0.93, 0.8, 0.25 + 0.75 * pulse));
        text_co("click or tap anywhere", W / 2., 156., 16., alpha(CREAM, 0.8));
        if t > 0.3 && (is_mouse_button_pressed(MouseButton::Left) || get_last_key_pressed().is_some()) {
            self.go(Page::Main);
        }
    }

    fn main_page(&mut self, save: &Save, m: Vec2) -> Option<Box<Game>> {
        if let Some(tex) = sprites::menu_art() {
            draw_texture_ex(&tex, 0., 0., WHITE, DrawTextureParams { dest_size: Some(vec2(W, H)), ..Default::default() });
        }
        // the art reaches y 385 in menu_art (its sign ends ~365), so the buttons start under it
        let (w, x, h, step) = (440., W / 2. - 220., 58., 68.);
        if self.resume.is_none() && save.run.is_some() {
            text_co("Saved run unavailable. Chips and perks are still here.", W / 2., 380., 16., CREAM);
        }
        let mut y = 390.;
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
        // Leaderboard and Settings share the last row
        let half = (w - 12.) / 2.;
        if button(Rect::new(x, y, half, h), "Leaderboard", true, m, TEAL, CREAM, 28.) {
            (self.board, self.rows, self.editing) = (None, None, None);
            self.board_map = home_board(&save.best);
            self.go(Page::Leaders);
        }
        if button(Rect::new(x + half + 12., y, half, h), "Settings", true, m, rgb(120, 28, 48), CREAM, 28.) {
            self.go(Page::Settings);
        }
        text_co(&format!("{} chips  ·  {} runs played", save.chips, save.runs), W / 2., y + h + 24., 16., CREAM);
        text_co("Beta", W / 2., H - 14., 13., alpha(CREAM, 0.7));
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
            let r = Rect::new(286. + i as f32 * 180., 112., 168., 44.);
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
            text_at(map.tagline, x + 16., y + 207., 15., rgb(120, 90, 95));
            let dc = match map.difficulty { "Easy" => GREEN_C, "Medium" => rgb(235, 165, 60), "Expert" => rgb(117, 57, 168), _ => RED_C };
            panel(x + 16., y + 232., 84., 28., 14., dc);
            title_c(map.difficulty, x + 58., y + 252., 18., CREAM);
            text_at(&format!("Best: wave {}", save.best[i]), x + 114., y + 252., 16., DARK);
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

    /// The online leaderboard: each player's best run on one map at a time, today, this week or ever, and the name they post under.
    fn leaders_page(&mut self, save: &mut Save, m: Vec2) {
        self.header("Leaderboard", save, m);
        let maps = board_maps();
        let map = maps[self.board_map % maps.len()];
        // pick the map
        let y = 100.;
        for (dx, step, label) in [(-300., maps.len() - 1, "<"), (252., 1, ">")] {
            if button(Rect::new(W / 2. + dx, y, 48., 44.), label, true, m, PILL, CREAM, 26.) {
                self.board_map = (self.board_map + step) % maps.len();
                (self.board, self.rows) = (None, None);
            }
        }
        title_c(MAPS[map].name, W / 2., y + 28., 28., GOLD_C);
        text_c(&format!("{}  ·  map {} of {}", MAPS[map].difficulty, self.board_map % maps.len() + 1, maps.len()), W / 2., y + 48., 15., alpha(CREAM, 0.7));
        // today, this week or all time
        for (i, p) in Period::ALL.into_iter().enumerate() {
            let on = p == self.period;
            let r = Rect::new(W / 2. - 330. + i as f32 * 224., y + 60., 212., 36.);
            if button(r, p.name(), true, m, if on { GOLD_C } else { PILL }, if on { DARK } else { CREAM }, 20.) && !on {
                self.period = p;
                (self.board, self.rows) = (None, None);
            }
        }
        let now = miniquad::date::now();
        let since = self.period.since(now);
        if since != self.since {
            // another board, or midnight passed while this one was open
            self.since = since;
            (self.board, self.rows) = (None, None);
        }

        // ask for the scores, and read them once they're back
        if leaderboard::enabled() && self.board.is_none() && self.rows.is_none() {
            self.board = Some(leaderboard::fetch(map, self.since.as_deref()));
        }
        if let Some(reply) = self.board.as_mut().and_then(|p| p.poll().cloned()) {
            self.rows = Some(reply.and_then(|json| leaderboard::best_per_player(&json)));
            self.board = None;
        }

        let (tx, ty, tw) = (W / 2. - 330., 208., 660.);
        panel(tx, ty, tw, 50. + leaderboard::TOP as f32 * 34., 14., rgb(70, 15, 32));
        for (label, cx, right) in [("#", tx + 34., false), ("Player", tx + 80., false), ("Wave", tx + tw - 150., true), ("Kills", tx + tw - 30., true)] {
            if right { text_r(label, cx, ty + 32., 17., GOLD_C); } else { text_at(label, cx, ty + 32., 17., GOLD_C); }
        }
        let note = |t: &str| text_c(t, W / 2., ty + 120., 20., CREAM);
        match &self.rows {
            _ if !leaderboard::enabled() => note("The leaderboard isn't switched on yet."),
            None => note("Loading..."),
            Some(Err(_)) => {
                note("Couldn't reach the leaderboard. Check your connection.");
                if button(Rect::new(W / 2. - 60., ty + 146., 120., 40.), "Retry", true, m, TEAL, CREAM, 20.) {
                    self.rows = None;
                }
            }
            Some(Ok(rows)) if rows.is_empty() => note(match self.period {
                Period::Today => "No scores on this map today. Be the first!",
                Period::Week => "No scores on this map this week. Be the first!",
                Period::AllTime => "No scores on this map yet. Be the first!",
            }),
            Some(Ok(rows)) => {
                for (i, e) in rows.iter().enumerate() {
                    let ry = ty + 50. + i as f32 * 34.;
                    let me = e.player == save.player;
                    if me {
                        rrect(tx + 10., ry, tw - 20., 30., 8., alpha(GOLD_C, 0.25));
                    }
                    let c = if me { GOLD_C } else { CREAM };
                    text_at(&(i + 1).to_string(), tx + 34., ry + 22., 19., c);
                    text_at(&e.name, tx + 80., ry + 22., 19., c);
                    text_r(&e.wave.to_string(), tx + tw - 150., ry + 22., 19., c);
                    text_r(&e.kills.to_string(), tx + tw - 30., ry + 22., 19., c);
                }
            }
        }

        // your best here, and the name you post under
        let by = ty + 50. + leaderboard::TOP as f32 * 34. + 34.;
        text_at(&format!("Your best here: wave {}", save.best[map]), tx, by + 6., 18., CREAM);
        match self.editing.take() {
            None => {
                text_r(&format!("Playing as {}", save.name), tx + tw - 150., by + 6., 18., CREAM);
                if button(Rect::new(tx + tw - 136., by - 16., 136., 32.), "Change name", true, m, PILL, CREAM, 16.) {
                    while get_char_pressed().is_some() {} // start from an empty queue
                    self.editing = Some(save.name.clone());
                }
            }
            Some(mut text) => {
                while let Some(c) = get_char_pressed() {
                    if !c.is_control() && text.chars().count() < leaderboard::NAME_MAX {
                        text.push(c);
                    }
                }
                if is_key_pressed(KeyCode::Backspace) {
                    text.pop();
                }
                let r = Rect::new(tx + tw - 420., by - 16., 270., 32.);
                rrect(r.x, r.y, r.w, r.h, 8., CREAM);
                let caret = if (self.time * 2.) as i32 % 2 == 0 { "|" } else { "" };
                text_at(&format!("{text}{caret}"), r.x + 10., r.y + 23., 19., DARK);
                let name = leaderboard::clean_name(&text);
                let ok = !name.is_empty();
                if button(Rect::new(tx + tw - 136., by - 16., 64., 32.), "Save", ok, m, GREEN_C, CREAM, 16.) || (ok && is_key_pressed(KeyCode::Enter)) {
                    save.name = name;
                    save.store();
                } else if !button(Rect::new(tx + tw - 66., by - 16., 66., 32.), "Cancel", true, m, PILL, CREAM, 16.) {
                    self.editing = Some(text);
                }
            }
        }
        let resets = self.period.resets_in(now).map(|t| format!("This board starts over in {t}.  ")).unwrap_or_default();
        text_c(&format!("{resets}New names show on your next runs."), W / 2., by + 40., 14., alpha(CREAM, 0.6));
    }

    fn perks_page(&mut self, save: &mut Save, m: Vec2) {
        self.header("Cash In Chips", save, m);
        text_c("Permanent upgrades apply to new runs. Deeper waves pay far more chips.", W / 2., 116., 16., alpha(CREAM, 0.75));
        // a phone's bigger text needs taller cards: the effect wraps onto two lines
        let (ch, gap) = if phone() { (240., 256.) } else { (180., 200.) };
        for (i, perk) in PERKS.iter().enumerate() {
            let (col, row) = (i % 4, i / 4);
            let (x, y) = (52. + col as f32 * 298., 150. + row as f32 * gap);
            panel(x, y, 280., ch, 12., CREAM);
            title_at(perk.name, x + 16., y + 34., 26., DARK);
            let lvl = save.perks[i];
            for k in 0..perk.max {
                let c = if k < lvl { GOLD_C } else { rgb(215, 205, 192) };
                draw_circle(x + 22. + k as f32 * 15., y + 56., 5.5, INK);
                draw_circle(x + 22. + k as f32 * 15., y + 56., 4., c);
            }
            text_at(&format!("Level {lvl} / {}", perk.max), x + 16., y + 86., 15., rgb(120, 90, 95));
            let lines = wrap(&format!("{} per level", perk.per), 250., 14.);
            for (n, line) in lines.iter().enumerate() {
                text_at(line, x + 16., y + 110. + n as f32 * 22., 14., DARK);
            }
            let maxed = lvl >= perk.max;
            let cost = save.cost(i);
            let label = if maxed { "Maxed".to_string() } else { format!("Buy  ·  {cost} chips") };
            if button(Rect::new(x + 14., y + ch - 42., 252., 30.), &label, !maxed && save.chips >= cost, m, RED_C, CREAM, 17.) {
                save.buy(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_leaderboard_opens_on_your_best_map() {
        let maps = board_maps();
        assert_eq!(maps.len(), tables().len());
        assert_eq!(MAPS[maps[0]].name, "Coyote Switch", "the map select's order");
        let mut best = vec![0; MAPS.len()];
        assert_eq!(home_board(&best), 0, "nothing played yet: the first map");
        (best[maps[3]], best[maps[9]]) = (12, 30);
        assert_eq!(home_board(&best), 9);
    }

    #[test]
    fn every_table_is_selectable_once() {
        let mut seen = vec![];
        for shelf in 0..SHELVES.len() {
            let ids = shelf_maps(shelf);
            assert!(!ids.is_empty());
            seen.extend(ids);
        }
        seen.sort_unstable();
        assert_eq!(seen, tables());
    }
}
