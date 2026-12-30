//! The first-run tutorial: it dims the screen, spotlights one part of the interface at a time and explains
//! it, while a demo pointer clicks the tabs and buttons it talks about. It runs at the start of the first game
//! (`Save::tutorial_done`), and Settings can replay it. While it's up the game behind it gets no clicks or keys
//! (`Game::frame`), except on the last steps of a first-timer's tour, which wait for them to buy a troop and a
//! tower themselves so the starting gold goes on defense before it goes on the tables.
use super::*;

/// (title, explanation) per step; `Game::tutorial_spot` says what each one highlights and `tour_script`
/// what the demo pointer does.
const STEPS: [(&str, &str); 17] = [
    ("Welcome to Bet the Base!", "Goblins hoards are marching to your casino, aiming to loot and destroy it. Hold them off for as many waves as you can, and play casino games to earn extra gold and summon VIPs that will aid in your defense. Casino feats also unlock new troops, towers and VIPs for good."),
    ("Protect your casino", "This is the casino. Goblins that make it to the door damage it, and when its health runs out, the slots stop spinning, game over!"),
    ("The goblin camp", "Goblins march out of their camp on the right. When you defeat a wave your troops can storm the camp for bonus gold. Be careful though, because the goblins will fight back!"),
    ("Your gold", "Defeating goblins and clearing waves earns gold. Spend it on towers and troops, or bet it at the casino to try and run up your winnings."),
    ("Towers", "The Casino's Towers can be placed around the map, and will permentately aid in your defenses. You can place a tower by tapping it, then clicking the spot on the map where you want to build it (or optionally drag the Tower there). Once placed, you can tap a built tower to upgrade or sell it."),
    ("Troops", "The Casino can hire Troops, who wait at the casino door and march down the road to fight when a new wave starts. However unlike towers, they can be lost in battle if their health falls to zero."),
    ("The Divide", "See the flag on the bridge over the lava? That's the Divide. During a wave your troops march up to it and stand their ground there, so build towers close enough to back them up. Once the wave is cleared, they can charge the goblin camp."),
    ("Start the wave", "Press Start when you're ready for the next wave. You can take breaks between waves for building up your defenses and hitting the casino. Click the 'Auto' button to start each wave for you automatically after a short break."),
    ("Speed and pause", "Fast-forward the battle up to 10x, or pause at any time."),
    ("The casino", "Hit the casino to bet your gold on slots, blackjack or roulette. Every bet heats the casino up, and a full heat bar gives everything double damage for 10 seconds. Big wins drop free prizes."),
    ("Expand the casino", "Tap the Expand Casino strip (or press C) between rounds for the big tables: slots with five paylines and a lever, a full roulette board, and blackjack with up to three hands. Tap Troops & Towers to slide back to the shop."),
    ("VIPs", "Every bet earns VIP Points, win or lose. Spend them here to summon a VIP from history: a powerful hero you send down the road, with a one-time ability. Three stars on the slots bring one free."),
    ("Evolve", "Defeating goblins earns XP. When this bar fills, evolve your casino into the next era for new troops and VIPs."),
    ("Prizes and abilities", "Prizes from the casino and your VIPs' abilities will appear here in this corner when unlocked. Tap one to use it when you need it most!"),
    ("How to build", "Watch: tap a tower card and drag it onto the map (or tap the spot) to build it. Tap a built tower to upgrade it, or sell it back for 70% of what you spent. Troops are even simpler: tap a troop card to hire one."),
    ("Your turn!", "Now buy your first defense: hire a troop or build a tower. Spending your starting gold on defense before hitting the tables is the best bet in the house."),
    ("You're ready!", "Press Start wave when you're ready. Keep enough gold for your defenses before you try your luck at the casino. Good luck, and remember: the house doesn't always win!"),
];

const HOLD_STEP: usize = 6; // the Divide's place in `STEPS`
const EXPAND_STEP: usize = 10;
const BUILD_STEP: usize = 14; // the pointer builds a tower and sells it again (only drawn: nothing is bought)
const BUY_STEP: usize = 15; // first-timers only: wait for them to buy a troop or a tower
const LAST_STEP: usize = 16;

/// The shop: its tabs, the XP bar and the card row (the whole strip but the casino's, on a phone).
fn shop_area() -> Rect {
    Rect::new(10., 482., if phone() { 1200. } else { 628. }, 226.)
}

/// The first card in the Troops and Towers rows.
fn first_card() -> Vec2 {
    card_rect(0, 0.).center() - vec2(0., 16.)
}

/// What the demo pointer does when it gets somewhere.
#[derive(Clone, Copy, PartialEq)]
enum Act { Point, Tab(ShopTab), Expand(bool) }

/// The pointer glides to each spot just before its time.
const GLIDE: f32 = 0.6;

impl Game {
    /// The part of the screen step `i` is about (`None` = just the explanation, centred); `k` is `hud_k()`.
    fn tutorial_spot(&self, i: usize, k: f32) -> Option<Rect> {
        let (casino, camp) = self.base_badges();
        let ((start, auto), (pause, speed)) = (Self::wave_controls(k), Self::play_controls(k));
        let union = |a: Rect, b: Rect| a.combine_with(b);
        match i {
            1 => Some(Rect::new(0., casino.y, 200., self.track.start().y + 24. - casino.y)),
            2 => Some(Rect::new(W - 200., camp.y, 200., self.track.end().y + 24. - camp.y)),
            3 => Some(Rect::new(10., 480., 200., 42.)),
            4 | 5 | BUY_STEP => Some(shop_area()),
            HOLD_STEP => {
                // the flag, its caption and the bridge it stands on
                let p = self.track.pos(self.hold_line());
                Some(Rect::new((p.x - 155.).clamp(6., W - 316.), p.y - 68., 310., 106.))
            }
            7 | LAST_STEP => Some(union(start, auto)),
            8 => Some(union(pause, speed)),
            // the casino (on a phone, folded into its strip)
            9 if phone() => Some(self.casino.strip()),
            9 => Some(Rect::new(646., 482., 622., 228.)),
            // the expand strip down the casino's left side; the whole strip once the demo has opened it
            EXPAND_STEP => Some(if self.casino.big { Rect::new(8., 482., W - 16., 228.) } else { self.casino.strip() }),
            11 => Some(shop_tab(2)),
            12 => Some(evolve_rect()),
            13 => Some((1..SHELF).fold(Self::shelf_rect(0), |r, k| union(r, Self::shelf_rect(k)))),
            _ => None,
        }
    }

    /// The demo pointer's moves on step `i`: (time on the step, where, what it does there).
    fn tour_script(&self, i: usize) -> Vec<(f32, Vec2, Act)> {
        let ((start, _), (_, speed)) = (Self::wave_controls(hud_k()), Self::play_controls(hud_k()));
        match i {
            4 => vec![(0.9, shop_tab(1).center(), Act::Tab(ShopTab::Towers))],
            5 => vec![(0.9, shop_tab(0).center(), Act::Tab(ShopTab::Troops))],
            7 | LAST_STEP => vec![(0.9, start.center(), Act::Point)],
            8 => vec![(0.9, speed.center(), Act::Point)],
            // the strip slides with the casino, and the pointer with it
            EXPAND_STEP => vec![(0.9, self.casino.strip().center(), Act::Expand(true)), (3.6, self.casino.strip().center(), Act::Expand(false))],
            11 => vec![(0.9, shop_tab(2).center(), Act::Tab(ShopTab::Heroes))],
            BUY_STEP => vec![(0., first_card(), Act::Point)],
            _ => vec![],
        }
    }

    /// Step `i`'s explanation, worded for a phone there (no keys, and the casino is a strip that says CASINO / SHOP).
    fn tour_text(i: usize) -> String {
        let t = no_keys(STEPS[i].1);
        if phone() { t.replace("the Expand Casino strip", "the CASINO strip").replace("Tap Troops & Towers", "Tap SHOP") } else { t }
    }

    /// Steps that wait for the player to do it themselves.
    fn tour_hands_on(i: usize) -> bool {
        i == BUY_STEP
    }

    /// The spotlight (padded) and the explanation box for step `i`.
    fn tour_layout(&self, i: usize) -> (Option<Rect>, Rect) {
        let spot = self.tutorial_spot(i, hud_k()).map(|r| Rect::new(r.x - 6., r.y - 6., r.w + 12., r.h + 12.));
        let w = 500.;
        let h = 112. + wrap(&Self::tour_text(i), w - 40., 17.).len() as f32 * 21.;
        let (x, y) = match spot {
            // the build demo uses the field and the shop, so its box sits over the casino
            _ if i == BUILD_STEP => (W - w - 16., H - h - 16.),
            // beside the spotlight: above it in the lower half of the screen, below it up top
            Some(s) => {
                let x = (s.center().x - w / 2.).clamp(16., W - w - 16.);
                let y = if s.center().y > H / 2. { s.y - h - 18. } else { s.bottom() + 18. };
                (x, y.clamp(16., H - h - 16.))
            }
            None => ((W - w) / 2., (H - h) / 2.),
        };
        (spot, Rect::new(x, y, w, h))
    }

    /// The pointer the game behind the tutorial sees: none at all, except on the hands-on steps, where it
    /// can use the shop and the field but not the casino, the wave controls or the tutorial's own box.
    pub(super) fn tour_mouse(&self, m: Vec2) -> Vec2 {
        let nowhere = vec2(-1e4, -1e4);
        match self.tutorial {
            None => m,
            Some(i) if Self::tour_hands_on(i) => {
                let casino = Rect::new(self.casino.strip().x - 14., 482., W, H);
                if casino.contains(m) || self.over_wave_controls(m) || self.tour_layout(i).1.contains(m) { nowhere } else { m }
            }
            Some(_) => nowhere,
        }
    }

    /// Moves the tour to step `to` (or ends it), undoing the last step's demo.
    fn tour_go(&mut self, to: Option<usize>, save: &mut Save) {
        self.casino.big = false;
        self.tour_t = 0.;
        self.tutorial = to;
        if to.is_none() {
            save.tutorial_done = true;
            save.store();
        }
    }

    /// Draws the demo pointer at `p`, pressed down by `press` (0 to 1), with a click ring `ring` (0 to 1) of the way out.
    fn tour_pointer(p: Vec2, press: f32, ring: Option<f32>) {
        if let Some(r) = ring {
            draw_circle_lines(p.x, p.y, 6. + 22. * r, 3., alpha(GOLD_C, 1. - r));
        }
        let k = 1. - 0.15 * press;
        let pt = |x: f32, y: f32| p + vec2(x, y) * k;
        let (tip, left, notch, right) = (pt(0., 0.), pt(0., 28.), pt(7., 22.), pt(20., 20.));
        let (tail_a, tail_b) = (pt(11., 34.), pt(15., 32.));
        draw_triangle(tip, left, notch, WHITE);
        draw_triangle(tip, notch, right, WHITE);
        draw_triangle(notch, tail_a, tail_b, WHITE);
        draw_triangle(notch, tail_b, pt(10., 21.), WHITE);
        for (a, b) in [(tip, left), (left, notch), (notch, tail_a), (tail_a, tail_b), (tail_b, pt(10., 21.)), (pt(10., 21.), right), (right, tip)] {
            draw_line(a.x, a.y, b.x, b.y, 2.5, INK);
        }
    }

    /// Where the build demo puts its tower: a free spot beside the road on our side, left of the popup it opens.
    fn demo_spot(&self) -> Vec2 {
        let end = self.hold_line();
        for f in [0.55, 0.4, 0.7, 0.25, 0.85] {
            let (p, q) = (self.track.pos(end * f), self.track.pos(end * f + 4.));
            let n = (q - p).normalize_or_zero().perp();
            for off in [64., -64., 80., -80.] {
                let s = p + n * off;
                if (60.0..370.).contains(&s.x) && (120.0..FIELD_H - 60.).contains(&s.y) && self.tower_fits(0, s) {
                    return s;
                }
            }
        }
        vec2(250., 300.)
    }

    /// The build demo, on a loop: the pointer drags the first tower card onto the map and drops it, taps the
    /// tower (the real popup opens) and sells it. Nothing is bought or sold: the tower is only drawn and the
    /// gold never moves.
    fn build_demo(&mut self) {
        const LOOP: f32 = 6.4;
        const DROP: f32 = 2.4; // the tower lands
        const TAP: f32 = 3.6; // its popup opens
        const SELL: f32 = 4.6; // Sell is pressed
        if self.tour_t > LOOP {
            self.tour_t = 0.;
        }
        let t = self.tour_t;
        if t < 0.1 {
            self.set_tab(ShopTab::Towers);
        }
        let ease = |a: f32| {
            let a = a.clamp(0., 1.);
            a * a * (3. - 2. * a)
        };
        let spot = self.demo_spot();
        let demo = Tower::new(spot, 0, self.tower_price(TOWERS[0].cost));
        // the popup's Sell button
        let sell = Self::sell_rect(Self::popup_rect(spot)).center();
        // glide to the card, drag it to the spot, step off and back to tap the tower, then over to Sell
        let mut at = first_card() + vec2(70., 90.) * (1. - ease(t / GLIDE));
        at = at.lerp(spot, ease((t - 1.0) / 1.3));
        at = at.lerp(spot + vec2(40., 30.), ease((t - 2.6) / 0.4));
        at = at.lerp(spot, ease((t - 3.1) / 0.4));
        at = at.lerp(sell, ease((t - 3.8) / 0.6));
        if (DROP..SELL).contains(&t) {
            draw_tower(0, [0, 0], spot, 0., 0., 0., self.time, 1., 0, false);
        }
        if (0.9..DROP).contains(&t) {
            // the tower being dragged, with its range, like a real placement
            let (r, c) = (TOWERS[0].range.max(26.), rgb(120, 220, 140));
            if at.y < FIELD_H {
                draw_circle(at.x, at.y, r, alpha(c, 0.18));
                draw_circle_lines(at.x, at.y, r, 2., alpha(c, 0.8));
            }
            draw_tower(0, [0, 0], at, 0., 0., 0., 0., 1., 0, false);
        }
        if (TAP..SELL).contains(&t) {
            // the real popup, for a tower that only exists while it's drawn (the pointer is the only one clicking)
            let selected = self.selected.replace(self.towers.len());
            self.towers.push(demo);
            self.tower_popup(vec2(-1e4, -1e4));
            self.towers.pop();
            self.selected = selected;
        }
        if (SELL..SELL + 1.4).contains(&t) {
            text_co("Sold! (just a demo: your gold is safe)", sell.x, sell.y - 34. - (t - SELL) * 16., 16., GOLD_C);
        }
        if t < SELL + 0.8 {
            let press = if (0.9..DROP).contains(&t) { 1. } else { [TAP, SELL].iter().map(|&c| 1. - ((t - c).abs() / 0.12).min(1.)).fold(0., f32::max) };
            let ring = [0.9, DROP, TAP, SELL].iter().map(|&c| t - c).find(|d| (0.0..0.45).contains(d)).map(|d| d / 0.45);
            Self::tour_pointer(at, press, ring);
        }
    }

    /// Draws the current tutorial step on top of everything and handles its buttons (Back / Skip / Next).
    pub(super) fn tutorial_ui(&mut self, save: &mut Save, m: Vec2) {
        let Some(i) = self.tutorial else { return };
        // the demo pointer: fire whatever it reached this frame
        let script = self.tour_script(i);
        let before = self.tour_t;
        self.tour_t += get_frame_time();
        for &(at, _, act) in &script {
            if before <= at && at < self.tour_t {
                match act {
                    Act::Tab(tab) => self.set_tab(tab),
                    Act::Expand(big) => self.casino.big = big,
                    Act::Point => {}
                }
            }
        }
        // a hands-on step moves on as soon as it's done
        let done = i == BUY_STEP && (!self.training.is_empty() || !self.units.is_empty() || !self.towers.is_empty());
        if done {
            return self.tour_go(Some(i + 1), save);
        }

        let (spot, panel_r) = self.tour_layout(i);
        // while a tower is being placed the whole field has to show
        let placing = i == BUY_STEP && self.placing.is_some();
        let shade = Color::new(0.03, 0.01, 0.03, if Self::tour_hands_on(i) { 0.45 } else { 0.62 });
        match spot {
            _ if placing || i == BUILD_STEP => {}
            // everything but the spotlight goes dark
            Some(s) => {
                draw_rectangle(0., 0., W, s.y, shade);
                draw_rectangle(0., s.bottom(), W, H - s.bottom(), shade);
                draw_rectangle(0., s.y, s.x, s.h, shade);
                draw_rectangle(s.right(), s.y, W - s.right(), s.h, shade);
                let glow = 0.55 + 0.45 * (self.clock * 4.).sin();
                draw_rectangle_lines(s.x, s.y, s.w, s.h, 4., alpha(GOLD_C, glow));
            }
            None => draw_rectangle(0., 0., W, H, shade),
        }

        let (title, body) = (STEPS[i].0, Self::tour_text(i));
        let (x, y, w, h) = (panel_r.x, panel_r.y, panel_r.w, panel_r.h);
        panel(x, y, w, h, 16., CREAM);
        title_at(title, x + 20., y + 36., 26., DARK);
        // a returning player's tour skips the hands-on step, so it's one shorter
        let (n, of) = if self.tour_guided { (i + 1, STEPS.len()) } else { (if i > BUY_STEP { i } else { i + 1 }, STEPS.len() - 1) };
        text_r(&format!("{n}/{of}"), x + w - 20., y + 32., 15., rgb(140, 110, 115));
        for (n, line) in wrap(&body, w - 40., 17.).iter().enumerate() {
            text_at(line, x + 20., y + 66. + n as f32 * 21., 17., rgb(90, 60, 70));
        }

        if i == BUILD_STEP {
            self.build_demo();
        }
        // a pointer that only clicks leaves once it has clicked its last button
        let last_click = script.last().filter(|e| e.2 != Act::Point && e.0 > 0.).map(|e| e.0);
        if !script.is_empty() && !placing && last_click.is_none_or(|at| self.tour_t < at + 0.8) {
            // glide in from below-right to the first spot, then from spot to spot, pressing the ones it clicks
            let t = self.tour_t;
            let ease = |a: f32| a * a * (3. - 2. * a);
            let mut p = script[0].1 + vec2(70., 90.) * (1. - ease((t / GLIDE).clamp(0., 1.)));
            for w in script.windows(2) {
                let (a, b) = (w[0], w[1]);
                p = p.lerp(b.1, ease(((t - (b.0 - GLIDE - 0.1)) / GLIDE).clamp(0., 1.)) * (t > a.0) as u8 as f32);
            }
            let (mut press, mut ring) = (0., None);
            for &(at, _, act) in &script {
                if act != Act::Point && at > 0. {
                    press = f32::max(press, 1. - ((t - at).abs() / 0.12).min(1.));
                    if (0.0..0.45).contains(&(t - at)) {
                        ring = Some((t - at) / 0.45);
                    }
                }
            }
            if script.iter().all(|s| s.2 == Act::Point || s.0 == 0.) {
                p.y += (self.clock * 4.).sin() * 4.; // just pointing: a gentle bob
            }
            Self::tour_pointer(p, press, ring);
        }

        let by = y + h - 50.;
        let last = i == LAST_STEP;
        let hands_on = Self::tour_hands_on(i);
        let next = !hands_on
            && (button(Rect::new(x + w - 150., by, 130., 36.), if last { "Let's play!" } else { "Next" }, true, m, GREEN_C, CREAM, 18.)
                || is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Right));
        if hands_on {
            text_r("Buy one to continue", x + w - 24., by + 24., 17., GREEN_C);
        }
        let back = i > 0 && (button(Rect::new(x + w - 270., by, 108., 36.), "Back", true, m, TEAL, CREAM, 18.) || is_key_pressed(KeyCode::Left));
        let skip = !last && (button(Rect::new(x + 20., by, 130., 36.), "Skip tutorial", true, m, rgb(120, 28, 48), CREAM, 16.) || is_key_pressed(KeyCode::Escape));
        // a returning player skips the hands-on steps
        let guided = self.tour_guided;
        if back {
            self.tour_go(Some(if i == LAST_STEP && !guided { BUILD_STEP } else { i - 1 }), save);
        } else if next && !last {
            self.tour_go(Some(if i + 1 == BUY_STEP && !guided { LAST_STEP } else { i + 1 }), save);
        } else if next || skip {
            self.tour_go(None, save);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hold_line_step_shows_the_flag() {
        assert_eq!(STEPS[HOLD_STEP].0, "The Divide");
        for &map in crate::maps::tables() {
            let g = Game::new(map, &Save::default());
            let flag = g.track.pos(g.hold_line());
            let spot = g.tutorial_spot(HOLD_STEP, 1.).unwrap();
            assert!(spot.contains(flag) && spot.contains(flag - vec2(0., 39.)), "{}", MAPS[map].name);
        }
    }

    #[test]
    fn every_tutorial_spotlight_is_on_screen() {
        for map in 0..MAPS.len() {
            let g = Game::new(map, &Save::default());
            for (i, k) in (0..STEPS.len()).flat_map(|i| [(i, 1.), (i, 1.5)]) {
                if let Some(r) = g.tutorial_spot(i, k) {
                    assert!(r.x >= 0. && r.y >= 0. && r.right() <= W && r.bottom() <= H && r.w > 0. && r.h > 0., "step {i} on map {map}: {r:?}");
                }
            }
        }
    }

    #[test]
    fn the_hands_on_step_waits_for_a_buy() {
        assert_eq!((STEPS[BUILD_STEP].0, STEPS[BUY_STEP].0), ("How to build", "Your turn!"));
        let mut g = Game::new(0, &Save::default());
        g.tutorial = Some(BUY_STEP);
        // the casino stays shut (the shop and field get through: that needs text measuring, so a window)
        let strip = g.casino.strip().center();
        assert_ne!(g.tour_mouse(strip), strip);
        g.tutorial = Some(4);
        assert_ne!(g.tour_mouse(first_card()), first_card(), "other steps let nothing through");
        // the starting gold covers both buys
        let tower = TOWERS.iter().map(|t| t.cost).min().unwrap();
        let troop = KINDS[0].iter().map(|k| k.cost).min().unwrap();
        assert!(Save::default().boosts().start_gold >= tower + troop);
    }
}
